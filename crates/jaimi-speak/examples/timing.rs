//! How long Jaimi's own voices take: the English lexicon, the runtime, loading each voice, then the first sentence
//! made three times. For the README's performance table:
//!
//!     cargo run --release -p jaimi-speak --example timing -- <pack dir>
use std::time::Instant;
fn main() -> Result<(), String> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    let t = Instant::now();
    let lex = std::fs::read_to_string(dir.join("en/lexicon.txt")).unwrap();
    let e = jaimi_speak::english::English::from_lexicon(lex);
    println!("english lexicon {:?}", t.elapsed());
    let t = Instant::now();
    let ps =
        e.phonemes(&jaimi_speak::english::normalize("Hi, I'm Jaimi! Your appointment is at 10:30 tomorrow morning."));
    println!("g2p {:?} {ps}", t.elapsed());
    let t = Instant::now();
    let mut sp = jaimi_speak::Speaker::new(&dir)?;
    println!("runtime {:?}", t.elapsed());
    for lang in [jaimi_speak::Lang::English, jaimi_speak::Lang::Thai] {
        let text = if lang == jaimi_speak::Lang::Thai {
            "สวัสดีค่ะ ไจ๋มิเองนะ วันนี้มีนัดหาหมอตอนสิบโมงครึ่ง"
        } else {
            "Hi, I'm Jaimi! Your appointment is at ten thirty tomorrow morning."
        };
        let t = Instant::now();
        let c = sp.chunks(text, lang)?;
        println!("{lang:?} load {:?}", t.elapsed());
        for _ in 0..3 {
            let t = Instant::now();
            let w = sp.render(&c[0], &jaimi_speak::Style::default())?;
            println!("  {:.2} s in {:?}", w.len() as f32 / 24000.0, t.elapsed());
        }
    }
    Ok(())
}
