//! The conversation in the panel: what the user typed, turned into an action (jaimi-core), an everyday tool's answer
//! (jaimi-tools), or a question for the AI, in that order.

use super::*;

impl App {
    pub(super) fn say(&self, mut l: ChatLine) {
        // a worked-out answer reads as cards
        if !l.mine && !l.title.is_empty() && l.parts.row_count() == 0 {
            let parts = answer_parts(&l.body);
            if !parts.is_empty() {
                l.parts = ModelRc::new(VecModel::from(parts));
            }
        }
        self.chat.push(l);
        while self.chat.row_count() > 60 {
            self.chat.remove(0);
            // the answer being written moved up a line with the rest
            self.answer_row.set(self.answer_row.get().and_then(|i| i.checked_sub(1)));
        }
        if let Some(p) = self.panel.get() {
            p.invoke_scroll_end();
            // once more after the new row is laid out
            let w = self.weak();
            slint::Timer::single_shot(Duration::from_millis(30), move || {
                if let Some(p) = w.upgrade().and_then(|a| a.panel.get().map(|p| p.as_weak()))
                    && let Some(p) = p.upgrade()
                {
                    p.invoke_scroll_end();
                }
            });
        }
    }

    pub(super) fn reply(&self, body: impl Into<SharedString>) {
        self.say(line(body));
    }

    /// Up (`back`) or Down in the chat box: bring back what was sent before. False when the key isn't for that, so
    /// the text box handles it as usual.
    pub(super) fn recall(&self, back: bool) -> bool {
        let Some(p) = self.panel.get() else { return false };
        let shown = self.recall.borrow_mut().step(back, &p.get_draft());
        match shown {
            Some(t) => {
                p.set_draft(t.into());
                true
            }
            None => false,
        }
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
            self.recall.borrow_mut().push(&text);
            self.say(ChatLine { mine: true, body: text.clone().into(), ..Default::default() });
        }
        let n = now();
        // "เตือนกินยา", "when?", "2 ทุ่ม": the time finishes the reminder that was waiting for it
        let pending = self.pending.borrow_mut().take();
        if let Some((what, repeat)) = pending
            && let Intent::Remind { what: w, when: Some(when), repeat: r } = jaimi_core::parse(&format!("เตือน {text}"))
            && w.is_empty()
        {
            self.set_reminder(what, when, if r == Repeat::Once { repeat } else { r });
            return;
        }
        // the user's own skills first: they made them for exactly this
        if self.skill_message(&text) {
            return;
        }
        match jaimi_core::parse(&text) {
            Intent::Timer { secs } => {
                let at = n.unix + i64::from(secs);
                if self.add_alarm(at, true, &duration_text(secs)).is_some() {
                    self.reply(tr!("Timer set for {}. It ends at {}.", duration_text(secs), n.clock(at)));
                    self.player.borrow_mut().once("happy");
                }
                self.learn("timer");
            }
            Intent::Remind { what, when: Some(when), repeat } => self.set_reminder(what, when, repeat),
            Intent::Remind { what, when: None, repeat } => {
                if what.is_empty() {
                    self.reply(tr!("What should I remind you about, and when? Like: remind me to call mom at 6pm"));
                } else {
                    self.reply(tr!(
                        "When should I remind you to {}? Say a time, like 8pm, tomorrow 9am, or in 30 minutes.",
                        what
                    ));
                    *self.pending.borrow_mut() = Some((what, repeat));
                }
            }
            Intent::TimeLeft => self.time_left(),
            Intent::Cancel(c) => self.cancel(c),
            Intent::ListAdd { list, items } => self.list_add(list, &items),
            Intent::ListShow { list } => self.list_show(list),
            Intent::ListRemove { list, item } => match self.lists.borrow_mut().remove(list, &item) {
                Some(x) => {
                    self.save_lists();
                    self.reply(tr!("Took {} off your {}.", x, list_name(list)));
                    self.fill_reminders_if_open();
                }
                None => self.reply(tr!("{} isn't on your {}.", item, list_name(list))),
            },
            Intent::Media(m) => {
                if self.press_media(m) {
                    self.reply(match m {
                        Media::PlayPause => tr!("Play or pause."),
                        Media::Next => tr!("Next track."),
                        Media::Previous => tr!("Previous track."),
                        Media::VolumeUp => tr!("A little louder."),
                        Media::VolumeDown => tr!("A little quieter."),
                        Media::Mute => tr!("Sound on or off."),
                    });
                } else {
                    self.reply(tr!("I can't press media keys on this computer."));
                }
                self.learn("media");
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
                // an allergy, a birthday, a name: kept the way Jaimi can use it
                if self.notice(&text, true) {
                    return;
                }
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
                let w = text.trim().to_lowercase();
                let gone: Vec<(String, String)> = self
                    .memory
                    .borrow()
                    .as_ref()
                    .map(|m| {
                        m.note
                            .entries
                            .iter()
                            .filter(|e| e.topic.to_lowercase().contains(&w) || e.value.to_lowercase().contains(&w))
                            .map(|e| (e.topic.clone(), e.value.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                let n = self.with_memory(|m| m.note.forget(&text) + usize::from(m.fav.remove(&text))).unwrap_or(0);
                self.forget_yearly_for(&gone);
                self.refresh_hello();
                self.reply(if n > 0 { tr!("Forgot {}.", text) } else { tr!("Nothing about {} in memory.", text) });
            }
            Intent::Ask { text } => {
                // "แพ้อะไร", "when is mom's birthday?": from memory, nothing sent anywhere
                if let Some(q) = jaimi_core::facts::question(&text)
                    && self.answer_about_me(q)
                {
                    return;
                }
                // "แพ้กุ้งนะ": kept; "แพ้กุ้ง กินอะไรดี": kept, then answered with it in mind
                if self.notice(&text, false) {
                    return;
                }
                // "ซื้อนมแล้ว": off the shopping list, if it's on it
                if self.tick_off(&text) {
                    return;
                }
                if self.try_tools(&text) {
                    return;
                }
                // the AI can't set reminders: don't let it say it did
                if jaimi_core::intent::sounds_like_reminder(&text) {
                    self.reply(tr!(
                        "I didn't catch when. Try: remind me to call mom at 6pm, tomorrow at 9am, or in 30 minutes."
                    ));
                    return;
                }
                self.ask_ai(&text);
            }
        }
    }

    fn set_reminder(&self, what: String, when: When, repeat: Repeat) {
        let n = now();
        let mut at = n.resolve(when);
        if let Repeat::Every { .. } = repeat {
            at = jaimi_core::schedule::daytime(at, n.offset);
        }
        let what = if what.is_empty() { tr!("Time's up").to_string() } else { what };
        let id = match repeat {
            Repeat::Once => self.add_alarm(at, false, &what),
            r => self.add_repeating(at, r, &what),
        };
        if id.is_some() {
            self.reply(tr!("I'll remind you \"{}\" {}.", what, super::alarms::when_words(n, at, repeat)));
            self.player.borrow_mut().once("happy");
            self.fill_reminders_if_open();
        }
        self.learn("remind");
    }

    /// "เหลืออีกกี่นาที", "มีเตือนอะไรบ้าง": the timers and reminders coming up.
    fn time_left(&self) {
        let n = now();
        let rows: Vec<String> = self
            .schedule
            .borrow()
            .alarms
            .iter()
            .take(8)
            .map(|a| {
                if a.timer {
                    tr!(
                        "Timer {}: {} left, ends at {}",
                        a.what,
                        duration_text((a.at - n.unix).max(0) as u32),
                        n.clock(a.at)
                    )
                } else {
                    let when = super::alarms::when_words(n, a.at, a.repeat);
                    format!("{}: {}", super::known::capital(&when), a.what)
                }
            })
            .collect();
        if rows.is_empty() {
            self.reply(tr!("No timers or reminders right now."));
            return;
        }
        *self.last_answer.borrow_mut() = rows.join("\n");
        self.say(ChatLine { title: tr!("Coming up").into(), body: rows.join("\n").into(), ..Default::default() });
    }

    fn cancel(&self, c: Cancel) {
        let mut gone = vec![];
        {
            let mut s = self.schedule.borrow_mut();
            match &c {
                Cancel::All => {
                    let n = s.alarms.len();
                    drop(s);
                    if n == 0 {
                        self.reply(tr!("No timers or reminders right now."));
                    } else {
                        self.say(ChatLine {
                            body: tr!("Cancel all {} timers and reminders?", n).into(),
                            link: "cancel-all".into(),
                            link_label: tr!("Cancel them all").into(),
                            ..Default::default()
                        });
                    }
                    return;
                }
                Cancel::Timers => s.alarms.retain(|a| {
                    if a.timer {
                        gone.push(a.what.clone());
                    }
                    !a.timer
                }),
                Cancel::Matching(w) => {
                    let w = w.to_lowercase();
                    s.alarms.retain(|a| {
                        let hit = !a.timer && a.what.to_lowercase().contains(&w);
                        if hit {
                            gone.push(a.what.clone());
                        }
                        !hit
                    })
                }
            }
        }
        if gone.is_empty() {
            self.reply(match c {
                Cancel::Matching(w) => tr!("I couldn't find a reminder about {}.", w),
                _ => tr!("No timer is running.").to_string(),
            });
            return;
        }
        self.save_schedule();
        self.check_alarms();
        self.reply(tr!("Cancelled: {}.", gone.join(", ")));
        self.fill_reminders_if_open();
    }

    /// The "Cancel them all" button.
    pub(super) fn cancel_all(&self) {
        self.schedule.borrow_mut().alarms.clear();
        self.save_schedule();
        self.check_alarms();
        self.reply(tr!("Cancelled them all."));
        self.fill_reminders_if_open();
    }

    fn list_add(&self, list: List, items: &[String]) {
        let mut l = self.lists.borrow_mut();
        let added: Vec<&str> = items.iter().filter(|i| l.add(list, i)).map(String::as_str).collect();
        let count = l.items(list).len();
        drop(l);
        if added.is_empty() {
            self.reply(tr!("Already on your {}.", list_name(list)));
            return;
        }
        self.save_lists();
        self.reply(tr!("Added to your {}: {}. {} on it now.", list_name(list), added.join(", "), count));
        self.player.borrow_mut().once("happy");
        self.learn("list");
        self.fill_reminders_if_open();
    }

    fn list_show(&self, list: List) {
        let items = self.lists.borrow().items(list).to_vec();
        if items.is_empty() {
            self.reply(match list {
                List::Shopping => tr!("Your shopping list is empty. Try: add milk to my shopping list"),
                List::Todo => tr!("Your to-do list is empty. Try: add call the bank to my to-do list"),
            });
            return;
        }
        let body = items.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n");
        *self.last_answer.borrow_mut() = body.clone();
        self.say(ChatLine {
            title: super::known::capital(&list_name(list)).into(),
            body: body.into(),
            note: tr!("Tick things off on the Reminders and notes page.").into(),
            ..Default::default()
        });
    }

    /// "ซื้อนมแล้ว", "bought milk": takes it off its list when it is there word for word.
    fn tick_off(&self, text: &str) -> bool {
        for item in jaimi_core::intent::done_item(text) {
            for list in [List::Shopping, List::Todo] {
                let i = self.lists.borrow().items(list).iter().position(|x| x.to_lowercase() == item.to_lowercase());
                if let Some(i) = i {
                    let x = self.lists.borrow_mut().remove_at(list, i).unwrap_or_default();
                    self.save_lists();
                    self.reply(tr!("Took {} off your {}.", x, list_name(list)));
                    self.player.borrow_mut().once("happy");
                    self.fill_reminders_if_open();
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn fill_reminders_if_open(&self) {
        if self.flags.panel_open.get() && self.panel.get().is_some_and(|p| p.get_page() == 1) {
            self.fill_reminders();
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
        let known = self.known();
        let mut ctx = jaimi_tools::Ctx { lang, now: n.unix, offset: n.offset, random: &mut random, known: &known };
        let Some(a) = jaimi_tools::run(text, &mut ctx) else { return false };
        let swatch = a.swatch.map(|c| Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8));
        *self.last_answer.borrow_mut() =
            if a.body.is_empty() { a.title.clone() } else { format!("{}\n{}", a.title, a.body) };
        // the same sum can be kept as a skill
        let keep = a.recipe.as_deref().is_some_and(|r| self.offer_keeping(r));
        self.say(ChatLine {
            title: a.title.into(),
            body: a.body.into(),
            copy: a.copy.into(),
            has_swatch: swatch.is_some(),
            swatch: swatch.unwrap_or_default(),
            note: if a.remembered { tr!("With what you told me").into() } else { "".into() },
            link: if keep { "skill-keep".into() } else { "".into() },
            link_label: if keep { tr!("Keep as a skill").into() } else { "".into() },
            ..Default::default()
        });
        self.learn("tools");
        true
    }
}

fn list_name(list: List) -> String {
    match list {
        List::Shopping => tr!("shopping list"),
        List::Todo => tr!("to-do list"),
    }
    .to_string()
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
        let known = jaimi_tools::Known::default();
        let mut ctx = jaimi_tools::Ctx { lang, now: 1_796_439_600, offset: 25_200, random: &mut random, known: &known };
        jaimi_tools::run(q, &mut ctx)
    }

    /// Everyday commands through the app, on a data folder of its own.
    #[test]
    fn everyday_commands() {
        use super::super::App;
        use slint::Model;
        let _ = slint::platform::set_platform(Box::new(crate::snap::Headless));
        let dir = std::env::temp_dir().join(format!("jaimi-chat-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::open(crate::config::Dirs::new(dir.clone()), false).unwrap();
        crate::i18n::set(crate::i18n::Lang::En);
        let last = |app: &App| app.chat.row_data(app.chat.row_count() - 1).unwrap().body.to_string();

        // a reminder without a time waits for one
        app.submit("remind me to take my pills every day", false);
        assert!(last(&app).starts_with("When should I remind you to take my pills?"), "{}", last(&app));
        app.submit("8pm", false);
        assert_eq!(last(&app), "I'll remind you \"take my pills\" every day at 20:00.");
        assert!(app.schedule.borrow().alarms.iter().any(|a| a.repeat == jaimi_core::Repeat::Daily));
        app.submit("remind me later", false);
        assert!(last(&app).starts_with("What should I remind you about"), "{}", last(&app));

        // lists, and ticking off
        app.submit("add milk and eggs to my shopping list", false);
        assert_eq!(last(&app), "Added to your shopping list: milk, eggs. 2 on it now.");
        app.submit("bought milk", false);
        assert_eq!(last(&app), "Took milk off your shopping list.");
        assert_eq!(std::fs::read_to_string(dir.join("lists.txt")).unwrap(), "# lists v1\nbuy eggs\n");

        // what's coming, and cancelling
        app.submit("timer 5 min", false);
        app.submit("how long is left", false);
        assert!(last(&app).starts_with("Timer 5 min: 5 min left"), "{}", last(&app));
        app.submit("cancel the timer", false);
        assert_eq!(last(&app), "Cancelled: 5 min.");
        app.submit("cancel the reminder to take my pills", false);
        assert_eq!(last(&app), "Cancelled: take my pills.");

        // the time comes from this computer's clock, never the AI
        let n = super::super::now();
        app.submit("what time is it?", false);
        let row = app.chat.row_data(app.chat.row_count() - 1).unwrap();
        assert!([n.clock(n.unix), n.clock(n.unix + 60)].contains(&row.title.to_string()), "{}", row.title);
        assert!(row.body.starts_with("By this computer's clock"), "{}", row.body);

        // the AI is never asked for a timer it can't set
        app.submit("set a timer", false);
        assert!(last(&app).starts_with("I didn't catch when."), "{}", last(&app));
        let _ = std::fs::remove_dir_all(&dir);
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

/// A worked-out answer as cards (jaimi_tools::cards); nothing for any other body (it's shown as it is).
pub(crate) fn answer_parts(body: &str) -> Vec<AnswerPart> {
    jaimi_tools::cards::cards(body)
        .into_iter()
        .map(|c| {
            let rows: Vec<AnswerRow> = c
                .rows
                .into_iter()
                .map(|(label, value, strong)| AnswerRow { label: label.into(), value: value.into(), strong })
                .collect();
            AnswerPart {
                heading: c.heading.into(),
                rows: ModelRc::new(VecModel::from(rows)),
                text: c.text.into(),
                main: c.main,
            }
        })
        .collect()
}

#[cfg(test)]
mod parts_tests {
    use super::*;

    #[test]
    fn cards_reach_the_chat() {
        let p = answer_parts(
            "If 5,000 is before VAT\nBefore VAT  5,000.00\nNet  5,200.00\n\nIf it includes VAT\nX  1\nNet  4,859.81",
        );
        assert_eq!(p.len(), 2);
        assert!(p[0].main && p[0].rows.row_data(1).is_some_and(|r| r.strong && r.value == "5,200.00"));
    }
}
