//! Does dropping voices and exiting go cleanly? drop_test <pack dir> <th|en> <exit|return>
fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let lang = if a[1] == "th" { jaimi_speak::Lang::Thai } else { jaimi_speak::Lang::English };
    let mut sp = jaimi_speak::Speaker::new(std::path::Path::new(&a[0]))?;
    let c = sp.chunks("hello สวัสดี", lang)?;
    sp.render(&c[0], &jaimi_speak::Style::default())?;
    eprintln!("rendered");
    drop(sp);
    eprintln!("dropped");
    let mut sp = jaimi_speak::Speaker::new(std::path::Path::new(&a[0]))?;
    let c = sp.chunks("hello สวัสดี", lang)?;
    sp.render(&c[0], &jaimi_speak::Style::default())?;
    eprintln!("again");
    if a[2] == "exit" {
        std::process::exit(0);
    }
    Ok(())
}
