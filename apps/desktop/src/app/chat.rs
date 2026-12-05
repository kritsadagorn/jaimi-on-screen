//! The conversation in the panel: what the user typed, turned into an action (jaimi-core), an everyday tool's answer
//! (jaimi-tools), or a question for the AI, in that order.

use super::*;

impl App {
    pub(super) fn say(&self, l: ChatLine) {
        self.chat.push(l);
        while self.chat.row_count() > 60 {
            self.chat.remove(0);
        }
        if let Some(p) = self.panel.get() {
            p.invoke_scroll_end();
            // once more after the new row is laid out
            let w = self.weak();
            slint::Timer::single_shot(Duration::from_millis(30), move || {
                if let Some(p) = w.upgrade().and_then(|a| a.panel.get().map(|p| p.as_weak())) {
                    if let Some(p) = p.upgrade() {
                        p.invoke_scroll_end();
                    }
                }
            });
        }
    }

    pub(super) fn reply(&self, body: impl Into<SharedString>) {
        self.say(line(body));
    }

    /// Something typed in the panel. `quiet_echo` skips repeating it as the user's line.
    pub(super) fn submit(&self, text: &str, quiet_echo: bool) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        if let Some(p) = self.panel.get() {
            p.set_draft("".into());
        }
        if !quiet_echo {
            self.say(ChatLine { mine: true, body: text.clone().into(), ..Default::default() });
        }
        let n = now();
        match jaimi_core::parse(&text) {
            Intent::Timer { secs } => {
                let at = n.unix + i64::from(secs);
                if self.add_alarm(at, true, &duration_text(secs)).is_some() {
                    self.reply(tr!("Timer set for {}. It ends at {}.", duration_text(secs), n.clock(at)));
                    self.player.borrow_mut().once("happy");
                }
                self.learn("timer");
            }
            Intent::Remind { what, when: Some(when) } => {
                let at = n.resolve(when);
                let what = if what.is_empty() { tr!("Time's up").to_string() } else { what };
                if self.add_alarm(at, false, &what).is_some() {
                    let local_day = |t: i64| (t + i64::from(n.offset)).div_euclid(86_400);
                    let msg = if local_day(at) != local_day(n.unix) {
                        tr!("I'll remind you \"{}\" tomorrow at {}.", what, n.clock(at))
                    } else {
                        tr!("I'll remind you \"{}\" at {}.", what, n.clock(at))
                    };
                    self.reply(msg);
                    self.player.borrow_mut().once("happy");
                }
                self.learn("remind");
            }
            Intent::Remind { what, when: None } => {
                self.reply(tr!(
                    "When should I remind you? Try again with a time, like: remind me to {} at 8pm, or in 30 minutes.",
                    what
                ));
            }
            Intent::Define { word } => self.define(&word),
            Intent::Speak => {
                let last = self.last_answer.borrow().clone();
                let text = if last.is_empty() { os::clipboard_text().unwrap_or_default() } else { last };
                self.speak(&text);
            }
            Intent::Note { text } => {
                if self.notes.borrow_mut().add(n, &text) {
                    self.save_notes();
                    self.reply(tr!("Noted. It's on the Reminders and notes page."));
                    self.player.borrow_mut().once("happy");
                }
                self.learn("note");
            }
            Intent::Remember { text } => {
                let r = self.with_memory(|m| m.note.remember(&text).map(|e| format!("{} {}", e.topic, e.value)));
                match r {
                    Some(Ok(e)) => {
                        self.reply(tr!("Got it: {}", e));
                        self.player.borrow_mut().once("happy");
                    }
                    Some(Err(NoteError::Full)) => {
                        self.reply(tr!("Memory is full (32 things). Delete some old ones on the Memory page first."))
                    }
                    Some(Err(_)) => self
                        .reply(tr!("I'd rather not remember that: it has a phone number, an email or a link in it.")),
                    None => self.reply(tr!("I couldn't open the memory folder.")),
                }
            }
            Intent::Forget { text } => {
                let n = self.with_memory(|m| m.note.forget(&text) + usize::from(m.fav.remove(&text))).unwrap_or(0);
                self.reply(if n > 0 { tr!("Forgot {}.", text) } else { tr!("Nothing about {} in memory.", text) });
            }
            Intent::Ask { text } => {
                if !self.try_tools(&text) {
                    self.ask_ai(&text);
                }
            }
        }
    }

    /// One of the everyday tools (crates/jaimi-tools) knows the answer: say it, in the language of the question.
    pub(super) fn try_tools(&self, text: &str) -> bool {
        let n = now();
        // Thai letters: Thai. Numbers and symbols only: the interface's language, if the tools speak it.
        let numbers_only = !text.chars().any(char::is_alphabetic);
        let lang = if os::has_thai(text) || (numbers_only && i18n::current() == Lang::Th) {
            jaimi_tools::Lang::Th
        } else {
            jaimi_tools::Lang::En
        };
        let mut random = os::random_u64;
        let mut ctx = jaimi_tools::Ctx { lang, now: n.unix, offset: n.offset, random: &mut random };
        let Some(a) = jaimi_tools::run(text, &mut ctx) else { return false };
        let swatch = a.swatch.map(|c| Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8));
        *self.last_answer.borrow_mut() =
            if a.body.is_empty() { a.title.clone() } else { format!("{}\n{}", a.title, a.body) };
        self.say(ChatLine {
            title: a.title.into(),
            body: a.body.into(),
            copy: a.copy.into(),
            has_swatch: swatch.is_some(),
            swatch: swatch.unwrap_or_default(),
            ..Default::default()
        });
        self.learn("tools");
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::i18n::CATALOGS;
    use jaimi_core::Intent;

    /// The string literals in `src` (escapes resolved), each with whether it is wrapped in @tr().
    fn strings(src: &str) -> Vec<(String, bool)> {
        let mut out = vec![];
        let mut chars = src.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            if c != '"' {
                continue;
            }
            let translated = src[..i].ends_with("@tr(");
            let mut s = String::new();
            while let Some((_, c)) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => {
                        if let Some((_, e)) = chars.next() {
                            s.push(e);
                        }
                    }
                    c => s.push(c),
                }
            }
            out.push((s, translated));
        }
        out
    }

    fn translations(msgid: &str) -> Vec<String> {
        CATALOGS
            .iter()
            .filter_map(|(_, pairs)| {
                pairs.binary_search_by(|(id, _)| (*id).cmp(msgid)).ok().map(|i| pairs[i].1.to_string())
            })
            .collect()
    }

    fn answer(q: &str) -> Option<jaimi_tools::Answer> {
        // splitmix64: passwords and dice need numbers that change
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut random = move || {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        let lang = if crate::os::has_thai(q) { jaimi_tools::Lang::Th } else { jaimi_tools::Lang::En };
        let mut ctx = jaimi_tools::Ctx { lang, now: 1_796_439_600, offset: 25_200, random: &mut random };
        jaimi_tools::run(q, &mut ctx)
    }

    /// Every example on the Tools page (ui/panel.slint) gets an answer, in English and in every translation.
    #[test]
    fn every_tools_example_has_an_answer() {
        let ui = include_str!("../../ui/panel.slint");
        let start = ui.find("tools: [").expect("the tools list");
        let end = start + ui[start..].find("\n    ];").expect("its end");
        let mut checked = 0;
        let mut failed = vec![];
        for block in ui[start..end].split("examples: [").skip(1) {
            let block = &block[..block.find(']').unwrap()];
            for (text, translated) in strings(block) {
                let mut all = vec![text.clone()];
                if translated {
                    all.extend(translations(&text));
                }
                for q in all {
                    checked += 1;
                    if answer(&q).is_none() {
                        failed.push(q);
                    }
                }
            }
        }
        assert!(checked > 60, "found only {checked} examples");
        assert!(failed.is_empty(), "no answer for:\n{}", failed.join("\n"));
    }

    /// The quick-start chips and the empty pages' hints make commands Jaimi understands, in every language.
    #[test]
    fn starters_and_hints_are_understood() {
        let check = |en: &str, rest: &str, ok: fn(&Intent) -> bool| {
            let mut all = vec![format!("{en}{rest}")];
            all.extend(translations(en).into_iter().map(|t| format!("{t}{rest}")));
            for q in all {
                assert!(ok(&jaimi_core::parse(&q)), "{q:?} -> {:?}", jaimi_core::parse(&q));
            }
        };
        check("define ", "cat", |i| matches!(i, Intent::Define { .. }));
        check("timer ", "5 min", |i| matches!(i, Intent::Timer { secs: 300 }));
        check("note: ", "buy eggs", |i| matches!(i, Intent::Note { .. }));
        check("remind me to ", "stretch at 4pm", |i| matches!(i, Intent::Remind { when: Some(_), .. }));
        for hint in ["Nothing yet. Try: remind me to stretch at 4pm", "Nothing yet. Try: note: buy eggs"] {
            for text in std::iter::once(hint.to_string()).chain(translations(hint)) {
                // what comes after the first ": " is the command to try
                let q = text.split_once(": ").map_or(text.as_str(), |(_, q)| q);
                assert!(
                    matches!(jaimi_core::parse(q), Intent::Remind { when: Some(_), .. } | Intent::Note { .. }),
                    "{q:?} -> {:?}",
                    jaimi_core::parse(q)
                );
            }
        }
    }
}
