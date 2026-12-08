//! Rewrite a pack's English lexicon from misaki's lists and CMUdict (after changing how it's built):
//!   cargo run -p jaimi-speak --example relex -- us_gold.json us_silver.json cmu_misaki_us.json <pack dir>/en/lexicon.txt
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let read = |p: &str| std::fs::read_to_string(p).unwrap();
    let text = jaimi_speak::pack::english_lexicon(&read(&a[0]), &read(&a[1]), &read(&a[2])).unwrap();
    std::fs::write(&a[3], text).unwrap();
}
