//! Try the recognizer on WAV files (mono 16 kHz):
//!
//!   cargo run --release -p jaimi-voice --example transcribe -- <model dir> clip.wav [more.wav ...]
//!   cargo run --release -p jaimi-voice --example transcribe -- --export model.nemo <model dir>
//!
//!   cargo run --release -p jaimi-voice --example transcribe -- --install <dir>
//!   cargo run --release -p jaimi-voice --example transcribe -- --listen clip.wav
//!
//! `--export` writes `<model dir>/model.safetensors` from a `.nemo`; the three JSON files must be there already.
//! `--install` downloads and prepares the Thai pack as the app does. `--listen` plays a clip, with a second of quiet
//! before and after, through the pause detection the microphone uses (`ROOM=-55` adds room noise, `GAIN=10` makes
//! the clip louder, both in dB).

use std::path::Path;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--export") {
        let t = Instant::now();
        let n = jaimi_voice::export_weights(Path::new(&args[1]), &Path::new(&args[2]).join("model.safetensors"))
            .expect("export");
        println!("{n} tensors in {:.1} s", t.elapsed().as_secs_f32());
        return;
    }
    if args.first().map(String::as_str) == Some("--install") {
        let pack = &jaimi_voice::THAI;
        let mut last = 0;
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let t = Instant::now();
        pack.install(
            Path::new(&args[1]),
            &mut |done, total| {
                let pct = done * 100 / total;
                if pct >= last + 10 {
                    last = pct;
                    println!("{pct}%");
                }
            },
            &cancel,
        )
        .expect("install");
        println!("installed in {:.1} s: {}", t.elapsed().as_secs_f32(), pack.installed(Path::new(&args[1])));
        return;
    }
    if args.first().map(String::as_str) == Some("--listen") {
        // like a real microphone: ROOM=-55 adds room noise (dB) throughout, GAIN=10 makes the clip louder (dB), and
        // the first 0.2 s are digital silence, as many microphones give right after they open
        let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        let (room, gain) = (env("ROOM", -200.0), 10f32.powf(env("GAIN", 0.0) / 20.0));
        let clip = typhoon_asr::read_wav_16k(Path::new(&args[1])).expect("wav");
        let quiet = vec![0.0f32; 16_000];
        let mut all: Vec<f32> = quiet.iter().chain(&clip).chain(&quiet).chain(&quiet).copied().collect();
        let mut seed = 1u32;
        let amp = 10f32.powf(room / 20.0) * 3.46;
        for (i, x) in all.iter_mut().enumerate() {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = ((seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * amp;
            *x = if i < 3_200 { 0.0 } else { (*x * gain + noise).clamp(-1.0, 1.0) };
        }
        let mut l = jaimi_voice::Listen::new();
        let mut last = jaimi_voice::Heard::Waiting;
        for (i, chunk) in all.chunks(1600).enumerate() {
            let h = l.push(chunk);
            if h != last {
                println!("{:.1} s: {h:?}", i as f32 * 0.1);
                last = h;
            }
        }
        println!(
            "clip {:.1} s (speech from 1.0 to {:.1} s), kept {:?} s",
            clip.len() as f32 / 16e3,
            1.0 + clip.len() as f32 / 16e3,
            l.speech(all.len()).map(|r| (r.start as f32 / 16e3, r.end as f32 / 16e3))
        );
        if let (Ok(dir), Some(r)) = (std::env::var("MODEL"), l.speech(all.len())) {
            let rec = jaimi_voice::Recognizer::load(Path::new(&dir)).expect("load");
            println!("kept part says: {}", rec.transcribe(&all[r]).expect("transcribe"));
        }
        return;
    }
    let threads = std::env::var("THREADS").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    println!("threads: {}", jaimi_voice::set_threads(threads));
    let t = Instant::now();
    let r = jaimi_voice::Recognizer::load(Path::new(&args[0])).expect("load");
    println!("loaded in {:.2} s", t.elapsed().as_secs_f32());
    for f in &args[1..] {
        let samples = typhoon_asr::read_wav_16k(Path::new(f)).expect("wav");
        let t = Instant::now();
        let text = r.transcribe(&samples).expect("transcribe");
        let secs = samples.len() as f32 / 16_000.0;
        println!("{:.1} s of audio in {:.0} ms: {text}", secs, t.elapsed().as_secs_f32() * 1000.0);
    }
}
