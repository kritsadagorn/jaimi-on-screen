#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Jaimi: a small assistant that lives on the edge of the screen.
//!
//! `jaimi`              start (or, when one is running already, bring it out)
//! `jaimi --autostart`  how Windows starts it at sign-in: the same, a little later and quieter
//! `jaimi --snap DIR`   draw every window into PNG files (development, see src/snap.rs)

mod app;
mod config;
mod frost;
mod geo;
mod i18n;
mod icons;
mod os;
mod recall;
mod snap;
mod sound;
mod sprite;

slint::include_modules!();

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--snap") {
        let dir = args.get(i + 1).cloned().unwrap_or_else(|| "snap".into());
        if let Err(e) = snap::run(std::path::Path::new(&dir)) {
            eprintln!("snap: {e}");
            std::process::exit(1);
        }
        return;
    }
    let autostart = args.iter().any(|a| a == "--autostart");
    if !os::single_instance() {
        return; // the running Jaimi shows itself
    }
    if let Err(e) = os::init() {
        os::fatal(&tr!("Jaimi couldn't start: {}", e));
        return;
    }
    let app = match app::App::new(autostart) {
        Ok(a) => a,
        Err(e) => {
            os::fatal(&tr!("Jaimi couldn't start: {}", e));
            return;
        }
    };
    let _ = slint::run_event_loop_until_quit();
    app.shutdown();
}
