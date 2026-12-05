# How Jaimi is built

A map for contributors: what each part does, how they talk, and why some things are done the way they are.
[`CONTRIBUTING.md`](../CONTRIBUTING.md) has the step-by-step guides; [`PLAN.md`](PLAN.md) (Thai) has the product
plan.

## The pieces

```text
                 apps/desktop  (the app: Windows today; winit on Linux for development)
   ┌──────────────────────────────────────────────────────────────────────────────────┐
   │ ui/*.slint     the windows: Stage (Jaimi + dial), Bubble, Panel                   │
   │ src/app/       what they do (one App, split by concern)                           │
   │ src/os/        the operating system: windows, tray, hotkeys, clipboard, voices    │
   │ src/i18n.rs    English source text, translations from translations/*.po          │
   └───────┬──────────────┬──────────────┬──────────────┬──────────────┬──────────────┘
           │              │              │              │              │
     jaimi-core     jaimi-tools     jaimi-dict     jaimi-memory     jaimi-llm
     commands,      everyday        dictionary     keyword          the user's
     schedule,      answers         packs          memory files     own AI
     notes          (offline)
```

The crates have no windows and no operating system code: plain Rust, tested with `cargo test`, reusable by the
macOS and mobile versions. Only `jaimi-llm` touches the network, and only when the user set up an AI.

| crate | in | out |
|---|---|---|
| `jaimi-core` | what the user typed | an `Intent` (timer, reminder, note, remember, forget, define, speak, or ask) |
| `jaimi-tools` | a question, the time, a random source | an `Answer` (title, body, what to copy) or `None` |
| `jaimi-dict` | a word | its senses, from a compressed `.jdict` pack |
| `jaimi-memory` | events (looked up, liked, asked to remember) | small keyword files, `MASTER.md` rules |
| `jaimi-llm` | a question, settings, memory to share | an answer, or a few keywords for memory |

## What happens when the user types something

`src/app/chat.rs`, `submit`:

1. `jaimi_core::parse` turns it into an `Intent`. Timers, reminders, notes, look-ups and memory commands are done
   right there, on the computer.
2. Anything else is a question (`Intent::Ask`). The everyday tools try first (`jaimi_tools::run`): sums, dates,
   units, money and so on, answered offline in the question's language.
3. If no tool knows, and the user set up an AI, the question goes to it (`src/app/ai.rs`), on a thread; the answer
   comes back through `slint::invoke_from_event_loop`. Without an AI, Jaimi says what it can do instead.

When the panel has been closed for a while, the conversation is forgotten: at most three keywords go to memory
(`end_session`), worked out by the AI if there is one, or by simple rules if not.

## The app (`apps/desktop`)

One `App` (`src/app/mod.rs`) holds the state; each file in `src/app/` adds the methods for one concern (the table
at the top of `mod.rs` lists them). Callbacks from the windows reach it through `with_app`, so no window holds the
`App` itself.

**Three windows** (`ui/`), each sized to what it shows, transparent around it:

- `Stage` (`stage.slint`): Jaimi, its glow and outline, the dial, the hello sparks. Small when Jaimi floats, a thin
  strip when tucked into an edge, big enough for the dial while it's open.
- `Bubble` (`bubble.slint`): a short message beside Jaimi; closes by itself.
- `Panel` (`panel.slint`): the speech bubble to talk in, with the reminders, memory, settings and tools pages.

`ui/parts.slint` has what they share: colors (`Zen`), pixel icons (`Px`, `PixelIcon`), glass, the controls, and the
motion pieces (`Reveal`, `Page`).

**Drawing.** Slint's software renderer into Windows layered windows (`src/os/win/`): per-pixel transparency
without a GPU context, which keeps memory around 15 MB. The cost is CPU per drawn pixel, so windows stay small and
nothing animates while nothing changes. The frosted glass is a blurred copy of the screen behind a card, taken when
it opens (`src/frost.rs`), kept in memory only while it's open.

**Timing.** Jaimi's pixel animation runs at the sprite's own speed (12 fps; a lazy 4 fps when tucked away). Moves
(peeking, popping out, the dial) run at the frame rate chosen in the settings, only while moving.

**Geometry** (`src/geo.rs`) is pure functions: where Jaimi sits on each edge, where the dial's buttons go near an
edge or a corner, where the panel opens. Tested without windows.

**Starting** (`src/app/intro.rs`): Jaimi appears pixel by pixel (an ordered dither), a few pixel sparks fly out, a
short chime plays (`src/sound.rs` makes it; no sound files are shipped), unless the user turned it off, set do not
disturb, or a full-screen app is in front. Started by Windows at sign-in (`--autostart`), it waits a little longer.
The first time, a bubble offers to open with Windows (a value under `HKCU\...\Run`).

**One Jaimi at a time.** Starting it again tells the running one to come out of its edge (`os::single_instance`).

## The operating system layer (`src/os/`)

`mod.rs` declares what the app needs (events, hotkeys, menus); `win/` implements it with the Win32 API;
`other.rs` is the stand-in for other systems while developing (no tray, no hotkeys, no voices). A macOS version
would add a sibling of `win/`.

| `os::` | Windows |
|---|---|
| windows and their placement | layered windows, `UpdateLayeredWindow` |
| tray icon and menus | `Shell_NotifyIcon`, `TrackPopupMenu` |
| hotkeys | `RegisterHotKey` (Ctrl+Alt+J, D, S, K) |
| the selection | sends Ctrl+C, waits for the clipboard, puts back what was there |
| typing text back (`paste_text`) | clipboard and Ctrl+V |
| reading aloud | the Windows voices (`win/tts.rs`) |
| API keys | Windows Credential Manager |
| sounds | `PlaySoundW` from memory |
| open with Windows | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |
| busy (full screen) | `SHQueryUserNotificationState` |

## Files on the user's computer

All in `%APPDATA%\Jaimi`, small, plain text, readable:

| file | what | written |
|---|---|---|
| `config.toml` | settings, where Jaimi sits | when a setting changes |
| `reminders.txt` | timers and reminders | when one is added, rung or cancelled |
| `notes.txt` | notes the user wrote | when one is added or deleted |
| `memory/fav.txt`, `note.txt`, `habit.txt`, `words.txt` | keyword memory ([`MASTER.md`](../assets/memory/MASTER.md)) | at the end of a session |

Writes go through `write_atomic` (a temporary file, then a rename), so a power cut never leaves half a file.

## Languages

English is the source text: `@tr("…")` in Slint, `tr!("…")` in Rust. Both read the same gettext catalogs,
`apps/desktop/translations/<code>/LC_MESSAGES/jaimi.po`, built into the program (`build.rs`). Switching language
in the settings takes effect at once: Slint updates its own text; the app fills in what it wrote itself again
(`set_language`). A test fails when a text has no translation or a translation's placeholders don't match.

The everyday tools and the command parser understand English and Thai on their own, whatever the interface
language, and answer in the language of the question.

## Checking the look without Windows

`jaimi --snap DIR` draws every window with sample content into PNG files, through a headless Slint platform
(`src/snap.rs`): Jaimi on each edge, the hello, the dial, the bubbles, every panel page over a fake desktop. With
`JAIMI_LANG=th`, `JAIMI_LIGHT=1` and `JAIMI_SNAP_SCALE=1.5` for the other variants. Attach these to pull requests
that change the interface.
