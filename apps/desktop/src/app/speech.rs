//! Reading text aloud with the voices Windows has.

use super::*;

impl App {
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
        let id = self.speech_id.get() + 1;
        self.speech_id.set(id);
        if os::speak(&text, id) {
            self.flags.speaking.set(id);
            self.learn("tts");
            self.refresh_state();
        } else {
            self.show_bubble(
                if os::has_thai(&text) { tr!("No Thai voice yet") } else { tr!("No voice yet") },
                tr!("Add one in Windows Settings / Time and language / Speech / Add voices."),
                "",
                &[Act::VoiceSettings],
                BubbleFor::NoVoice,
            );
        }
    }

    pub(super) fn stop_speaking(&self) {
        os::stop_speaking();
        self.flags.speaking.set(0);
        self.refresh_state();
    }
}
