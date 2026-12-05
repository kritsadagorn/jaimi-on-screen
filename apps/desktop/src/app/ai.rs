//! Questions for the user's own AI (bring your own key), and the few keywords memory keeps afterwards.

use super::*;

impl App {
    pub(super) fn ai_settings(&self) -> Option<Settings> {
        let c = self.cfg.borrow();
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
        })
    }

    pub(super) fn system_prompt(&self) -> String {
        let (y, m, d, h, mi) = now().local();
        // written in English (models follow it best); the answer comes in the user's language
        let mut s = format!(
            "You are Jaimi, a small assistant that lives on the edge of the user's computer screen.\n\
             Answer in the language the user writes in. Be brief and friendly: usually 5 lines or fewer, unless \
             they ask for detail.\n\
             Plain text only: no markdown, no tables.\n\
             The user's local time now: {y}-{m:02}-{d:02} {h:02}:{mi:02}\n\
             If they want a timer, a reminder, a note or something remembered, tell them to type it briefly, \
             like \"timer 5 min\", \"remind me to take medicine at 8pm\", \"note: ...\" or \"remember ...\", \
             and Jaimi does it on this computer."
        );
        if self.cfg.borrow().share_memory {
            if let Some(ctx) = self.memory.borrow().as_ref().map(|m| m.prompt_context()).filter(|c| !c.is_empty()) {
                s.push_str("\n\n");
                s.push_str(&ctx);
            }
        }
        s
    }

    pub(super) fn ask_ai(&self, q: &str) {
        let Some(s) = self.ai_settings() else {
            self.say(ChatLine {
                body: tr!("This one needs AI. Add your own API key in Settings. Without one, the dictionary, timers, reminders, notes and everyday tools still work.").into(),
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
        let system = self.system_prompt();
        let history = self.history.borrow().clone();
        let q = q.to_string();
        std::thread::spawn(move || {
            let r = jaimi_llm::ask(&s, &system, &history, &q);
            let _ = slint::invoke_from_event_loop(move || with_app(|a| a.on_answer(r)));
        });
    }

    pub(super) fn on_answer(&self, r: Result<Answer, jaimi_llm::Error>) {
        self.flags.thinking.set(false);
        if let Some(p) = self.panel.get() {
            p.set_thinking(false);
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
                self.say(ChatLine { body: a.text.clone().into(), speakable: true, ..Default::default() });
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
                let settings = matches!(e, jaimi_llm::Error::NoKey | jaimi_llm::Error::Status(401 | 403, _));
                let why = ai_error(&e);
                self.say(ChatLine {
                    body: why.clone().into(),
                    link: if settings { "settings".into() } else { "".into() },
                    link_label: if settings { tr!("Settings").into() } else { "".into() },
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
        self.chat.clear();
        self.last_answer.borrow_mut().clear();
        if !self.cfg.borrow().learn || lines.is_empty() {
            return;
        }
        match self.ai_settings().filter(|s| !s.key.is_empty() || s.provider == Provider::OpenAi) {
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
    }
}
