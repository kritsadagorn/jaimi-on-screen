# Contributing to Jaimi

Thanks for helping. Jaimi is small on purpose, and these notes are here to keep it that way: what it promises its
users, how the code is laid out, and step-by-step guides for the changes people make most.

## What Jaimi promises

Every change keeps these. A pull request that breaks one will be asked to change, however useful it is.

1. **Light.** About 17 MB of memory and 0.05% of one core while idle; the program about 11 MB. Nothing runs on a timer
   faster than it needs to. Measure before and after a change that could affect this (Task Manager is enough).
2. **Private.** No telemetry, no accounts, no server of ours. Nothing leaves the computer unless the user turned on
   an AI with their own key, and then only the question and what they chose to share. Memory stays a few keywords
   in text files the user can read (see [`assets/memory/MASTER.md`](assets/memory/MASTER.md)); full sentences are
   never written to disk.
3. **Quiet.** Nothing pops up unasked, except reminders the user set. No sounds except the start-up chime (which can
   be turned off) and reminders. Full-screen apps are never interrupted.
4. **Works offline.** Everything except the AI works without a network or an API key.
5. **For everyone.** Plain words in the interface, English and Thai first, more languages welcome.

## Getting started

[Rust](https://rustup.rs) 1.90 or newer. On Linux the app runs through winit for working on the UI; the real
target today is Windows (see [README](README.md#building) for building `jaimi.exe` from Linux or WSL).

```bash
cargo test                                   # every crate
cargo run -p jaimi                           # the app
cargo run -p jaimi -- --snap snap/           # every window drawn to PNG files: look at these for UI changes
JAIMI_LANG=th JAIMI_LIGHT=1 cargo run -p jaimi -- --snap snap-th/   # in Thai, light look
```

Before sending a change:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets       # no warnings
cargo test --workspace
python3 scripts/i18n.py --check              # every text translated (see "Text and languages")
```

CI runs the same on Linux and Windows.

## How the code is organised

[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) has the full picture. In short:

| where | what |
|---|---|
| `crates/jaimi-core` | understanding commands (timers, reminders, notes, look-ups), the schedule, notes |
| `crates/jaimi-tools` | everyday tools: money, dates, time zones, units, numbers, text, code, design, health |
| `crates/jaimi-dict` | the dictionary pack format and look-ups |
| `crates/jaimi-memory` | keyword memory files |
| `crates/jaimi-llm` | the AI: on this computer (llama.cpp engine and models), or the user's own (Claude, OpenAI-compatible) |
| `crates/jaimi-fetch` | downloads pinned by SHA-256, reading zips |
| `crates/jaimi-voice` | speech to text on the user's computer (Thai), the voice pack download |
| `crates/jaimi-speak` | Jaimi's own voices: Thai and English text to speech on the user's computer, their download |
| `apps/desktop` | the app: windows (Slint, in `ui/`), what they do (`src/app/`), the operating system (`src/os/`) |

The crates know nothing about windows or the operating system, so they are tested with plain `cargo test`, and
they will serve the macOS and mobile versions too. Put logic in a crate when you can, and keep `apps/desktop` about
showing things and wiring them up.

## Code style

- `cargo fmt` (settings in `rustfmt.toml`), no clippy warnings.
- Comments say *why*, in plain sentences; the code says *what*. Every module starts with a `//!` paragraph saying
  what it is for.
- Names are whole words (`reminder`, not `rmd`), except the usual short ones (`i`, `n`, `x`, `y`).
- No new dependency without a good reason: each one costs every user disk space and start-up time. Say why in the
  pull request.
- Tests sit beside the code (`#[cfg(test)] mod tests`). Anything that parses what users type gets examples in both
  English and Thai.

## Text and languages

English is the source text. Everything the user sees is written as:

- `@tr("Open folder")` in `.slint` files, and
- `tr!("Open folder")` or `tr!("Timer set for {}", time)` in Rust (`apps/desktop/src/i18n.rs`).

Translations live in `apps/desktop/translations/<code>/LC_MESSAGES/jaimi.po` (gettext; Poedit or any text editor
works). After adding or changing text:

```bash
python3 scripts/i18n.py            # adds new texts to every catalog, untranslated
```

then fill in the empty `msgstr` lines. `cargo test` fails while any text is untranslated, or when a translation has
a different number of `{}` placeholders. Placeholders can be reordered with `{0}`, `{1}`.

**Adding a language** (German, say):

1. `python3 scripts/i18n.py --new de`, then translate `apps/desktop/translations/de/LC_MESSAGES/jaimi.po`.
2. Add `De` to `Lang` in `apps/desktop/src/i18n.rs` (its code, `"de"`, and its own name, `"Deutsch"`). The settings
   page lists it from there.
3. Everyday tools answer in English or Thai for now (`jaimi_tools::Lang`); other languages get English answers
   until someone adds theirs.
4. If the language needs a script the bundled font (Anuphan: Latin and Thai) lacks, say so in the pull request.

## Adding an everyday tool

Say, a tip calculator for `tip 15% on 640`.

1. Pick the module it belongs to in `crates/jaimi-tools/src/` (here `money.rs`), or start a new one with a `//!`
   paragraph and `pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer>`, listed in `TOOLS` in `lib.rs`
   (more specific tools go first) and in the table at the top of `lib.rs`.
2. Return `None` quickly when the question isn't for you: look for your keywords first, in English and Thai.
3. Answer with `Answer::new(title, body, copy)`: the title is the result (big), the body how it was worked out
   (small), `copy` what the copy button copies (plain digits, no thousands separators). Use `ctx.lang.pick(english,
   thai)` for words, and `num::money`, `num::fmt` for numbers.
4. Tests in both languages, including questions it must *not* answer. Randomness only through `ctx.below(n)`.
5. Try it: `cargo run -p jaimi-tools --example ask -- "tip 15% on 640"`.
6. Optionally, add an example to the Tools page: the `tools` list in `apps/desktop/ui/panel.slint`, wrapped in
   `@tr()` if it has words, with a translation that also works (`cargo test` checks every example gets an answer).

## Adding a button to the dial

1. A pixel icon: a 12x12 mask in `apps/desktop/src/icons.rs` and its name in `Px` in `ui/parts.slint` (the comment
   at the top of `icons.rs` shows how).
2. In `apps/desktop/src/app/dial.rs`: a feature name in `DEFAULT_DIAL` (`src/app/mod.rs`), its icon in `dial_icon`,
   its name in `dial_label`, what it does in `dial_action`.
3. Translate the new name (see above) and check `cargo run -p jaimi -- --snap snap/` (`stage-dial.png`).

## User interface

- Small by default, bigger only when asked. Glass, soft motion, pixel icons; no arrow or symbol characters in
  buttons (use a pixel icon or a word).
- Motion is short: 140 to 320 ms, ease-out. Things that appear rise a few pixels and fade in (`Reveal` in
  `ui/parts.slint`); pages slide (`Page`). Animate only while something changes, never in a loop that runs while
  Jaimi is idle.
- Check your change in both languages and both looks with `--snap`, and attach the pictures to the pull request.

## Privacy checklist for a pull request

- Does it write anything new to disk? Then it's listed in `docs/PLAN.md` section 8, and it's keywords, not text.
- Does it send anything anywhere? Then only when the user asked, only to the service they chose, and the settings
  page says so ("Who Jaimi talks to").
- Does it read the screen, the clipboard or the selection? Only when the user asked, and nothing is kept.

## License of contributions

Jaimi is dual licensed under the MIT license and the Apache License 2.0 ([`LICENSE-MIT`](LICENSE-MIT),
[`LICENSE-APACHE`](LICENSE-APACHE)). Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in Jaimi by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions. Code, art or data under other terms (like the font's OFL) stays in its own folder
with its license file beside it; say so in the pull request.
