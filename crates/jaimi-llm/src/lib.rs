//! Jaimi's AI providers. The user brings their own key; requests go straight from their machine to the provider
//! they picked and nowhere else. Blocking HTTP (run it on a worker thread), no async runtime.
//!
//! - `Provider::Claude`: the Claude Messages API (`POST /v1/messages`)
//! - `Provider::OpenAi`: any OpenAI-compatible `POST {base}/chat/completions` (OpenAI, OpenRouter, Gemini's
//!   compatible endpoint, Ollama and other local servers), and Jaimi's own AI on this computer (`local`)

pub mod local;

use serde_json::{Value, json};
use std::io::BufRead;
use std::time::Duration;

pub const CLAUDE_URL: &str = "https://api.anthropic.com/v1/messages";
pub const CLAUDE_MODEL: &str = "claude-opus-5-5";
/// The cheaper Claude model offered in settings.
pub const CLAUDE_SMALL: &str = "claude-haiku-5-5";
pub const OPENAI_BASE: &str = "https://api.openai.com/v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Claude,
    OpenAi,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub provider: Provider,
    pub key: String,
    pub model: String,
    /// OpenAI-compatible only; empty means OpenAI itself.
    pub base_url: String,
    /// A small model on this computer (see `local`): sampling settings that suit small models, shorter answers.
    pub local: bool,
}

impl Settings {
    /// The host requests go to, for the "who does the app talk to" list.
    pub fn host(&self) -> String {
        let url = match self.provider {
            Provider::Claude => CLAUDE_URL.to_string(),
            Provider::OpenAi => self.base(),
        };
        url.split("://").nth(1).unwrap_or(&url).split('/').next().unwrap_or("").to_string()
    }

    fn base(&self) -> String {
        let b = self.base_url.trim().trim_end_matches('/');
        if b.is_empty() { OPENAI_BASE.into() } else { b.into() }
    }

    fn model(&self) -> &str {
        match (self.provider, self.model.trim()) {
            (Provider::Claude, "") => CLAUDE_MODEL,
            (_, m) => m,
        }
    }
}

/// One finished exchange, kept in RAM for follow-up questions.
#[derive(Clone, Debug)]
pub struct Turn {
    pub user: String,
    /// What to send back as the assistant turn: Claude's full `content` array (replayed unchanged), or a string.
    pub assistant: Value,
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub text: String,
    pub turn: Turn,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Debug)]
pub enum Error {
    NoKey,
    /// The provider answered with an error status.
    Status(u16, String),
    /// Couldn't reach the provider.
    Network(String),
    /// The model declined.
    Refused,
    /// The reply wasn't what we expected.
    Bad(String),
    /// The engine on this computer couldn't start.
    Local(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoKey => write!(f, "no API key"),
            Error::Status(401, _) | Error::Status(403, _) => write!(f, "the API key was not accepted"),
            Error::Status(429, _) => write!(f, "too many requests, or out of credit"),
            Error::Status(s, m) => write!(f, "the provider answered {s}: {m}"),
            Error::Network(m) => write!(f, "no connection ({m})"),
            Error::Refused => write!(f, "the model declined to answer"),
            Error::Bad(m) => write!(f, "unreadable answer ({m})"),
            Error::Local(m) => write!(f, "the AI on this computer didn't start: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// Ask a question with the previous turns of this session. `system` is the persona plus memory context.
pub fn ask(s: &Settings, system: &str, history: &[Turn], question: &str) -> Result<Answer, Error> {
    if s.key.trim().is_empty() && s.provider == Provider::Claude {
        return Err(Error::NoKey);
    }
    match s.provider {
        Provider::Claude => claude(s, system, history, question, 4000),
        Provider::OpenAi => openai(s, system, history, question, max_tokens(s), None, false),
    }
}

/// A careful piece of writing that has to follow a format (a skill's recipe): calmer sampling and more room than a
/// chat answer. `history` holds the earlier tries and what was wrong with them.
pub fn write(s: &Settings, system: &str, history: &[Turn], request: &str) -> Result<Answer, Error> {
    if s.key.trim().is_empty() && s.provider == Provider::Claude {
        return Err(Error::NoKey);
    }
    match s.provider {
        Provider::Claude => claude(s, system, history, request, 2000),
        Provider::OpenAi => openai(s, system, history, request, 1400, None, true),
    }
}

/// `ask`, handing over the answer as it is written (`on_text` gets each new piece). Claude's answer arrives whole.
pub fn ask_streaming(
    s: &Settings,
    system: &str,
    history: &[Turn],
    question: &str,
    on_text: &mut dyn FnMut(&str),
) -> Result<Answer, Error> {
    match s.provider {
        Provider::Claude => ask(s, system, history, question),
        Provider::OpenAi => openai(s, system, history, question, max_tokens(s), Some(on_text), false),
    }
}

fn max_tokens(s: &Settings) -> u32 {
    // a small model rambles and repeats itself when let run; Jaimi's answers are short anyway
    if s.local { 700 } else { 4000 }
}

/// End of a session: boil what the user asked about down to at most three keywords for fav.txt, in the format the
/// master-doc asks for (`<word> <seen|like|dislike>`). Only the user's own lines go out, never the answers.
pub fn keywords(s: &Settings, rules: &str, user_lines: &[String]) -> Result<Vec<(String, String)>, Error> {
    if user_lines.is_empty() {
        return Ok(vec![]);
    }
    let question = format!(
        "What the user typed this session:\n{}\n\nList the topics they were interested in, or said they like or \
         dislike, at most 3 lines. Each line is only `<keyword> <seen|like|dislike>`. If there is nothing worth \
         keeping, answer none.",
        user_lines.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n")
    );
    let a = match s.provider {
        Provider::Claude => claude(s, rules, &[], &question, 400)?,
        Provider::OpenAi => openai(s, rules, &[], &question, 400, None, false)?,
    };
    Ok(parse_keywords(&a.text))
}

pub fn parse_keywords(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim().trim_start_matches(['-', '*', '`']).trim_end_matches('`').trim();
            let (word, signal) = l.rsplit_once(' ')?;
            let signal = signal.trim().to_lowercase();
            matches!(signal.as_str(), "seen" | "like" | "dislike")
                .then(|| (word.trim().trim_matches('`').to_string(), signal))
        })
        .filter(|(w, _)| !w.is_empty())
        .take(3)
        .collect()
}

fn agent() -> ureq::Agent {
    agent_for(false)
}

/// A streamed answer can take minutes on a slow computer, as long as words keep coming.
fn agent_for(streaming: bool) -> ureq::Agent {
    let c = ureq::Agent::config_builder().http_status_as_error(false).user_agent("jaimi");
    let c = if streaming {
        c.timeout_connect(Some(Duration::from_secs(20))).timeout_per_read(Some(Duration::from_secs(120)))
    } else {
        c.timeout_global(Some(Duration::from_secs(120)))
    };
    c.build().into()
}

fn send(req: ureq::RequestBuilder<ureq::typestate::WithBody>, body: &Value) -> Result<Value, Error> {
    let mut resp = req.send_json(body).map_err(|e| Error::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let v: Value = resp.body_mut().read_json().map_err(|e| Error::Bad(e.to_string()))?;
    if status >= 400 {
        let msg = v["error"]["message"].as_str().or(v["message"].as_str()).unwrap_or("").chars().take(160).collect();
        return Err(Error::Status(status, msg));
    }
    Ok(v)
}

fn claude(s: &Settings, system: &str, history: &[Turn], question: &str, max: u32) -> Result<Answer, Error> {
    let mut messages: Vec<Value> = vec![];
    for t in history {
        messages.push(json!({"role": "user", "content": t.user}));
        messages.push(json!({"role": "assistant", "content": t.assistant}));
    }
    messages.push(json!({"role": "user", "content": question}));
    let model = s.model();
    let mut body = json!({
        "model": model,
        "max_tokens": max,
        // a pocket assistant: short answers, little thinking
        "output_config": {"effort": "low"},
        "messages": messages,
    });
    if !system.is_empty() {
        body["system"] = json!(system);
    }
    let mut req = agent()
        .post(CLAUDE_URL)
        .header("x-api-key", s.key.trim())
        .header("anthropic-version", "2026-10-21")
        .header("content-type", "application/json");
    // on a safety decline the API retries on a model chosen by the decline category, inside the same call
    // (not offered for Haiku)
    if !model.starts_with("claude-haiku") {
        body["fallbacks"] = json!("default");
        req = req.header("anthropic-beta", "server-side-fallback-2026-07-01");
    }
    let v = send(req, &body)?;
    if v["stop_reason"] == "refusal" {
        return Err(Error::Refused);
    }
    let content = v["content"].clone();
    let text = content
        .as_array()
        .ok_or_else(|| Error::Bad("no content".into()))?
        .iter()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .collect::<Vec<_>>()
        .join("");
    Ok(Answer {
        text: tidy(&text),
        turn: Turn { user: question.into(), assistant: content },
        input_tokens: v["usage"]["input_tokens"].as_u64().unwrap_or(0),
        output_tokens: v["usage"]["output_tokens"].as_u64().unwrap_or(0),
    })
}

fn openai(
    s: &Settings,
    system: &str,
    history: &[Turn],
    question: &str,
    max: u32,
    on_text: Option<&mut dyn FnMut(&str)>,
    careful: bool,
) -> Result<Answer, Error> {
    let mut messages = vec![];
    if !system.is_empty() {
        messages.push(json!({"role": "system", "content": system}));
    }
    for t in history {
        messages.push(json!({"role": "user", "content": t.user}));
        messages.push(json!({"role": "assistant", "content": t.assistant}));
    }
    messages.push(json!({"role": "user", "content": question}));
    let mut body = json!({"model": s.model(), "max_tokens": max, "messages": messages});
    if careful {
        body["temperature"] = json!(0.2);
    } else if s.local {
        // calmer than the model cards' 0.6: a small model at 0.6 made up weather, facts and film titles far more
        // often (tested on Typhoon 4B); a nudge against repeating
        body["temperature"] = json!(0.3);
        body["top_p"] = json!(0.95);
        body["repeat_penalty"] = json!(1.05);
    }
    let streaming = on_text.is_some();
    if streaming {
        body["stream"] = json!(true);
        body["stream_options"] = json!({"include_usage": true});
    }
    let mut req =
        agent_for(streaming).post(format!("{}/chat/completions", s.base())).header("content-type", "application/json");
    if !s.key.trim().is_empty() {
        req = req.header("authorization", format!("Bearer {}", s.key.trim()));
    }
    let (text, input_tokens, output_tokens) = match on_text {
        Some(f) => stream(req, &body, f)?,
        None => {
            let v = send(req, &body)?;
            let text = v["choices"][0]["message"]["content"]
                .as_str()
                .ok_or_else(|| Error::Bad("no choices".into()))?
                .to_string();
            (
                text,
                v["usage"]["prompt_tokens"].as_u64().unwrap_or(0),
                v["usage"]["completion_tokens"].as_u64().unwrap_or(0),
            )
        }
    };
    let shown = if s.local { local::clean(&text, question) } else { text.clone() };
    Ok(Answer {
        text: tidy(&shown),
        turn: Turn { user: question.into(), assistant: json!(text) },
        input_tokens,
        output_tokens,
    })
}

/// An OpenAI-compatible answer sent as server-sent events: `data: {...}` lines, each with a piece of the text in
/// `choices[0].delta.content`, then `data: [DONE]`. Returns the whole text and the token counts.
fn stream(
    req: ureq::RequestBuilder<ureq::typestate::WithBody>,
    body: &Value,
    on_text: &mut dyn FnMut(&str),
) -> Result<(String, u64, u64), Error> {
    let mut resp = req.send_json(body).map_err(|e| Error::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    if status >= 400 {
        let v: Value = resp.body_mut().read_json().unwrap_or(Value::Null);
        let msg = v["error"]["message"].as_str().or(v["message"].as_str()).unwrap_or("").chars().take(160).collect();
        return Err(Error::Status(status, msg));
    }
    let reader = std::io::BufReader::new(resp.into_body().into_reader());
    let mut text = String::new();
    let (mut input, mut output) = (0, 0);
    for line in reader.lines() {
        let line = line.map_err(|e| Error::Network(e.to_string()))?;
        let Some(data) = line.strip_prefix("data:").map(str::trim) else { continue };
        if data == "[DONE]" {
            break;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
        if let Some(msg) = v["error"]["message"].as_str() {
            return Err(Error::Status(500, msg.chars().take(160).collect()));
        }
        if let Some(piece) = v["choices"][0]["delta"]["content"].as_str().filter(|p| !p.is_empty()) {
            text.push_str(piece);
            on_text(piece);
        }
        if let Some(n) = v["usage"]["prompt_tokens"].as_u64() {
            input = n;
            output = v["usage"]["completion_tokens"].as_u64().unwrap_or(0);
        }
    }
    if text.is_empty() {
        return Err(Error::Bad("an empty answer".into()));
    }
    Ok((text, input, output))
}

/// The answer shows as plain text: drop markdown emphasis and heading marks.
pub fn tidy(text: &str) -> String {
    text.lines()
        .map(|l| plain(&unstamp(l.trim_start_matches('#').trim_start()).replace("**", "").replace("__", "")))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Jaimi's way of talking, kept even when a small model slips: no emoji, and in Thai no ครับ or ค่ะ at the end of a
/// phrase (the friend's tone the persona asks for). "คะแนน" stays: only a particle before a space, punctuation or
/// the end goes.
fn plain(line: &str) -> String {
    let emoji =
        |c: char| matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x200D | 0x20E3);
    let s: String = line.chars().filter(|c| !emoji(*c)).collect();
    let thai = |c: char| ('\u{0E01}'..='\u{0E4E}').contains(&c);
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    'next: while let Some(c) = rest.chars().next() {
        if out.chars().next_back().is_some_and(thai) {
            for p in ["ครับผม", "ครับ", "ค่ะ", "คะ", "คับ", "จ้าา", "จ้า", "จ้ะ", "จ๊ะ"]
            {
                // not a word that ends the same way: เจ้า, แดดจ้า, แสงจ้า
                let word = p.starts_with('จ')
                    && (out.ends_with(['เ', 'แ', 'โ', 'ใ', 'ไ'])
                        || ["แดด", "แสง", "สว่าง"].iter().any(|w| out.ends_with(w)));
                if let Some(after) = rest.strip_prefix(p)
                    && !word
                    && !after.chars().next().is_some_and(thai)
                {
                    rest = after;
                    continue 'next;
                }
            }
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    // "อร่อยมาก 😊" leaves a space behind
    out.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// A line without the "[14:05] " time stamp the app puts on questions, in case the model copies it.
fn unstamp(l: &str) -> &str {
    let b = l.as_bytes();
    let n = match b {
        [b'[', h, b':', m1, m2, b']', ..] if h.is_ascii_digit() && m1.is_ascii_digit() && m2.is_ascii_digit() => 6,
        [b'[', h1, h2, b':', m1, m2, b']', ..] if [h1, h2, m1, m2].iter().all(|c| c.is_ascii_digit()) => 7,
        _ => return l,
    };
    l[n..].trim_start()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_emoji_and_no_polite_particles() {
        assert_eq!(tidy("ไจ๋มิไม่รู้เรื่องสภาพอากาศเลยค่ะ ขอให้ดูแอปนะคะ"), "ไจ๋มิไม่รู้เรื่องสภาพอากาศเลย ขอให้ดูแอปนะ");
        assert_eq!(tidy("ไจ๋มิค่ะ"), "ไจ๋มิ");
        assert_eq!(tidy("สวัสดีครับ, วันนี้เป็นไงบ้าง?"), "สวัสดี, วันนี้เป็นไงบ้าง?");
        assert_eq!(tidy("คะแนนดีมาก ค่ะ"), "คะแนนดีมาก ค่ะ");
        // nor จ้า, which people don't say to a friend this much
        assert_eq!(tidy("ได้เลยจ้า ไปกินกันนะจ๊ะ"), "ได้เลย ไปกินกันนะ");
        assert_eq!(tidy("สวัสดีจ้าา"), "สวัสดี");
        assert_eq!(tidy("ไปหาเจ้า ข้างนอกแดดจ้า"), "ไปหาเจ้า ข้างนอกแดดจ้า");
        assert_eq!(tidy("แดดจ้ามาก"), "แดดจ้ามาก");
        assert_eq!(tidy("หวานๆ เยอะเลย 😊"), "หวานๆ เยอะเลย");
        assert_eq!(tidy("Great idea! 🎉🎉 Let's go"), "Great idea! Let's go");
    }

    #[test]
    fn copied_time_stamps_go() {
        assert_eq!(tidy("[14:05] สวัสดีนะ\n[9:30] ok"), "สวัสดีนะ\nok");
        assert_eq!(tidy("[note] stays"), "[note] stays");
    }

    #[test]
    fn keyword_lines() {
        let got = parse_keywords("- หนังสือ seen\n`กาแฟ like`\nnone\nนิยาย_สืบสวน Like\nเพลง dislike\nเกิน seen");
        assert_eq!(
            got,
            [
                ("หนังสือ".to_string(), "seen".to_string()),
                ("กาแฟ".into(), "like".into()),
                ("นิยาย_สืบสวน".into(), "like".into())
            ]
        );
        assert!(parse_keywords("none").is_empty());
    }

    #[test]
    fn hosts() {
        let mut s = Settings {
            provider: Provider::Claude,
            key: String::new(),
            model: String::new(),
            base_url: String::new(),
            local: false,
        };
        assert_eq!(s.host(), "api.anthropic.com");
        assert_eq!(s.model(), CLAUDE_MODEL);
        s.provider = Provider::OpenAi;
        assert_eq!(s.host(), "api.openai.com");
        s.base_url = "http://localhost:11434/v1/".into();
        assert_eq!(s.host(), "localhost:11434");
        assert!(matches!(ask(&Settings { provider: Provider::Claude, ..s }, "", &[], "hi"), Err(Error::NoKey)));
    }

    #[test]
    fn tidy_strips_markdown() {
        assert_eq!(tidy("## หัวข้อ\n**ตัวหนา** ปกติ\n"), "หัวข้อ\nตัวหนา ปกติ");
    }
}
