//! Try the AI on this computer the way Jaimi runs it: start the engine, ask, print the answer as it streams in.
//!
//!     cargo run --release -p jaimi-llm --example local_chat -- <llama-server> <model.gguf> "question" ["question" ...]

use jaimi_llm::local::{Launch, wait_ready};
use jaimi_llm::{Provider, Settings, Turn, ask_streaming};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [server, model, questions @ ..] = args.as_slice() else {
        eprintln!("usage: local_chat <llama-server> <model.gguf> \"question\" [...]");
        std::process::exit(2);
    };
    let launch = Launch::new();
    let start = Instant::now();
    let mut child = launch.command(Path::new(server), Path::new(model)).spawn().expect("start the engine");
    if let Err(e) = wait_ready(launch.port, &mut child, Duration::from_secs(180)) {
        eprintln!("{e}");
        let _ = child.kill();
        std::process::exit(1);
    }
    println!("ready in {:.1} s (port {}, {} threads)", start.elapsed().as_secs_f32(), launch.port, launch.threads);
    let s = Settings {
        provider: Provider::OpenAi,
        key: launch.key.clone(),
        model: "jaimi".into(),
        base_url: launch.base_url(),
        local: true,
    };
    let mut wrong = s.clone();
    wrong.key = "not-the-key".into();
    match jaimi_llm::ask(&wrong, "", &[], "hi") {
        Err(e) => println!("a wrong key is turned away: {e}"),
        Ok(_) => println!("A WRONG KEY WAS ACCEPTED"),
    }
    let mut history: Vec<Turn> = vec![];
    for q in questions {
        let t = Instant::now();
        let mut first = None;
        println!("\nQ: {q}");
        let r =
            ask_streaming(&s, "Reply briefly, in the user's language. Plain text, no emoji.", &history, q, &mut |p| {
                first.get_or_insert(t.elapsed());
                print!("{p}");
                let _ = std::io::stdout().flush();
            });
        match r {
            Ok(a) => {
                println!(
                    "\n[first word {:.1} s, all {:.1} s, {} tokens in, {} out]\nshown: {}",
                    first.unwrap_or_default().as_secs_f32(),
                    t.elapsed().as_secs_f32(),
                    a.input_tokens,
                    a.output_tokens,
                    a.text
                );
                history.push(a.turn);
            }
            Err(e) => println!("\nerror: {e}"),
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}
