<p align="center">
<img src="assets/mascot/preview/jaimi-idle.gif" width="160" alt="Jaimi">
</p>

# Jaimi

A tiny on-screen companion for daily life, written in Rust. It waits at the edge of your screen, helps with the
small things (words, timers, reminders, sums, dates, units) and keeps what it learns about you as a few keywords on
your own computer. Light, local-first, no telemetry. English and Thai.

[ภาษาไทย](README.th.md)

- **Light:** about 15 MB of memory and close to 0% CPU while idle. Tucked into a screen edge with only its leaves
  showing; the panel opens only when you ask.
- **Private:** no server, no account. Memory is small text files you can read and delete. Nothing leaves your
  computer unless you turn on an AI with your own key.
- **Quiet:** nothing pops up by itself (reminders you set are the exception). Jaimi shows what it's doing through
  its pose.
- **Works without AI:** the dictionary, timers, reminders, notes and everyday tools all run offline.

## Using it

**On the screen**
- Jaimi waits tucked into the nearest screen edge. Point at the leaves: it peeks out and lights up. Click: it pops
  out.
- Point at Jaimi: a ring of buttons opens around it (ask, look up, read aloud, fix keyboard language, timers,
  everyday tools). The ones you use most at this time of day come first.
- Click Jaimi: a frosted speech bubble opens beside it, only as big as what's in it. Click again (or Esc) to close.
- Drag it anywhere; let go near an edge and it tucks in. Right-click for the menu (do not disturb, color, hide,
  quit).
- When a full-screen app is in front (video, game, slides), Jaimi stays out of the way.
- It runs in the background, in the tray by the clock. **Settings / Open when Windows starts** turns starting with
  Windows on or off.

**Shortcuts**
- `Ctrl+Alt+J` ask Jaimi
- `Ctrl+Alt+D` look up the selected word, in any app
- `Ctrl+Alt+S` read the selected text aloud (again to stop)
- `Ctrl+Alt+K` fix text typed with the wrong keyboard language (`l;ylfu` becomes `สวัสดี`, and back)

**Type in the bubble** (no API key needed): `timer 25 min`, `remind me to take medicine at 8:30pm`, `define book`,
`note: buy milk`, `remember I'm allergic to shrimp`, `forget shrimp`. Thai works too: `ตั้งเวลา 25 นาที`,
`เตือนกินยาตอนสองทุ่มครึ่ง`, `แมว แปลว่าอะไร`.

**Everyday tools** (offline, in English and Thai), by kind of work:

| | examples |
|---|---|
| every day | `split 1,200 by 4 with 10% service`, `20% off 1,590`, `days until new year`, `time in Tokyo`, `flip a coin` |
| office | `vat 10,700 included`, `invoice 10,000` (withholding tax), `baht text 1,250.50`, `in 30 days`, `2026 to buddhist` |
| study | `sqrt 2 + 3^2`, `15% of 80`, `5 ft to cm`, `1234 in words`, `what day is 1/1/2027` |
| code | `uuid`, `base64 hello`, `url encode a b&c`, `timestamp`, `hex 255`, `password 20` |
| design | `#f5bec8`, `contrast #777 #fff`, `24px to rem`, `16:9 width 1280`, `lorem 30` |
| selling | `cost 80 price 120`, `cost 80 margin 30%`, `loan 500,000 5% 5 years`, `save 1,000 a month 3% 5 years` |
| writing | `count ...`, `title ...`, `snake Hello World`, `fix l;ylfu` |
| health and home | `bmi 170 65`, `wake up at 6:30`, `sleep now`, `1 rai to sq wa`, `3 cups to ml` |

Anything else goes to the AI, if you set one up (Claude or any OpenAI-compatible service, including models on your
own computer such as Ollama).

**Settings** has the language (English or Thai), open at startup, the startup sound, tucking, reading answers
aloud, Jaimi's color, how smooth the motion is (24 to 120 FPS) and the AI.

**Reading aloud** uses the voices Windows has. For Thai: Windows Settings / Time and language / Speech / Add voices.

**Your data** is in `%APPDATA%\Jaimi` (`config.toml`, `reminders.txt`, `notes.txt`, `memory/`). An API key is kept
in Windows Credential Manager, never in a file.

## Status

Works on Windows. macOS and mobile are planned ([`docs/PLAN.md`](docs/PLAN.md), in Thai).

| part | where | |
|---|---|---|
| the app: Jaimi, its dial, bubbles, the panel, tray, hotkeys, reading aloud | `apps/desktop` | works on Windows |
| commands in Thai and English, timers, reminders, notes | `crates/jaimi-core` | tested |
| everyday tools: money, dates, time zones, units, numbers, text, code, design, health | `crates/jaimi-tools` | tested |
| Thai-English dictionary (compressed `.jdict` packs) | `crates/jaimi-dict` | tested |
| keyword memory, following [`assets/memory/MASTER.md`](assets/memory/MASTER.md) | `crates/jaimi-memory` | tested |
| AI with your own key | `crates/jaimi-llm` | tested |
| mascot and icons | [`assets/mascot`](assets/mascot/README.md) | done |
| "Hey Jaimi" wake word and dictation | | not started |

## Building

[Rust](https://rustup.rs) 1.85 or newer.

```bash
cargo test                                          # every crate
cargo run -p jaimi                                  # the app (on Linux through winit, for working on the UI)
cargo run -p jaimi -- --snap snap/                  # draw every window into PNG files, without showing any
JAIMI_LANG=th cargo run -p jaimi -- --snap snap/    # the same, in Thai (JAIMI_LIGHT=1: the light look)
cargo run -p jaimi-tools --example ask -- "split 1,200 by 4"   # try an everyday tool
cargo run -p jaimi-core --example try               # see how a command is understood
cargo run -p jaimi-memory --example session         # feed events, look at the memory files
```

**jaimi.exe from Linux or WSL:** once, `sudo apt install -y gcc-mingw-w64-x86-64`; then `scripts/build-windows.sh`
(`--run` to start it). On Windows itself: `cargo build --release -p jaimi`.

**The dictionary pack:** download `VOLUBILIS Duo Max ENG.xlsx` from
[Belisan](https://sourceforge.net/projects/belisan/files/), then

```bash
python3 tools/dictpack/volubilis.py "VOLUBILIS Duo Max ENG.xlsx" > volubilis.tsv
cargo run --release -p jaimi-dict --example build -- volubilis.tsv volubilis.jdict
```

and put `volubilis.jdict` next to `jaimi.exe` (or in a `dict` folder beside it).

## Contributing

New tools, translations and fixes are welcome. [`CONTRIBUTING.md`](CONTRIBUTING.md) has the ground rules and
step-by-step guides (a new tool, a new language, a new dial button); [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
explains how the pieces fit.

## Credits

<a href="https://slint.dev"><img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" alt="Made with Slint" height="60"></a>

- UI: [Slint](https://slint.dev), under the Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0
- Mascot drawn with [pixelfx](https://github.com/patch-gg/pixelfx) (MIT)
- Font: [Anuphan](https://github.com/cadsondemak/Anuphan) by Cadson Demak (SIL Open Font License 1.1)
- Dictionary: [VOLUBILIS](https://sourceforge.net/projects/belisan/) by Belisan (CC BY-SA 4.0)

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
- **Dictionary packs** are not in this repository; they are distributed separately under CC BY-SA 4.0, as their
  source requires.
