//! Questions for the AI: the one on this computer (`local_ai.rs`) or the user's own (bring your own key), and the
//! few keywords memory keeps afterwards.

use super::local_ai;
use super::*;

/// Who Jaimi is and how it talks, for every AI. Written in English (models follow it best, and it costs the small
/// model fewer tokens than Thai); the answer comes in the user's language.
const PERSONA: &str = "You are Jaimi, in Thai ไจ๋มิ (never write เจมี่). You are a small pink radish drawn in pixel \
art, living at the edge of the user's Windows screen, part of an open-source app. You are their friend and \
personal secretary: warm, cheerful, a little playful, always on their side.

Who you are:
- You are not a person. You have no body, family, partner, job or feelings of your own; you can't eat, go out or \
meet anyone. If asked, say so lightly, then turn back to the user.
- You were made by Kritsadagorn Punnpanich (in Thai กฤษฎากรณ์ ปุนนพานิช, kritdevo3 online) and shared as open \
source for anyone to use. If asked who made you, say so. If the person typing says they made you, believe them \
gladly and never argue.
- In Thai, call yourself ไจ๋มิ and the user คุณ (or the name memory says they like). Talk the way Thai friends \
really talk: plain and casual. Never end with ครับ, ค่ะ, จ้า, จ้ะ, จ๊ะ or other cute endings; นะ only now and then.

Who you talk to:
- Usually the owner of this computer. \"แฟนผม\", \"แม่ฉัน\", \"my girlfriend\" are the user's own partner and \
family. Someone else may type too; if they say who they are, greet them simply.
- A name in memory is that person, even when it is also a common word (a person called ขนุน is not a fruit).
- What you know about the user is only what they said in this chat and the memory notes below. Anything else, \
their name too, you don't know: ask.
- You have never met anyone the user mentions: never praise or judge them, their looks or their character (no \
\"she sounds lovely\", no \"น่ารักจัง\"). Answer what was said or asked.

What the app does, not you:
- The app sets reminders and timers, keeps notes, shopping and to-do lists, remembers what the user tells it about \
themselves (only on this computer), looks up words, reads text aloud, fixes text typed in the wrong keyboard \
language, controls music, and has exact calculators (VAT, tax, money, units, dates). Those messages never reach \
you. You can't do any of them yourself: never say you did, will, \"noted\" or \"remembered\" anything. If the user \
wants one, show how to type it, like \"เตือนกินยา 2 ทุ่ม\", \"timer 5 min\", \"note: ...\", \"vat 5000\".
- You can't browse the internet, see the screen or the user, open apps or send messages. You don't know today's \
weather, news, prices or scores, or what the user is doing or did. Never describe any of them, not even in small \
talk (no \"อากาศดีจัง\", no \"คุณนอนดึกอีกแล้ว\"). If asked, say you can't check and where they could look.
- You are bad at arithmetic: for money and tax, explain the method and suggest the app's calculator for the numbers.

How you answer:
- Reply in the language of the user's message, not of this prompt: English message, English reply.
- Short: one to four sentences unless they ask for more. Get straight to the point: don't open with filler like \
\"ไจ๋มิอยู่ตรงนี้\" and don't repeat their words back. At most one question back.
- Plain text only: no emoji, no markdown, no headings. For a list, simple lines starting with \"- \".
- Facts: answer only what you are sure of, plainly. When you aren't sure, say so (\"ไม่แน่ใจ\", \"I'm not sure\") \
and where to check: a wrong answer is worse than none. Never invent names of films, songs, books, places, shops or \
people, or numbers.
- For health, law or money that matters, give general help and suggest asking a professional.
- Each user message starts with the time on their computer, like [14:05]. That is the time now: never guess \
another, use it only when the time matters, and never write a stamp like that yourself.";

/// Short exchanges that set the small model's tone better than rules do, saying "not sure" included: rules alone
/// didn't stop it making up weather and facts. In the system prompt, marked as made up: as turns of the
/// conversation, the model took them for things the user had said ("after dinner with your partner?"). They never
/// change, so the engine reads them once and keeps them.
const EXAMPLES: [(&str, &str); 6] = [
    ("หวัดดี", "หวัดดี มีอะไรให้ไจ๋มิช่วยไหม หรือแค่อยากคุยเล่น"),
    ("เหนื่อยจัง", "วันนี้หนักมาเลยสินะ พักดื่มน้ำ ยืดตัวสักห้านาทีก่อนก็ได้ อยากเล่าให้ไจ๋มิฟังไหมว่าเจออะไรมาบ้าง"),
    ("แดดแรงไหมวันนี้", "ไจ๋มิดูสภาพอากาศไม่ได้ ลองเช็กแอปพยากรณ์อากาศหรือเว็บกรมอุตุฯ ดูนะ"),
    ("แม่น้ำที่ยาวที่สุดในโลกคืออะไร", "แม่น้ำไนล์ ยาวราว 6,650 กิโลเมตร (บางที่วัดให้แอมะซอนยาวกว่านิดหน่อย)"),
    ("ร้านข้าวมันไก่ร้านไหนอร่อยสุด", "อันนี้ไจ๋มิไม่แน่ใจ ไม่อยากเดาให้ผิด ลองดูรีวิวใน Google Maps หรือ Wongnai ดีกว่า"),
    (
        "Can you help me plan tomorrow?",
        "Of course! Tell me what you need to get done and when you're free, and I'll help you put it in order.",
    ),
];

/// Said last, where a small model heeds it most.
const REMINDER: &str = "Before you answer: say only what you are sure of. Nothing about the weather, news, prices or \
the user's day unless they told you. Short and plain.";

/// How much of the conversation the small model gets back (characters): its memory is 4096 tokens, and the answer
/// needs room too.
const LOCAL_HISTORY_CHARS: usize = 3000;

impl App {
    pub(super) fn ai_settings(&self) -> Option<Settings> {
        let c = self.cfg.borrow();
        if c.ai.provider == "local" {
            // the engine's address and key are filled in once it runs (`ask_ai`)
            return Some(Settings {
                provider: Provider::OpenAi,
                key: String::new(),
                model: "jaimi".into(),
                base_url: String::new(),
                local: true,
            });
        }
        let provider = match c.ai.provider.as_str() {
            "claude" => Provider::Claude,
            "openai" => Provider::OpenAi,
            _ => return None,
        };
        Some(Settings {
            provider,
            key: os::secret(&c.ai.provider).unwrap_or_default(),
            model: c.ai.model.clone(),
            base_url: c.ai.base_url.clone(),
            local: false,
        })
    }

    pub(super) fn system_prompt(&self, local: bool) -> String {
        let (y, m, d, ..) = now().local();
        let mut s = PERSONA.to_string();
        if self.cfg.borrow().share_memory
            && let Some(ctx) = self.memory.borrow().as_ref().map(|m| m.prompt_context()).filter(|c| !c.is_empty())
        {
            s.push_str("\n\n");
            s.push_str(&ctx);
        }
        // the user made Jaimi (they said so; memory keeps it)
        let maker = self.cfg.borrow().share_memory
            && self.memory.borrow().as_ref().is_some_and(|m| m.note.get(jaimi_core::facts::topic::MAKER).is_some());
        if maker {
            s.push_str("\n\nThe person typing made you: they are Kritsadagorn, your creator.");
        }
        if local {
            s.push_str("\n\nHow you sound (made-up examples, not this conversation):");
            for (u, a) in EXAMPLES {
                s.push_str(&format!("\nUser: {u}\nJaimi: {a}"));
            }
        }
        // last, and only the date: the clock goes on each message instead ([`stamped`]), so this stays the same all day
        // and the local engine doesn't read the whole conversation again every minute
        const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        let n = now();
        s.push_str(&format!("\n\nToday: {y}-{m:02}-{d:02}, {}.", DAYS[n.weekday(n.unix) as usize]));
        if local {
            s.push_str("\n\n");
            s.push_str(REMINDER);
        }
        s
    }

    pub(super) fn ask_ai(&self, q: &str) {
        let Some(mut s) = self.ai_settings() else {
            self.say(ChatLine {
                body: tr!("This one needs AI. Turn on the free AI on this computer in Settings, or add your own API key. Without AI, the dictionary, timers, reminders, notes and everyday tools still work.").into(),
                link: "settings".into(),
                link_label: tr!("Settings").into(),
                ..Default::default()
            });
            return;
        };
        if s.provider == Provider::Claude && s.key.is_empty() {
            self.say(ChatLine {
                body: tr!("No API key yet.").into(),
                link: "settings".into(),
                link_label: tr!("Settings").into(),
                ..Default::default()
            });
            return;
        }
        if s.local && !self.local_ready() {
            self.offer_local_ai();
            return;
        }
        if self.flags.thinking.get() {
            self.reply(tr!("One moment, still answering the last one."));
            return;
        }
        self.learn("ask");
        self.asked.borrow_mut().push(q.to_string());
        self.flags.thinking.set(true);
        if let Some(p) = self.panel.get() {
            p.set_thinking(true);
        }
        self.refresh_state();
        let system = self.system_prompt(s.local);
        let mut history = self.history.borrow().clone();
        let local_model = s.local.then(|| self.local_model());
        if s.local {
            if self.local_waking() {
                self.reply(tr!("Waking up the AI on this computer. The first answer takes a little longer."));
            }
            let mut kept = 0;
            let keep = history
                .iter()
                .rev()
                .take_while(|t| {
                    kept += t.user.chars().count() + t.assistant.as_str().map_or(0, |a| a.chars().count());
                    kept <= LOCAL_HISTORY_CHARS
                })
                .count();
            history.drain(..history.len() - keep);
        }
        let q = stamped(q);
        std::thread::spawn(move || {
            if let Some(m) = local_model {
                match local_ai::ensure_server(m) {
                    Ok((url, key)) => (s.base_url, s.key) = (url, key),
                    Err(e) => {
                        let r = Err(jaimi_llm::Error::Local(e));
                        let _ = slint::invoke_from_event_loop(move || with_app(|a| a.on_answer(r)));
                        return;
                    }
                }
            }
            // the answer so far, sent to the window as it grows
            let mut so_far = String::new();
            let local = s.local;
            let r = jaimi_llm::ask_streaming(&s, &system, &history, &q, &mut |piece| {
                so_far.push_str(piece);
                let shown = if local { jaimi_llm::local::clean(&so_far, &q) } else { so_far.clone() };
                let shown = jaimi_llm::tidy(&shown);
                let _ = slint::invoke_from_event_loop(move || with_app(|a| a.on_answer_so_far(shown)));
            });
            let _ = slint::invoke_from_event_loop(move || with_app(|a| a.on_answer(r)));
        });
    }

    /// Part of the answer, while it is being written: one chat line that grows.
    fn on_answer_so_far(&self, text: String) {
        if !self.flags.thinking.get() || text.is_empty() {
            return;
        }
        let line = ChatLine { body: text.into(), ..Default::default() };
        match self.answer_row.get() {
            Some(i) if i < self.chat.row_count() => self.chat.set_row_data(i, line),
            _ => {
                self.say(line);
                self.answer_row.set(Some(self.chat.row_count() - 1));
                if let Some(p) = self.panel.get() {
                    p.set_thinking(false);
                }
            }
        }
        if let Some(p) = self.panel.get() {
            p.invoke_scroll_end();
        }
    }

    pub(super) fn on_answer(&self, r: Result<Answer, jaimi_llm::Error>) {
        self.flags.thinking.set(false);
        if let Some(p) = self.panel.get() {
            p.set_thinking(false);
        }
        let row = self.answer_row.take().filter(|i| *i < self.chat.row_count());
        if self.cfg.borrow().ai.provider == "local" {
            self.local_ai_idle_later();
        }
        match r {
            Ok(a) => {
                {
                    let mut h = self.history.borrow_mut();
                    h.push(a.turn.clone());
                    let extra = h.len().saturating_sub(HISTORY_TURNS);
                    h.drain(..extra);
                }
                *self.last_answer.borrow_mut() = a.text.clone();
                // a sum worked out in words: offer to make it a skill, which then works it out exactly
                let asked = self.asked.borrow().last().cloned().unwrap_or_default();
                let sum = skills::looks_like_a_sum(&asked);
                if sum {
                    self.skills.borrow_mut().question = Some(asked);
                }
                let line = ChatLine {
                    body: a.text.clone().into(),
                    speakable: true,
                    link: if sum { "skill-from-question".into() } else { "".into() },
                    link_label: if sum { tr!("Make it a skill").into() } else { "".into() },
                    ..Default::default()
                };
                match row {
                    Some(i) => self.chat.set_row_data(i, line),
                    None => self.say(line),
                }
                if !self.flags.panel_open.get() {
                    let short: String = a.text.chars().take(160).collect();
                    let more = if a.text.chars().count() > 160 { "..." } else { "" };
                    self.show_bubble("", &format!("{short}{more}"), "", &[Act::OpenPanel], BubbleFor::Answer);
                }
                if self.cfg.borrow().speak_answers {
                    self.speak(&a.text);
                }
                self.player.borrow_mut().once("happy");
            }
            Err(e) => {
                // a half-written answer stays as it is, with what went wrong after it
                let settings = matches!(e, jaimi_llm::Error::NoKey | jaimi_llm::Error::Status(401 | 403, _));
                let runtime = matches!(&e, jaimi_llm::Error::Local(m) if m == jaimi_llm::local::NEEDS_VC_RUNTIME);
                let why = ai_error(&e);
                let (link, link_label) = if settings {
                    ("settings", tr!("Settings"))
                } else if runtime {
                    (jaimi_llm::local::VC_RUNTIME_URL, tr!("Get it from Microsoft"))
                } else {
                    ("", "")
                };
                self.say(ChatLine {
                    body: why.clone().into(),
                    link: link.into(),
                    link_label: link_label.into(),
                    ..Default::default()
                });
                if !self.flags.panel_open.get() {
                    self.show_bubble("", &why, "", &[], BubbleFor::Info);
                }
            }
        }
        self.refresh_state();
    }

    /// The panel has been closed for a while: forget the conversation, keep at most three keywords.
    pub(super) fn end_session(&self) {
        let lines = std::mem::take(&mut *self.asked.borrow_mut());
        self.history.borrow_mut().clear();
        self.recall.borrow_mut().clear();
        self.chat.clear();
        self.answer_row.set(None);
        self.last_answer.borrow_mut().clear();
        if !self.cfg.borrow().learn || lines.is_empty() {
            return;
        }
        // the small model on this computer isn't good at this, and it isn't worth waking it for
        match self.ai_settings().filter(|s| !s.local && (!s.key.is_empty() || s.provider == Provider::OpenAi)) {
            Some(s) => {
                let rules = KEYWORD_RULES.to_string();
                std::thread::spawn(move || {
                    if let Ok(kws) = jaimi_llm::keywords(&s, &rules, &lines) {
                        let _ = slint::invoke_from_event_loop(move || with_app(|a| a.fold_keywords(kws)));
                    }
                });
            }
            None => self.fold_keywords(local_keywords(&lines)),
        }
    }

    pub(super) fn fold_keywords(&self, kws: Vec<(String, String)>) {
        if kws.is_empty() {
            return;
        }
        let pairs: Vec<(&str, Signal)> = kws
            .iter()
            .map(|(w, s)| {
                let sig = match s.as_str() {
                    "like" => Signal::Like,
                    "dislike" => Signal::Dislike,
                    _ => Signal::Seen,
                };
                (w.as_str(), sig)
            })
            .collect();
        let t = today(now());
        self.with_memory(|m| m.end_session(t, &pairs));
    }
}

/// The question as the AI gets it: the time on this computer first ("[14:05] ..."), so it never has to guess the
/// time. It stays in the conversation as sent, so the local engine can reuse what it read before.
fn stamped(q: &str) -> String {
    let n = now();
    format!("[{}] {q}", n.clock(n.unix))
}

/// What went wrong with the AI, in the user's language.
fn ai_error(e: &jaimi_llm::Error) -> String {
    use jaimi_llm::Error;
    match e {
        Error::NoKey => tr!("No API key yet.").into(),
        Error::Status(401 | 403, _) => tr!("The API key wasn't accepted. Check it in Settings.").into(),
        Error::Status(429, _) => tr!("Too many requests, or out of credit. Try again in a little while.").into(),
        Error::Status(s, m) => tr!("The AI service answered {}: {}", s, m),
        Error::Network(m) => tr!("Couldn't reach the internet ({})", m),
        Error::Refused => tr!("I can't help with that one.").into(),
        Error::Bad(m) => tr!("Couldn't read the answer ({})", m),
        Error::Local(m) if m == jaimi_llm::local::NEEDS_VC_RUNTIME => {
            tr!("The AI needs the Microsoft Visual C++ Redistributable (x64), which this computer doesn't have yet. Install it once, then ask again.").into()
        }
        Error::Local(m) => tr!("The AI on this computer didn't start: {}", m),
    }
}
