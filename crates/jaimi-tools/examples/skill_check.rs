//! Try a skill: `cargo run -p jaimi-tools --example skill_check -- [what to type] < recipe.txt`. The recipe is a full
//! one (starting `jaimi-skill 1`) or bare formulas, as typed after "make a skill:".
use jaimi_tools::skill;
use std::io::Read;

fn main() {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let parsed = if text.contains(skill::HEADER) {
        skill::parse(&text)
    } else {
        skill::quick(&text).ok_or_else(|| "not a formula skill (it would go to the AI)".to_string())
    };
    let s = match parsed.and_then(|s| skill::verify(&s).map(|_| s)) {
        Ok(s) => s,
        Err(e) => {
            println!("ERROR: {e}");
            return;
        }
    };
    let call = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    let call = if call.is_empty() { skill::how_to(&s) } else { call };
    println!("OK: {call}");
    match skill::run(&s, &call, true) {
        Some(r) => println!("{}\n\n{}", r.title, r.body),
        None => println!("(not enough numbers)"),
    }
}
