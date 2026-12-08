//! What the user sent before, for Up and Down in the chat box, the way a terminal or a chat app does it: Up shows
//! the previous message, Down goes back towards the newest, and past the newest is what was being typed.
//!
//! Full sentences, so they live in memory only, like the conversation, and are forgotten with it (`clear`, when the
//! session ends). Nothing here is written to disk.

/// Older messages are dropped past this many.
const KEEP: usize = 50;

#[derive(Default)]
pub struct Recall {
    /// Oldest first, each once.
    sent: Vec<String>,
    /// While stepping: which message the box shows.
    at: Option<usize>,
    /// What was in the box before stepping started, to give back after the newest.
    draft: String,
}

impl Recall {
    /// A message was sent: it becomes the newest (moved there if it was sent before), and stepping starts over.
    pub fn push(&mut self, text: &str) {
        self.at = None;
        self.draft.clear();
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.sent.retain(|s| s != text);
        self.sent.push(text.to_string());
        if self.sent.len() > KEEP {
            self.sent.remove(0);
        }
    }

    /// Up (`back`) or Down (not `back`) with `current` in the box: what the box should hold now, or `None` when the
    /// key isn't for history (nothing sent yet, or Down while not stepping), so the text box handles it as usual.
    pub fn step(&mut self, back: bool, current: &str) -> Option<String> {
        // Still showing the message we put there? If it was edited (or something else filled the box), the edit is
        // the new draft and stepping starts again from the newest.
        let at = self.at.filter(|&i| self.sent.get(i).is_some_and(|s| s == current));
        let next = if back {
            match at {
                Some(i) => i.saturating_sub(1),
                None if self.sent.is_empty() => return None,
                None => {
                    self.draft = current.to_string();
                    self.sent.len() - 1
                }
            }
        } else {
            let i = at?;
            if i + 1 == self.sent.len() {
                self.at = None;
                return Some(std::mem::take(&mut self.draft));
            }
            i + 1
        };
        self.at = Some(next);
        Some(self.sent[next].clone())
    }

    /// Forget everything (the conversation ended).
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(texts: &[&str]) -> Recall {
        let mut r = Recall::default();
        for t in texts {
            r.push(t);
        }
        r
    }

    #[test]
    fn up_goes_back_down_comes_forward_and_returns_the_draft() {
        let mut r = sent(&["timer 5 min", "define book", "ตั้งเวลา 10 นาที"]);
        assert_eq!(r.step(true, "half typed").as_deref(), Some("ตั้งเวลา 10 นาที"));
        assert_eq!(r.step(true, "ตั้งเวลา 10 นาที").as_deref(), Some("define book"));
        assert_eq!(r.step(true, "define book").as_deref(), Some("timer 5 min"));
        // the oldest stays put
        assert_eq!(r.step(true, "timer 5 min").as_deref(), Some("timer 5 min"));
        assert_eq!(r.step(false, "timer 5 min").as_deref(), Some("define book"));
        assert_eq!(r.step(false, "define book").as_deref(), Some("ตั้งเวลา 10 นาที"));
        assert_eq!(r.step(false, "ตั้งเวลา 10 นาที").as_deref(), Some("half typed"));
        // back at the draft: Down is the text box's again
        assert_eq!(r.step(false, "half typed"), None);
    }

    #[test]
    fn nothing_sent_leaves_the_keys_alone() {
        let mut r = Recall::default();
        assert_eq!(r.step(true, ""), None);
        assert_eq!(r.step(false, ""), None);
    }

    #[test]
    fn an_edited_message_becomes_the_draft() {
        let mut r = sent(&["a", "b"]);
        assert_eq!(r.step(true, "").as_deref(), Some("b"));
        // edited "b" into "bc": Down isn't history any more, and Up starts again from the newest
        assert_eq!(r.step(false, "bc"), None);
        assert_eq!(r.step(true, "bc").as_deref(), Some("b"));
        assert_eq!(r.step(false, "b").as_deref(), Some("bc"));
    }

    #[test]
    fn sending_again_moves_it_to_the_newest_once() {
        let mut r = sent(&["a", "b", "a", "  ", "c"]);
        let mut seen = vec![];
        let mut cur = String::new();
        while let Some(t) = r.step(true, &cur) {
            if seen.last() == Some(&t) {
                break;
            }
            seen.push(t.clone());
            cur = t;
        }
        assert_eq!(seen, ["c", "a", "b"]);
    }

    #[test]
    fn keeps_only_the_newest() {
        let mut r = Recall::default();
        for i in 0..KEEP + 10 {
            r.push(&i.to_string());
        }
        assert_eq!(r.sent.len(), KEEP);
        assert_eq!(r.sent[0], "10");
        r.clear();
        assert_eq!(r.step(true, ""), None);
    }
}
