//! The AI on this computer (`jaimi_llm::local`): getting it (a one-time download the user asks for), starting the
//! engine when a question needs it, and stopping it after a while without questions, or with Jaimi.

use super::*;
use jaimi_llm::local::{self, Launch, MODELS, Model, Place};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The engine stops after this long without a question; the next one starts it again (a few seconds).
const AI_IDLE: Duration = Duration::from_secs(10 * 60);

/// The engine, while it runs.
struct Running {
    child: Child,
    model: &'static str,
    base_url: String,
    key: String,
}

static SERVER: Mutex<Option<Running>> = Mutex::new(None);

#[derive(Default)]
pub(super) struct LocalAi {
    installing: Option<Arc<AtomicBool>>,
    percent: u32,
}

pub(super) fn place() -> Place {
    Place { root: os::local_data_dir().join("ai") }
}

/// The engine for `m`, running and ready: (base URL, key). Starts it when needed (blocks, on a worker thread).
pub(super) fn ensure_server(m: &'static Model) -> Result<(String, String), String> {
    let mut slot = SERVER.lock().map_err(|_| "the AI engine is stuck".to_string())?;
    if let Some(r) = slot.as_mut() {
        let alive = matches!(r.child.try_wait(), Ok(None));
        if alive && r.model == m.id {
            return Ok((r.base_url.clone(), r.key.clone()));
        }
    }
    if let Some(mut old) = slot.take() {
        let _ = old.child.kill();
        let _ = old.child.wait();
    }
    let p = place();
    let server = p.server().ok_or("the AI engine isn't on this computer")?;
    let launch = Launch::new();
    let mut cmd = launch.command(&server, &p.model_path(m));
    os::quiet_child(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("couldn't start the AI engine: {e}"))?;
    os::tie_to_app(&child);
    if let Err(e) = local::wait_ready(launch.port, &mut child, Duration::from_secs(180)) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    let r = Running { child, model: m.id, base_url: launch.base_url(), key: launch.key };
    let out = (r.base_url.clone(), r.key.clone());
    *slot = Some(r);
    Ok(out)
}

/// Is the engine running and ready (so the next answer starts right away)? Never waits: while the engine is being
/// started the lock is held, and that counts as not ready yet.
fn server_running() -> bool {
    SERVER.try_lock().ok().is_some_and(|mut s| s.as_mut().is_some_and(|r| matches!(r.child.try_wait(), Ok(None))))
}

/// Jaimi is closing: stop the engine without waiting for one that is still starting (on Windows the job object
/// ends that one as Jaimi exits).
pub(super) fn stop_server_now() {
    if let Ok(mut s) = SERVER.try_lock()
        && let Some(mut r) = s.take()
    {
        let _ = r.child.kill();
        let _ = r.child.wait();
    }
}

/// Stop the engine, if it runs. Gives its memory back.
pub(super) fn stop_server() {
    if let Ok(mut s) = SERVER.lock()
        && let Some(mut r) = s.take()
    {
        let _ = r.child.kill();
        let _ = r.child.wait();
    }
}

impl App {
    pub(super) fn local_model(&self) -> &'static Model {
        local::model(&self.cfg.borrow().ai.local_model)
    }

    pub(super) fn local_ready(&self) -> bool {
        place().ready(self.local_model())
    }

    /// Before the first answer from a stopped engine: a word about the wait.
    pub(super) fn local_waking(&self) -> bool {
        !server_running()
    }

    /// Start the engine while the user is still typing, so the answer doesn't also wait for the model to load.
    pub(super) fn warm_local_ai(&self) {
        if self.cfg.borrow().ai.provider != "local" || self.warming.get() || server_running() || !self.local_ready() {
            return;
        }
        self.warming.set(true);
        let m = self.local_model();
        std::thread::spawn(move || {
            let _ = ensure_server(m);
            let _ = slint::invoke_from_event_loop(|| {
                with_app(|a| {
                    a.warming.set(false);
                    a.local_ai_idle_later();
                })
            });
        });
    }

    /// Stop the engine after a while without questions.
    pub(super) fn local_ai_idle_later(&self) {
        self.ai_timer.start(TimerMode::SingleShot, AI_IDLE, || {
            std::thread::spawn(stop_server);
        });
    }

    /// The AI on this computer needs its download first: say so, with the button to get it.
    pub(super) fn offer_local_ai(&self) {
        if self.local_ai.borrow().installing.is_some() {
            self.reply(tr!(
                "The AI is still downloading ({}%). I'll say when it's ready.",
                self.local_ai.borrow().percent
            ));
            return;
        }
        let m = self.local_model();
        self.say(ChatLine {
            body: tr!(
                "To answer this on your computer, I need the AI once: {}, {}. After that it works offline and nothing you ask leaves this computer.",
                m.name,
                size_text(place().download_size(m))
            )
            .into(),
            link: "ai-download".into(),
            link_label: tr!("Download").into(),
            ..Default::default()
        });
    }

    pub(super) fn install_local_ai(&self) {
        if self.local_ai.borrow().installing.is_some() || self.local_ready() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut l = self.local_ai.borrow_mut();
            l.installing = Some(cancel.clone());
            l.percent = 0;
        }
        let m = self.local_model();
        self.reply(tr!("Downloading the AI ({}). I'll say when it's ready.", m.name));
        self.fill_local_ai();
        std::thread::spawn(move || {
            let mut last = 0;
            let r = place().install(
                m,
                &mut |done, total| {
                    let pct = (done * 100 / total.max(1)) as u32;
                    if pct != last {
                        last = pct;
                        let _ = slint::invoke_from_event_loop(move || with_app(|a| a.local_ai_progress(pct)));
                    }
                },
                &cancel,
            );
            let cancelled = cancel.load(Ordering::Relaxed);
            let _ = slint::invoke_from_event_loop(move || with_app(|a| a.local_ai_installed(r, cancelled)));
        });
    }

    fn local_ai_progress(&self, percent: u32) {
        self.local_ai.borrow_mut().percent = percent;
        self.fill_local_ai();
    }

    fn local_ai_installed(&self, r: Result<(), String>, cancelled: bool) {
        self.local_ai.borrow_mut().installing = None;
        self.fill_local_ai();
        self.fill_settings();
        match r {
            Ok(()) => {
                self.reply(tr!("The AI is ready. Ask me anything; it all stays on this computer."));
                self.player.borrow_mut().once("happy");
                if !self.flags.panel_open.get() {
                    self.show_bubble("", tr!("The AI is ready"), "", &[], BubbleFor::Info);
                }
            }
            Err(_) if cancelled => {}
            Err(e) => self.reply(tr!("The AI didn't finish downloading: {}", e)),
        }
    }

    /// The settings page's buttons: "download", "cancel", "remove".
    pub(super) fn local_ai_pack(&self, what: &str) {
        match what {
            "download" => self.install_local_ai(),
            "cancel" => {
                if let Some(c) = &self.local_ai.borrow().installing {
                    c.store(true, Ordering::Relaxed);
                }
            }
            "remove" => {
                let m = self.local_model();
                // stopping may wait for an engine that is starting: not on the window's thread
                std::thread::spawn(move || {
                    stop_server();
                    place().remove(m);
                    let _ = slint::invoke_from_event_loop(|| with_app(|a| a.fill_local_ai()));
                });
            }
            _ => {}
        }
    }

    pub(super) fn pick_local_model(&self, i: usize) {
        let Some(m) = MODELS.get(i) else { return };
        if self.local_ai.borrow().installing.is_some() {
            return;
        }
        self.cfg.borrow_mut().ai.local_model = m.id.into();
        self.save_cfg();
        self.fill_local_ai();
    }

    pub(super) fn fill_local_ai(&self) {
        let Some(p) = self.panel.get() else { return };
        let here = place();
        let names: Vec<SharedString> =
            MODELS.iter().map(|m| format!("{}, {}", m.name, size_text(m.file.size)).into()).collect();
        p.set_local_models(ModelRc::new(VecModel::from(names)));
        let m = self.local_model();
        p.set_local_model(MODELS.iter().position(|o| o.id == m.id).unwrap_or(0) as i32);
        let l = self.local_ai.borrow();
        let (state, text) = if l.installing.is_some() {
            (1, tr!("Downloading {}, {}%", m.name, l.percent))
        } else if here.ready(m) {
            (2, tr!("Ready. Answers are written on this computer; nothing you ask leaves it. Small AIs can get facts wrong, so check what matters.").to_string())
        } else {
            (0, tr!("Free, private and offline after a one-time download of {}.", size_text(here.download_size(m))))
        };
        p.set_local_state(state);
        p.set_local_status(format!("{} {text}", about(m)).into());
    }
}

/// What sets a model apart, in a few words.
pub(super) fn about(m: &Model) -> &'static str {
    match m.id {
        "typhoon2.5-4b" => tr!("Best at Thai."),
        "qwen3.5-2b" => tr!("Lighter and quicker."),
        _ => tr!("Lightest, for older computers."),
    }
}

/// 2.5 GB, 533 MB.
fn size_text(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{} MB", bytes.div_ceil(1_000_000))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_a_person_would_say_them() {
        assert_eq!(size_text(2_497_276_128), "2.5 GB");
        assert_eq!(size_text(532_517_120), "533 MB");
        assert_eq!(size_text(1_280_835_840), "1.3 GB");
    }
}
