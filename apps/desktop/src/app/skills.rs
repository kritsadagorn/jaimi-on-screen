//! The user's own skills (`jaimi_tools::skill`): calculators for their work. Written as a formula they need no AI
//! ("make a skill: shipping = weight × 20 + 30"); described in words, the AI writes the recipe once. Jaimi checks it
//! against the user's example, shows a sample, and keeps it only when the user says so. After that it runs here,
//! exactly, with no AI. A recipe is plain text: copying it shares the skill, and pasting one into the chat adds it.
//! The guide for people is docs/skills.md.

use super::local_ai;
use super::*;
use jaimi_tools::skill::{self, Skill};
use std::path::PathBuf;

/// How many times the AI may try before Jaimi says it couldn't.
const TRIES: usize = 3;

const MAKE: &[&str] = &[
    "สร้างสกิล",
    "สอนสกิล",
    "สกิลใหม่",
    "ทำสกิล",
    "สร้างฟีเจอร์",
    "make a skill",
    "make skill",
    "new skill",
    "create a skill",
    "create skill",
];
const FIX: &[&str] = &["แก้สกิล", "แก้", "ไม่ใช่", "ผิด", "fix", "change", "wrong", "no,"];
const HELP: &[&str] = &[
    "วิธีสร้างสกิล",
    "สร้างสกิลยังไง",
    "สกิลคืออะไร",
    "สกิลใช้ยังไง",
    "how to make a skill",
    "how do i make a skill",
    "how do skills work",
    "skill help",
];
/// The full guide, for the chat's link.
const GUIDE_URL: &str = "https://github.com/kritsadagorn/jaimi-on-screen/blob/main/docs/skills.md";
const LIST: &[&str] = &["สกิลของฉัน", "สกิลทั้งหมด", "มีสกิลอะไรบ้าง", "my skills", "list skills"];
const SHARE: &[&str] = &["แชร์สกิล", "share skill", "share the skill"];
const DELETE: &[&str] = &["ลบสกิล", "delete skill", "remove skill", "delete the skill"];

#[derive(Default)]
pub(super) struct Skills {
    /// Saved, with their files.
    list: Vec<(PathBuf, Skill)>,
    /// Written and checked, waiting for the user to save it (or ask for a change).
    draft: Option<Draft>,
    /// The last answer's sum as a recipe (without its name line), for "Keep as a skill".
    offer: Option<String>,
    /// Asked for a name for `offer`: the next short message is it.
    naming: Option<String>,
    /// The last question the AI answered that was a sum, for "Make it a skill".
    pub(super) question: Option<String>,
}

/// The longest name Jaimi takes for a skill when it asks for one.
const NAME_MAX: usize = 30;

/// A question that works something out ("ค่าคอม 15% ของ 10000 หักภาษี 3% ได้เท่าไหร่"): a number, and a percent or a
/// word for a sum.
pub(super) fn looks_like_a_sum(q: &str) -> bool {
    let low = q.to_lowercase();
    const WORDS: &[&str] = &[
        "%",
        "เปอร์เซ็นต์",
        "ภาษี",
        "vat",
        "คิด",
        "คำนวณ",
        "ค่าคอม",
        "ดอกเบี้ย",
        "หาร",
        "คูณ",
        "เท่าไหร่",
        "เท่าไร",
        "how much",
        "calculate",
        "commission",
        "tax",
        "interest",
        "per ",
    ];
    low.chars().any(|c| c.is_ascii_digit()) && WORDS.iter().any(|w| low.contains(w))
}

struct Draft {
    skill: Skill,
    /// The conversation with the writer so far, for a change the user asks for.
    turns: Vec<Turn>,
}

/// What the writer thread hands back.
type Written = Result<(Skill, Vec<Turn>), String>;

impl App {
    pub(super) fn load_skills(&self) {
        let dir = self.dirs.skills();
        let mut list: Vec<(PathBuf, Skill)> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "txt"))
            .filter_map(|p| Some((p.clone(), skill::parse(&std::fs::read_to_string(&p).ok()?).ok()?)))
            .collect();
        list.sort_by(|a, b| a.1.name.cmp(&b.1.name));
        self.skills.borrow_mut().list = list;
        self.fill_skills();
    }

    /// The skills on the tools page.
    pub(super) fn fill_skills(&self) {
        if let Some(p) = self.panel.get() {
            p.set_skills(self.skill_rows());
        }
    }

    pub(super) fn skill_rows(&self) -> ModelRc<SkillRow> {
        let rows: Vec<SkillRow> = self
            .skills
            .borrow()
            .list
            .iter()
            .map(|(_, s)| SkillRow {
                name: s.name.clone().into(),
                call: skill::how_to(s).into(),
                about: s.about.clone().into(),
            })
            .collect();
        ModelRc::new(VecModel::from(rows))
    }

    /// Everything about skills a message can be: a recipe pasted in, making, changing, listing, sharing, deleting
    /// or using one. True when it was.
    pub(super) fn skill_message(&self, text: &str) -> bool {
        if text.contains(skill::HEADER) {
            self.import_skill(text);
            return true;
        }
        // the name Jaimi asked for; anything else goes on as usual
        let naming = self.skills.borrow_mut().naming.take();
        if let Some(recipe) = naming
            && let Some(name) = skill_name(text)
        {
            self.keep_skill(&name, &recipe);
            return true;
        }
        let low = text.to_lowercase();
        if HELP.iter().any(|w| low.trim().trim_end_matches(['?', ' ']) == *w) {
            self.skill_help();
            return true;
        }
        if let Some(desc) = after_any(&low, text, MAKE) {
            self.make_skill(desc);
            return true;
        }
        if self.skills.borrow().draft.is_some()
            && let Some(change) = after_any(&low, text, FIX).filter(|c| !c.is_empty())
        {
            self.revise_skill(change);
            return true;
        }
        if LIST.iter().any(|w| low.trim() == *w) {
            self.list_skills();
            return true;
        }
        if let Some(name) = after_any(&low, text, SHARE) {
            self.share_skill_named(name);
            return true;
        }
        if let Some(name) = after_any(&low, text, DELETE) {
            self.delete_skill_named(name);
            return true;
        }
        self.use_skill(text)
    }

    /// A saved skill named in the message works it out; one named without its numbers says how to call it.
    fn use_skill(&self, text: &str) -> bool {
        let thai = os::has_thai(text) || i18n::current() == Lang::Th;
        let found = {
            let skills = self.skills.borrow();
            skills.list.iter().find(|(_, s)| skill::called(s, text)).map(|(_, s)| s.clone())
        };
        let Some(s) = found else { return false };
        match skill::run(&s, text, thai) {
            Some(r) => {
                *self.last_answer.borrow_mut() = format!("{}\n{}", r.title, r.body);
                self.say(ChatLine {
                    title: r.title.into(),
                    body: r.body.into(),
                    copy: r.copy.into(),
                    note: tr!("Your skill: {}", s.name).into(),
                    ..Default::default()
                });
                self.learn("tools");
                true
            }
            // the name alone: how to use it. In a longer sentence it may mean something else.
            None if text.split_whitespace().count() <= 3 => {
                self.reply(tr!("{}: type it with the numbers, like: {}", s.name, skill::how_to(&s)));
                true
            }
            None => false,
        }
    }

    /// An answer's sum can be a skill: keep its recipe for "Keep as a skill", if it reads back and agrees.
    pub(super) fn offer_keeping(&self, recipe: &str) -> bool {
        let ok = skill::parse(&format!("{}\nx\n{recipe}", skill::HEADER)).is_ok_and(|s| skill::verify(&s).is_ok());
        self.skills.borrow_mut().offer = ok.then(|| recipe.to_string());
        ok
    }

    /// "Keep as a skill": ask what to call it.
    pub(super) fn ask_skill_name(&self) {
        let Some(recipe) = self.skills.borrow().offer.clone() else { return };
        self.skills.borrow_mut().naming = Some(recipe);
        self.reply(tr!(
            "What should I call it? Type a short name, like work tax. Then type the name and the amount any time: work tax 5000"
        ));
        if let Some(p) = self.panel.get() {
            p.invoke_focus_ask();
        }
    }

    /// The name came: save it at once (the user already said to keep it).
    fn keep_skill(&self, name: &str, recipe: &str) {
        match skill::parse(&format!("{}\n{name}\n{recipe}", skill::HEADER)) {
            Ok(s) => {
                self.skills.borrow_mut().draft = Some(Draft { skill: s, turns: vec![] });
                self.save_skill();
            }
            Err(e) => self.reply(tr!("That name doesn't work: {}", e)),
        }
    }

    /// "Make it a skill" under an AI answer: the question becomes the description.
    pub(super) fn skill_from_question(&self) {
        let Some(q) = self.skills.borrow_mut().question.take() else { return };
        self.make_skill(&q);
    }

    /// How to make one: the three ways, short, with the full guide a link away.
    fn skill_help(&self) {
        let body = [
            tr!("Three ways to make one:").to_string(),
            String::new(),
            tr!("1. As a formula. No AI needed:").to_string(),
            tr!("make a skill: shipping = weight × 20 + 30").to_string(),
            tr!("Words the formula uses become the numbers you type: shipping 3").to_string(),
            String::new(),
            tr!("2. Several steps, one per line (Shift+Enter for a new line), the name first:").to_string(),
            tr!("make a skill: work tax\nbefore VAT = amount / 1.07\ntax 3% = before VAT × 3%\npay = amount - tax 3%")
                .to_string(),
            String::new(),
            tr!("3. In your own words, with an example and its answer. AI writes it once:").to_string(),
            tr!("make a skill: commission is 15% of the premium, 20% for health, minus 3% tax. e.g. 10000 health = 1940")
                .to_string(),
            String::new(),
            tr!("Jaimi shows a test run first; save it and it works offline. To share one, press copy next to it on the Everyday tools page: pasting that text into anyone's Jaimi adds it.")
                .to_string(),
        ];
        self.say(ChatLine {
            title: tr!("Making a skill").into(),
            body: body.join("\n").into(),
            link: GUIDE_URL.into(),
            link_label: tr!("The full guide").into(),
            ..Default::default()
        });
    }

    fn make_skill(&self, description: &str) {
        if description.trim().is_empty() {
            self.skill_help();
            return;
        }
        // written as formulas: no AI
        if let Some(s) = skill::quick(description) {
            match skill::verify(&s) {
                Ok(()) => self.offer_skill(s, vec![]),
                Err(e) => self.reply(tr!("That doesn't match your example: {}", e)),
            }
            return;
        }
        let request = format!("Description: {description}");
        self.write_skill(vec![], request);
    }

    fn revise_skill(&self, change: &str) {
        let (turns, recipe) = match &self.skills.borrow().draft {
            Some(d) => (d.turns.clone(), skill::render(&d.skill)),
            None => return,
        };
        // a skill the AI didn't write (a formula, a pasted one): show it the recipe first
        let request = if turns.is_empty() {
            format!(
                "This is the recipe:\n{recipe}\nThe person says: {change}\nWrite the whole recipe again with that change."
            )
        } else {
            format!("The person says: {change}\nWrite the whole recipe again with that change.")
        };
        self.write_skill(turns, request);
    }

    /// Have the AI write (or rewrite) the recipe, check it, and try again with what was wrong, up to `TRIES` times.
    fn write_skill(&self, turns: Vec<Turn>, request: String) {
        let Some(mut s) = self.ai_settings() else {
            self.say(ChatLine {
                body: tr!("Making a skill from a description needs AI once (after that it works offline). Without AI, write it as a formula: make a skill: shipping = weight × 20 + 30. Or turn on AI in Settings, or paste a skill someone shared.").into(),
                link: "settings".into(),
                link_label: tr!("Settings").into(),
                ..Default::default()
            });
            return;
        };
        if s.local && !self.local_ready() {
            self.offer_local_ai();
            return;
        }
        if self.flags.thinking.get() {
            self.reply(tr!("One moment, still answering the last one."));
            return;
        }
        self.flags.thinking.set(true);
        if let Some(p) = self.panel.get() {
            p.set_thinking(true);
        }
        self.refresh_state();
        self.reply(if s.local {
            tr!("Writing the skill and checking it. The AI on this computer takes a minute or two for this.")
        } else {
            tr!("Writing the skill and checking it...")
        });
        let local_model = s.local.then(|| self.local_model());
        std::thread::spawn(move || {
            if let Some(m) = local_model {
                match local_ai::ensure_server(m) {
                    Ok((url, key)) => (s.base_url, s.key) = (url, key),
                    Err(e) => {
                        let r: Written = Err(jaimi_llm::Error::Local(e).to_string());
                        let _ = slint::invoke_from_event_loop(move || with_app(|a| a.on_skill_written(r)));
                        return;
                    }
                }
            }
            let r = write_until_right(&s, turns, request);
            let _ = slint::invoke_from_event_loop(move || with_app(|a| a.on_skill_written(r)));
        });
    }

    fn on_skill_written(&self, r: Written) {
        self.flags.thinking.set(false);
        if let Some(p) = self.panel.get() {
            p.set_thinking(false);
        }
        if self.cfg.borrow().ai.provider == "local" {
            self.local_ai_idle_later();
        }
        self.refresh_state();
        match r {
            Ok((s, turns)) => self.offer_skill(s, turns),
            Err(e) => {
                let local = self.cfg.borrow().ai.provider == "local";
                self.say(ChatLine {
                    body: if local {
                        tr!("The AI on this computer couldn't get it right ({}). Claude or OpenAI write skills much better (Settings, AI). Or write the steps yourself, one per line: make a skill: work tax, then lines like before VAT = amount / 1.07", e)
                    } else {
                        tr!("I couldn't get the skill right ({}). Try describing it step by step, with an example and its answer.", e)
                    }
                    .into(),
                    ..Default::default()
                });
            }
        }
    }

    /// A recipe pasted into the chat (shared by someone): checked, then offered like one Jaimi wrote.
    fn import_skill(&self, text: &str) {
        match skill::parse(text).and_then(|s| skill::verify(&s).map(|_| s)) {
            Ok(s) => self.offer_skill(s, vec![]),
            Err(e) => self.reply(tr!("That skill has a mistake in it: {}", e)),
        }
    }

    /// Show the skill working on sample numbers, with a button to keep it.
    fn offer_skill(&self, s: Skill, turns: Vec<Turn>) {
        let thai = os::has_thai(&s.name) || i18n::current() == Lang::Th;
        let call = skill::how_to(&s);
        let sample = skill::run(&s, &call, thai);
        let mut body = vec![];
        if !s.about.is_empty() {
            body.push(s.about.clone());
        }
        body.push(tr!("Type it like: {}", call));
        if let Some(r) = sample {
            body.push(String::new());
            body.push(tr!("For example, {}:", call));
            body.push(r.title);
            body.push(r.body);
        }
        body.push(String::new());
        body.push(tr!("Check the numbers. If something is off, tell me, starting with \"fix\": fix the tax is on the amount before VAT").to_string());
        self.say(ChatLine {
            title: tr!("New skill: {}", s.name).into(),
            body: body.join("\n").into(),
            note: if s.checks.is_empty() {
                tr!("No example to check it against: look the numbers over.").into()
            } else {
                tr!("Matches your example.").into()
            },
            link: "skill-save".into(),
            link_label: tr!("Save this skill").into(),
            ..Default::default()
        });
        self.skills.borrow_mut().draft = Some(Draft { skill: s, turns });
    }

    /// The "Save this skill" button.
    pub(super) fn save_skill(&self) {
        let Some(d) = self.skills.borrow_mut().draft.take() else {
            self.reply(tr!("That one is already saved."));
            return;
        };
        let dir = self.dirs.skills();
        let _ = std::fs::create_dir_all(&dir);
        // the same name again replaces it
        let old = self.skills.borrow().list.iter().find(|(_, s)| s.name == d.skill.name).map(|(p, _)| p.clone());
        let path = old.unwrap_or_else(|| dir.join(format!("{}.txt", file_name(&d.skill.name))));
        write_atomic(&path, &skill::render(&d.skill));
        if !path.exists() {
            self.reply(tr!("I couldn't save it in {}.", dir.display()));
            self.skills.borrow_mut().draft = Some(d);
            return;
        }
        self.load_skills();
        self.reply(tr!(
            "Saved. Type {} any time; it works offline. It's on the Everyday tools page too.",
            skill::how_to(&d.skill)
        ));
        self.player.borrow_mut().once("happy");
    }

    fn list_skills(&self) {
        let lines: Vec<String> =
            self.skills.borrow().list.iter().map(|(_, s)| format!("- {}: {}", s.name, skill::how_to(s))).collect();
        if lines.is_empty() {
            self.reply(tr!("No skills yet. Make one: make a skill: how you work it out, with an example."));
        } else {
            self.reply(format!("{}\n{}", tr!("Your skills:"), lines.join("\n")));
        }
    }

    fn find_skill(&self, name: &str) -> Option<usize> {
        let n = name.trim().to_lowercase();
        let skills = self.skills.borrow();
        let list = &skills.list;
        if n.is_empty() {
            return (list.len() == 1).then_some(0);
        }
        list.iter()
            .position(|(_, s)| s.name.to_lowercase() == n)
            .or_else(|| list.iter().position(|(_, s)| s.name.to_lowercase().contains(&n) || s.words.contains(&n)))
    }

    fn share_skill_named(&self, name: &str) {
        match self.find_skill(name) {
            Some(i) => self.share_skill(i),
            None => self.reply(tr!("Which skill? Your skills are on the Everyday tools page.")),
        }
    }

    /// Copy the recipe: pasted into another Jaimi's chat, it adds the skill there.
    pub(super) fn share_skill(&self, i: usize) {
        let Some((text, name)) = self.skills.borrow().list.get(i).map(|(_, s)| (skill::render(s), s.name.clone()))
        else {
            return;
        };
        os::set_clipboard_text(&text);
        self.reply(tr!(
            "Copied the recipe of {}. Send it to anyone: pasting it into Jaimi's chat adds the skill.",
            name
        ));
    }

    fn delete_skill_named(&self, name: &str) {
        match self.find_skill(name) {
            Some(i) => self.delete_skill(i),
            None => self.reply(tr!("Which skill? Your skills are on the Everyday tools page.")),
        }
    }

    pub(super) fn delete_skill(&self, i: usize) {
        let Some((path, name)) = self.skills.borrow().list.get(i).map(|(p, s)| (p.clone(), s.name.clone())) else {
            return;
        };
        let _ = std::fs::remove_file(&path);
        self.load_skills();
        self.reply(tr!("Deleted the skill {}.", name));
    }
}

/// The writer's loop, on its own thread: write, read, check against the user's example, send back what was wrong.
fn write_until_right(s: &Settings, mut turns: Vec<Turn>, mut request: String) -> Written {
    let mut last = String::new();
    for _ in 0..TRIES {
        let a = jaimi_llm::write(s, skill::WRITER, &turns, &request).map_err(|e| e.to_string())?;
        let text = if s.local { jaimi_llm::local::clean(&a.text, &request) } else { a.text.clone() };
        turns.push(Turn { user: request.clone(), assistant: a.turn.assistant.clone() });
        match skill::parse(&text).and_then(|k| skill::verify(&k).map(|_| k)) {
            Ok(k) => return Ok((k, turns)),
            Err(e) => {
                request = format!("Jaimi tried it: {e}\nWrite the whole recipe again, fixed.");
                last = e.lines().next().unwrap_or_default().to_string();
            }
        }
    }
    Err(last)
}

/// A message that is a name for a skill: short, one line, no numbers, not a command.
fn skill_name(text: &str) -> Option<String> {
    let t = text.trim().trim_matches(['"', '\'', '`', '.']).trim();
    let ok = !t.is_empty()
        && t.chars().count() <= NAME_MAX
        && t.split_whitespace().count() <= 4
        && !t.contains(['\n', '=', ':', '|', '[', '{'])
        && !t.chars().any(|c| c.is_ascii_digit() || ('๐'..='๙').contains(&c));
    ok.then(|| t.to_string())
}

/// The text after the first of `words` that starts the message (matched without case), without a ":" after it.
fn after_any<'a>(low: &str, text: &'a str, words: &[&str]) -> Option<&'a str> {
    let w = words.iter().find(|w| low.trim_start().starts_with(**w))?;
    // lower-casing keeps byte lengths for ASCII and Thai, which is all these words are
    let start = text.len() - text.trim_start().len() + w.len();
    let rest = text.get(start..)?;
    Some(rest.trim_start_matches([':', ' ', ',']).trim())
}

/// A file name from a skill's name: Thai and letters kept, what Windows forbids left out.
fn file_name(name: &str) -> String {
    let n: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .chars()
        .take(60)
        .collect();
    if n.is_empty() { "skill".into() } else { n }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands() {
        let t = "สร้างสกิล: ค่าคอม 15%";
        assert_eq!(after_any(&t.to_lowercase(), t, MAKE), Some("ค่าคอม 15%"));
        let t = "Make a skill: commission 15%";
        assert_eq!(after_any(&t.to_lowercase(), t, MAKE), Some("commission 15%"));
        assert_eq!(after_any("ค่าคอม", "ค่าคอม", MAKE), None);
        assert_eq!(file_name("ภาษี WHT: 3/5%"), "ภาษี WHT_ 3_5%");
        assert_eq!(file_name(".."), "skill");
        assert_eq!(skill_name(" ภาษีงาน "), Some("ภาษีงาน".into()));
        assert_eq!(skill_name("\"work tax\""), Some("work tax".into()));
        assert_eq!(skill_name("vat 5000"), None, "a number: a new question");
        assert_eq!(skill_name("เตือนกินยาตอนสองทุ่มครึ่งทุกวันนะ ไม่ลืม"), None, "too long");
        assert!(looks_like_a_sum("ค่าคอม 15% ของ 10000 หักภาษี 3% ได้เท่าไหร่"));
        assert!(looks_like_a_sum("how much is 3 shirts at 250 each?"));
        assert!(!looks_like_a_sum("เหนื่อยจัง"));
        assert!(!looks_like_a_sum("ปี 2026 มีอะไรน่าเที่ยว"));
    }
}

#[cfg(test)]
mod app_tests {
    use super::super::App;
    use slint::Model;

    /// A skill someone shared: pasted, offered with a sample, saved, used, shared again, deleted.
    #[test]
    fn shared_skill_round_trip() {
        let _ = slint::platform::set_platform(Box::new(crate::snap::Headless));
        let dir = std::env::temp_dir().join(format!("jaimi-skill-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::open(crate::config::Dirs::new(dir.clone()), false).unwrap();
        crate::i18n::set(crate::i18n::Lang::En);
        let last = |app: &App| app.chat.row_data(app.chat.row_count() - 1).unwrap();
        let recipe = "jaimi-skill 1\nTip | tip\nBill = ?\nPeople = ?\nTip 10% = Bill * 10%\nEach pays = (Bill + Tip 10%) / People\ncheck: 100 4 = 27.5\n";

        // a recipe with a slip is refused, with the reason
        app.submit(&recipe.replace("Bill * 10%", "Bill * 20%"), false);
        assert!(
            last(&app).body.contains("for `100 4` the recipe gives 30.00 but it should be 27.50"),
            "{}",
            last(&app).body
        );

        app.submit(recipe, false);
        let offer = last(&app);
        assert_eq!(offer.title.as_str(), "New skill: Tip");
        assert_eq!(offer.link.as_str(), "skill-save");
        assert!(offer.body.contains("Type it like: tip 5000 12"), "{}", offer.body);
        assert_eq!(offer.note.as_str(), "Matches your example.");
        assert!(!dir.join("skills").join("Tip.txt").exists(), "not kept before the user says so");

        app.save_skill();
        assert!(dir.join("skills").join("Tip.txt").exists());
        assert!(last(&app).body.starts_with("Saved. Type tip 5000 12 any time"), "{}", last(&app).body);

        // used, and a name alone says how
        app.submit("tip 1,000 4", false);
        let r = last(&app);
        assert_eq!(r.title.as_str(), "Each pays  275.00");
        assert_eq!(r.note.as_str(), "Your skill: Tip");
        app.submit("tip", false);
        assert!(last(&app).body.starts_with("Tip: type it with the numbers"), "{}", last(&app).body);
        // "tip" inside other words is not it
        app.submit("multiple 5 x 3", false);
        assert_ne!(last(&app).note.as_str(), "Your skill: Tip");

        app.submit("my skills", false);
        assert!(last(&app).body.contains("- Tip: tip 5000 12"), "{}", last(&app).body);
        app.submit("delete skill tip", false);
        assert_eq!(last(&app).body.as_str(), "Deleted the skill Tip.");
        assert!(!dir.join("skills").join("Tip.txt").exists());

        // a formula needs no AI
        app.submit("make a skill: shipping = weight × 20 + 30", false);
        assert_eq!(last(&app).title.as_str(), "New skill: shipping");
        assert!(last(&app).body.contains("Type it like: shipping 5000"), "{}", last(&app).body);
        app.save_skill();
        app.submit("shipping 3", false);
        assert_eq!(last(&app).title.as_str(), "shipping  90.00");
        // steps on lines, the name first, with an example that doesn't match
        app.submit("make a skill: work tax\nbefore VAT = amount / 1.07\npay = before VAT - 1\ncheck: 107 = 50", false);
        assert!(
            last(&app).body.starts_with("That doesn't match your example: for `107` the recipe gives 99.00"),
            "{}",
            last(&app).body
        );
        // an answer kept as a skill: Jaimi asks for its name, the next message is it, and it's saved
        app.submit("vat 5000 wht 3%", false);
        assert_eq!(last(&app).link.as_str(), "skill-keep");
        app.ask_skill_name();
        assert!(last(&app).body.starts_with("What should I call it?"), "{}", last(&app).body);
        app.submit("work tax", false);
        assert!(last(&app).body.starts_with("Saved. Type work tax 5000"), "{}", last(&app).body);
        app.submit("work tax 5000 5%", false);
        assert_eq!(last(&app).title.as_str(), "Net  5,100.00");
        assert!(last(&app).body.contains("Withheld 5%  250.00"), "{}", last(&app).body);
        // asked for a name but a question came: it's answered, nothing is named
        app.submit("vat 1000 wht 3%", false);
        app.ask_skill_name();
        app.submit("timer 5 min", false);
        assert!(!dir.join("skills").join("timer 5 min.txt").exists());
        app.submit("2 + 2", false);
        assert_eq!(last(&app).link.as_str(), "", "a short sum isn't offered");
        // words need AI once
        app.submit("make a skill: commission 15% minus 3% tax", false);
        assert!(last(&app).body.starts_with("Making a skill from a description needs AI"), "{}", last(&app).body);
        app.submit("how to make a skill?", false);
        assert_eq!(last(&app).title.as_str(), "Making a skill");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
