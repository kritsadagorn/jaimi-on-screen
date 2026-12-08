//! How long opening a pack and looking words up take, for the README's performance table:
//!
//! ```text
//! cargo run --release -p jaimi-dict --example lookup_speed -- volubilis.jdict
//! ```
//!
//! Every word sits in a different compressed block, so each lookup reads and inflates one, as a new word in the
//! app does.

use jaimi_dict::Dict;
use std::time::Instant;

const WORDS: &[&str] =
    &["procrastinate", "serendipity", "book", "running", "weather", "แมว", "ผัดวันประกันพรุ่ง", "สวัสดี", "กาแฟ", "ความสุข"];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: lookup_speed <pack.jdict>")?;
    let t = Instant::now();
    let dict = Dict::open(&path)?;
    println!("opened in {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
    let mut times = vec![];
    for w in WORDS {
        let t = Instant::now();
        let hit = dict.lookup(w)?;
        let us = t.elapsed().as_secs_f64() * 1e6;
        times.push(us);
        let first = hit.as_ref().and_then(|l| l.hits.first()).map_or("(not found)", |h| h.text.as_str());
        println!("{us:>8.1} µs  {w}  ->  {first}");
    }
    times.sort_by(f64::total_cmp);
    println!("slowest {:.1} µs, typical {:.1} µs", times[times.len() - 1], times[times.len() / 2]);
    Ok(())
}
