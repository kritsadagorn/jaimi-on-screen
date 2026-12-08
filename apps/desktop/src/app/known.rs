//! What Jaimi knows about the user (note.txt and fav.txt in the memory folder) and what it does with it: noticing
//! it in what they type ("แพ้กุ้ง", "call me Sam", "วันเกิดแม่ 12 สิงหา", "แฟนชื่อขนุน"), answering questions about
//! it ("แพ้อะไร", "ขนุนคือใคร"), a reminder every year for a birthday, the greeting, and the hints the everyday tools
//! use.
//!
//! Everything picked up is said in the chat right away, with a button to take it back; the Memory page lists it
//! all, and a switch there turns noticing off.

use super::*;
use jaimi_core::facts::{self, Day, Question, Said, topic};
use jaimi_core::schedule::days_from_civil;
use jaimi_memory::keyword;

/// What one message added, so its "Don't remember" button can take exactly that back.
#[derive(Clone, Debug, Default)]
pub(super) struct Picked {
    /// (topic, value, the value it replaced)
    notes: Vec<(String, String, Option<String>)>,
    /// fav.txt keys that were new
    fav: Vec<String>,
}

/// The last few messages' pickings, by the number in their button's link.
#[derive(Default)]
pub(super) struct Pickings {
    next: u32,
    kept: Vec<(u32, Picked)>,
}

impl App {
    /// Pick up what the user says about themselves in `text` (when noticing is on, or always when they asked Jaimi
    /// to remember: `told`). Says what was kept, with a way to undo it. Returns whether that was all the message
    /// said, so nothing else needs to answer it.
    pub(super) fn notice(&self, text: &str, told: bool) -> bool {
        if !told && !self.cfg.borrow().notice {
            return false;
        }
        let heard = facts::hear_knowing(text, told, &self.people());
        if heard.said.is_empty() {
            return false;
        }
        let day = today(now()).date;
        let mut picked = Picked::default();
        let mut shown = vec![];
        let mut dates = vec![];
        let mut full = false;
        let opened = self.with_memory(|m| {
            for s in &heard.said {
                match s {
                    Said::Fact { topic, value } => {
                        let (t, v) = (norm(topic), norm(value).replace('_', " "));
                        let before = (!topic::is_list(&t)).then(|| m.note.get(&t).map(str::to_string)).flatten();
                        match m.note.learn(&t, &v, topic::is_list(&t)) {
                            Ok(true) => {
                                shown.push(describe(&t, &v));
                                if topic::birthday_of(&t).is_some() || t.starts_with(topic::ANNIVERSARY) {
                                    dates.push(t.clone());
                                }
                                picked.notes.push((t, v, before));
                            }
                            Ok(false) => shown.push(describe(&t, &v)),
                            Err(NoteError::Full) => full = true,
                            Err(_) => {}
                        }
                    }
                    Said::Like(k) | Said::Dislike(k) => {
                        let like = matches!(s, Said::Like(_));
                        let new = keyword::normalize(k).is_some_and(|key| m.fav.get(&key).is_none());
                        let signal = if like { Signal::Like } else { Signal::Dislike };
                        if let Ok(key) = m.fav.observe(k, signal, day) {
                            shown.push(if like { tr!("you like {}", k) } else { tr!("you don't like {}", k) });
                            if new {
                                picked.fav.push(key);
                            }
                        }
                    }
                }
            }
        });
        if opened.is_none() || (shown.is_empty() && !full) {
            return false;
        }
        if full {
            self.reply(tr!("Memory is full (32 things). Delete some old ones on the Memory page first."));
        }
        if !shown.is_empty() {
            let mut p = self.pickings.borrow_mut();
            p.next += 1;
            let id = p.next;
            let changed = !picked.notes.is_empty() || !picked.fav.is_empty();
            p.kept.push((id, picked));
            if p.kept.len() > 10 {
                p.kept.remove(0);
            }
            drop(p);
            self.say(ChatLine {
                body: tr!("I'll remember: {}.", shown.join(", ")).into(),
                note: tr!("Only on this computer. The Memory page has everything.").into(),
                link: if changed { format!("undo-notice:{id}").into() } else { "".into() },
                link_label: tr!("Don't remember").into(),
                ..Default::default()
            });
            self.player.borrow_mut().once("happy");
        }
        for t in dates {
            self.offer_yearly(&t);
        }
        self.refresh_hello();
        if self.flags.panel_open.get() && self.panel.get().is_some_and(|p| p.get_page() == 2) {
            self.fill_memory();
        }
        heard.only
    }

    /// The "Don't remember" button under what was just picked up.
    pub(super) fn undo_notice(&self, id: u32) {
        let picked = {
            let mut p = self.pickings.borrow_mut();
            let Some(i) = p.kept.iter().position(|(k, _)| *k == id) else { return };
            p.kept.remove(i).1
        };
        self.with_memory(|m| {
            for (t, v, before) in &picked.notes {
                m.note.unlearn(t, v);
                if let Some(old) = before {
                    let _ = m.note.learn(t, old, false);
                }
            }
            for k in &picked.fav {
                m.fav.remove(k);
            }
        });
        self.reply(tr!("Okay, forgotten."));
        self.refresh_hello();
    }

    /// The people Jaimi knows by name.
    pub(super) fn people(&self) -> Vec<facts::Person> {
        let m = self.memory.borrow();
        let Some(m) = m.as_ref() else { return vec![] };
        m.note
            .entries
            .iter()
            .filter_map(|e| Some(facts::Person { rel: topic::name_of(&e.topic)?.to_string(), name: e.value.clone() }))
            .collect()
    }

    /// A question about what Jaimi knows of the user, answered from memory (no AI, nothing sent). False when it is
    /// about someone Jaimi doesn't know ("ไอน์สไตน์คือใคร"): that one is for the AI.
    pub(super) fn answer_about_me(&self, q: Question) -> bool {
        let people = self.people();
        let thai = i18n::current() == Lang::Th;
        let guard = self.memory.borrow();
        let Some(m) = guard.as_ref() else {
            drop(guard);
            if matches!(q, Question::Person(_)) {
                return false;
            }
            self.reply(tr!("I couldn't open the memory folder."));
            return true;
        };
        let note = &m.note;
        let list = |t: &str| note.all(t).iter().map(|v| facts::food_name(v, thai)).collect::<Vec<_>>().join(", ");
        let not_yet = |example: &str| tr!("You haven't told me yet. Just say it, like: {}", example);
        let mut link = None;
        let (title, body) = match q {
            Question::Name => match note.get(topic::NAME) {
                Some(n) => (n.to_string(), tr!("That's what you asked me to call you.").to_string()),
                None => (String::new(), not_yet(tr!("call me Sam"))),
            },
            Question::Allergies => match list(topic::ALLERGY) {
                l if l.is_empty() => (String::new(), not_yet(tr!("I'm allergic to shrimp"))),
                l => (l, tr!("What you told me you're allergic to.").to_string()),
            },
            Question::Avoid => {
                let (a, b) = (list(topic::AVOID), list(topic::ALLERGY));
                let all = [a, b].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
                if all.is_empty() {
                    (String::new(), not_yet(tr!("I don't eat pork")))
                } else {
                    (all, tr!("What you don't eat or are allergic to.").to_string())
                }
            }
            Question::Wake => match note.get(topic::WAKE) {
                Some(w) => (w.to_string(), tr!("When you usually wake up.").to_string()),
                None => (String::new(), not_yet(tr!("I usually wake up at 6:30"))),
            },
            Question::Birthday(who) => {
                let found = note.entries.iter().find(|e| match (topic::birthday_of(&e.topic), &who) {
                    (Some(""), None) => true,
                    (Some(w), Some(asked)) if !w.is_empty() => facts::same_person(w, asked),
                    _ => false,
                });
                match found.and_then(|e| Some((e, Day::parse(&e.value)?))) {
                    Some((e, d)) => {
                        let (_, days) = d.next(now());
                        let when = match days {
                            0 => tr!("It's today!").to_string(),
                            1 => tr!("It's tomorrow.").to_string(),
                            n => tr!("In {} days.", n),
                        };
                        if !self.has_yearly(&e.topic) {
                            link = Some(e.topic.clone());
                        }
                        (d.text(thai), format!("{}. {when}", capital(&describe(&e.topic, &e.value))))
                    }
                    None => (String::new(), not_yet(tr!("my mom's birthday is 12 August"))),
                }
            }
            Question::Anniversary => {
                match note
                    .entries
                    .iter()
                    .find(|e| e.topic.starts_with(topic::ANNIVERSARY))
                    .and_then(|e| Some((e, Day::parse(&e.value)?)))
                {
                    Some((e, d)) => {
                        if !self.has_yearly(&e.topic) {
                            link = Some(e.topic.clone());
                        }
                        (d.text(thai), capital(&describe(&e.topic, &e.value)))
                    }
                    None => (String::new(), not_yet(tr!("our anniversary is 3 March"))),
                }
            }
            Question::Person(x) => {
                let x = x.to_lowercase();
                let rel = facts::relation(&x);
                let named: Vec<&facts::Person> = people.iter().filter(|p| p.name.to_lowercase() == x).collect();
                if rel.is_none() && named.is_empty() {
                    return false;
                }
                // who: everyone with that relation, or the one named
                let who: Vec<&facts::Person> = match rel {
                    Some(r) => people.iter().filter(|p| p.rel == r.id).collect(),
                    None => named,
                };
                let mut keys: Vec<String> = who.iter().map(|p| p.key()).collect();
                if let Some(r) = rel {
                    keys.push(r.id.to_string());
                }
                let mut lines: Vec<String> =
                    who.iter().map(|p| capital(&describe(&format!("{}_{}", topic::NAME_OF, p.rel), &p.name))).collect();
                for e in &note.entries {
                    if let Some((_, k)) = topic::of_person(&e.topic)
                        && keys.iter().any(|x| facts::same_person(x, k))
                    {
                        lines.push(capital(&describe(&e.topic, &e.value)));
                    }
                }
                let title = match (who.is_empty(), rel) {
                    (false, _) => who.iter().map(|p| capital(&p.name)).collect::<Vec<_>>().join(", "),
                    (true, Some(r)) => capital(&rel_word(r.id)),
                    (true, None) => String::new(),
                };
                if lines.is_empty() {
                    (title, not_yet(tr!("my partner's name is Mint")))
                } else {
                    (title, lines.join("\n"))
                }
            }
            Question::Job => match note.get(topic::JOB) {
                Some(j) => (j.to_string(), tr!("What you told me you do.").to_string()),
                None => (String::new(), not_yet(tr!("I work as a nurse"))),
            },
            Question::Home => match note.get(topic::HOME) {
                Some(h) => (capital(h), tr!("Where you told me you live.").to_string()),
                None => (String::new(), not_yet(tr!("I live in Chiang Mai"))),
            },
            Question::Everything | Question::About(_) => {
                let about = match &q {
                    Question::About(x) => Some(x.to_lowercase()),
                    _ => None,
                };
                let hits = |s: &str| about.as_ref().is_none_or(|a| s.to_lowercase().contains(a.as_str()));
                let mut lines: Vec<String> = note
                    .entries
                    .iter()
                    .filter(|e| hits(&e.topic) || hits(&e.value) || hits(&describe(&e.topic, &e.value)))
                    .map(|e| capital(&describe(&e.topic, &e.value)))
                    .collect();
                let likes: Vec<&str> =
                    m.fav.entries.iter().filter(|e| e.level >= 2 && hits(&e.key)).map(|e| e.key.as_str()).collect();
                let dislikes: Vec<&str> =
                    m.fav.entries.iter().filter(|e| e.level < 0 && hits(&e.key)).map(|e| e.key.as_str()).collect();
                if !likes.is_empty() {
                    lines.push(tr!("Likes: {}", likes.join(", ").replace('_', " ")));
                }
                if !dislikes.is_empty() {
                    lines.push(tr!("Doesn't like: {}", dislikes.join(", ").replace('_', " ")));
                }
                if lines.is_empty() {
                    let nothing = match &about {
                        Some(a) => tr!("Nothing about {} yet.", a),
                        None => tr!("Nothing yet.").to_string(),
                    };
                    (
                        String::new(),
                        format!(
                            "{nothing} {}",
                            tr!(
                                "Tell me things about yourself as we talk, like: I'm allergic to shrimp, or my birthday is 3 March. I'll keep them on this computer."
                            )
                        ),
                    )
                } else {
                    (tr!("What I remember").to_string(), lines.join("\n"))
                }
            }
        };
        drop(guard);
        *self.last_answer.borrow_mut() = if title.is_empty() { body.clone() } else { format!("{title}\n{body}") };
        self.say(ChatLine {
            title: title.into(),
            body: body.into(),
            link: link.as_ref().map_or("".into(), |t| format!("yearly:{t}").into()),
            link_label: tr!("Remind me every year").into(),
            ..Default::default()
        });
        true
    }

    /// After a birthday or an anniversary is picked up: offer a reminder every year.
    fn offer_yearly(&self, t: &str) {
        if self.has_yearly(t) {
            return;
        }
        self.say(ChatLine {
            body: tr!("Want me to remind you a day before, every year?").into(),
            link: format!("yearly:{t}").into(),
            link_label: tr!("Remind me every year").into(),
            ..Default::default()
        });
    }

    fn yearly_words(&self, t: &str) -> Option<String> {
        let v = self.memory.borrow().as_ref()?.note.get(t)?.to_string();
        let d = Day::parse(&v)?;
        Some(tr!("Tomorrow: {} ({})", describe_short(t), d.text(i18n::current() == Lang::Th)))
    }

    fn has_yearly(&self, t: &str) -> bool {
        let Some(w) = self.yearly_words(t) else { return false };
        self.schedule.borrow().alarms.iter().any(|a| a.yearly() && a.what == w)
    }

    /// The "Remind me every year" button: a reminder at 9:00 the day before, every year.
    pub(super) fn add_yearly(&self, t: &str) {
        let Some(what) = self.yearly_words(t) else { return };
        let Some(d) = self.memory.borrow().as_ref().and_then(|m| Day::parse(m.note.get(t)?)) else { return };
        let n = now();
        let at = |year: i32| {
            (days_from_civil(year, d.month, d.day.min(if d.month == 2 { 28 } else { 31 })) - 1) * 86_400 + 9 * 3600
                - i64::from(n.offset)
        };
        let (year, _) = d.next(n);
        let at = if at(year) > n.unix { at(year) } else { at(year + 1) };
        let id = self.schedule.borrow_mut().add_yearly(at, &what);
        if id.is_none() {
            self.reply(tr!("That's a lot already (50). Cancel some on the Reminders and notes page first."));
            return;
        }
        self.save_schedule();
        self.check_alarms();
        let (_, mo, dd, ..) = Now { unix: at, offset: n.offset }.local();
        let next = Day::new(dd, mo).map_or(String::new(), |x| x.text(i18n::current() == Lang::Th));
        self.reply(tr!("Done. I'll remind you a day before, every year. Next: {}, 09:00.", next));
        self.player.borrow_mut().once("happy");
        if self.flags.panel_open.get() && self.panel.get().is_some_and(|p| p.get_page() == 1) {
            self.fill_reminders();
        }
    }

    /// Forgetting a birthday ("ลืมวันเกิดแม่") also stops its yearly reminder.
    pub(super) fn forget_yearly_for(&self, removed: &[(String, String)]) {
        let words: Vec<String> = removed.iter().filter_map(|(t, _)| self.yearly_words_of(t)).collect();
        let mut s = self.schedule.borrow_mut();
        let n = s.alarms.len();
        s.alarms.retain(|a| !(a.yearly() && words.iter().any(|w| a.what.starts_with(w.as_str()))));
        let changed = n != s.alarms.len();
        drop(s);
        if changed {
            self.save_schedule();
            self.check_alarms();
        }
    }

    /// The start of a yearly reminder's words for a topic, without the date (the entry may be gone already).
    fn yearly_words_of(&self, t: &str) -> Option<String> {
        (topic::birthday_of(t).is_some() || t.starts_with(topic::ANNIVERSARY))
            .then(|| tr!("Tomorrow: {} ({})", describe_short(t), "").trim_end_matches("()").trim().to_string())
    }

    /// What the everyday tools may use.
    pub(super) fn known(&self) -> jaimi_tools::Known {
        let m = self.memory.borrow();
        let Some(n) = m.as_ref().map(|m| &m.note) else { return Default::default() };
        let service = n.get(topic::SERVICE).and_then(|v| v.trim_end_matches('%').trim().parse().ok());
        let wake = n.get(topic::WAKE).and_then(|v| {
            let (h, mi) = v.split_once(':')?;
            Some((h.parse().ok()?, mi.parse().ok()?))
        });
        let mut avoid: Vec<String> = n
            .all(topic::ALLERGY)
            .into_iter()
            .chain(n.all(topic::AVOID))
            .filter_map(facts::canonical)
            .map(str::to_string)
            .collect();
        avoid.dedup();
        jaimi_tools::Known { service, wake, avoid }
    }

    /// What the user asked to be called, if anything.
    pub(super) fn user_name(&self) -> Option<String> {
        let m = self.memory.borrow();
        let n = m.as_ref()?.note.get(topic::NAME)?;
        // as written, with a capital for Latin names
        Some(capital(n))
    }

    /// The panel's greeting: by name and time of day once Jaimi knows the name.
    pub(super) fn refresh_hello(&self) {
        let Some(p) = self.panel.get() else { return };
        let hello = match self.user_name() {
            Some(name) => match today(now()).hour {
                5..=11 => tr!("Good morning, {}. How can I help?", name),
                12..=16 => tr!("Good afternoon, {}. How can I help?", name),
                17..=21 => tr!("Good evening, {}. How can I help?", name),
                _ => tr!("Still up, {}? How can I help?", name),
            },
            None => tr!("How can I help?").to_string(),
        };
        p.set_hello(hello.into());
    }

    /// The memory page's list of what the user told Jaimi, one thing a line.
    pub(super) fn told_text(&self) -> String {
        let m = self.memory.borrow();
        let Some(m) = m.as_ref() else { return String::new() };
        m.note.entries.iter().map(|e| capital(&describe(&e.topic, &e.value))).collect::<Vec<_>>().join("\n")
    }
}

fn norm(s: &str) -> String {
    keyword::normalize(s).unwrap_or_default()
}

/// A note.txt line for people, in the interface's language: "allergic to shrimp", "your mom's birthday is 12 Aug",
/// "your partner is Mint".
pub(super) fn describe(t: &str, v: &str) -> String {
    let thai = i18n::current() == Lang::Th;
    let day = || Day::parse(v).map_or_else(|| v.to_string(), |d| d.text(thai));
    if let Some(rel) = topic::name_of(t) {
        return tr!("your {} is {}", rel_word(rel), capital(v));
    }
    if let Some((base, key)) = topic::of_person(t)
        && base != topic::BIRTHDAY
    {
        let (who, food) = (person_words(key), facts::food_name(v, thai));
        return match base {
            topic::ALLERGY => tr!("{} is allergic to {}", who, food),
            topic::AVOID => tr!("{} doesn't eat {}", who, food),
            topic::LIKES => tr!("{} likes {}", who, v),
            _ => tr!("{} doesn't like {}", who, v),
        };
    }
    match t {
        topic::JOB => tr!("you work as {}", v),
        topic::HOME => tr!("you live in {}", capital(v)),
        topic::MAKER => tr!("you made Jaimi").to_string(),
        topic::NAME => tr!("call you {}", capital(v)),
        topic::ALLERGY => tr!("allergic to {}", facts::food_name(v, thai)),
        topic::AVOID => tr!("you don't eat {}", facts::food_name(v, thai)),
        topic::WAKE => tr!("you usually wake up at {}", v),
        topic::SERVICE => tr!("you usually pay {} service", v),
        topic::BIRTHDAY => tr!("your birthday is {}", day()),
        t if topic::birthday_of(t).is_some() => tr!("{}'s birthday is {}", who(t), day()),
        t if t == format!("{}_แต่งงาน", topic::ANNIVERSARY) => {
            tr!("your wedding anniversary is {}", day())
        }
        t if t.starts_with(topic::ANNIVERSARY) => tr!("your anniversary is {}", day()),
        _ if v.is_empty() => t.replace('_', " "),
        _ => format!("{} {}", t.replace('_', " "), v),
    }
}

/// A date's topic as a name: "mom's birthday", "your anniversary".
fn describe_short(t: &str) -> String {
    match t {
        topic::BIRTHDAY => tr!("your birthday").to_string(),
        t if topic::birthday_of(t).is_some() => tr!("{}'s birthday", who(t)),
        t if t == format!("{}_แต่งงาน", topic::ANNIVERSARY) => {
            tr!("your wedding anniversary").to_string()
        }
        _ => tr!("your anniversary").to_string(),
    }
}

fn who(t: &str) -> String {
    person_words(topic::birthday_of(t).unwrap_or(""))
}

/// Someone a memory line is about, as people say it: "your mom", "Mint" (in Thai: "แม่", "ขนุน").
fn person_words(key: &str) -> String {
    match facts::relation(key) {
        Some(r) if i18n::current() == Lang::Th => r.id.to_string(),
        Some(r) => format!("your {}", r.en),
        None => capital(&key.replace('_', " ")),
    }
}

/// A relation in the interface's language: "partner", "แฟน".
fn rel_word(id: &str) -> String {
    match facts::relation(id) {
        Some(r) if i18n::current() != Lang::Th => r.en.to_string(),
        Some(r) => r.id.to_string(),
        None => id.to_string(),
    }
}

/// The first letter upper-case (Latin; Thai has no case).
pub(super) fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real messages through the app, on a memory folder of its own: picked up, answered from memory, used by the
    /// tools, a birthday reminded every year, taken back.
    #[test]
    fn what_the_user_says_about_themselves() {
        let _ = slint::platform::set_platform(Box::new(crate::snap::Headless));
        let dir = std::env::temp_dir().join(format!("jaimi-known-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::open(Dirs::new(dir.clone()), false).unwrap();
        i18n::set(Lang::En);
        let last = |app: &App| app.chat.row_data(app.chat.row_count() - 1).unwrap();
        let note = || std::fs::read_to_string(dir.join("memory/note.txt")).unwrap_or_default();

        app.submit("by the way, I'm allergic to shrimp", false);
        assert_eq!(last(&app).body, "I'll remember: allergic to shrimp.");
        assert!(note().ends_with("แพ้ shrimp\n"), "{}", note());

        app.submit("what am I allergic to?", false);
        assert_eq!(last(&app).title, "shrimp");

        for _ in 0..20 {
            app.submit("what should I eat", false);
            let l = last(&app);
            assert!(
                !["Tom yum goong", "Pad thai", "Som tam and grilled chicken", "Dim sum"].contains(&l.title.as_str())
            );
            assert_eq!(l.note, "With what you told me");
        }

        app.submit("my mom's birthday is 12 August", false);
        let offer = last(&app);
        assert_eq!(offer.link, "yearly:วันเกิด_แม่");
        app.add_yearly("วันเกิด_แม่");
        assert!(
            app.schedule
                .borrow()
                .alarms
                .iter()
                .any(|a| a.yearly() && a.what == "Tomorrow: your mom's birthday (12 Aug)")
        );
        app.submit("when is mom's birthday?", false);
        assert_eq!(last(&app).title, "12 Aug");
        assert_eq!(last(&app).link, "", "already reminded every year");

        app.submit("call me sam", false);
        assert_eq!(app.user_name().as_deref(), Some("Sam"));
        let id: u32 = last(&app).link.strip_prefix("undo-notice:").unwrap().parse().unwrap();
        app.undo_notice(id);
        assert_eq!(app.user_name(), None);

        // the people in the user's life, and what a name means once Jaimi knows it
        app.submit("my girlfriend's name is Mint", false);
        assert_eq!(last(&app).body, "I'll remember: your partner is Mint.");
        app.submit("Mint is allergic to crab", false);
        assert_eq!(last(&app).body, "I'll remember: your partner is allergic to crab.");
        app.submit("who is Mint?", false);
        assert_eq!(
            (last(&app).title.as_str(), last(&app).body.as_str()),
            ("Mint", "Your partner is Mint\nYour partner is allergic to crab")
        );
        app.submit("what's my girlfriend's name?", false);
        assert_eq!(last(&app).title, "Mint");
        assert!(!app.answer_about_me(Question::Person("einstein".into())), "someone else is for the AI");
        assert!(note().contains("ชื่อ_แฟน mint\n") && note().contains("แพ้_แฟน crab\n"), "{}", note());

        app.submit("forget แม่", false);
        assert!(!app.schedule.borrow().alarms.iter().any(|a| a.yearly()), "its reminder went with it");
        assert!(!note().contains("แม่"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The examples Jaimi suggests ("Just say it, like: ...") are understood, in English and in every translation.
    #[test]
    fn suggested_examples_are_understood() {
        use crate::i18n::CATALOGS;
        for en in [
            "call me Sam",
            "I'm allergic to shrimp",
            "I don't eat pork",
            "I usually wake up at 6:30",
            "my mom's birthday is 12 August",
            "our anniversary is 3 March",
            "my partner's name is Mint",
            "I work as a nurse",
            "I live in Chiang Mai",
        ] {
            let mut all = vec![en.to_string()];
            for (_, pairs) in CATALOGS {
                if let Ok(i) = pairs.binary_search_by(|(id, _)| (*id).cmp(en)) {
                    all.push(pairs[i].1.to_string());
                }
            }
            assert!(all.len() > 1, "{en} has no translation");
            for q in all {
                let h = facts::hear(&q);
                assert!(h.only && !h.said.is_empty(), "{q:?} -> {h:?}");
            }
        }
    }
}
