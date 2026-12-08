//! Jaimi's memory: four tiny text files in a folder the user can open, read and delete, run by the rules in
//! `MASTER.md` (shipped into the same folder). Raw conversation text never reaches this crate's disk writes:
//! a session hands over at most a few keywords when it ends.
//!
//! ```no_run
//! use jaimi_memory::{Memory, Today, Signal};
//! let today = Today::new(2026, 12, 4, 21).unwrap();
//! let mut mem = Memory::open("memory").unwrap();
//! mem.maintain(today);
//! mem.end_session(today, &[("หนังสือ", Signal::Seen)]);
//! mem.save().unwrap();
//! println!("{}", mem.prompt_context());
//! ```

pub mod date;
pub mod files;
pub mod keyword;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub use date::{Date, Month};
pub use files::{Fav, Habit, Lang, Note, NoteError, Signal, Slot, Words};
pub use keyword::{Origin, Refusal};

/// The master-doc as shipped. Written into the memory folder when it isn't there; the copy on disk wins after
/// that, so a user can edit the prompt part.
pub const MASTER: &str = include_str!("../../../assets/memory/MASTER.md");

/// At most this many keywords from one session go into fav.txt.
pub const KEYWORDS_PER_SESSION: usize = 3;

/// The local date and hour, from the caller's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Today {
    pub date: Date,
    pub hour: u8,
}

impl Today {
    pub fn new(year: u16, month: u8, day: u8, hour: u8) -> Option<Self> {
        (hour < 24).then_some(())?;
        Some(Today { date: Date::new(year, month, day)?, hour })
    }
}

pub struct Memory {
    dir: PathBuf,
    pub fav: Fav,
    pub note: Note,
    pub habit: Habit,
    pub words: Words,
    /// The month "forget on its own" last ran.
    maintained: Option<Month>,
}

const FILES: [&str; 4] = ["fav", "note", "habit", "words"];

impl Memory {
    /// Open (or create) the memory folder. Missing or broken files read as empty.
    pub fn open(dir: impl AsRef<Path>) -> io::Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        let master = dir.join("MASTER.md");
        match fs::read_to_string(&master) {
            Err(_) => write_atomic(&master, MASTER)?,
            Ok(old) => {
                if let Some(new) = updated_prompt(&old) {
                    write_atomic(&master, &new)?;
                }
            }
        }
        let read = |name: &str| fs::read_to_string(dir.join(format!("{name}.txt"))).unwrap_or_default();
        let (fav, note, habit, words) = (read("fav"), read("note"), read("habit"), read("words"));
        let maintained = [("fav", &fav), ("note", &note), ("habit", &habit), ("words", &words)]
            .iter()
            .filter_map(|(n, t)| files::header(t, n))
            .max();
        Ok(Memory {
            fav: Fav::parse(&fav),
            note: Note::parse(&note),
            habit: Habit::parse(&habit),
            words: Words::parse(&words),
            maintained,
            dir,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Run "forget on its own" if a new month has started since it last ran. Returns whether it ran.
    pub fn maintain(&mut self, today: Today) -> bool {
        let now = today.date.month();
        let months = match self.maintained {
            None => {
                self.maintained = Some(now);
                return false;
            }
            Some(m) => m.months_until(now),
        };
        if months <= 0 {
            return false;
        }
        let months = months as u32;
        self.fav.fade(now, months);
        self.habit.fade(months);
        self.words.fade(now);
        self.maintained = Some(now);
        true
    }

    /// A session ended: fold its keywords (from the AI compressor or the local one) into fav.txt. Only the first
    /// few accepted ones count; refused ones are dropped silently.
    pub fn end_session(&mut self, today: Today, keywords: &[(&str, Signal)]) -> Vec<String> {
        keywords
            .iter()
            .filter_map(|(k, s)| self.fav.observe(k, *s, today.date).ok())
            .take(KEYWORDS_PER_SESSION)
            .collect()
    }

    /// The text sent to the AI with each question: the prompt part of MASTER.md, then fav and note. Empty when
    /// there is nothing to send.
    pub fn prompt_context(&self) -> String {
        if self.fav.entries.is_empty() && self.note.entries.is_empty() {
            return String::new();
        }
        let master = fs::read_to_string(self.dir.join("MASTER.md")).unwrap_or_else(|_| MASTER.to_string());
        let intro = prompt_part(&master).or_else(|| prompt_part(MASTER)).unwrap_or_default();
        let m = self.maintained.unwrap_or(Month { year: 2000, month: 1 });
        let strip = |s: String| s.lines().skip(1).collect::<Vec<_>>().join("\n");
        let mut out = intro.trim().to_string();
        for (name, body) in [("fav", strip(self.fav.render(m))), ("note", strip(self.note.render(m)))] {
            if !body.is_empty() {
                out.push_str(&format!("\n\n{name}:\n{body}"));
            }
        }
        out
    }

    /// Write every file (temp file + rename, so a power cut never leaves half a file).
    pub fn save(&self) -> io::Result<()> {
        let m = self.maintained.unwrap_or(Month { year: 2000, month: 1 });
        write_atomic(&self.dir.join("fav.txt"), &self.fav.render(m))?;
        write_atomic(&self.dir.join("note.txt"), &self.note.render(m))?;
        write_atomic(&self.dir.join("habit.txt"), &self.habit.render(m))?;
        write_atomic(&self.dir.join("words.txt"), &self.words.render(m))?;
        Ok(())
    }

    /// "ลืมทั้งหมด": delete every memory file, keep MASTER.md.
    pub fn forget_all(&mut self) -> io::Result<()> {
        for name in FILES {
            match fs::remove_file(self.dir.join(format!("{name}.txt"))) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        (self.fav, self.note, self.habit, self.words) = Default::default();
        Ok(())
    }
}

/// Earlier versions asked the AI to call a "remember" tool it never had, so it said it would remember things it
/// didn't. A copy of MASTER.md with that part as shipped gets the new part; one the user changed is left alone.
/// Jaimi's Thai name was written เจมี่ before; it is ไจ๋มิ (the user's own words around it stay).
fn updated_prompt(old: &str) -> Option<String> {
    let part = prompt_part(old)?;
    if part.contains("ให้เรียกเครื่องมือ remember") {
        let new = prompt_part(MASTER)?;
        return Some(old.replacen(part, new, 1));
    }
    old.contains("เจมี่").then(|| old.replace("เจมี่", "ไจ๋มิ"))
}

fn prompt_part(master: &str) -> Option<&str> {
    let a = master.find("<!-- prompt:start -->")? + "<!-- prompt:start -->".len();
    let b = master[a..].find("<!-- prompt:end -->")? + a;
    Some(&master[a..b])
}

fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jaimi-memory-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    /// A MASTER.md from an earlier version gets the new prompt part; the rest of it, and a user's own prompt, stay.
    #[test]
    fn old_prompt_is_updated() {
        let dir = tmp_dir("old-prompt");
        fs::create_dir_all(&dir).unwrap();
        let old = "# my notes\n<!-- prompt:start -->\nx\nถ้าผู้ใช้บอกชอบหรือไม่ชอบอะไรชัด ๆ ให้เรียกเครื่องมือ remember\n<!-- prompt:end -->\nkept\n";
        fs::write(dir.join("MASTER.md"), old).unwrap();
        Memory::open(&dir).unwrap();
        let now = fs::read_to_string(dir.join("MASTER.md")).unwrap();
        assert!(now.starts_with("# my notes\n") && now.ends_with("kept\n"));
        assert_eq!(prompt_part(&now), prompt_part(MASTER));
        let own = "<!-- prompt:start -->\nmy own words\n<!-- prompt:end -->\n";
        fs::write(dir.join("MASTER.md"), own).unwrap();
        Memory::open(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("MASTER.md")).unwrap(), own);
        // the old Thai name, in the user's own words too
        fs::write(dir.join("MASTER.md"), "<!-- prompt:start -->\nเจมี่ตอบสั้น ๆ\n<!-- prompt:end -->\n").unwrap();
        Memory::open(&dir).unwrap();
        assert!(fs::read_to_string(dir.join("MASTER.md")).unwrap().contains("ไจ๋มิตอบสั้น ๆ"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn session_to_disk_and_back() {
        let dir = tmp_dir("roundtrip");
        let today = Today::new(2026, 12, 4, 21).unwrap();
        let mut mem = Memory::open(&dir).unwrap();
        assert!(dir.join("MASTER.md").exists());
        assert_eq!(mem.prompt_context(), "", "nothing remembered, nothing sent");

        mem.maintain(today);
        let kept = mem.end_session(
            today,
            &[
                ("หนังสือ", Signal::Seen),
                ("me@x.com", Signal::Like),
                ("กาแฟ", Signal::Like),
                ("ชา", Signal::Seen),
                ("ขนม", Signal::Seen),
            ],
        );
        assert_eq!(kept, ["หนังสือ", "กาแฟ", "ชา"]);
        mem.note.remember("แพ้ กุ้ง").unwrap();
        mem.habit.used("dict", today.hour);
        mem.words.looked_up("serendipity", today.date).unwrap();
        mem.save().unwrap();

        assert_eq!(
            fs::read_to_string(dir.join("fav.txt")).unwrap(),
            "# fav v1 2612\nหนังสือ + 261204\nกาแฟ ++ 261204\nชา + 261204\n"
        );
        let again = Memory::open(&dir).unwrap();
        assert_eq!(again.fav, mem.fav);
        assert_eq!(again.note, mem.note);
        let ctx = again.prompt_context();
        assert!(ctx.starts_with("ความจำของผู้ใช้"), "{ctx}");
        assert!(ctx.ends_with("fav:\nหนังสือ + 261204\nกาแฟ ++ 261204\nชา + 261204\n\nnote:\nแพ้ กุ้ง"), "{ctx}");
        assert!(!ctx.contains("dict") && !ctx.contains("serendipity"), "habit and words never leave the machine");

        let mut again = again;
        again.forget_all().unwrap();
        assert!(!dir.join("fav.txt").exists() && dir.join("MASTER.md").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn maintains_once_a_month() {
        let dir = tmp_dir("maintain");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("fav.txt"), "# fav v1 2611\nเก่า ++ 260701\n").unwrap();
        let mut mem = Memory::open(&dir).unwrap();
        let today = Today::new(2026, 12, 4, 9).unwrap();
        assert!(mem.maintain(today));
        assert!(!mem.maintain(today), "already ran this month");
        assert_eq!(mem.fav.get("เก่า").unwrap().level, 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn shipped_example_files_parse() {
        let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/memory/example");
        let mem = Memory::open(&ex).unwrap();
        assert_eq!(mem.fav.entries.len(), 4);
        assert_eq!(mem.note.entries.len(), 3);
        assert_eq!(mem.habit.entries.len(), 3);
        assert_eq!(mem.words.entries.len(), 2);
        assert_eq!(mem.maintained, Month::new(2026, 12));
    }
}
