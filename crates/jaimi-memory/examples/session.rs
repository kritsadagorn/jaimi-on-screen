//! Play with the memory files: each line is one event, then the files are saved and printed.
//!
//!     cargo run -p jaimi-memory --example session -- /tmp/jaimi-memory
//!
//! Events:  seen <topic> | like <topic> | dislike <topic> | remember <topic> <value> | forget <word>
//!          lookup <word> | use <feature> | context | files | forget-all
use jaimi_memory::{Memory, Signal, Today};
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let dir =
        std::env::args().nth(1).unwrap_or_else(|| std::env::temp_dir().join("jaimi-memory").display().to_string());
    let today = now();
    let mut mem = Memory::open(&dir)?;
    if mem.maintain(today) {
        println!("ลืมเองประจำเดือนแล้ว");
    }
    println!("โฟลเดอร์ความจำ: {dir}");
    println!(
        "คำสั่ง: seen/like/dislike <เรื่อง>, remember <หัวข้อ> <ค่า>, forget <คำ>, lookup <คำ>, use <ฟีเจอร์>, context, files, forget-all"
    );
    let stdin = io::stdin();
    loop {
        print!("> ");
        io::stdout().flush()?;
        let mut line = String::new();
        if stdin.lock().read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        let (cmd, arg) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let signal = match cmd {
            "seen" => Some(Signal::Seen),
            "like" => Some(Signal::Like),
            "dislike" => Some(Signal::Dislike),
            _ => None,
        };
        let msg = if let Some(s) = signal {
            match mem.fav.observe(arg, s, today.date) {
                Ok(k) => format!("fav: {k} = {}", mem.fav.get(&k).map_or(0, |e| e.level)),
                Err(r) => format!("ไม่เก็บ ({r:?})"),
            }
        } else {
            match cmd {
                "remember" => match mem.note.remember(arg) {
                    Ok(e) => format!("note: {} {}", e.topic, e.value),
                    Err(e) => format!("ไม่เก็บ ({e:?})"),
                },
                "forget" => format!("ลบ {} บรรทัด", mem.note.forget(arg) + usize::from(mem.fav.remove(arg))),
                "lookup" => match mem.words.looked_up(arg, today.date) {
                    Ok(()) => "words: นับแล้ว".into(),
                    Err(r) => format!("ไม่เก็บ ({r:?})"),
                },
                "use" => {
                    mem.habit.used(arg, today.hour);
                    "habit: นับแล้ว".into()
                }
                "context" => format!("--- ส่งให้ AI ---\n{}\n---", mem.prompt_context()),
                "files" => files(&mem),
                "forget-all" => {
                    mem.forget_all()?;
                    "ลบความจำทั้งหมดแล้ว (เหลือ MASTER.md)".into()
                }
                _ => "ไม่รู้จักคำสั่งนี้".into(),
            }
        };
        mem.save()?;
        println!("  {msg}");
    }
    println!("{}", files(&mem));
    Ok(())
}

fn files(mem: &Memory) -> String {
    ["fav", "note", "habit", "words"]
        .iter()
        .map(|n| {
            format!(
                "--- {n}.txt ---\n{}",
                std::fs::read_to_string(mem.dir().join(format!("{n}.txt"))).unwrap_or_default().trim_end()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Local date and hour without a date crate: UTC plus the offset in JAIMI_UTC_OFFSET (hours, default +7).
fn now() -> Today {
    let off: i64 = std::env::var("JAIMI_UTC_OFFSET").ok().and_then(|v| v.parse().ok()).unwrap_or(7);
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
        + off * 3600;
    let date = jaimi_memory::Date::from_unix_days(secs.div_euclid(86_400)).expect("clock between 2000 and 2099");
    Today { date, hour: (secs.rem_euclid(86_400) / 3600) as u8 }
}
