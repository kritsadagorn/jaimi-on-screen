//! Jaimi's AI providers. The user brings their own key; requests go straight from their machine to the provider
//! they picked and nowhere else. Blocking HTTP (run it on a worker thread), no async runtime.
//!
//! - `Provider::Claude`: the Claude Messages API (`POST /v1/messages`)
//! - `Provider::OpenAi`: any OpenAI-compatible `POST {base}/chat/completions` (OpenAI, OpenRouter, Gemini's
//!   compatible endpoint, Ollama and other local servers)

use serde_json::{Value, json};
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
        Provider::OpenAi => openai(s, system, history, question, 4000),
    }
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
        Provider::OpenAi => openai(s, rules, &[], &question, 400)?,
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
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .http_status_as_error(false)
        .user_agent("jaimi")
        .build()
        .into()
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

fn openai(s: &Settings, system: &str, history: &[Turn], question: &str, max: u32) -> Result<Answer, Error> {
    let mut messages = vec![];
    if !system.is_empty() {
        messages.push(json!({"role": "system", "content": system}));
    }
    for t in history {
        messages.push(json!({"role": "user", "content": t.user}));
        messages.push(json!({"role": "assistant", "content": t.assistant}));
    }
    messages.push(json!({"role": "user", "content": question}));
    let body = json!({"model": s.model(), "max_tokens": max, "messages": messages});
    let mut req = agent().post(format!("{}/chat/completions", s.base())).header("content-type", "application/json");
    if !s.key.trim().is_empty() {
        req = req.header("authorization", format!("Bearer {}", s.key.trim()));
    }
    let v = send(req, &body)?;
    let text =
        v["choices"][0]["message"]["content"].as_str().ok_or_else(|| Error::Bad("no choices".into()))?.to_string();
    Ok(Answer {
        text: tidy(&text),
        turn: Turn { user: question.into(), assistant: json!(text) },
        input_tokens: v["usage"]["prompt_tokens"].as_u64().unwrap_or(0),
        output_tokens: v["usage"]["completion_tokens"].as_u64().unwrap_or(0),
    })
}

/// The answer shows as plain text: drop markdown emphasis and heading marks.
pub fn tidy(text: &str) -> String {
    text.lines()
        .map(|l| l.trim_start_matches('#').trim_start().replace("**", "").replace("__", ""))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut s =
            Settings { provider: Provider::Claude, key: String::new(), model: String::new(), base_url: String::new() };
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
