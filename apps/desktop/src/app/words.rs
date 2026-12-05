//! Words: the dictionary (typed in the panel or selected in any app), and text typed with the wrong keyboard
//! layout.

use super::*;

impl App {
    pub(super) fn dict(&self) -> Option<&Dict> {
        self.dict.get_or_init(|| self.dirs.dictionary().and_then(|p| Dict::open(p).ok())).as_ref()
    }

    /// (title, body, what to read aloud) for a word, or None when the pack doesn't have it.
    pub(super) fn look_up(&self, word: &str) -> Option<(String, String, String, String)> {
        let l = self.dict()?.lookup(word).ok()??;
        let mut senses = vec![];
        for h in &l.hits {
            let s = match l.lang {
                jaimi_dict::Lang::Th => format!("{} {}", h.pos, h.text),
                jaimi_dict::Lang::En => format!("{}  ({})", h.text, h.pos),
            };
            if !senses.contains(&s) {
                senses.push(s);
            }
            if senses.len() == 4 {
                break;
            }
        }
        let title = match (l.lang, l.hits.first()) {
            (jaimi_dict::Lang::Th, Some(h)) if !h.extra.is_empty() => format!("{}  {}", l.word, h.extra),
            _ => l.word.clone(),
        };
        let speak = l.word.clone();
        if self.cfg.borrow().learn {
            let d = today(now()).date;
            self.with_memory(|m| m.words.looked_up(&l.word, d));
        }
        self.learn("dict");
        Some((l.word, title, senses.join("\n"), speak))
    }

    pub(super) fn define(&self, word: &str) {
        match self.look_up(word) {
            Some((_, title, body, _)) => {
                self.say(ChatLine {
                    title: title.into(),
                    body: body.into(),
                    note: dict_credit().into(),
                    speakable: true,
                    ..Default::default()
                });
                self.player.borrow_mut().once("happy");
            }
            None if self.ai_settings().is_some() => self.ask_ai(&tr!("What does \"{}\" mean?", word)),
            None if self.dict().is_none() => {
                self.reply(tr!("No dictionary pack yet. Put a .jdict file next to jaimi.exe and try again."))
            }
            None => self.reply(tr!("\"{}\" isn't in the dictionary. With an AI set up, Jaimi can look further.", word)),
        }
    }

    pub(super) fn lookup_selection(&self, sel: Option<String>) {
        let Some(word) = sel.map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")) else {
            self.show_bubble(
                "",
                &tr!("Select a word first, then press {}", Hotkey::Lookup.label()),
                "",
                &[],
                BubbleFor::Info,
            );
            return;
        };
        let word: String = word.chars().take(60).collect();
        match self.look_up(&word) {
            Some((w, title, body, speak)) => {
                self.show_bubble(
                    &title,
                    &body,
                    dict_credit(),
                    &[Act::Listen, Act::OpenPanel],
                    BubbleFor::Word { word: w, speak, title: title.clone(), body: body.clone() },
                );
                self.player.borrow_mut().once("happy");
            }
            None if self.dict().is_none() => self.show_bubble(
                tr!("No dictionary yet"),
                tr!("Put a .jdict file next to jaimi.exe and try again."),
                "",
                &[],
                BubbleFor::Info,
            ),
            None if self.ai_settings().is_some() => self.show_bubble(
                &word,
                tr!("Not in the dictionary"),
                "",
                &[Act::AskAi],
                BubbleFor::NotFound(word.clone()),
            ),
            None => self.show_bubble(&word, tr!("Not in the dictionary"), "", &[], BubbleFor::Info),
        }
    }

    /// Text typed with the wrong keyboard layout (Thai letters from English keys, or the other way round): type it
    /// again, the right way, over the selection.
    pub(super) fn fix_selection(&self, sel: Option<String>) {
        let Some(text) = sel.filter(|s| !s.trim().is_empty() && s.chars().count() <= 2000) else {
            self.show_bubble(
                "",
                &tr!("Select the text first, then press {}", Hotkey::Fix.label()),
                "",
                &[],
                BubbleFor::Info,
            );
            return;
        };
        let fixed = jaimi_tools::text::fix_layout(&text);
        if fixed == text {
            self.show_bubble("", tr!("That looks right already."), "", &[], BubbleFor::Info);
            return;
        }
        os::paste_text(&fixed);
        self.learn("fix");
        self.player.borrow_mut().once("happy");
        self.refresh_state();
    }
}
