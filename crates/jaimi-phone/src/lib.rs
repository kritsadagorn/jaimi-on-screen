//! Jaimi on a phone: the same command parser, everyday tools, skills, lists, notes and reminders as the desktop
//! app, behind one call the Android app makes ([`handle`]; `jni.rs` carries it across). Text in, JSON out. The
//! state is the desktop's own plain files (reminders.txt, notes.txt, lists.txt, skills/, memory/) in the app's
//! private folder; the phone sets its alarm clock for the next reminder and shows it as a notification.
//!
//! A request is lines: the command, the folder, unix seconds, the UTC offset in seconds, the language of the
//! interface (`th` or `en`), then the text (which may have lines of its own).
//!
//! - `ask`: a message from the chat. Answers a [`Reply`] as JSON.
//! - `link`: a link under an answer was pressed (`skill-keep`, `cancel-all`).
//! - `due`: the alarm clock rang. Takes what is due and sets repeating ones again: `{"rang":[...],"next":t}`.
//! - `next`: when the next reminder rings, 0 for none (after a restart).
//! - `fix`: text typed with the wrong keyboard layout, fixed (the text-selection menu).

#[cfg(target_os = "android")]
mod jni;
pub mod json;
mod words;

use jaimi_core::facts::{self, Day, Question, Said, topic};
use jaimi_core::{Cancel, Intent, List, Lists, Media, Notes, Now, Repeat, Schedule, When};
use jaimi_memory::{Memory, NoteError};
use jaimi_tools::skill::{self, Skill};
use json::{Obj, array, quote};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use words::{capital, duration, list_name, w};

const MAKE: &[&str] = &[
    "สร้างสกิล",
    "สอนสกิล",
    "สกิลใหม่",
    "ทำสกิล",
    "make a skill",
    "make skill",
    "new skill",
    "create a skill",
    "create skill",
];
const LIST_SKILLS: &[&str] = &["สกิลของฉัน", "สกิลทั้งหมด", "มีสกิลอะไรบ้าง", "my skills", "list skills"];
const DELETE_SKILL: &[&str] = &["ลบสกิล", "delete skill", "remove skill", "delete the skill"];
const SHOW_NOTES: &[&str] =
    &["โน้ตของฉัน", "ดูโน้ต", "มีโน้ตอะไรบ้าง", "จดอะไรไว้บ้าง", "my notes", "show notes", "show my notes"];
/// The longest name Jaimi takes for a skill when it asks for one.
const NAME_MAX: usize = 30;

/// What the phone keeps between calls while the app runs.
#[derive(Default)]
struct Session {
    /// "เตือนกินยา" without a time: the time comes next.
    pending: Option<(String, Repeat)>,
    /// The last answer's sum as a recipe, for "Keep as a skill".
    offer: Option<String>,
    /// Asked for a name for `offer`: the next short message is it.
    naming: Option<String>,
    /// The last answer, for "read it aloud".
    last: String,
}

/// One session per folder (the app has one; the tests have many).
static SESSIONS: Mutex<Vec<(PathBuf, Session)>> = Mutex::new(Vec::new());

/// An answer for the chat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub title: String,
    pub body: String,
    pub note: String,
    /// What the copy button copies.
    pub copy: String,
    /// A color the answer is about (0xRRGGBB), for a swatch.
    pub swatch: Option<u32>,
    /// A link under the answer and its words.
    pub link: String,
    pub link_label: String,
    /// For the phone to do: `speak` (read `say` aloud), `media:next`, `media:volume-up`, ...
    pub action: String,
    pub say: String,
    /// Something was kept or set: Jaimi looks pleased.
    pub happy: bool,
}

impl Reply {
    fn text(body: impl Into<String>) -> Self {
        Reply { body: body.into(), ..Default::default() }
    }

    fn happy(body: impl Into<String>) -> Self {
        Reply { body: body.into(), happy: true, ..Default::default() }
    }

    /// As the app reads it; a worked-out body comes as cards too.
    pub fn json(&self, next: i64) -> String {
        let cards = array(jaimi_tools::cards::cards(&self.body).iter().map(|c| {
            let rows = array(c.rows.iter().map(|(l, v, s)| format!("[{},{},{s}]", quote(l), quote(v))));
            Obj::new().str("heading", &c.heading).str("text", &c.text).bool("main", c.main).raw("rows", &rows).end()
        }));
        Obj::new()
            .str("title", &self.title)
            .str("body", &self.body)
            .str("note", &self.note)
            .str("copy", &self.copy)
            .num("swatch", self.swatch.map_or(-1, i64::from))
            .str("link", &self.link)
            .str("linkLabel", &self.link_label)
            .str("action", &self.action)
            .str("say", &self.say)
            .bool("happy", self.happy)
            .raw("cards", &cards)
            .num("next", next)
            .end()
    }
}

/// One call from the app (see the module docs for the request).
pub fn handle(req: &str) -> String {
    let mut f = req.splitn(6, '\n');
    let mut field = || f.next().unwrap_or("").trim_end_matches('\r').to_string();
    let (cmd, dir, unix, offset, lang) = (field(), field(), field(), field(), field());
    let text = f.next().unwrap_or("");
    if dir.is_empty() {
        return Obj::new().str("error", "no folder").end();
    }
    let dir = PathBuf::from(dir);
    let _ = std::fs::create_dir_all(&dir);
    let now = Now { unix: unix.trim().parse().unwrap_or(0), offset: offset.trim().parse().unwrap_or(0) };
    let mut all = SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    let i = match all.iter().position(|(d, _)| *d == dir) {
        Some(i) => i,
        None => {
            all.push((dir.clone(), Session::default()));
            all.len() - 1
        }
    };
    let mut p = Phone { dir: &dir, now, th: lang.trim() == "th", s: &mut all[i].1 };
    match cmd.as_str() {
        "ask" => {
            let r = p.ask(text);
            r.json(p.next_at())
        }
        "link" => {
            let r = p.link(text.trim());
            r.json(p.next_at())
        }
        "due" => p.due(),
        "next" => Obj::new().num("next", p.next_at()).end(),
        "fix" => Obj::new().str("text", &jaimi_tools::text::fix_layout(text)).end(),
        _ => Obj::new().str("error", "unknown command").end(),
    }
}

struct Phone<'a> {
    dir: &'a Path,
    now: Now,
    /// The interface is in Thai.
    th: bool,
    s: &'a mut Session,
}

impl Phone<'_> {
    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.join(name)).unwrap_or_default()
    }

    fn write(&self, name: &str, text: &str) -> bool {
        write_atomic(&self.dir.join(name), text)
    }

    fn schedule(&self) -> Schedule {
        Schedule::parse(&self.read("reminders.txt"))
    }

    fn save_schedule(&self, s: &Schedule) {
        self.write("reminders.txt", &s.render(self.now));
    }

    fn next_at(&self) -> i64 {
        self.schedule().next_at().unwrap_or(0)
    }

    fn memory(&self) -> Option<Memory> {
        Memory::open(self.dir.join("memory")).ok()
    }

    fn ask(&mut self, text: &str) -> Reply {
        let text = text.trim();
        if text.is_empty() {
            return Reply::default();
        }
        // "เตือนกินยา", "when?", "2 ทุ่ม": the time finishes the reminder that was waiting for it
        if let Some((what, repeat)) = self.s.pending.take()
            && let Intent::Remind { what: w, when: Some(when), repeat: r } = jaimi_core::parse(&format!("เตือน {text}"))
            && w.is_empty()
        {
            return self.set_reminder(what, when, if r == Repeat::Once { repeat } else { r });
        }
        // the user's own skills first: they made them for exactly this
        if let Some(r) = self.skill_message(text) {
            return r;
        }
        let th = self.th;
        match jaimi_core::parse(text) {
            Intent::Timer { secs } => {
                let at = self.now.unix + i64::from(secs);
                let d = duration(th, secs);
                let mut s = self.schedule();
                if s.add(at, true, &d).is_none() {
                    return self.full();
                }
                self.save_schedule(&s);
                let clock = self.now.clock(at);
                Reply::happy(if th {
                    format!("จับเวลา {d} ครบตอน {clock}")
                } else {
                    format!("Timer set for {d}. It ends at {clock}.")
                })
            }
            Intent::Remind { what, when: Some(when), repeat } => self.set_reminder(what, when, repeat),
            Intent::Remind { what, when: None, repeat } => {
                if what.is_empty() {
                    return Reply::text(w(
                        th,
                        "What should I remind you about, and when? Like: remind me to call mom at 6pm",
                        "ให้เตือนเรื่องอะไร ตอนไหนดี เช่น: เตือนโทรหาแม่ 6 โมงเย็น",
                    ));
                }
                let r = Reply::text(if th {
                    format!("ให้เตือน{what}ตอนไหนดี บอกเวลาได้เลย เช่น สองทุ่ม พรุ่งนี้ 9 โมง หรือ อีก 30 นาที")
                } else {
                    format!("When should I remind you to {what}? Say a time, like 8pm, tomorrow 9am, or in 30 minutes.")
                });
                self.s.pending = Some((what, repeat));
                r
            }
            Intent::TimeLeft => self.time_left(),
            Intent::Cancel(c) => self.cancel(c),
            Intent::ListAdd { list, items } => self.list_add(list, &items),
            Intent::ListShow { list } => self.list_show(list),
            Intent::ListRemove { list, item } => {
                let mut l = Lists::parse(&self.read("lists.txt"));
                let name = list_name(th, list);
                match l.remove(list, &item) {
                    Some(x) => {
                        self.write("lists.txt", &l.render());
                        Reply::text(if th {
                            format!("เอา {x} ออกจาก{name}แล้ว")
                        } else {
                            format!("Took {x} off your {name}.")
                        })
                    }
                    None => Reply::text(if th {
                        format!("ไม่มี {item} ใน{name}")
                    } else {
                        format!("{item} isn't on your {name}.")
                    }),
                }
            }
            Intent::Media(m) => {
                let (action, en, thai) = match m {
                    Media::PlayPause => ("playpause", "Play or pause.", "กดเล่นหรือหยุดให้แล้ว"),
                    Media::Next => ("next", "Next track.", "ข้ามไปเพลงถัดไปแล้ว"),
                    Media::Previous => ("previous", "Previous track.", "กลับไปเพลงก่อนหน้าแล้ว"),
                    Media::VolumeUp => ("volume-up", "A little louder.", "เพิ่มเสียงให้แล้ว"),
                    Media::VolumeDown => ("volume-down", "A little quieter.", "ลดเสียงให้แล้ว"),
                    Media::Mute => ("mute", "Sound on or off.", "เปิดหรือปิดเสียงให้แล้ว"),
                };
                Reply { action: format!("media:{action}"), ..Reply::text(w(th, en, thai)) }
            }
            Intent::Define { .. } => {
                Reply::text(w(th, "The dictionary isn't on the phone yet.", "พจนานุกรมยังไม่มีในมือถือ"))
            }
            Intent::Speak => {
                let say = self.s.last.clone();
                if say.is_empty() {
                    return Reply::text(w(th, "Nothing to read yet.", "ยังไม่มีอะไรให้อ่าน"));
                }
                Reply { action: "speak".into(), say, ..Default::default() }
            }
            Intent::Note { text } => {
                let mut n = Notes::parse(&self.read("notes.txt"));
                if !n.add(self.now, &text) {
                    return Reply::text(w(
                        th,
                        "Notes are full (100). Delete some old ones first.",
                        "โน้ตเต็มแล้ว (100 อัน) ลบอันเก่าก่อนนะ",
                    ));
                }
                self.write("notes.txt", &n.render());
                Reply::happy(w(th, "Noted. Type: my notes to see them.", "จดแล้ว พิมพ์ โน้ตของฉัน เพื่อดูได้"))
            }
            Intent::Remember { text } => self.remember(&text, true),
            Intent::Forget { text } => {
                let Some(mut m) = self.memory() else { return self.no_memory() };
                let n = m.note.forget(&text) + usize::from(m.fav.remove(&text));
                let _ = m.save();
                Reply::text(match (n > 0, th) {
                    (true, true) => format!("ลืม {text} แล้ว"),
                    (true, false) => format!("Forgot {text}."),
                    (false, true) => format!("ไม่มีเรื่อง {text} ในความจำ"),
                    (false, false) => format!("Nothing about {text} in memory."),
                })
            }
            Intent::Ask { text } => self.question(&text),
        }
    }

    /// A message that isn't a command: about the user, a list item done, a sum, else "not on the phone yet".
    fn question(&mut self, text: &str) -> Reply {
        let th = self.th;
        let low = text.to_lowercase();
        if SHOW_NOTES.iter().any(|w| low.trim().trim_end_matches('?') == *w) {
            return self.show_notes();
        }
        if let Some(q) = facts::question(text) {
            return self.about_me(q);
        }
        // "แพ้กุ้งนะ": kept, like the desktop does
        let heard = facts::hear(text);
        if heard.only && !heard.said.is_empty() {
            return self.remember(text, false);
        }
        if let Some(r) = self.tick_off(text) {
            return r;
        }
        if let Some(r) = self.tools(text) {
            return r;
        }
        if jaimi_core::intent::sounds_like_reminder(text) {
            return Reply::text(w(
                th,
                "I didn't catch when. Try: remind me to call mom at 6pm, tomorrow at 9am, or in 30 minutes.",
                "ยังไม่รู้ว่าให้เตือนตอนไหน ลองแบบนี้: เตือนโทรหาแม่ 6 โมงเย็น, พรุ่งนี้ 9 โมง หรือ อีก 30 นาที",
            ));
        }
        Reply {
            note: w(th, "No AI on the phone yet", "มือถือยังไม่มี AI"),
            ..Reply::text(w(
                th,
                "I can't answer that on the phone yet. Here I can do timers, reminders, lists, notes, sums, units, money, dates and your skills.",
                "ข้อนี้ไจ๋มิยังตอบบนมือถือไม่ได้ ที่ทำได้ตอนนี้คือ จับเวลา เตือน รายการ โน้ต คิดเลข แปลงหน่วย เงิน วันที่ และสกิลของคุณ",
            ))
        }
    }

    fn full(&self) -> Reply {
        Reply::text(w(
            self.th,
            "I keep 50 timers and reminders at most. Cancel some first.",
            "เก็บการจับเวลาและการเตือนได้สูงสุด 50 อัน ยกเลิกอันเก่าก่อนนะ",
        ))
    }

    fn no_memory(&self) -> Reply {
        Reply::text(w(self.th, "I couldn't open the memory folder.", "เปิดโฟลเดอร์ความจำไม่ได้"))
    }

    fn set_reminder(&mut self, what: String, when: When, repeat: Repeat) -> Reply {
        let n = self.now;
        let mut at = n.resolve(when);
        if let Repeat::Every { .. } = repeat {
            at = jaimi_core::schedule::daytime(at, n.offset);
        }
        let what = if what.is_empty() { w(self.th, "Time's up", "หมดเวลาแล้ว") } else { what };
        let mut s = self.schedule();
        let id = match repeat {
            Repeat::Once => s.add(at, false, &what),
            r => s.add_repeating(at, r, &what),
        };
        if id.is_none() {
            return self.full();
        }
        self.save_schedule(&s);
        let when = words::when(self.th, n, at, repeat);
        Reply::happy(if self.th {
            format!("จะเตือน \"{what}\" {when}")
        } else {
            format!("I'll remind you \"{what}\" {when}.")
        })
    }

    /// "เหลืออีกกี่นาที", "มีเตือนอะไรบ้าง": the timers and reminders coming up.
    fn time_left(&mut self) -> Reply {
        let (n, th) = (self.now, self.th);
        let rows: Vec<String> = self
            .schedule()
            .alarms
            .iter()
            .take(8)
            .map(|a| {
                if a.timer {
                    let (left, clock) = (duration(th, (a.at - n.unix).max(0) as u32), n.clock(a.at));
                    if th {
                        format!("จับเวลา {} เหลืออีก {left} ครบตอน {clock}", a.what)
                    } else {
                        format!("Timer {}: {left} left, ends at {clock}", a.what)
                    }
                } else {
                    format!("{}: {}", capital(&words::when(th, n, a.at, a.repeat)), a.what)
                }
            })
            .collect();
        if rows.is_empty() {
            return Reply::text(w(th, "No timers or reminders right now.", "ตอนนี้ไม่มีการจับเวลาหรือการเตือน"));
        }
        self.s.last = rows.join("\n");
        Reply { title: w(th, "Coming up", "ที่จะถึง"), ..Reply::text(rows.join("\n")) }
    }

    fn cancel(&mut self, c: Cancel) -> Reply {
        let th = self.th;
        let mut s = self.schedule();
        let mut gone = vec![];
        match &c {
            Cancel::All => {
                let n = s.alarms.len();
                if n == 0 {
                    return Reply::text(w(th, "No timers or reminders right now.", "ตอนนี้ไม่มีการจับเวลาหรือการเตือน"));
                }
                return Reply {
                    link: "cancel-all".into(),
                    link_label: w(th, "Cancel them all", "ยกเลิกทั้งหมด"),
                    ..Reply::text(if th {
                        format!("ยกเลิกการจับเวลาและการเตือนทั้ง {n} อันเลยไหม")
                    } else {
                        format!("Cancel all {n} timers and reminders?")
                    })
                };
            }
            Cancel::Timers => s.alarms.retain(|a| {
                if a.timer {
                    gone.push(a.what.clone());
                }
                !a.timer
            }),
            Cancel::Matching(word) => {
                let word = word.to_lowercase();
                s.alarms.retain(|a| {
                    let hit = !a.timer && a.what.to_lowercase().contains(&word);
                    if hit {
                        gone.push(a.what.clone());
                    }
                    !hit
                })
            }
        }
        if gone.is_empty() {
            return Reply::text(match (c, th) {
                (Cancel::Matching(x), true) => format!("ไม่เจอการเตือนเรื่อง {x}"),
                (Cancel::Matching(x), false) => format!("I couldn't find a reminder about {x}."),
                (_, _) => w(th, "No timer is running.", "ตอนนี้ไม่มีการจับเวลา"),
            });
        }
        self.save_schedule(&s);
        let gone = gone.join(", ");
        Reply::text(if th { format!("ยกเลิกแล้ว: {gone}") } else { format!("Cancelled: {gone}.") })
    }

    /// A link under an answer.
    fn link(&mut self, id: &str) -> Reply {
        let th = self.th;
        match id {
            "cancel-all" => {
                let mut s = self.schedule();
                s.alarms.clear();
                self.save_schedule(&s);
                Reply::text(w(th, "Cancelled them all.", "ยกเลิกทั้งหมดแล้ว"))
            }
            "skill-keep" => match self.s.offer.clone() {
                Some(recipe) => {
                    self.s.naming = Some(recipe);
                    Reply::text(w(
                        th,
                        "What should I call it? Type a short name, like work tax. Then type the name and the amount any time: work tax 5000",
                        "จะให้เรียกว่าอะไรดี พิมพ์ชื่อสั้น ๆ มาเลย เช่น ภาษีงาน แล้วต่อไปพิมพ์ชื่อตามด้วยยอดได้ทุกเมื่อ เช่น ภาษีงาน 5000",
                    ))
                }
                None => Reply::default(),
            },
            _ => Reply::default(),
        }
    }

    fn list_add(&mut self, list: List, items: &[String]) -> Reply {
        let th = self.th;
        let mut l = Lists::parse(&self.read("lists.txt"));
        let added: Vec<&str> = items.iter().filter(|i| l.add(list, i)).map(String::as_str).collect();
        let (name, count) = (list_name(th, list), l.items(list).len());
        if added.is_empty() {
            return Reply::text(if th {
                format!("มีอยู่ใน{name}แล้ว")
            } else {
                format!("Already on your {name}.")
            });
        }
        self.write("lists.txt", &l.render());
        let added = added.join(", ");
        Reply::happy(if th {
            format!("เพิ่มใน{name}แล้ว: {added} ตอนนี้มี {count} อย่าง")
        } else {
            format!("Added to your {name}: {added}. {count} on it now.")
        })
    }

    fn list_show(&mut self, list: List) -> Reply {
        let th = self.th;
        let items = Lists::parse(&self.read("lists.txt")).items(list).to_vec();
        if items.is_empty() {
            return Reply::text(match list {
                List::Shopping => w(
                    th,
                    "Your shopping list is empty. Try: add milk to my shopping list",
                    "รายการซื้อของยังว่างอยู่ ลองพิมพ์: เพิ่มนมในรายการซื้อของ",
                ),
                List::Todo => w(
                    th,
                    "Your to-do list is empty. Try: add call the bank to my to-do list",
                    "สิ่งที่ต้องทำยังว่างอยู่ ลองพิมพ์: เพิ่มโทรหาธนาคารในสิ่งที่ต้องทำ",
                ),
            });
        }
        let body = items.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n");
        self.s.last = body.clone();
        Reply {
            title: capital(&list_name(th, list)),
            note: w(th, "Done with one? Type: bought milk", "ซื้อแล้วพิมพ์บอกได้ เช่น ซื้อนมแล้ว"),
            ..Reply::text(body)
        }
    }

    /// "ซื้อนมแล้ว", "bought milk": off its list when it is there word for word.
    fn tick_off(&mut self, text: &str) -> Option<Reply> {
        let mut l = Lists::parse(&self.read("lists.txt"));
        for item in jaimi_core::intent::done_item(text) {
            for list in [List::Shopping, List::Todo] {
                let i = l.items(list).iter().position(|x| x.to_lowercase() == item.to_lowercase());
                if let Some(i) = i {
                    let x = l.remove_at(list, i).unwrap_or_default();
                    self.write("lists.txt", &l.render());
                    let name = list_name(self.th, list);
                    return Some(Reply::happy(if self.th {
                        format!("เอา {x} ออกจาก{name}แล้ว")
                    } else {
                        format!("Took {x} off your {name}.")
                    }));
                }
            }
        }
        None
    }

    fn show_notes(&mut self) -> Reply {
        let n = Notes::parse(&self.read("notes.txt"));
        if n.lines.is_empty() {
            return Reply::text(w(self.th, "Nothing yet. Try: note: buy eggs", "ยังไม่มี ลองพิมพ์: จดว่า ซื้อไข่"));
        }
        let body = n.lines.iter().rev().take(20).map(|l| format!("- {}", l.text)).collect::<Vec<_>>().join("\n");
        self.s.last = body.clone();
        Reply { title: w(self.th, "Notes", "โน้ต"), ..Reply::text(body) }
    }

    /// What the tools may use from memory.
    fn known(&self) -> jaimi_tools::Known {
        let Some(m) = self.memory() else { return jaimi_tools::Known::default() };
        let service = m.note.get(topic::SERVICE).and_then(|v| v.trim().trim_end_matches('%').trim().parse().ok());
        let wake = m.note.get(topic::WAKE).and_then(|v| {
            let (h, mi) = v.trim().split_once(':')?;
            Some((h.parse().ok()?, mi.parse().ok()?))
        });
        let avoid = [topic::ALLERGY, topic::AVOID]
            .iter()
            .flat_map(|t| m.note.all(t))
            .filter_map(facts::canonical)
            .map(str::to_string)
            .collect();
        jaimi_tools::Known { service, wake, avoid }
    }

    /// One of the everyday tools knows the answer, in the language of the question.
    fn tools(&mut self, text: &str) -> Option<Reply> {
        let numbers_only = !text.chars().any(char::is_alphabetic);
        let lang =
            if has_thai(text) || (numbers_only && self.th) { jaimi_tools::Lang::Th } else { jaimi_tools::Lang::En };
        let mut random = random_u64;
        let known = self.known();
        let mut ctx =
            jaimi_tools::Ctx { lang, now: self.now.unix, offset: self.now.offset, random: &mut random, known: &known };
        let a = jaimi_tools::run(text, &mut ctx)?;
        self.s.last = if a.body.is_empty() { a.title.clone() } else { format!("{}\n{}", a.title, a.body) };
        // the same sum can be kept as a skill
        let keep = a.recipe.as_deref().is_some_and(|r| {
            let ok = skill::parse(&format!("{}\nx\n{r}", skill::HEADER)).is_ok_and(|s| skill::verify(&s).is_ok());
            self.s.offer = ok.then(|| r.to_string());
            ok
        });
        let th = self.th;
        Some(Reply {
            title: a.title,
            body: a.body,
            copy: a.copy,
            swatch: a.swatch,
            note: if a.remembered {
                w(th, "With what you told me", "คิดจากที่คุณเคยบอกไว้")
            } else {
                String::new()
            },
            link: if keep { "skill-keep".into() } else { String::new() },
            link_label: if keep {
                w(th, "Keep as a skill", "เก็บไว้เป็นสกิล")
            } else {
                String::new()
            },
            ..Default::default()
        })
    }

    /// "จำไว้ว่า...", or a message that only tells something about the user ("แพ้กุ้งนะ").
    fn remember(&mut self, text: &str, told: bool) -> Reply {
        let th = self.th;
        let Some(mut m) = self.memory() else { return self.no_memory() };
        let heard = if told { facts::hear_told(text) } else { facts::hear(text) };
        let (mut kept, mut full) = (vec![], false);
        for s in &heard.said {
            if let Said::Fact { topic: t, value } = s {
                let value = value.replace('_', " ");
                match m.note.learn(t, &value, topic::is_list(t)) {
                    Ok(_) => kept.push(format!("{t} {value}")),
                    Err(NoteError::Full) => full = true,
                    Err(_) => {}
                }
            }
        }
        if kept.is_empty() && !full && told {
            match m.note.remember(text) {
                Ok(e) => kept.push(format!("{} {}", e.topic, e.value)),
                Err(NoteError::Full) => full = true,
                Err(_) => {
                    return Reply::text(w(
                        th,
                        "I'd rather not remember that: it has a phone number, an email or a link in it.",
                        "ขอไม่จำอันนี้นะ มีเบอร์โทร อีเมล หรือลิงก์อยู่",
                    ));
                }
            }
        }
        if full {
            return Reply::text(w(
                th,
                "Memory is full (32 things). Forget some old ones first.",
                "ความจำเต็มแล้ว (32 เรื่อง) ให้ลืมเรื่องเก่าก่อนนะ",
            ));
        }
        if kept.is_empty() || m.save().is_err() {
            return self.no_memory();
        }
        let kept = kept.join(", ");
        Reply::happy(if th { format!("จำแล้ว: {kept}") } else { format!("Got it: {kept}") })
    }

    /// "ฉันชื่ออะไร", "แพ้อะไร", "จำอะไรไว้บ้าง": from memory.
    fn about_me(&mut self, q: Question) -> Reply {
        let th = self.th;
        let Some(m) = self.memory() else { return self.no_memory() };
        let note = &m.note;
        let list = |t: &str| note.all(t).iter().map(|v| facts::food_name(v, th)).collect::<Vec<_>>().join(", ");
        let one = |t: &str| note.get(t).map(str::to_string);
        let found = match &q {
            Question::Name => one(topic::NAME),
            Question::Allergies => Some(list(topic::ALLERGY)),
            Question::Avoid => Some(
                [list(topic::AVOID), list(topic::ALLERGY)]
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            Question::Wake => one(topic::WAKE),
            Question::Job => one(topic::JOB),
            Question::Home => one(topic::HOME),
            Question::Birthday(None) => note.get(topic::BIRTHDAY).and_then(Day::parse).map(|d| d.text(th)),
            // everything, or the lines with the word in them
            Question::Everything | Question::Anniversary => Some(lines(note, "")),
            Question::About(x) | Question::Person(x) | Question::Birthday(Some(x)) => Some(lines(note, x)),
        };
        match found.filter(|x| !x.is_empty()) {
            Some(x) => {
                self.s.last = x.clone();
                Reply::text(x)
            }
            None => Reply::text(w(
                th,
                "You haven't told me yet. Just say it, like: remember I'm allergic to shrimp",
                "ยังไม่เคยบอกเลย พิมพ์บอกได้เลย เช่น จำไว้ว่าแพ้กุ้ง",
            )),
        }
    }

    // --- skills

    fn skills(&self) -> Vec<(PathBuf, Skill)> {
        let mut list: Vec<(PathBuf, Skill)> = std::fs::read_dir(self.dir.join("skills"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "txt"))
            .filter_map(|p| Some((p.clone(), skill::parse(&std::fs::read_to_string(&p).ok()?).ok()?)))
            .collect();
        list.sort_by(|a, b| a.1.name.cmp(&b.1.name));
        list
    }

    /// Everything about skills a message can be: a recipe pasted in, a name Jaimi asked for, making, listing,
    /// deleting or using one.
    fn skill_message(&mut self, text: &str) -> Option<Reply> {
        let th = self.th;
        if text.contains(skill::HEADER) {
            let from = text.find(skill::HEADER).unwrap_or(0);
            return Some(match skill::parse(&text[from..]) {
                Ok(s) => self.save_skill(s),
                Err(e) => Reply::text(if th {
                    format!("อ่านสกิลนี้ไม่ได้: {e}")
                } else {
                    format!("I couldn't read that skill: {e}")
                }),
            });
        }
        if let Some(recipe) = self.s.naming.take()
            && let Some(name) = skill_name(text)
        {
            return Some(match skill::parse(&format!("{}\n{name}\n{recipe}", skill::HEADER)) {
                Ok(s) => self.save_skill(s),
                Err(e) => Reply::text(if th {
                    format!("ใช้ชื่อนี้ไม่ได้ {e}")
                } else {
                    format!("That name doesn't work: {e}")
                }),
            });
        }
        let low = text.to_lowercase();
        if let Some(desc) = after_any(&low, text, MAKE) {
            return Some(self.make_skill(desc));
        }
        if LIST_SKILLS.iter().any(|x| low.trim() == *x) {
            let lines: Vec<String> =
                self.skills().iter().map(|(_, s)| format!("- {}: {}", s.name, skill::how_to(s))).collect();
            return Some(if lines.is_empty() {
                Reply::text(w(
                    th,
                    "No skills yet. Make one: make a skill: shipping = weight × 20 + 30",
                    "ยังไม่มีสกิล สร้างได้โดยพิมพ์ เช่น สร้างสกิล: ค่าส่ง = น้ำหนัก × 20 + 30",
                ))
            } else {
                Reply {
                    title: w(th, "Your skills:", "สกิลของคุณ:"), ..Reply::text(lines.join("\n"))
                }
            });
        }
        if let Some(name) = after_any(&low, text, DELETE_SKILL) {
            let n = name.trim().to_lowercase();
            let found = self.skills().into_iter().find(|(_, s)| s.name.to_lowercase() == n);
            return Some(match found {
                Some((path, s)) if std::fs::remove_file(&path).is_ok() => Reply::text(if th {
                    format!("ลบสกิล {} แล้ว", s.name)
                } else {
                    format!("Deleted the skill {}.", s.name)
                }),
                _ => Reply::text(w(th, "Which skill? Type: my skills", "สกิลไหน พิมพ์ สกิลของฉัน เพื่อดูชื่อ")),
            });
        }
        self.use_skill(text)
    }

    fn make_skill(&mut self, description: &str) -> Reply {
        let th = self.th;
        // written as formulas: no AI. In words needs the AI, which the phone doesn't have yet.
        match skill::quick(description) {
            Some(s) => match skill::verify(&s) {
                Ok(()) => self.save_skill(s),
                Err(e) => Reply::text(if th {
                    format!("ไม่ตรงกับตัวอย่างของคุณ: {e}")
                } else {
                    format!("That doesn't match your example: {e}")
                }),
            },
            None => Reply::text(w(
                th,
                "On the phone a skill is written as a formula for now: make a skill: shipping = weight × 20 + 30. Or ask a sum, then press Keep as a skill.",
                "บนมือถือตอนนี้สร้างสกิลจากสูตรได้ เช่น สร้างสกิล: ค่าส่ง = น้ำหนัก × 20 + 30 หรือถามโจทย์ที่มีตัวเลขแล้วกด เก็บไว้เป็นสกิล",
            )),
        }
    }

    fn save_skill(&mut self, s: Skill) -> Reply {
        let th = self.th;
        let dir = self.dir.join("skills");
        let _ = std::fs::create_dir_all(&dir);
        // the same name again replaces it
        let old = self.skills().into_iter().find(|(_, x)| x.name == s.name).map(|(p, _)| p);
        let path = old.unwrap_or_else(|| dir.join(format!("{}.txt", file_name(&s.name))));
        if !write_atomic(&path, &skill::render(&s)) {
            return Reply::text(w(th, "I couldn't save it.", "บันทึกไม่ได้"));
        }
        let call = skill::how_to(&s);
        Reply::happy(if th {
            format!("บันทึกแล้ว พิมพ์ {call} ได้ทุกเมื่อ ใช้ได้โดยไม่ต้องต่อเน็ต")
        } else {
            format!("Saved. Type {call} any time; it works offline.")
        })
    }

    /// A saved skill named in the message works it out; one named without its numbers says how to call it.
    fn use_skill(&mut self, text: &str) -> Option<Reply> {
        let thai = has_thai(text) || self.th;
        let s = self.skills().into_iter().map(|(_, s)| s).find(|s| skill::called(s, text))?;
        match skill::run(&s, text, thai) {
            Some(r) => {
                self.s.last = format!("{}\n{}", r.title, r.body);
                Some(Reply {
                    title: r.title,
                    body: r.body,
                    copy: r.copy,
                    note: if self.th {
                        format!("สกิลของคุณ: {}", s.name)
                    } else {
                        format!("Your skill: {}", s.name)
                    },
                    ..Default::default()
                })
            }
            // the name alone: how to use it. In a longer sentence it may mean something else.
            None if text.split_whitespace().count() <= 3 => {
                let call = skill::how_to(&s);
                Some(Reply::text(if self.th {
                    format!("{}: พิมพ์พร้อมตัวเลข เช่น {call}", s.name)
                } else {
                    format!("{}: type it with the numbers, like: {call}", s.name)
                }))
            }
            None => None,
        }
    }

    /// The alarm clock rang: what is due, with the words for its notification.
    fn due(&mut self) -> String {
        let th = self.th;
        let mut s = self.schedule();
        let rang = s.take_due(self.now.unix);
        if !rang.is_empty() {
            s.ring_again(&rang, self.now);
            self.save_schedule(&s);
        }
        let items = array(rang.iter().map(|a| {
            let (title, text) = if a.timer {
                (
                    w(th, "Time's up", "หมดเวลาแล้ว"),
                    if th { format!("จับเวลา {}", a.what) } else { format!("Timer, {}", a.what) },
                )
            } else {
                (a.what.clone(), w(th, "A reminder from Jaimi", "ไจ๋มิมาเตือน"))
            };
            Obj::new().num("id", i64::from(a.id)).str("title", &title).str("text", &text).bool("timer", a.timer).end()
        }));
        Obj::new().raw("rang", &items).num("next", s.next_at().unwrap_or(0)).end()
    }
}

/// Memory lines with `word` in them (all of them for ""), one a line.
fn lines(note: &jaimi_memory::Note, word: &str) -> String {
    let word = word.to_lowercase();
    note.entries
        .iter()
        .filter(|e| word.is_empty() || e.topic.to_lowercase().contains(&word) || e.value.to_lowercase().contains(&word))
        .map(|e| format!("- {} {}", e.topic.replace('_', " "), e.value))
        .collect::<Vec<_>>()
        .join("\n")
}

fn has_thai(s: &str) -> bool {
    s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))
}

/// 64 random bits from the system (passwords and UUIDs need good ones).
fn random_u64() -> u64 {
    use std::io::Read;
    let mut b = [0u8; 8];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_ok() {
        return u64::from_le_bytes(b);
    }
    // no /dev/urandom: the standard library's per-process random keys
    use std::hash::BuildHasher;
    std::collections::hash_map::RandomState::new().hash_one(std::time::SystemTime::now())
}

/// Write `text` through a temporary file, so a crash never leaves half a file.
fn write_atomic(path: &Path, text: &str) -> bool {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).is_ok()
}

/// The text after the first of `words` that starts the message (matched without case), without a ":" after it.
fn after_any<'a>(low: &str, text: &'a str, words: &[&str]) -> Option<&'a str> {
    let w = words.iter().find(|w| low.trim_start().starts_with(**w))?;
    // lower-casing keeps byte lengths for ASCII and Thai, which is all these words are
    let start = text.len() - text.trim_start().len() + w.len();
    let rest = text.get(start..)?;
    Some(rest.trim_start_matches([':', ' ', ',']).trim())
}

/// A short name for a skill, or `None` when the message is something else.
fn skill_name(text: &str) -> Option<String> {
    let t = text.trim().trim_matches(['"', '\'', '`', '.']).trim();
    let ok = !t.is_empty()
        && t.chars().count() <= NAME_MAX
        && t.split_whitespace().count() <= 4
        && !t.contains(['\n', '=', ':', '|', '[', '{'])
        && !t.chars().any(|c| c.is_ascii_digit() || ('๐'..='๙').contains(&c));
    ok.then(|| t.to_string())
}

/// A file name from a skill's name: Thai and letters kept, what file systems forbid left out.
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
mod tests;
