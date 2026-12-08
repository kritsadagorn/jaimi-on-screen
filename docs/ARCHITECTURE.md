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
   │ src/os/        the operating system: windows, tray, hotkeys, clipboard, voices,   │
   │                the microphone, the speakers                                      │
   │ src/i18n.rs    English source text, translations from translations/*.po          │
   └──────┬────────────┬────────────┬────────────┬────────────┬────────────┬────────────┬──────┘
          │            │            │            │            │            │            │
     jaimi-core   jaimi-tools  jaimi-dict   jaimi-memory  jaimi-llm   jaimi-voice  jaimi-speak
     commands,    everyday     dictionary   keyword       the user's  speech to    Jaimi's own
     schedule,    answers      packs        memory files  AI, here    text, on     voices: text
     notes        (offline)                                           this PC      to speech
```

The crates have no windows and no operating system code: plain Rust, tested with `cargo test`, reusable by the
macOS and mobile versions. Only `jaimi-llm` touches the network: when the user chose an AI service, and once, to
download the AI on this computer when the user asks for it; `jaimi-voice`, once, to download the speech model
when the user asks for voice typing; and `jaimi-speak`, once, to download Jaimi's own voices. Every download goes
through `jaimi-fetch`, which pins every file by size and SHA-256 (and reads the zips the engines come in).

Jaimi's own voices (`jaimi-speak`, played by `src/app/own_voice.rs`) are two small ONNX models: Paradee for Thai
(MakHamTTS) and Kitten TTS 2 nano for English. Their text front ends are ports: MakHam's Thai normaliser and
dictionary word cutting, Kitten's English normaliser with misaki's pronunciation lists and CMUdict. ONNX Runtime
comes in the download (its library, out of the official Python package) and is loaded at run time, so the app
carries none of it. A worker thread makes the sound a few sentences at a time and queues each piece on the
speakers (waveOut) as soon as it's ready.

The AI on this computer (`jaimi_llm::local`, started from `src/app/local_ai.rs`) is llama.cpp's `llama-server`, run
by Jaimi only while it is needed: on `127.0.0.1`, a free port, a one-time key, below-normal priority, and on Windows
in a job object so it ends with Jaimi. Jaimi talks to it like any OpenAI-compatible service, streaming the answer.

| crate | in | out |
|---|---|---|
| `jaimi-core` | what the user typed | an `Intent` (timer, reminder, note, remember, forget, define, speak, or ask) |
| `jaimi-tools` | a question, the time, a random source | an `Answer` (title, body, what to copy) or `None` |
| `jaimi-dict` | a word | its senses, from a compressed `.jdict` pack |
| `jaimi-memory` | events (looked up, liked, asked to remember) | small keyword files, `MASTER.md` rules |
| `jaimi-llm` | a question, settings, memory to share | an answer (streamed or whole), or a few keywords for memory; the AI on this computer: model list, download, engine command line |
| `jaimi-fetch` | a pinned file (URL, size, SHA-256) | the checked file; files read out of a zip |
| `jaimi-voice` | sound (16 kHz mono) | when speech started and ended (`Listen`), the words (`Recognizer`); the voice pack download |
| `jaimi-speak` | text, Thai or English, a voice, speed and tone | sound (24 kHz mono), a chunk at a time (`Speaker`); the voice pack download |
| `jaimi-phone` | one request from the Android app (a command, its folder, the time, the language, the text) | a JSON answer: text, cards, a link, an action for the phone, the next alarm |

## The Android app (`apps/android`)

A Kotlin shell around the same crates. `crates/jaimi-phone` puts `jaimi-core`, `jaimi-tools` (with the skills)
and `jaimi-memory` behind one JNI call, `Core.call(byte[]): byte[]`: UTF-8 in, JSON out (read with Android's own
`org.json`), written against the JNI function table directly so it needs no crates outside the workspace. Its
files are the desktop's (`reminders.txt`, `notes.txt`, `lists.txt`, `skills/`, `memory/`) in the app's private
folder. The Kotlin side does what only the phone can: Jaimi floating over other apps (`BubbleService`, a
foreground service, special use), the chat and its cards (`ChatActivity`), the permissions page (`SetupActivity`),
the alarm clock and notifications (`Alarms.kt`, set again after a restart), the phone's speech-to-text and
text-to-speech, media keys, and the text-selection menu (Ask Jaimi, Fix keyboard language, Read aloud). The
sprite and the font come from `assets/`, the icons from `scripts/android-icon.py`. `scripts/build-android.sh`
builds both halves.

## What happens when the user types something

`src/app/chat.rs`, `submit`:

1. `jaimi_core::parse` turns it into an `Intent`. Timers, reminders, notes, look-ups and memory commands are done
   right there, on the computer.
2. Anything else is a question (`Intent::Ask`). The everyday tools try first (`jaimi_tools::run`): sums, dates,
   units, money and so on, answered offline in the question's language.
3. If no tool knows, and the user set up an AI, the question goes to it (`src/app/ai.rs`), on a thread; the answer
   comes back through `slint::invoke_from_event_loop`. Without an AI, Jaimi says what it can do instead.

**Speaking instead** (`src/app/voice.rs`): the microphone (`os::Mic`, waveIn on Windows) hands each tenth of a
second to `jaimi_voice::Listen` on its own thread, which closes it after a pause. The speech part goes to the
`Recognizer` on a worker thread, and the words land in the box for the user to check and send; nothing is sent by
itself. The model loads while the user speaks and is dropped 3 minutes after the last use.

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
without a GPU context, which keeps memory around 17 MB. The cost is CPU per drawn pixel, so windows stay small and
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
