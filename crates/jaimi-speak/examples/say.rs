//! Speak with Jaimi's own voices into a WAV file:
//!   cargo run --release -p jaimi-speak --example say -- <pack dir> <th|en> "text" out.wav [voice] [pitch] [speed]
//!   cargo run --release -p jaimi-speak --example say -- --install <pack dir>
use std::time::Instant;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "--install" {
        let dir = std::path::Path::new(&a[1]);
        let t = Instant::now();
        let mut last = 0;
        jaimi_speak::pack::install(
            dir,
            &mut |done, total| {
                let p = done * 10 / total;
                if p != last {
                    last = p;
                    eprintln!("{}%", p * 10);
                }
            },
            &std::sync::atomic::AtomicBool::new(false),
        )?;
        println!("installed in {:?}: {}", t.elapsed(), jaimi_speak::pack::installed(dir));
        return Ok(());
    }
    let dir = std::path::Path::new(&a[0]);
    let lang = if a[1] == "th" { jaimi_speak::Lang::Thai } else { jaimi_speak::Lang::English };
    let style = jaimi_speak::Style {
        english_voice: a.get(4).cloned().unwrap_or_else(|| "serena".into()),
        pitch: a.get(5).and_then(|p| p.parse().ok()).unwrap_or(1.0),
        speed: a.get(6).and_then(|p| p.parse().ok()).unwrap_or(1.0),
    };
    let t = Instant::now();
    let mut sp = jaimi_speak::Speaker::new(dir)?;
    let chunks = sp.chunks(&a[2], lang)?;
    println!("front end in {:?}", t.elapsed());
    let mut all = vec![];
    for c in &chunks {
        let t = Instant::now();
        let w = sp.render(c, &style)?;
        println!("{:>5.2} s in {:>4} ms  {}", w.len() as f32 / 24000.0, t.elapsed().as_millis(), c.phonemes);
        all.extend(w);
    }
    std::fs::write(&a[3], jaimi_speak::audio::wav(&all, jaimi_speak::audio::RATE)).map_err(|e| e.to_string())?;
    Ok(())
}
