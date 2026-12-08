//! Reading text aloud with Jaimi's own voices (own_voice.rs; not Windows' Narrator voices), and choosing them in the
//! settings.

use super::*;

/// The speed choices in the settings: slower, normal, faster.
pub(super) const SPEEDS: [f64; 3] = [0.8, 1.0, 1.3];
/// The tone choices: the voice's own, brighter, cute (higher).
pub(super) const PITCHES: [f64; 3] = [1.0, 1.15, 1.3];

/// Which of `choices` is closest to `v`.
fn nearest(choices: &[f64], v: f64) -> i32 {
    choices.iter().enumerate().min_by(|a, b| (a.1 - v).abs().total_cmp(&(b.1 - v).abs())).map_or(0, |(i, _)| i as i32)
}

/// What a voice says when it's picked, in its own language.
fn sample(thai: bool) -> &'static str {
    if thai {
        "สวัสดี ไจ๋มิจะอ่านออกเสียงด้วยเสียงนี้"
    } else {
        "Hi, I'm Jaimi. This is how I'll read aloud."
    }
}

impl App {
    pub(super) fn speech_prefs(&self) -> os::SpeechPrefs {
        let c = self.cfg.borrow();
        os::SpeechPrefs {
            thai: c.voice_th.clone(),
            english: c.voice_en.clone(),
            rate: c.speech_rate,
            pitch: c.voice_pitch,
        }
    }

    /// The reading aloud settings: each language's voices (first "Automatic"), the chosen ones, the speed.
    pub(super) fn fill_voices(&self) {
        let Some(p) = self.panel.get() else { return };
        let (th, en) = if own_voice::ready() { own_voice::voices() } else { (vec![], vec![]) };
        let c = self.cfg.borrow().clone();
        let fill = |list: &[(String, String)], chosen: &str| -> (Vec<SharedString>, i32) {
            if list.is_empty() {
                return (vec![], 0);
            }
            let names = std::iter::once(tr!("Automatic").into()).chain(list.iter().map(|(_, l)| l.into()));
            let at = list.iter().position(|(id, _)| id == chosen).map_or(0, |i| i as i32 + 1);
            (names.collect(), at)
        };
        let (names, at) = fill(&th, &c.voice_th);
        p.set_thai_voices(ModelRc::new(VecModel::from(names)));
        p.set_thai_voice(at);
        let (names, at) = fill(&en, &c.voice_en);
        p.set_english_voices(ModelRc::new(VecModel::from(names)));
        p.set_english_voice(at);
        p.set_speech_speed(nearest(&SPEEDS, c.speech_rate));
        p.set_voice_tone(nearest(&PITCHES, c.voice_pitch));
        p.set_voice_status(
            if own_voice::ready() {
                tr!("English inside Thai text is read with the English voice.")
            } else {
                tr!("Jaimi reads aloud with its own voices, a one-time download below.")
            }
            .into(),
        );
        *self.voice_ids.borrow_mut() =
            (th.into_iter().map(|(id, _)| id).collect(), en.into_iter().map(|(id, _)| id).collect());
    }

    /// A voice was picked in the settings (`index` 0 = Automatic): keep it and let it say hello.
    pub(super) fn pick_voice(&self, thai: bool, index: usize) {
        let id = {
            let ids = self.voice_ids.borrow();
            let list = if thai { &ids.0 } else { &ids.1 };
            index.checked_sub(1).and_then(|i| list.get(i)).cloned().unwrap_or_default()
        };
        {
            let mut c = self.cfg.borrow_mut();
            if thai {
                c.voice_th = id;
            } else {
                c.voice_en = id;
            }
        }
        self.save_cfg();
        self.preview_voice(thai);
    }

    pub(super) fn set_speech_speed(&self, index: usize) {
        self.cfg.borrow_mut().speech_rate = SPEEDS.get(index).copied().unwrap_or(1.0);
        self.save_cfg();
        self.preview_in_language();
    }

    pub(super) fn set_voice_tone(&self, index: usize) {
        self.cfg.borrow_mut().voice_pitch = PITCHES.get(index).copied().unwrap_or(1.0);
        self.save_cfg();
        self.preview_in_language();
    }

    /// The sample in the interface's language.
    pub(super) fn preview_in_language(&self) {
        self.preview_voice(i18n::current() == Lang::Th);
    }

    /// Say the sample sentence with the chosen voice for that language.
    pub(super) fn preview_voice(&self, thai: bool) {
        self.speak(sample(thai));
    }

    pub(super) fn speak_selection(&self, sel: Option<String>) {
        match sel {
            Some(t) => self.speak(&t),
            None => {
                let last = self.last_answer.borrow().clone();
                if last.is_empty() {
                    self.show_bubble(
                        "",
                        &tr!("Select some text first, then press {}", Hotkey::Speak.label()),
                        "",
                        &[],
                        BubbleFor::Info,
                    );
                } else {
                    self.speak(&last);
                }
            }
        }
    }

    pub(super) fn speak(&self, text: &str) {
        let text: String = text.trim().chars().take(3000).collect();
        if text.is_empty() {
            return;
        }
        if !self.speak_quietly(&text) {
            self.show_bubble(
                tr!("No voice yet"),
                tr!("Jaimi reads aloud with its own voices, Thai and English. They're a one-time download (about 57 MB)."),
                "",
                &[Act::OwnVoices],
                BubbleFor::NoVoice,
            );
        }
    }

    /// Read aloud if Jaimi can, saying nothing otherwise (a reminder still shows). True when it's reading.
    pub(super) fn speak_quietly(&self, text: &str) -> bool {
        if !self.can_speak() {
            return false;
        }
        let id = self.speech_id.get() + 1;
        self.speech_id.set(id);
        own_voice::speak(text, &self.speech_prefs(), id);
        self.flags.speaking.set(id);
        self.learn("tts");
        self.refresh_state();
        true
    }

    pub(super) fn stop_speaking(&self) {
        own_voice::stop();
        self.flags.speaking.set(0);
        self.refresh_state();
    }
}
