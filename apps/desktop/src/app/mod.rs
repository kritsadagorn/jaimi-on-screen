//! The app: Jaimi on the screen (the stage: the sprite and its dial), the bubble, the panel, and what they do.
//!
//! `App` holds the state; each file below adds the methods for one part:
//!
//! | file        | what                                                                      |
//! |-------------|---------------------------------------------------------------------------|
//! | `stage.rs`  | Jaimi's window: placing, dragging, tucking into an edge, popping out       |
//! | `player.rs` | the pixel animation (states, colors, turning for an edge)                 |
//! | `intro.rs`  | hello on start: the dissolve, the burst, the chime, the first-run bubble   |
//! | `dial.rs`   | the ring of buttons around Jaimi                                          |
//! | `bubble.rs` | short messages beside Jaimi                                               |
//! | `panel.rs`  | the speech-bubble panel and its pages                                     |
//! | `chat.rs`   | what the user types: commands, tools, or a question for the AI; Up/Down    |
//! | `known.rs`  | what the user tells Jaimi about themselves: noticing, answering, using it |
//! | `words.rs`  | the dictionary                                                            |
//! | `speech.rs` | reading aloud                                                             |
//! | `voice.rs`  | voice typing: the microphone, speech to text, the voice pack              |
//! | `alarms.rs` | timers, reminders and notes                                               |
//! | `ai.rs`     | the user's own AI, and the keywords memory keeps                          |
//! | `events.rs` | the tray menu, hotkeys and other OS events                                |
//! | `look.rs`   | colors, light and dark, frosted glass                                     |
//!
//! Text the user sees goes through `tr!("English")` (see src/i18n.rs).

mod ai;
mod alarms;
mod bubble;
mod chat;
mod dial;
mod events;
mod intro;
mod known;
mod local_ai;
mod look;
pub(crate) mod music;
pub(crate) mod own_voice;
mod panel;
mod player;
mod skills;
mod speech;
mod stage;
mod voice;
mod words;

// for `jaimi --snap` (src/snap.rs), which draws the same things without running the app
pub(crate) use bubble::Act;
pub(crate) use chat::answer_parts;
pub(crate) use dial::dial_rows;
pub(crate) use intro::dither;
pub(crate) use stage::set_seen;
pub(crate) fn intro_steps() -> u8 {
    intro::STEPS
}

use player::Player;

use crate::config::{Config, Dirs, write_atomic};
use crate::frost;
use crate::geo::{self, DialGeom, Ease, Edge, Metrics};
use crate::i18n::{self, Lang};
use crate::icons;
use crate::os::{self, Hotkey, Kind, MenuItem, OsEvent, Rect};
use crate::recall::Recall;
use crate::sound;
use crate::sprite::{self, Atlas};
use crate::tr;
use crate::{
    AlarmRow, AnswerPart, AnswerRow, Bubble, ChatLine, DialItem, NoteRow, Panel, SkillRow, Stage, ThemeDot, Zen,
};
use jaimi_core::{Alarm, Cancel, Intent, List, Lists, Media, Notes, Now, Repeat, Schedule, When};
use jaimi_dict::Dict;
use jaimi_llm::{Answer, Provider, Settings, Turn};
use jaimi_memory::{Memory, NoteError, Signal, Today};
use slint::{
    Color, ComponentHandle, Image, Model, ModelRc, PhysicalPosition, Rgba8Pixel, SharedPixelBuffer, SharedString,
    Timer, TimerMode, VecModel,
};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Pixels the pointer travels while pressed before a press becomes a drag.
const DRAG_SLOP: f32 = 4.0;
/// Let go of Jaimi this close to a screen edge and it tucks itself in.
const SNAP: i32 = 28;
/// The pointer rests on Jaimi this long before the dial opens.
const HOVER_DWELL: Duration = Duration::from_millis(140);
/// Out and left alone this long, Jaimi goes back into the edge.
const IDLE_TUCK: Duration = Duration::from_secs(6);
/// The pointer has been away from the dial this long: it closes.
const DIAL_LEAVE: Duration = Duration::from_millis(320);
/// The panel's chat closes its session (and memory gets its few keywords) after this long closed.
const SESSION_IDLE: Duration = Duration::from_secs(5 * 60);
const HISTORY_TURNS: usize = 20;
/// The dial's buttons (by feature name, as habit.txt counts them), before habits reorder them.
pub(crate) const DEFAULT_DIAL: [&str; 12] =
    ["ask", "voice", "dict", "tts", "fix", "timer", "tools", "note", "skills", "memory", "settings", "tuck"];
/// The frame rates offered in settings.
const FPS_CHOICES: [u32; 4] = [24, 30, 60, 120];

thread_local! {
    static APP: RefCell<Weak<App>> = const { RefCell::new(Weak::new()) };
}

/// Run on the app from a callback that only has `'static + Send` data (worker threads, delayed OS events).
fn with_app(f: impl FnOnce(&App)) {
    if let Some(app) = APP.with(|a| a.borrow().upgrade()) {
        f(&app);
    }
}

fn center(r: Rect) -> (i32, i32) {
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

fn now() -> Now {
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    Now { unix, offset: os::local_offset() }
}

fn today(n: Now) -> Today {
    let (y, m, d, h, _) = n.local();
    Today::new(y as u16, m, d, h).unwrap_or_else(|| Today::new(2026, 1, 1, 0).unwrap())
}

fn duration_text(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    let mut parts = vec![];
    if h > 0 {
        parts.push(tr!("{} hr", h));
    }
    if m > 0 {
        parts.push(tr!("{} min", m));
    }
    if s > 0 || parts.is_empty() {
        parts.push(tr!("{} sec", s));
    }
    parts.join(" ")
}

fn hex(c: &str) -> Color {
    let [r, g, b] = sprite::rgb(c).unwrap_or([200, 200, 200]);
    Color::from_rgb_u8(r, g, b)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color::from_rgb_u8(m(a.red(), b.red()), m(a.green(), b.green()), m(a.blue(), b.blue()))
}

fn line(body: impl Into<SharedString>) -> ChatLine {
    ChatLine { body: body.into(), ..Default::default() }
}

fn rgba_image(px: &[u8], n: u32) -> Image {
    rgba_image_wh(px, n, n)
}

fn rgba_image_wh(px: &[u8], w: u32, h: u32) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(px, w, h))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// out on the screen; `pos` is the sprite's top-left
    Float { pos: (i32, i32) },
    /// tucked into an edge at depth `u` (see `stage`)
    Dock { edge: Edge, at: i32, u: f32 },
}

struct Drag {
    cursor: Option<(i32, i32)>,
    start: (i32, i32),
    moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Move {
    Depth { from: f32, to: f32 },
    Glide { from: (i32, i32), to: (i32, i32) },
}

/// What happens when a move ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Then {
    Nothing,
    /// popped out of the edge: float there
    Out,
    /// reached the edge: go in
    TuckIn {
        edge: Edge,
        at: i32,
        u0: f32,
    },
}

struct Tween {
    start: Instant,
    dur: Duration,
    ease: Ease,
    mv: Move,
    then: Then,
}

struct Geo {
    m: Metrics,
    wa: Rect,
    mode: Mode,
    hover: bool,
    dial: Option<DialGeom>,
    drag: Option<Drag>,
    /// the last press was a drag (so its click doesn't count)
    dragged: bool,
    /// the window and the sprite's top-left, on screen
    win: Rect,
    sprite: (i32, i32),
    tween: Option<Tween>,
    /// the music arc outside the dial's, on screen (all of it, the song's name too)
    card: Option<Rect>,
}

enum BubbleFor {
    Info,
    /// the first-run hello, which offers to open with Windows
    Welcome,
    Alarm(Vec<Alarm>),
    Word {
        word: String,
        speak: String,
        title: String,
        body: String,
    },
    NotFound(String),
    NoVoice,
    Answer,
}

#[derive(Default)]
struct Flags {
    /// the start-up dissolve is drawing the sprite: the animation must not draw over it
    appearing: Cell<bool>,
    thinking: Cell<bool>,
    speaking: Cell<u64>,
    busy: Cell<bool>,
    dial_open: Cell<bool>,
    bubble_open: Cell<bool>,
    panel_open: Cell<bool>,
    confirm_forget: Cell<bool>,
    /// the microphone is open (voice typing)
    listening: Cell<bool>,
    /// what was said is being written down
    transcribing: Cell<bool>,
}

pub struct App {
    me: Weak<App>,
    dirs: Dirs,
    cfg: RefCell<Config>,
    stage: Stage,
    dial_items: Rc<VecModel<DialItem>>,
    bubble: OnceCell<Bubble>,
    panel: OnceCell<Panel>,
    player: RefCell<Player>,
    geo: RefCell<Geo>,
    memory: RefCell<Option<Memory>>,
    schedule: RefCell<Schedule>,
    notes: RefCell<Notes>,
    lists: RefCell<Lists>,
    /// What some app is playing now (None: nothing, or not watching).
    music: RefCell<Option<os::NowPlaying>>,
    /// The user's own calculators, and one waiting to be saved.
    skills: RefCell<skills::Skills>,
    /// A reminder waiting for its time ("เตือนกินยา", then "ตอนไหนดี", then "2 ทุ่ม"): what, how often.
    pending: RefCell<Option<(String, Repeat)>>,
    dict: OnceCell<Option<Dict>>,
    chat: Rc<VecModel<ChatLine>>,
    history: RefCell<Vec<Turn>>,
    /// What the user typed this session, in RAM only, for the keyword summary when it ends.
    asked: RefCell<Vec<String>>,
    /// What the user sent, for Up and Down in the chat box (RAM only, forgotten with the conversation).
    recall: RefCell<Recall>,
    voice: RefCell<voice::Voice>,
    local_ai: RefCell<local_ai::LocalAi>,
    own_voice: RefCell<own_voice::OwnVoice>,
    /// why Jaimi's own voice failed since the app started; empty while it works
    own_voice_error: RefCell<String>,
    /// The engine is being started ahead of a question.
    warming: Cell<bool>,
    /// The chat line an answer is being written into, while it streams in.
    answer_row: Cell<Option<usize>>,
    /// the voice ids behind the settings' voice lists (Thai, English), in their order after "Automatic"
    voice_ids: RefCell<(Vec<String>, Vec<String>)>,
    last_answer: RefCell<String>,
    /// What the last few messages taught Jaimi, for their "Don't remember" buttons.
    pickings: RefCell<known::Pickings>,
    hotkeys: RefCell<Vec<(Hotkey, bool)>>,
    bubble_for: RefCell<BubbleFor>,
    flags: Flags,
    speech_id: Cell<u64>,
    dial_seen: Cell<Instant>,
    /// how far the wheel has turned the dial (slots), and the part of a notch not used yet
    dial_scroll: Cell<i32>,
    dial_wheel: Cell<f32>,
    /// slots still to turn: a flick sends many notches at once, the dial turns one slot at a time
    dial_pending: Cell<i32>,
    dial_step_timer: Timer,
    /// the same for the music ring's volume
    volume_wheel: Cell<f32>,
    volume_timer: Timer,
    anim: Timer,
    anim_ms: Cell<u64>,
    mover: Timer,
    dwell: Timer,
    idle: Timer,
    alarm_timer: Timer,
    bubble_timer: Timer,
    dial_timer: Timer,
    flash_timer: Timer,
    shrink_timer: Timer,
    session_timer: Timer,
    voice_timer: Timer,
    ai_timer: Timer,
    busy_timer: Timer,
}

impl App {
    /// `autostart`: Windows started Jaimi at sign-in.
    pub fn new(autostart: bool) -> Result<Rc<App>, Box<dyn std::error::Error>> {
        Self::open(Dirs::new(os::data_dir()), autostart)
    }

    /// The app on the files in `dirs` (tests use a folder of their own).
    pub(crate) fn open(dirs: Dirs, autostart: bool) -> Result<Rc<App>, Box<dyn std::error::Error>> {
        let cfg = Config::load(&dirs.config());
        os::next_window(Kind::Stage);
        let stage = Stage::new()?;
        // translations take effect once the first window exists
        i18n::set(Lang::from_code(&cfg.language));
        icons::install!(stage);
        let player = Player::new(Atlas::load()?, &cfg.theme);
        let schedule = Schedule::parse(&std::fs::read_to_string(dirs.reminders()).unwrap_or_default());
        let notes = Notes::parse(&std::fs::read_to_string(dirs.notes()).unwrap_or_default());
        let lists = Lists::parse(&std::fs::read_to_string(dirs.lists()).unwrap_or_default());
        let memory = Memory::open(dirs.memory()).ok();
        // fixed rows: the dial's buttons keep their place in the window and animate from Jaimi each time it opens
        let dial_items = Rc::new(VecModel::from(vec![DialItem::default(); DEFAULT_DIAL.len()]));
        stage.set_items(ModelRc::from(dial_items.clone()));
        let app = Rc::new_cyclic(|me| App {
            me: me.clone(),
            dirs,
            cfg: RefCell::new(cfg),
            stage,
            dial_items,
            bubble: OnceCell::new(),
            panel: OnceCell::new(),
            player: RefCell::new(player),
            geo: RefCell::new(Geo {
                m: Metrics::for_scale(1.0),
                wa: Rect::default(),
                mode: Mode::Float { pos: (0, 0) },
                hover: false,
                dial: None,
                drag: None,
                dragged: false,
                win: Rect::default(),
                sprite: (0, 0),
                tween: None,
                card: None,
            }),
            memory: RefCell::new(memory),
            schedule: RefCell::new(schedule),
            notes: RefCell::new(notes),
            lists: RefCell::new(lists),
            music: RefCell::new(None),
            skills: RefCell::default(),
            pending: RefCell::default(),
            dict: OnceCell::new(),
            chat: Rc::new(VecModel::default()),
            history: RefCell::new(vec![]),
            asked: RefCell::new(vec![]),
            recall: RefCell::new(Recall::default()),
            voice: RefCell::new(voice::Voice::default()),
            local_ai: RefCell::default(),
            own_voice: RefCell::default(),
            own_voice_error: RefCell::default(),
            warming: Cell::new(false),
            answer_row: Cell::new(None),
            voice_ids: RefCell::default(),
            last_answer: RefCell::new(String::new()),
            pickings: RefCell::default(),
            hotkeys: RefCell::new(vec![]),
            bubble_for: RefCell::new(BubbleFor::Info),
            flags: Flags::default(),
            speech_id: Cell::new(0),
            dial_seen: Cell::new(Instant::now()),
            dial_scroll: Cell::new(0),
            dial_wheel: Cell::new(0.0),
            dial_pending: Cell::new(0),
            dial_step_timer: Timer::default(),
            volume_wheel: Cell::new(0.0),
            volume_timer: Timer::default(),
            anim: Timer::default(),
            anim_ms: Cell::new(0),
            mover: Timer::default(),
            dwell: Timer::default(),
            idle: Timer::default(),
            alarm_timer: Timer::default(),
            bubble_timer: Timer::default(),
            dial_timer: Timer::default(),
            flash_timer: Timer::default(),
            shrink_timer: Timer::default(),
            session_timer: Timer::default(),
            voice_timer: Timer::default(),
            ai_timer: Timer::default(),
            busy_timer: Timer::default(),
        });
        APP.with(|a| *a.borrow_mut() = Rc::downgrade(&app));
        app.start(autostart);
        Ok(app)
    }

    pub(super) fn weak(&self) -> Weak<App> {
        self.me.clone()
    }

    pub(super) fn start(&self, autostart: bool) {
        let n = now();
        self.with_memory(|m| m.maintain(today(n)));
        self.place_from_config();
        self.wire_stage();
        os::on_event(|ev| with_app(|a| a.on_os_event(ev)));
        *self.hotkeys.borrow_mut() = os::start_services("Jaimi");
        self.paint_windows();
        os::set_frame_rate(self.cfg.borrow().fps);
        self.watch_music();
        self.load_skills();
        self.refresh_state();
        self.check_alarms();
        if self.cfg.borrow().hidden {
            self.repaint_sprite();
            self.idle_restart();
        } else {
            // at sign-in the desktop is still busy appearing: say hello a little later
            self.intro(if autostart { Duration::from_millis(2500) } else { Duration::from_millis(120) });
        }
        let w = self.weak();
        self.busy_timer.start(TimerMode::Repeated, Duration::from_secs(15), move || {
            if let Some(a) = w.upgrade() {
                a.check_busy();
            }
        });
    }

    pub fn shutdown(&self) {
        self.save_cfg();
        self.with_memory(|m| m.maintain(today(now())));
        self.save_schedule();
        own_voice::stop();
        local_ai::stop_server_now();
        os::shutdown();
    }

    pub(super) fn quit(&self) {
        let _ = slint::quit_event_loop();
    }

    pub(super) fn save_cfg(&self) {
        self.cfg.borrow().save(&self.dirs.config());
    }

    /// Run on memory (if the folder could be opened) and save it.
    pub(super) fn with_memory<R>(&self, f: impl FnOnce(&mut Memory) -> R) -> Option<R> {
        let mut m = self.memory.borrow_mut();
        let m = m.as_mut()?;
        let r = f(m);
        let _ = m.save();
        Some(r)
    }

    pub(super) fn learn(&self, feature: &str) {
        if self.cfg.borrow().learn {
            let h = today(now()).hour;
            self.with_memory(|m| m.habit.used(feature, h));
        }
    }
}

/// The dictionary's credit, shown under every entry (its license asks for it).
fn dict_credit() -> &'static str {
    tr!("VOLUBILIS by Belisan (CC BY-SA 4.0)")
}

/// How the AI boils a session down to keywords (the rules in assets/memory/MASTER.md).
const KEYWORD_RULES: &str = "You turn what the user was interested in into keywords, following Jaimi's memory rules:\n\
- a keyword is at most 3 words, joined with _, in the language the user wrote in (lower case for English)\n\
- seen = only asked or talked about it, like = clearly said they like it, dislike = clearly said they don't\n\
- never names of people, addresses, phone numbers, emails, links, long numbers, health, religion, politics or \
sexuality\n\
- answer with the keyword lines only, no explanation";

/// Without AI: English words the user used at least twice (Thai would need a word segmenter).
fn local_keywords(lines: &[String]) -> Vec<(String, String)> {
    const STOP: &[&str] = &[
        "what", "that", "this", "with", "from", "have", "about", "your", "there", "which", "would", "could", "should",
        "please", "does", "mean", "word", "when", "where", "they", "them", "will", "just", "like", "into",
    ];
    let mut counts: Vec<(String, usize)> = vec![];
    for w in lines.iter().flat_map(|l| l.split(|c: char| !c.is_ascii_alphabetic())) {
        let w = w.to_ascii_lowercase();
        if w.len() < 4 || STOP.contains(&w.as_str()) {
            continue;
        }
        match counts.iter_mut().find(|(k, _)| *k == w) {
            Some((_, n)) => *n += 1,
            None => counts.push((w, 1)),
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    counts.into_iter().filter(|(_, n)| *n >= 2).take(3).map(|(w, _)| (w, "seen".into())).collect()
}

fn theme_name(t: &str) -> &'static str {
    match t {
        "pink" => tr!("Pink"),
        "mint" => tr!("Mint"),
        "sky" => tr!("Sky"),
        "lemon" => tr!("Lemon"),
        "lilac" => tr!("Lilac"),
        "stone" => tr!("Stone"),
        _ => tr!("Other"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(duration_text(300), "5 min");
        assert_eq!(duration_text(5400), "1 hr 30 min");
        assert_eq!(duration_text(45), "45 sec");
    }

    #[test]
    fn local_keyword_fallback() {
        let lines = vec!["recommend a novel".to_string(), "another novel please".into(), "what is rust".into()];
        assert_eq!(local_keywords(&lines), vec![("novel".to_string(), "seen".to_string())]);
    }
}
