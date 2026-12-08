<div align="center">

<img src="assets/mascot/preview/jaimi-idle.gif" width="192" height="192" alt="Jaimi, a small pink radish with two leaves">

# Jaimi

**A small companion on your screen for everyday things.**

Look up words, set timers and reminders, do quick sums, take notes, and speak instead of typing.<br>
Light, private, and it works offline, in English and Thai.

[![CI](https://github.com/kritsadagorn/jaimi-on-screen/actions/workflows/ci.yml/badge.svg)](https://github.com/kritsadagorn/jaimi-on-screen/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-f5bec8)](#license)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-2b2930)](#getting-started)
[![Rust](https://img.shields.io/badge/rust-1.90%2B-c86f84)](https://rustup.rs)
[![Made with Slint](https://img.shields.io/badge/made%20with-Slint-2379f4)](https://slint.dev)

**English** &nbsp;·&nbsp; [ภาษาไทย](README.th.md)

[Features](#features) &nbsp;·&nbsp; [Performance](#performance) &nbsp;·&nbsp; [Requirements](#system-requirements) &nbsp;·&nbsp; [Getting started](#getting-started) &nbsp;·&nbsp; [Using Jaimi](#using-jaimi) &nbsp;·&nbsp; [Privacy](#privacy) &nbsp;·&nbsp; [Building](#building-from-source) &nbsp;·&nbsp; [Contributing](#contributing)

</div>

<br>

https://github.com/user-attachments/assets/7d0ea107-4eaa-4cfd-bc9d-85be55e47cbc

<p align="center"><sub>Can't play it here? <a href="https://github.com/kritsadagorn/jaimi-on-screen/raw/main/assets/readme/jaimi-v0.1.0.mp4">Download the video</a> (7.5 MB).</sub></p>

<table>
  <tr>
    <td width="50%"><img src="assets/readme/en/dial.png" alt="Pointing at Jaimi opens a ring of buttons around it"></td>
    <td width="50%"><img src="assets/readme/en/ask.png" alt="The speech bubble with a dictionary answer and a bill split"></td>
  </tr>
  <tr>
    <td align="center"><b>The dial.</b> Point at Jaimi and its buttons open around it.</td>
    <td align="center"><b>The speech bubble.</b> Click Jaimi to ask, type or talk.</td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/en/voice.png" alt="Voice typing: Jaimi listening, the microphone button glowing"></td>
    <td width="50%"><img src="assets/readme/en/tools.png" alt="The everyday tools page"></td>
  </tr>
  <tr>
    <td align="center"><b>Voice typing.</b> Speak, pause, and it's written down.</td>
    <td align="center"><b>Everyday tools.</b> Money, dates, units and more, offline.</td>
  </tr>
</table>

## Why Jaimi

<table>
  <tr>
    <td width="25%" valign="top"><img src="assets/readme/icons/leaf.svg" width="40" height="40" alt=""><br><b>Light</b><br>About 17 MB of memory and 0.05% of one processor core while idle (<a href="#performance">measured</a>). It waits in a screen edge with only its leaves showing.</td>
    <td width="25%" valign="top"><img src="assets/readme/icons/lock.svg" width="40" height="40" alt=""><br><b>Private</b><br>No server and no account. What Jaimi remembers is a few small text files you can read and delete.</td>
    <td width="25%" valign="top"><img src="assets/readme/icons/moon.svg" width="40" height="40" alt=""><br><b>Quiet</b><br>Nothing pops up by itself, except reminders you set. Jaimi shows what it's doing through its pose.</td>
    <td width="25%" valign="top"><img src="assets/readme/icons/house.svg" width="40" height="40" alt=""><br><b>Works offline</b><br>Dictionary, timers, notes, everyday tools, voice typing and even the AI can all run on your computer.</td>
  </tr>
</table>

## Features

| | Feature | What it does |
|:-:|---|---|
| <img src="assets/readme/icons/ask.svg" width="32" height="32" alt=""> | **Ask** | Type in the speech bubble: `timer 25 min`, `define book`, `remind me to call mom at 6pm`. Up and Down bring back what you sent. |
| <img src="assets/readme/icons/mic.svg" width="32" height="32" alt=""> | **Voice typing** | Press the microphone and speak. Jaimi stops listening when you pause and writes it into the box for you to check. Thai for now. |
| <img src="assets/readme/icons/dict.svg" width="32" height="32" alt=""> | **Dictionary** | Select a word in any app and press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>D</kbd>: Thai and English meanings, offline. |
| <img src="assets/readme/icons/speak.svg" width="32" height="32" alt=""> | **Read aloud** | Select text and press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd>. In Jaimi's own cute voices, Thai and English, made on your computer; English inside Thai text is read in the English voice. |
| <img src="assets/readme/icons/swap.svg" width="32" height="32" alt=""> | **Fix keyboard language** | Typed with the wrong layout? <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>K</kbd> turns `l;ylfu` into `สวัสดี`, and back. |
| <img src="assets/readme/icons/time.svg" width="32" height="32" alt=""> | **Timers** | `timer 5 min`, or one click on a ready-made timer. |
| <img src="assets/readme/icons/bell.svg" width="32" height="32" alt=""> | **Reminders** | `remind me to take medicine at 8:30pm`. The only thing that ever pops up by itself. |
| <img src="assets/readme/icons/note.svg" width="32" height="32" alt=""> | **Notes** | `note: buy milk`. Kept in a plain text file. |
| <img src="assets/readme/icons/grid.svg" width="32" height="32" alt=""> | **Everyday tools** | Bill splits, VAT, discounts, dates, time zones, units, Thai baht text, colors, code helpers and more. |
| <img src="assets/readme/icons/wand.svg" width="32" height="32" alt=""> | **Your own skills** | Ask a sum once, like `vat 5000 wht 3%`, and press **Keep as a skill** under the answer: from then on `work tax 5000`. Or write a formula, or describe it and AI writes it once. Exact and offline after that, and shareable as a few lines of text. |
| <img src="assets/readme/icons/music.svg" width="32" height="32" alt=""> | **Music** | Whatever plays (Spotify, YouTube in a browser, any player Windows knows) opens as a second ring outside the dial's, on the same side: previous, the cover as play or pause, next, and the title and artist. Jaimi puts on headphones and bobs along. |
| <img src="assets/readme/icons/heart.svg" width="32" height="32" alt=""> | **Memory** | Mention things as you chat (`I'm allergic to shrimp`, `mom's birthday is 12 August`, `call me Sam`) and Jaimi keeps them, saying so with an undo button. Then it uses them offline: food ideas skip what you can't eat, a birthday gets a yearly reminder, a bill split adds your usual service charge, `what am I allergic to?` is answered from memory. Short keywords in text files you control; `forget shrimp` removes it. |
| <img src="assets/readme/icons/spark.svg" width="32" height="32" alt=""> | **AI on your computer** | Chat, ideas, short letters and translations from a free AI that runs offline (Typhoon 2.5, good at Thai). Or use Claude or any OpenAI-compatible service with your own key. |
| <img src="assets/readme/icons/gear.svg" width="32" height="32" alt=""> | **Make it yours** | English or Thai, six colors, open at startup, tuck into the edge when idle, motion from 24 to 120 FPS. |

<p align="center">
  <img src="assets/mascot/preview/themes.png" width="576" alt="Jaimi in its six colors: pink, mint, blue, yellow, lilac and gray">
</p>

## Performance

<p align="center">
  <img src="assets/readme/en/perf-tiles.svg" width="880" alt="Measured: 17 MB of memory and 0.05% of one processor core while idle, an 11 MB app, voice typing 20 times faster than real time">
</p>

Jaimi is written in Rust and draws its own windows with [Slint](https://slint.dev)'s software renderer: no browser
engine inside, no graphics card needed. The heavy parts (speech, voices, the AI) are separate downloads that load
only when you use them and are let go a few minutes later.

<p align="center">
  <img src="assets/readme/en/perf-memory.svg" width="880" alt="Memory while in use: Jaimi itself 17 MB; voice typing 0.3 GB; Jaimi's own voices 0.5 GB; the AI on this computer 0.9 GB with Qwen3.5 0.8B, 1.9 GB with Qwen3.5 2B, 4.7 GB with Typhoon 2.5 4B">
</p>

| What | Measured |
|---|---|
| Jaimi itself, idle | 17 MB of memory (5 MB of it its own, the rest shared Windows code), 0.05% of one processor core, 2 threads |
| The app | `jaimi.exe` is 11 MB, plus the 6.6 MB dictionary |
| Everyday tools | 1 to 27 µs an answer (6 µs typically) |
| Dictionary | 0.15 ms a word; the pack opens in 1.3 ms |
| Voice typing (Thai) | 12 seconds of speech written down in 0.6 s, 20 times faster than real time; the model loads in 0.2 s (1.4 s the first time after the computer starts) |
| Jaimi's own voices | A 4-second Thai sentence made in 0.13 s (30 times faster than real time), a 4.4-second English one in 0.6 s (7 times) |

| AI on this computer | Engine ready | Reads your question | Writes the answer | Memory, at most |
|---|---:|---:|---:|---:|
| Qwen3.5 0.8B | 1.1 s | 213 tokens/s | 41 tokens/s | 0.9 GB |
| Qwen3.5 2B | 1.7 s | 95 tokens/s | 19 tokens/s | 1.9 GB |
| Typhoon 2.5 4B (default) | 4.4 s | 32 tokens/s | 8.6 tokens/s | 4.7 GB |

In English a token is about three quarters of a word, so even the 4B model writes faster than most people read; Thai
takes more tokens a word. The first answer of a conversation also waits for the engine to read Jaimi's own
instructions, which Jaimi starts as soon as you begin typing.

<details>
<summary><b>How this was measured</b></summary>

- **Computer:** a 2020 laptop, AMD Ryzen 5 4600HS (6 cores, 12 threads), 24 GB of memory, Windows 11 Home
  (build 26200), plugged in, Balanced power mode.
- **Jaimi itself:** the release `jaimi.exe` running on Windows with its bubble closed; working set, private memory and
  processor time from Windows over 30 seconds.
- **Everything else:** the same engines and settings the app uses (4 threads; for the AI, llama.cpp b13016 with a
  4096-token context), run in WSL 2 on the same laptop, so Windows itself may differ slightly. Times are medians of
  several runs; memory is the most the process used, and for the AI it includes the model file the system keeps
  cached. AI speeds are `llama-bench` with a 512-token question and a 128-token answer; "engine ready" is the
  start-up with the model file already cached (the first start after the computer starts also reads it from disk).
- **Clips:** six Thai sentences from [FLEURS](https://huggingface.co/datasets/google/fleurs) (8 to 13 seconds each).

To measure on your own computer:

```bash
cargo run --release -p jaimi-tools --example answer_speed
cargo run --release -p jaimi-dict  --example lookup_speed -- volubilis.jdict
cargo run --release -p jaimi-voice --example transcribe -- voice/ clip.wav       # mono 16 kHz WAV
cargo run --release -p jaimi-speak --example timing -- speak/
cargo run --release -p jaimi-llm   --example local_chat -- llama-server model.gguf "Hi"
```

</details>

## System requirements

**Jaimi itself**

| | Minimum |
|---|---|
| Windows | Windows 10 version 1703 or later, or Windows 11, 64-bit (x64) |
| Processor | Any 64-bit x86 processor |
| Memory | What Windows itself needs; Jaimi adds about 17 MB |
| Disk | 18 MB |
| Screen | Any size; Jaimi follows each monitor's scaling |
| Internet | Not needed, except for the optional downloads below or an AI service |

**Optional parts.** Each is downloaded once, from inside the app, when you turn it on:

| Feature | Download | Memory while in use | Also needs | Smallest computer |
|---|---:|---:|---|---|
| Voice typing (Thai) | 133 MB | 0.3 GB, let go 3 minutes after you last spoke | A microphone | 4 GB of memory |
| Jaimi's own voices | 57 MB | up to 0.5 GB, let go 4 minutes after Jaimi last spoke | [Visual C++ Redistributable (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe) | 4 GB of memory |
| AI on this computer, Qwen3.5 0.8B | 26 MB engine + 533 MB | 0.9 GB | Visual C++ Redistributable (x64) | 4 GB of memory |
| AI on this computer, Qwen3.5 2B | 26 MB engine + 1.3 GB | 1.9 GB | Visual C++ Redistributable (x64) | 4 GB of memory (8 GB to keep other apps open) |
| AI on this computer, Typhoon 2.5 4B | 26 MB engine + 2.5 GB | 4.7 GB | Visual C++ Redistributable (x64) | 8 GB of memory, 4 processor cores |
| Claude or an OpenAI-compatible service | None | None | Internet and your own API key | Any |

The AI runs on the processor; no graphics card is needed. A processor with AVX2 is much faster, and on an older or
2-core computer the 0.8B model is the one to pick.

**With everything, the default AI included:** Windows 11, 4 processor cores, 8 GB of memory and about 3 GB of free
disk space.

## Getting started

**You need** Windows 10 (version 1703 or later) or Windows 11, 64-bit. The optional parts have their own needs: see
[System requirements](#system-requirements). macOS and mobile are planned.

1. Download **`Jaimi-0.1.0-windows-x64.zip`** from the [latest release](https://github.com/kritsadagorn/jaimi-on-screen/releases/latest) and unzip it anywhere you
   like. Keep the `dict` folder beside `jaimi.exe`: it's the dictionary.
2. Run `jaimi.exe`. It isn't code-signed yet, so Windows may say "Windows protected your PC": choose **More info**,
   then **Run anyway**. Jaimi appears with a little sparkle and a chime, then tucks into the nearest screen edge.
3. Point at its leaves and it peeks out. Click to bring it out.
4. Point at Jaimi for the dial, or click it to open the speech bubble.
5. To start Jaimi with Windows, turn on **Settings / General / Open when Windows starts**.

Or [build it from source](#building-from-source) with one command.

Jaimi runs in the background, in the tray by the clock. Right-click Jaimi or the tray icon for the menu: do not
disturb, color, hide, quit.

## Using Jaimi

### On the screen

- Jaimi waits tucked into the nearest screen edge. Point at the leaves and it peeks out; click and it pops out.
- Point at Jaimi: a ring of buttons opens around it (ask, speak, look up, read aloud, fix keyboard language, timers,
  everyday tools). The ones you use most at this time of day come first. Turn the mouse wheel over it for more:
  notes, your skills, memory, settings, and tucking Jaimi into the edge.
- Click Jaimi: a frosted speech bubble opens beside it, only as big as what's in it. Click again, or press
  <kbd>Esc</kbd>, to close it.
- Drag Jaimi anywhere; let go near an edge and it tucks in.
- While music plays, Jaimi wears headphones. Point at it and the song opens as a second ring outside the dial's, on the
  side the dial opens toward: previous, the cover (press it to play or pause), next, and the title, artist and app. The mouse wheel over it turns the volume up or down. Turn it off in **Settings / General / Show what's playing**.
- When a full-screen app is in front (a video, a game, slides), Jaimi stays out of the way.

### Shortcuts

| Shortcut | What it does |
|---|---|
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>J</kbd> | Ask Jaimi |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Space</kbd> | Speak instead of typing (again to stop listening) |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>D</kbd> | Look up the selected word, in any app |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>S</kbd> | Read the selected text aloud (again to stop) |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>K</kbd> | Fix text typed with the wrong keyboard language |
| <kbd>Up</kbd> / <kbd>Down</kbd> in the box | Bring back what you sent before, as in a terminal |

### Typing

None of these need an API key. Thai works as well as English.

| You type | Jaimi does |
|---|---|
| `timer 25 min` &nbsp; `ตั้งเวลา 25 นาที` | Starts a timer |
| `remind me to take medicine at 8:30pm` &nbsp; `เตือนกินยาตอนสองทุ่มครึ่ง` | Sets a reminder |
| `remind me tomorrow at 9 to pay rent` &nbsp; `เตือนประชุมวันศุกร์บ่ายสอง` | A reminder on another day |
| `remind me to take my pills every day at 8pm` &nbsp; `เตือนดื่มน้ำทุกชั่วโมง` | Comes back every day, week or hour (hourly ones keep to daytime) |
| `how long is left?` &nbsp; `cancel the timer` &nbsp; `ไม่ต้องเตือนกินยาแล้ว` | What's coming up, and cancelling |
| `add milk and eggs to my shopping list` &nbsp; `ต้องซื้ออะไรบ้าง` &nbsp; `ซื้อนมแล้ว` | Shopping and to-do lists |
| `next song` &nbsp; `ลดเสียง` &nbsp; `หยุดเพลง` | Controls whatever is playing, in any app |
| `define book` &nbsp; `แมว แปลว่าอะไร` | Looks the word up in the dictionary |
| `note: buy milk` | Takes a note |
| `I'm allergic to shrimp` &nbsp; `my mom's birthday is 12 August` | Remembers it (undo right there) |
| `my girlfriend's name is Mint` &nbsp; `Mint is allergic to crab` | Remembers the people in your life; a name you told it means that person |
| `what do you know about me?` &nbsp; `when is mom's birthday?` &nbsp; `who is Mint?` | Answers from memory |
| `forget shrimp` | Forgets it |
| `make a skill: shipping = weight × 20 + 30` | Makes your own calculator (see [Your own skills](#your-own-skills)) |

What you sent stays in RAM only until the conversation is forgotten, 5 minutes after the bubble closes.

### Voice typing

Press the microphone beside the box (or the dial's microphone, or <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>) and
speak. When Jaimi hears you, the box says so; pause for about a second and it stops listening by itself, then writes
what you said into the box. Check it, fix a word if you like, and send.

> [!IMPORTANT]
> Voice typing understands **Thai** for now. The first time, Jaimi downloads a Thai speech model once (133 MB, from
> its authors' page on Hugging Face). After that it works offline.

Speech is turned into text on your computer. The sound stays in RAM only until it's written down; nothing is saved
or sent. The model takes about 0.3 GB of memory while in use and is let go 3 minutes after you last spoke.
**Settings / Voice** downloads or removes it.

### Everyday tools

Offline, answering in the language you asked in. Open them from the dial, or just type:

| | Examples |
|---|---|
| Every day | `split 1,200 by 4 with 10% service`, `20% off 1,590`, `days until new year`, `time in Tokyo`, `flip a coin` |
| Office | `vat 10,700 included`, `invoice 10,000` (withholding tax), `baht text 1,250.50`, `in 30 days`, `2026 to buddhist` |
| Study | `sqrt 2 + 3^2`, `15% of 80`, `5 ft to cm`, `1234 in words`, `what day is 1/1/2027` |
| Code | `uuid`, `base64 hello`, `url encode a b&c`, `timestamp`, `hex 255`, `password 20` |
| Design | `#f5bec8`, `contrast #777 #fff`, `24px to rem`, `16:9 width 1280`, `lorem 30` |
| Selling | `cost 80 price 120`, `cost 80 margin 30%`, `loan 500,000 5% 5 years`, `save 1,000 a month 3% 5 years` |
| Writing | `count ...`, `title ...`, `snake Hello World`, `fix l;ylfu` |
| Health and home | `bmi 170 65`, `wake up at 6:30`, `sleep now`, `1 rai to sq wa`, `3 cups to ml` |

### Your own skills

A skill is a calculator for your own work: a commission rule, a tax rate, overtime, shipping. Four ways to make one:

| Type | |
|---|---|
| `vat 5000 wht 3%`, then **Keep as a skill** under the answer | The easiest. Jaimi asks for a name (`work tax`); then `work tax 5000`, or `work tax 5000 5%` for another rate. Under tax answers and sums of two or more steps. No AI. |
| `make a skill: shipping = weight × 20 + 30` | A formula. Words that aren't numbers become the numbers you type: `shipping 3`. No AI. |
| `make a skill: work tax` and then one step per line (<kbd>Shift</kbd>+<kbd>Enter</kbd>), like `before VAT = amount / 1.07` | Steps, each shown in the answer. No AI. |
| `make a skill: commission is 15% of the premium, 20% for health, minus 3% tax. e.g. 10000 health = 1940` | Your own words. AI writes it once and Jaimi checks it against your example. |

Jaimi shows a test run before anything is saved; add `check: 5000 = 4859.81` with a known answer and it won't save a
skill that disagrees. After that the skill works out the numbers itself, exactly and offline. Copy one from
**Everyday tools / My skills** to share it; pasting that text into anyone's Jaimi adds it. A skill holds only
arithmetic. The guide: [`docs/skills.md`](docs/skills.md).

### AI on your computer

Anything Jaimi can't answer itself goes to the AI you pick in **Settings / AI**:

| Choice | What you need | Where your questions go |
|---|---|---|
| **AI on this computer** (free) | A one-time download: the [llama.cpp](https://github.com/ggml-org/llama.cpp) engine (26 MB) and one model | Nowhere. It runs offline. |
| **Claude** | Your own API key | Anthropic |
| **OpenAI or similar** | Your own key, or none for a server on your computer such as Ollama | The service you set |

Models for the AI on this computer:

| Model | Download | Good for |
|---|---|---|
| [Typhoon 2.5 4B](https://huggingface.co/typhoon-ai/typhoon2.5-qwen3-4b-gguf) (default) | 2.5 GB | Natural Thai and English; computers with 8 GB of RAM or more |
| [Qwen3.5 2B](https://huggingface.co/unsloth/Qwen3.5-2B-GGUF) | 1.3 GB | Quicker, weaker Thai |
| [Qwen3.5 0.8B](https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF) | 533 MB | Older computers; English mostly |

Jaimi starts the engine when you first ask (or start typing), only for itself on `127.0.0.1` with a one-time key, at
low priority, and stops it after 10 minutes without questions. Answers appear as they are written. Small models
can get facts wrong, so check what matters. Keys for Claude and other services are kept in Windows Credential Manager,
never in a file.

### Reading aloud

Jaimi reads with its own voices, not the Windows ones. They are a one-time download (57 MB) and are made on your
computer, nothing sent anywhere. In **Settings / Voice**, choose the English voice, how fast they read and their tone
(natural, bright or cute); each plays a short sample when you pick it.

| Language | Voice | By |
|---|---|---|
| Thai | Paradee, from [MakHamTTS](https://github.com/wannaphong/MakHamTTS) (8 MB) | Wannaphong Phatthiyaphaibun, PyThaiNLP |
| English | Ten voices of [Kitten TTS 2 nano](https://huggingface.co/KittenML/kitten-tts-2-nano) (17 MB): Serena, Grace, Iris and more | KittenML |

They run on [ONNX Runtime](https://onnxruntime.ai), which comes with the download. The first sentence plays while the
rest is made, so speaking starts in about a second. The tone makes them higher by resampling, which sounds younger
rather than just higher. The Thai voice says the English words Thai people use (Spotify, VAT, AI) itself, and hands
other English inside Thai text to the English voice. The voices are let go from memory 4 minutes after Jaimi last
spoke.

## Privacy

Jaimi keeps everything on your computer unless you choose an AI service with your own key.

| What | Where it's kept | Leaves your computer |
|---|---|---|
| Settings | `%APPDATA%\Jaimi\config.toml` | No |
| Reminders and notes | `reminders.txt` and `notes.txt` in the same folder | No |
| What you like, and what you told Jaimi about yourself | small text files in its `memory` folder | With your AI questions, if you allow it |
| Habits and words you looked up | small text files in its `memory` folder | No |
| Your conversation | RAM only, forgotten 5 minutes after the bubble closes | Only to the AI you chose |
| Microphone sound | RAM only, while listening, gone once written down | No |
| The speech model | `%LOCALAPPDATA%\Jaimi\voice` | No (downloaded once) |
| The AI on this computer | `%LOCALAPPDATA%\Jaimi\ai` | No (downloaded once) |
| Jaimi's own voices | `%LOCALAPPDATA%\Jaimi\speak` | No (downloaded once) |
| API key | Windows Credential Manager | Only to that AI service |
| The screen behind a card (for the frosted glass) | RAM only, blurred, while the card is open | No |

There are no crash reports, no analytics and no update checks. **Settings / Privacy and about** lists every
service Jaimi may contact with your current settings.

## Project status

Works on Windows. An early Android version is in `apps/android`; macOS is planned ([`docs/PLAN.md`](docs/PLAN.md), in
Thai).

| Part | Where | Status |
|---|---|---|
| The app: Jaimi, its dial, bubbles, the panel, tray, hotkeys, reading aloud | `apps/desktop` | Works on Windows |
| Commands in Thai and English, timers, reminders, notes | `crates/jaimi-core` | Tested |
| Everyday tools: money, dates, time zones, units, numbers, text, code, design, health | `crates/jaimi-tools` | Tested |
| Thai-English dictionary (compressed `.jdict` packs) | `crates/jaimi-dict` | Tested |
| Voice typing: Thai speech to text on your computer, the voice pack download | `crates/jaimi-voice` | Tested; new on Windows |
| Keyword memory, following [`assets/memory/MASTER.md`](assets/memory/MASTER.md) | `crates/jaimi-memory` | Tested |
| AI: on this computer (llama.cpp engine, model download), or your own key | `crates/jaimi-llm` | Tested; new on Windows |
| Jaimi's own voices: Thai and English text to speech on ONNX Runtime, the voice pack download | `crates/jaimi-speak` | Tested; new on Windows |
| Android: Jaimi floating over other apps, the chat with the same commands, tools and skills, reminders as notifications, the permissions page, Ask Jaimi / Fix keyboard language / Read aloud in the text menu | `apps/android`, `crates/jaimi-phone` | Early: tested on the Android 17 emulator; no AI, dictionary or music on the phone yet |
| Mascot and icons | [`assets/mascot`](assets/mascot/README.md) | Done |
| "Hey Jaimi" wake word, English voice typing | | Not started |

## Building from source

You need [Rust](https://rustup.rs) 1.90 or newer.

```bash
git clone https://github.com/kritsadagorn/jaimi-on-screen.git
cd jaimi-on-screen
cargo build --release -p jaimi        # on Windows: target\release\jaimi.exe
```

**From Linux or WSL:** once, `sudo apt install -y gcc-mingw-w64-x86-64`; then `scripts/build-windows.sh` (`--run`
to start it).

**Android:** the Android SDK with an NDK, JDK 17 or newer, `rustup target add aarch64-linux-android
x86_64-linux-android` and `cargo install cargo-ndk`; then `scripts/build-android.sh` (`--install` to put it on the
phone or emulator `adb` sees).

<details>
<summary><b>Developer commands</b></summary>

```bash
cargo test                                          # every crate
cargo run -p jaimi                                  # the app (on Linux through winit, for working on the UI)
cargo run -p jaimi -- --snap snap/                  # draw every window into PNG files, without showing any
JAIMI_LANG=th cargo run -p jaimi -- --snap snap/    # the same, in Thai (JAIMI_LIGHT=1: the light look)
cargo run -p jaimi-tools --example ask -- "split 1,200 by 4"   # try an everyday tool
cargo run -p jaimi-core --example try               # see how a command is understood
cargo run -p jaimi-memory --example session         # feed events, look at the memory files
cargo run --release -p jaimi-voice --example transcribe -- --install voice/       # get the Thai speech model
cargo run --release -p jaimi-voice --example transcribe -- voice/ clip.wav        # speech to text (mono 16 kHz)
cargo run --release -p jaimi-speak --example say -- --install speak/             # get Jaimi's own voices
cargo run --release -p jaimi-speak --example say -- speak/ en "Hi there" hi.wav  # text to speech (th or en)
python3 scripts/readme_assets.py                    # redraw the pictures in this README
```

</details>

<details>
<summary><b>The dictionary pack</b></summary>

Download `VOLUBILIS Duo Max ENG.xlsx` from [Belisan](https://sourceforge.net/projects/belisan/files/), then

```bash
python3 tools/dictpack/volubilis.py "VOLUBILIS Duo Max ENG.xlsx" > volubilis.tsv
cargo run --release -p jaimi-dict --example build -- volubilis.tsv volubilis.jdict
```

and put `volubilis.jdict` next to `jaimi.exe` (or in a `dict` folder beside it).

</details>

## Contributing

New tools, translations and fixes are welcome. [`CONTRIBUTING.md`](CONTRIBUTING.md) has the ground rules and
step-by-step guides (a new tool, a new language, a new dial button), and
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) explains how the pieces fit.

## Credits

<a href="https://slint.dev"><img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" alt="Made with Slint" height="60"></a>

| | By | License |
|---|---|---|
| UI toolkit: [Slint](https://slint.dev) | SixtyFPS GmbH | Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0 |
| Mascot drawn with [pixelfx](https://github.com/patch-gg/pixelfx) | patch-gg | MIT |
| Font: [Anuphan](https://github.com/cadsondemak/Anuphan) | Cadson Demak | SIL Open Font License 1.1 |
| Dictionary: [VOLUBILIS](https://sourceforge.net/projects/belisan/) | Belisan | CC BY-SA 4.0 |
| Speech model: [Typhoon ASR Edge](https://huggingface.co/typhoon-ai/typhoon-asr-edge) | Typhoon team, SCB 10X | CC BY-SA 4.0 |
| Speech engine: [typhoon-asr](https://github.com/pongib/typhoon-asr-inference) | pongib | Apache-2.0 |
| AI engine: [llama.cpp](https://github.com/ggml-org/llama.cpp) | ggml-org | MIT |
| AI model: [Typhoon 2.5 4B](https://huggingface.co/scb10x/typhoon2.5-qwen3-4b) | Typhoon team, SCB 10X ([terms](https://opentyphoon.ai/tac)) | Apache-2.0 |
| AI models: [Qwen3.5 2B and 0.8B](https://huggingface.co/Qwen) (GGUF by Unsloth) | Qwen team, Alibaba | Apache-2.0 |
| Thai voice: [MakHamTTS](https://github.com/wannaphong/MakHamTTS) (Paradee) | Wannaphong Phatthiyaphaibun, PyThaiNLP | Apache-2.0 |
| English voices: [Kitten TTS 2 nano](https://huggingface.co/KittenML/kitten-tts-2-nano) | KittenML | Apache-2.0 |
| English pronunciation: [misaki](https://github.com/hexgrad/misaki) and CMUdict (as converted by KittenML) | hexgrad; Carnegie Mellon University | Apache-2.0; BSD-2-Clause |
| Voice engine: [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Microsoft | MIT |

## License

Jaimi is licensed under either of

- Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
- MIT license ([`LICENSE-MIT`](LICENSE-MIT))

at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
Jaimi by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms
or conditions.

Some parts come with their own terms:

- **Slint** is used under its royalty-free license, which asks for the "Made with Slint" badge above on the page
  where the app can be downloaded. If you distribute your own build, show the badge on your download page too (or
  use Slint under the GPLv3 instead).
- **The Anuphan font** (`assets/fonts/Anuphan`) is under the SIL Open Font License 1.1 (`OFL.txt` beside it).
- **Dictionary packs** are not in this repository. The release zip carries the VOLUBILIS pack (`dict/volubilis.jdict`)
  under CC BY-SA 4.0, as its source requires, with its license beside it.
- **The speech model** is not in this repository or in `jaimi.exe` either. The app downloads it from its authors'
  page on Hugging Face when you ask for voice typing; it is under CC BY-SA 4.0.
