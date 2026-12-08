//! Type a command the way you'd say it to Jaimi and see what the local parser makes of it.
//!
//!     cargo run -p jaimi-core --example try
//!     cargo run -p jaimi-core --example try -- "เตือนกินยาตอนสองทุ่ม"
use jaimi_core::{Intent, Repeat, When, parse};
use std::io::{self, BufRead, Write};

fn show(line: &str) {
    let out = match parse(line) {
        Intent::Timer { secs } => format!("ตั้งเวลา {}", dur(secs)),
        Intent::Remind { what, when, repeat } => format!(
            "เตือน \"{what}\" {}{}",
            match when {
                Some(When::In { secs }) => format!("ในอีก {}", dur(secs)),
                Some(When::At { hour, minute }) => format!("ตอน {hour:02}:{minute:02} น."),
                Some(When::On { day, hour, minute }) => format!("{day:?} ตอน {hour:02}:{minute:02} น."),
                None => "(ไม่ได้บอกเวลา จะถามกลับ)".into(),
            },
            if repeat == Repeat::Once { String::new() } else { format!(" ซ้ำ {repeat:?}") }
        ),
        Intent::TimeLeft => "บอกว่าเหลือเวลาเท่าไหร่ / มีเตือนอะไรบ้าง".into(),
        Intent::Cancel(c) => format!("ยกเลิก {c:?}"),
        Intent::ListAdd { list, items } => format!("เพิ่มใน {list:?}: {items:?}"),
        Intent::ListShow { list } => format!("เปิดรายการ {list:?}"),
        Intent::ListRemove { list, item } => format!("เอา {item} ออกจาก {list:?}"),
        Intent::Media(m) => format!("ปุ่มสื่อ {m:?}"),
        Intent::Define { word } => format!("ค้นพจนานุกรม: {word}"),
        Intent::Speak => "อ่านข้อความที่เลือกให้ฟัง".into(),
        Intent::Note { text } => format!("จดโน้ต: {text}"),
        Intent::Remember { text } => format!("จำไว้ใน note.txt: {text}"),
        Intent::Forget { text } => format!("ลืมเรื่อง: {text}"),
        Intent::Ask { text } => format!("ส่งให้ AI: {text}"),
    };
    println!("  -> {out}");
}

fn dur(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    [(h, "ชั่วโมง"), (m, "นาที"), (s, "วินาที")]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, u)| format!("{n} {u}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        return show(&args.join(" "));
    }
    println!("พิมพ์คำสั่งแล้วกด Enter (บรรทัดว่างหรือ Ctrl+D เพื่อออก)");
    let stdin = io::stdin();
    loop {
        print!("> ");
        io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
        show(line.trim());
    }
}
