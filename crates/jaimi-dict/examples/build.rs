//! Build a dictionary pack from a Thai -> English TSV (thai, romanization, pos, english, level, usage), e.g. the
//! output of tools/dictpack/volubilis.py. The English -> Thai side is made by splitting each English gloss on `;`.
//!
//!     cargo run --release -p jaimi-dict --example build -- volubilis.tsv volubilis.jdict
//!     cargo run --release -p jaimi-dict --example build -- --try volubilis.jdict serendipity แมว
use jaimi_dict::{Builder, Dict, Lang, normalize_en};
use std::collections::{HashMap, HashSet};

/// Most senses kept for one English word (common verbs map to hundreds of Thai words).
const EN_SENSES: usize = 12;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--try") {
        let d = Dict::open(&args[1])?;
        for w in &args[2..] {
            match d.lookup(w)? {
                Some(l) => {
                    println!("{} ({:?})", l.word, l.lang);
                    for h in l.hits {
                        println!("  {} {}  [{}]", h.pos, h.text, h.extra);
                    }
                }
                None => println!("{w}: not found"),
            }
        }
        return Ok(());
    }
    let [tsv, out] = &args[..] else {
        return Err("usage: build <in.tsv> <out.jdict> | build --try <pack> <word>...".into());
    };
    let text = std::fs::read_to_string(tsv)?;
    let rows: Vec<[&str; 6]> = text
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 4).then(|| std::array::from_fn(|i| f.get(i).copied().unwrap_or("")))
        })
        .collect();

    let mut b = Builder::default();
    // per English word: (sort key, [pos, thai, gloss]); the sort key puts common Thai words first, then senses
    // where this English word is the first meaning listed
    type Sense<'a> = ((u8, bool, usize), [&'a str; 3]);
    let mut en: HashMap<String, Vec<Sense>> = HashMap::new();
    let mut seen = HashSet::new();
    for (n, [thai, rom, pos, eng, level, usage]) in rows.iter().enumerate() {
        let gloss = if usage.is_empty() { eng.to_string() } else { format!("{eng} {usage}") };
        b.add(Lang::Th, thai, &[pos, &gloss, rom]);
        for (i, part) in eng.split(';').enumerate() {
            let key = normalize_en(&strip_notes(part));
            if key.is_empty() || key.len() > 40 || key.split(' ').count() > 4 || !seen.insert((key.clone(), *thai)) {
                continue;
            }
            en.entry(key).or_default().push(((rank(level), i > 0, n), [pos, thai, eng]));
        }
    }
    let (th_n, en_n) = (rows.len(), en.len());
    for (key, senses) in &mut en {
        senses.sort_by_key(|(k, _)| *k);
        for (_, s) in senses.iter().take(EN_SENSES) {
            b.add(Lang::En, key, s);
        }
    }
    b.write(out)?;
    let size = std::fs::metadata(out)?.len();
    println!("{th_n} Thai senses, {en_n} English words -> {out} ({:.1} MB)", size as f64 / 1e6);
    Ok(())
}

/// Common words first: VOLUBILIS levels A0 < A1 < A2 < S < M < I < U < X.
fn rank(level: &str) -> u8 {
    match level.split_whitespace().next().unwrap_or("") {
        "A0" => 0,
        "A1" => 1,
        "A2" => 2,
        "S" => 3,
        "M" => 4,
        "I" => 5,
        "U" | "" => 6,
        _ => 7,
    }
}

/// Drop "(Am.)", "[final particle]" and similar notes from a gloss.
fn strip_notes(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1i32).max(0),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}
