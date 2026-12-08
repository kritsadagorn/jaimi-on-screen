//! How long the everyday tools take to answer, for the README's performance table:
//!
//! ```text
//! cargo run --release -p jaimi-tools --example answer_speed
//! ```
//!
//! Each question is answered many times; the median is printed. The app answers on the same thread it reads the
//! box on, so this is the whole wait.

use jaimi_tools::{Ctx, Lang, run};
use std::time::Instant;

const QUESTIONS: &[&str] = &[
    "split 1,200 by 4 with 10% service",
    "20% off 1,590",
    "vat 10,700 included",
    "baht text 1,250.50",
    "time in Tokyo",
    "days until new year",
    "5 ft to cm",
    "sqrt 2 + 3^2",
    "loan 500,000 5% 5 years",
    "contrast #777 #fff",
    "uuid",
    "หาร 1,200 4 คน",
];

const RUNS: usize = 2_000;

fn main() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut all = vec![];
    for q in QUESTIONS {
        let lang = if q.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c)) { Lang::Th } else { Lang::En };
        let mut times = Vec::with_capacity(RUNS);
        let mut title = String::new();
        for _ in 0..RUNS {
            let mut ctx =
                Ctx { lang, now: 1_796_000_000, offset: 7 * 3600, random: &mut random, known: &Default::default() };
            let t = Instant::now();
            let a = run(q, &mut ctx);
            times.push(t.elapsed().as_secs_f64() * 1e6);
            if title.is_empty() {
                title = a.map_or_else(|| "(no answer)".into(), |a| a.title);
            }
        }
        times.sort_by(f64::total_cmp);
        let median = times[RUNS / 2];
        all.push(median);
        println!("{median:>8.1} µs  {q}  ->  {title}");
    }
    all.sort_by(f64::total_cmp);
    println!("slowest median {:.1} µs, typical {:.1} µs", all[all.len() - 1], all[all.len() / 2]);
}
