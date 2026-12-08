//! When someone has started and stopped speaking, from the microphone's sound, so voice typing stops by itself after
//! a pause, without a second click.
//!
//! Everything is relative, because microphones and rooms differ a lot: a laptop's may peak at a hundredth of what a
//! headset gives, a fan may hum under everything, and many microphones hand over pure silence for a moment after
//! they open.
//!
//! - The sound first loses its lowest frequencies: a microphone's DC offset, mains hum, desk thumps.
//! - The room's noise is the quietest moment of the last second and a half (moments of pure digital silence don't
//!   count), so it follows a fan turning on, or a microphone that starts out silent.
//! - Speech starts with sound well above that noise. Once someone speaks, sound far below their own voice (a TV
//!   across the room) no longer counts as them either.
//! - A second of quiet after speaking: done.

use crate::SAMPLE_RATE;
use std::collections::VecDeque;

/// 30 ms frames.
const FRAME: usize = SAMPLE_RATE as usize * 30 / 1000;
/// The room's noise is the quietest frame of the last 1.5 s.
const NOISE_WINDOW: usize = 50;
/// Whether someone is still speaking is judged over 90 ms, so a single click doesn't count.
const SMOOTH: usize = 3;
/// Speech starts this far above the room's noise (dB)...
const START_ABOVE: f32 = 10.0;
/// ...in this many of the last five frames.
const START_FRAMES: usize = 3;
/// Still speaking while this far above the room's noise (dB)...
const KEEP_ABOVE: f32 = 6.0;
/// ...and no more than this far below the speaker's own voice (dB).
const BELOW_VOICE: f32 = 22.0;
/// The remembered voice level fades by this much per frame (about 3 dB a second), so a loud first word doesn't
/// make the quieter rest look like silence.
const VOICE_FADE: f32 = 0.1;
/// Quiet this long after speaking: done (about a second).
const END_QUIET: usize = 33;
/// Nothing said this long: give up.
const GIVE_UP: usize = 7 * 1000 / 30;
/// Never listen longer than this.
const LONGEST: usize = 30 * 1000 / 30;
/// Quieter than this (dB below full scale) is digital silence: a microphone starting up, or muted.
const SILENT: f32 = -90.0;
/// Quieter than this is never speech, however quiet the room.
const NEVER_SPEECH: f32 = -72.0;
/// The high-pass filter's coefficient: about 130 Hz at 16 kHz.
const HIGH_PASS: f32 = 0.95;
/// Kept before speech started and after it ended, so soft first and last sounds aren't cut (frames).
const PAD_BEFORE: usize = 15;
const PAD_AFTER: usize = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Listening, nothing said yet.
    Waiting,
    /// Someone is talking.
    Speaking,
    /// They stopped: transcribe what was heard.
    Done,
    /// Nobody said anything.
    Nothing,
}

#[derive(Default)]
pub struct Listen {
    /// filtered samples not yet a whole frame
    pending: Vec<f32>,
    /// the high-pass filter's last input and output
    last_in: f32,
    last_out: f32,
    frames: usize,
    /// recent frame levels (dB), without digital silence: their minimum is the room's noise
    noise: VecDeque<f32>,
    /// the last few frames' power, for the smoothed level
    power: VecDeque<f32>,
    /// which of the last five frames were loud enough to start speech
    recent: VecDeque<bool>,
    /// the speaker's voice level (dB), once they speak
    voice: Option<f32>,
    started_at: Option<usize>,
    last_voiced: usize,
    level: f32,
    state: Option<Heard>,
}

impl Listen {
    pub fn new() -> Self {
        Self::default()
    }

    /// More sound from the microphone (mono, 16 kHz). Returns what has been heard so far.
    pub fn push(&mut self, samples: &[f32]) -> Heard {
        for &x in samples {
            let y = HIGH_PASS * (self.last_out + x - self.last_in);
            (self.last_in, self.last_out) = (x, y);
            self.pending.push(y);
        }
        let mut start = 0;
        while self.pending.len() - start >= FRAME && !self.finished() {
            let s = &self.pending[start..start + FRAME];
            let power = s.iter().map(|x| x * x).sum::<f32>() / FRAME as f32;
            self.frame(power);
            start += FRAME;
        }
        self.pending.drain(..start);
        self.heard()
    }

    pub fn heard(&self) -> Heard {
        self.state.unwrap_or(Heard::Waiting)
    }

    fn finished(&self) -> bool {
        matches!(self.state, Some(Heard::Done | Heard::Nothing))
    }

    fn frame(&mut self, power: f32) {
        let i = self.frames;
        self.frames += 1;
        let db = decibels(power);
        let silent = db < SILENT;
        if !silent {
            self.noise.push_back(db);
            if self.noise.len() > NOISE_WINDOW {
                self.noise.pop_front();
            }
        }
        self.power.push_back(power);
        if self.power.len() > SMOOTH {
            self.power.pop_front();
        }
        let smooth = decibels(self.power.iter().sum::<f32>() / self.power.len() as f32);
        let noise = self.noise.iter().copied().reduce(f32::min);

        // the level meter: the room's noise is 0, 30 dB above it is 1; quick up, slower down
        let shown = noise.map_or(0.0, |n| ((db - n - 3.0) / 27.0).clamp(0.0, 1.0));
        self.level = if shown > self.level { shown } else { self.level * 0.8 + shown * 0.2 };

        let Some(noise) = noise else {
            // only silence so far
            if i >= GIVE_UP {
                self.state = Some(Heard::Nothing);
            }
            return;
        };
        match self.started_at {
            None => {
                let loud = !silent && db > (noise + START_ABOVE).max(NEVER_SPEECH);
                self.recent.push_back(loud);
                if self.recent.len() > 5 {
                    self.recent.pop_front();
                }
                if self.recent.iter().filter(|&&l| l).count() >= START_FRAMES {
                    self.started_at = Some(i);
                    self.last_voiced = i;
                    self.voice = Some(smooth);
                    self.state = Some(Heard::Speaking);
                } else if i >= GIVE_UP {
                    self.state = Some(Heard::Nothing);
                }
            }
            Some(_) => {
                let voice = self.voice.unwrap_or(smooth) - VOICE_FADE;
                let threshold = (noise + KEEP_ABOVE).max(voice - BELOW_VOICE).max(NEVER_SPEECH);
                if smooth > threshold {
                    self.last_voiced = i;
                    self.voice = Some(voice.max(smooth));
                } else {
                    self.voice = Some(voice);
                }
                if i - self.last_voiced >= END_QUIET || i >= LONGEST {
                    self.state = Some(Heard::Done);
                }
            }
        }
    }

    /// How loud it is now, 0 to 1, for a level meter.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// The samples worth transcribing, out of everything pushed: from a little before speech started to a little
    /// after it ended (`None` when nobody spoke). Speech that started within the first moments is kept from the very
    /// start: the room's noise wasn't known yet, so its first sounds may have gone unnoticed.
    pub fn speech(&self, all: usize) -> Option<std::ops::Range<usize>> {
        let s = self.started_at?;
        let from = if s < NOISE_WINDOW { 0 } else { s.saturating_sub(5 + PAD_BEFORE) * FRAME };
        let to = ((self.last_voiced + PAD_AFTER + 1) * FRAME).min(all);
        (from < to).then_some(from..to)
    }
}

fn decibels(power: f32) -> f32 {
    10.0 * (power + 1e-12).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = SAMPLE_RATE as f32;

    /// Made-up sounds, repeatable.
    struct Make {
        seed: u32,
    }

    impl Make {
        fn noise(&mut self) -> f32 {
            self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((self.seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 3.46 // about -1..1 RMS 1
        }

        /// Room noise at `db` RMS.
        fn room(&mut self, secs: f32, db: f32) -> Vec<f32> {
            let amp = 10f32.powf(db / 20.0);
            (0..(secs * RATE) as usize).map(|_| self.noise() * amp).collect()
        }

        /// Something like talking at `db` RMS: a voice (140 Hz and its harmonics) in syllables of a quarter second
        /// that dip between them, with a little breath.
        fn talk(&mut self, secs: f32, db: f32) -> Vec<f32> {
            let mut s: Vec<f32> = (0..(secs * RATE) as usize)
                .map(|i| {
                    let t = i as f32 / RATE;
                    let syllable = (t % 0.25) / 0.25;
                    let env =
                        if syllable < 0.76 { (syllable / 0.76 * std::f32::consts::PI).sin().max(0.15) } else { 0.1 };
                    let voice: f32 =
                        (1..12).map(|k| (t * 140.0 * k as f32 * std::f32::consts::TAU).sin() / k as f32).sum();
                    env * (voice + 0.3 * self.noise())
                })
                .collect();
            let rms = (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt();
            let gain = 10f32.powf(db / 20.0) / rms.max(1e-9);
            s.iter_mut().for_each(|x| *x *= gain);
            s
        }
    }

    fn mix(a: &mut [f32], b: &[f32]) {
        for (x, y) in a.iter_mut().zip(b) {
            *x += y;
        }
    }

    /// Feed `s` in microphone-sized pieces; what was heard, in order, with the second each began.
    fn run(s: &[f32]) -> (Listen, Vec<(Heard, f32)>) {
        let mut l = Listen::new();
        let mut seen: Vec<(Heard, f32)> = vec![];
        for (n, chunk) in s.chunks(1600).enumerate() {
            let h = l.push(chunk);
            if seen.last().map(|s| s.0) != Some(h) {
                seen.push((h, (n + 1) as f32 * 0.1));
            }
        }
        (l, seen)
    }

    fn states(seen: &[(Heard, f32)]) -> Vec<Heard> {
        seen.iter().map(|s| s.0).collect()
    }

    fn when(seen: &[(Heard, f32)], h: Heard) -> f32 {
        seen.iter().find(|s| s.0 == h).map(|s| s.1).unwrap_or(f32::NAN)
    }

    /// `parts`: (seconds, talking level or None) over room noise at `room` dB.
    fn scene(m: &mut Make, room: f32, parts: &[(f32, Option<f32>)]) -> Vec<f32> {
        let mut s = vec![];
        for &(secs, talk) in parts {
            let mut part = m.room(secs, room);
            if let Some(db) = talk {
                mix(&mut part, &m.talk(secs, db));
            }
            s.extend(part);
        }
        s
    }

    #[test]
    fn speech_then_a_pause_is_done_about_a_second_later() {
        let mut m = Make { seed: 7 };
        let s = scene(&mut m, -60.0, &[(2.0, None), (2.0, Some(-25.0)), (2.5, None)]);
        let (l, seen) = run(&s);
        assert_eq!(states(&seen), [Heard::Waiting, Heard::Speaking, Heard::Done]);
        let done = when(&seen, Heard::Done);
        assert!((4.8..=5.4).contains(&done), "done at {done}");
        let r = l.speech(s.len()).unwrap();
        assert!(r.start > 20_000 && r.start < 32_000, "{r:?}");
        assert!(r.end > 64_000 && r.end < 74_000, "{r:?}");
    }

    /// The bug from the first try on a real computer: a microphone that hands over pure silence for its first
    /// moment made the room seem silent, and the room's hiss then sounded like someone talking forever.
    #[test]
    fn a_microphone_that_starts_silent() {
        let mut m = Make { seed: 3 };
        let mut s = vec![0.0; 3_200];
        s.extend(scene(&mut m, -52.0, &[(1.0, None), (2.0, Some(-30.0)), (2.5, None)]));
        let (_, seen) = run(&s);
        assert_eq!(states(&seen), [Heard::Waiting, Heard::Speaking, Heard::Done]);
        let done = when(&seen, Heard::Done);
        assert!((4.0..=4.6).contains(&done), "done at {done}");
    }

    #[test]
    fn dc_offset_and_mains_hum() {
        let mut m = Make { seed: 11 };
        let mut s = scene(&mut m, -55.0, &[(1.5, None), (2.0, Some(-28.0)), (2.5, None)]);
        for (i, x) in s.iter_mut().enumerate() {
            *x += 0.05 + 0.02 * (i as f32 / RATE * 50.0 * std::f32::consts::TAU).sin();
        }
        let (_, seen) = run(&s);
        assert_eq!(states(&seen), [Heard::Waiting, Heard::Speaking, Heard::Done]);
        assert!(when(&seen, Heard::Done) < 5.2);
    }

    #[test]
    fn talking_right_away_keeps_the_start() {
        let mut m = Make { seed: 5 };
        let s = scene(&mut m, -58.0, &[(2.0, Some(-24.0)), (2.0, None)]);
        let (l, seen) = run(&s);
        assert_eq!(*states(&seen).last().unwrap(), Heard::Done);
        assert_eq!(l.speech(s.len()).unwrap().start, 0);
    }

    #[test]
    fn a_noisy_room() {
        // a fan only 15 dB under the voice
        let mut m = Make { seed: 9 };
        let s = scene(&mut m, -40.0, &[(1.5, None), (2.0, Some(-25.0)), (2.5, None)]);
        let (_, seen) = run(&s);
        assert_eq!(states(&seen), [Heard::Waiting, Heard::Speaking, Heard::Done]);
        assert!(when(&seen, Heard::Done) < 5.2);
    }

    #[test]
    fn someone_talking_quietly_across_the_room() {
        let mut m = Make { seed: 13 };
        let mut s = scene(&mut m, -65.0, &[(1.5, None), (2.0, Some(-22.0)), (3.0, None)]);
        // a TV, 30 dB under the speaker, the whole time
        let tv = m.talk(6.5, -52.0);
        mix(&mut s, &tv);
        let (_, seen) = run(&s);
        assert_eq!(*states(&seen).last().unwrap(), Heard::Done);
        let done = when(&seen, Heard::Done);
        assert!(done < 5.2, "done at {done}");
    }

    #[test]
    fn a_short_pause_in_the_middle_keeps_listening() {
        let mut m = Make { seed: 2 };
        let s = scene(&mut m, -60.0, &[(1.5, None), (1.0, Some(-25.0)), (0.6, None), (1.0, Some(-25.0)), (0.5, None)]);
        let (_, seen) = run(&s);
        assert_eq!(states(&seen), [Heard::Waiting, Heard::Speaking]);
    }

    #[test]
    fn a_loud_first_word_does_not_cut_off_the_quieter_rest() {
        let mut m = Make { seed: 4 };
        let s = scene(&mut m, -60.0, &[(1.5, None), (0.5, Some(-12.0)), (2.0, Some(-30.0)), (0.5, None)]);
        let (_, seen) = run(&s);
        assert_eq!(states(&seen), [Heard::Waiting, Heard::Speaking]);
    }

    #[test]
    fn nothing_said_gives_up() {
        let mut m = Make { seed: 1 };
        let (l, seen) = run(&m.room(8.0, -55.0));
        assert_eq!(states(&seen), [Heard::Waiting, Heard::Nothing]);
        assert_eq!(l.speech(8 * 16_000), None);
        // a muted microphone: only digital silence
        let (_, seen) = run(&[0.0; 8 * 16_000]);
        assert_eq!(states(&seen), [Heard::Waiting, Heard::Nothing]);
    }

    #[test]
    fn a_steady_hum_is_not_speech_but_talking_over_it_is() {
        let tone = |secs: f32, amp: f32| (0..(secs * RATE) as usize).map(move |i| amp * (i as f32 * 0.07).sin());
        let (_, seen) = run(&tone(3.0, 0.03).collect::<Vec<_>>());
        assert_eq!(states(&seen), [Heard::Waiting]);
        let mut m = Make { seed: 6 };
        let mut s: Vec<f32> = tone(5.0, 0.03).collect();
        let mut talk = vec![0.0; 24_000];
        talk.extend(m.talk(1.0, -14.0));
        mix(&mut s, &talk);
        let (_, seen) = run(&s);
        assert_eq!(states(&seen), [Heard::Waiting, Heard::Speaking, Heard::Done]);
    }

    #[test]
    fn a_click_is_not_speech() {
        let mut m = Make { seed: 8 };
        let mut s = m.room(3.0, -60.0);
        for x in &mut s[16_000..16_200] {
            *x += 0.5;
        }
        let (_, seen) = run(&s);
        assert_eq!(states(&seen), [Heard::Waiting]);
    }

    #[test]
    fn the_level_follows_the_sound() {
        let mut m = Make { seed: 1 };
        let mut l = Listen::new();
        l.push(&m.room(0.6, -60.0));
        let quiet = l.level();
        l.push(&m.talk(0.3, -25.0));
        assert!(l.level() > quiet + 0.5, "{quiet} {}", l.level());
    }
}
