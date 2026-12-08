//! Compare the Thai front end with the MakHam web demo's own output:
//!   cargo run -p jaimi-speak --example thai_ref -- dict.json reference.json
//! where reference.json is a list of {"text", "norm", "phonemes"} written by running the demo's JavaScript.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dict = std::fs::read_to_string(&a[0]).unwrap();
    let t = std::time::Instant::now();
    let thai = jaimi_speak::thai::Thai::from_lexicon(jaimi_speak::pack::thai_lexicon(&dict).unwrap());
    println!("loaded in {:?}", t.elapsed());
    let refs: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let (mut same, mut all) = (0, 0);
    for r in refs.as_array().unwrap() {
        let text = r["text"].as_str().unwrap();
        let norm = jaimi_speak::thai::normalize(text);
        let ps = thai.phonemes(&norm);
        all += 1;
        if norm == r["norm"].as_str().unwrap() && ps == r["phonemes"].as_str().unwrap() {
            same += 1;
        } else {
            println!("DIFF {text}\n  want {}\n  got  {norm}\n  want {}\n  got  {ps}", r["norm"], r["phonemes"]);
        }
    }
    println!("{same}/{all} the same");
}
