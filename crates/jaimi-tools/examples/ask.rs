//! Try the everyday tools from a terminal, without the app:
//!
//! ```text
//! cargo run -p jaimi-tools --example ask -- "split 1,200 by 4"
//! cargo run -p jaimi-tools --example ask -- --th "หาร 1,200 4 คน"
//! cargo run -p jaimi-tools --example ask              (one question per line; empty line to stop)
//! ```
//!
//! The clock and the time zone are the computer's; Bangkok (UTC+7) when the zone can't be read.

use jaimi_tools::{Ctx, Lang, run};
use std::io::BufRead;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let th = args.iter().any(|a| a == "--th");
    args.retain(|a| a != "--th");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    // a simple generator is fine here (the app uses the operating system's)
    let mut state = now as u64 | 1;
    let mut random = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut answer = |q: &str| {
        let lang = if th || q.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c)) { Lang::Th } else { Lang::En };
        let mut ctx = Ctx { lang, now, offset: 7 * 3600, random: &mut random, known: &Default::default() };
        match run(q, &mut ctx) {
            Some(a) => {
                println!("{}", a.title);
                if !a.body.is_empty() {
                    println!("{}", a.body);
                }
                if !a.copy.is_empty() && a.copy != a.title {
                    println!("[copy] {}", a.copy);
                }
            }
            None => println!("(no tool answers this; the app would ask the AI)"),
        }
    };
    if !args.is_empty() {
        answer(&args.join(" "));
        return;
    }
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            break;
        }
        answer(&line);
        println!();
    }
}
