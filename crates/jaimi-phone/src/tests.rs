use super::*;

/// 2026-12-08 09:00 in Bangkok.
const NOW: i64 = 1_796_695_200;

/// A fresh folder for one test.
fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("jaimi-phone-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn call(dir: &Path, cmd: &str, at: i64, text: &str) -> String {
    handle(&format!("{cmd}\n{}\n{at}\n25200\nth\n{text}", dir.display()))
}

#[test]
fn a_timer_rings_and_is_gone() {
    let d = folder("timer");
    let r = call(&d, "ask", NOW, "ตั้งเวลา 5 นาที");
    assert!(r.contains(r#""body":"จับเวลา 5 นาที ครบตอน 09:05""#), "{r}");
    assert!(r.contains(&format!(r#""next":{}"#, NOW + 300)) && r.contains(r#""happy":true"#), "{r}");
    assert_eq!(call(&d, "next", NOW, ""), format!(r#"{{"next":{}}}"#, NOW + 300));
    // not yet
    assert_eq!(call(&d, "due", NOW + 299, ""), format!(r#"{{"rang":[],"next":{}}}"#, NOW + 300));
    let r = call(&d, "due", NOW + 300, "");
    assert!(r.contains(r#""title":"หมดเวลาแล้ว","text":"จับเวลา 5 นาที","timer":true"#), "{r}");
    assert!(r.ends_with(r#""next":0}"#), "{r}");
}

#[test]
fn a_reminder_waits_for_its_time_and_comes_back() {
    let d = folder("remind");
    let r = call(&d, "ask", NOW, "เตือนกินยา");
    assert!(r.contains("ให้เตือนกินยาตอนไหนดี"), "{r}");
    let r = call(&d, "ask", NOW, "2 ทุ่ม");
    assert!(r.contains(r#"จะเตือน \"กินยา\" ตอน 20:00"#), "{r}");
    let r = call(&d, "ask", NOW, "เตือนรดน้ำต้นไม้ทุกวัน 7 โมงเช้า");
    assert!(r.contains("ทุกวันตอน 07:00"), "{r}");
    let r = call(&d, "ask", NOW, "มีเตือนอะไรบ้าง");
    assert!(r.contains(r#""title":"ที่จะถึง""#) && r.contains("ตอน 20:00: กินยา"), "{r}");
    // the daily one rings and is set for the next morning
    let morning = NOW + 22 * 3600;
    let r = call(&d, "due", morning, "");
    assert!(r.contains(r#""title":"กินยา""#) && r.contains(r#""title":"รดน้ำต้นไม้""#), "{r}");
    assert!(r.ends_with(&format!(r#""next":{}}}"#, morning + 86_400)), "{r}");
}

#[test]
fn lists_fill_and_empty() {
    let d = folder("lists");
    let r = call(&d, "ask", NOW, "เพิ่มนมกับไข่ในรายการซื้อของ");
    assert!(r.contains("เพิ่มในรายการซื้อของแล้ว: นม, ไข่ ตอนนี้มี 2 อย่าง"), "{r}");
    let r = call(&d, "ask", NOW, "ซื้อนมแล้ว");
    assert!(r.contains("เอา นม ออกจากรายการซื้อของแล้ว"), "{r}");
    let r = call(&d, "ask", NOW, "ต้องซื้ออะไรบ้าง");
    assert!(r.contains(r#""body":"- ไข่""#), "{r}");
}

#[test]
fn a_tax_answer_comes_as_cards_and_can_be_kept() {
    let d = folder("skill");
    let r = call(&d, "ask", NOW, "vat 5000 หัก 3%");
    assert!(r.contains(r#""title":"5,200.00""#), "{r}");
    assert!(r.contains(r#"["ยอดสุทธิ","5,200.00",true]"#) && r.contains(r#""main":true"#), "{r}");
    assert!(r.contains(r#""link":"skill-keep","linkLabel":"เก็บไว้เป็นสกิล""#), "{r}");
    let r = call(&d, "link", NOW, "skill-keep");
    assert!(r.contains("จะให้เรียกว่าอะไรดี"), "{r}");
    let r = call(&d, "ask", NOW, "ภาษีงาน");
    assert!(r.contains("บันทึกแล้ว"), "{r}");
    let r = call(&d, "ask", NOW, "ภาษีงาน 10000");
    assert!(r.contains("สกิลของคุณ: ภาษีงาน"), "{r}");
    let r = call(&d, "ask", NOW, "สกิลของฉัน");
    assert!(r.contains("- ภาษีงาน: "), "{r}");
    // a formula is a skill at once
    let r = call(&d, "ask", NOW, "สร้างสกิล: ค่าส่ง = น้ำหนัก × 20 + 30");
    assert!(r.contains("บันทึกแล้ว"), "{r}");
    let r = call(&d, "ask", NOW, "ค่าส่ง 3");
    assert!(r.contains("90"), "{r}");
}

#[test]
fn memory_is_kept_and_asked() {
    let d = folder("memory");
    let r = call(&d, "ask", NOW, "จำไว้ว่าแพ้กุ้ง");
    assert!(r.contains("จำแล้ว"), "{r}");
    let r = call(&d, "ask", NOW, "ฉันแพ้อะไร");
    assert!(r.contains("กุ้ง"), "{r}");
    let r = call(&d, "ask", NOW, "ลืมกุ้ง");
    assert!(r.contains("ลืม กุ้ง แล้ว"), "{r}");
}

#[test]
fn the_rest_is_said_plainly() {
    let d = folder("rest");
    assert_eq!(call(&d, "fix", NOW, "l;ylfu"), r#"{"text":"สวัสดี"}"#);
    let r = call(&d, "ask", NOW, "เพลงถัดไป");
    assert!(r.contains(r#""action":"media:next""#), "{r}");
    let r = call(&d, "ask", NOW, "ใครชนะบอลเมื่อคืน");
    assert!(r.contains("ยังตอบบนมือถือไม่ได้"), "{r}");
    let r = call(&d, "ask", NOW, "จดว่า ซื้อไข่");
    assert!(r.contains("จดแล้ว"), "{r}");
    let r = call(&d, "ask", NOW, "โน้ตของฉัน");
    assert!(r.contains("- ซื้อไข่"), "{r}");
    assert!(handle("ask\n\n0\n0\nth\nhi").contains("error"));
}
