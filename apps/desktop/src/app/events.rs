//! What the OS and the user's shortcuts ask for: the right-click and tray menu, hotkeys, tray clicks.

use super::*;

impl App {
    pub(super) fn show_menu(&self) {
        self.close_dial_now();
        let cfg = self.cfg.borrow().clone();
        let docked = self.docked_edge().is_some();
        let hk = |h: Hotkey| {
            if self.hotkeys.borrow().iter().any(|(k, ok)| *k == h && *ok) {
                format!("\t{}", h.label())
            } else {
                String::new()
            }
        };
        let themes = sprite::THEMES
            .iter()
            .enumerate()
            .map(|(i, t)| MenuItem::check(100 + i as u32, theme_name(t), cfg.theme == *t))
            .collect();
        let items = vec![
            MenuItem::item(1, format!("{}{}", tr!("Ask Jaimi"), hk(Hotkey::Ask))),
            MenuItem::item(2, format!("{}{}", tr!("Look up the selected word"), hk(Hotkey::Lookup))),
            MenuItem::item(3, format!("{}{}", tr!("Read the selection aloud"), hk(Hotkey::Speak))),
            MenuItem::item(12, format!("{}{}", tr!("Fix keyboard language"), hk(Hotkey::Fix))),
            MenuItem::item(14, format!("{}{}", tr!("Speak instead of typing"), hk(Hotkey::Talk))),
            MenuItem::Separator,
            MenuItem::item(13, tr!("Everyday tools")),
            MenuItem::item(4, tr!("Reminders and notes")),
            MenuItem::item(5, tr!("Memory")),
            MenuItem::item(6, tr!("Settings")),
            MenuItem::Separator,
            MenuItem::item(7, if docked { tr!("Come out of the edge") } else { tr!("Tuck into the screen edge") }),
            MenuItem::check(11, tr!("Tuck into the screen edge when idle"), cfg.auto_tuck),
            MenuItem::check(8, tr!("Do not disturb"), cfg.quiet),
            MenuItem::Sub { text: tr!("Jaimi's color").into(), items: themes },
            MenuItem::item(
                9,
                if cfg.hidden { tr!("Show Jaimi") } else { tr!("Hide Jaimi (the tray icon brings it back)") },
            ),
            MenuItem::Separator,
            MenuItem::item(10, tr!("Quit Jaimi")),
        ];
        let Some(id) = os::menu(&items) else { return };
        match id {
            1 => self.open_panel(0),
            2 => self.on_hotkey(Hotkey::Lookup),
            3 => self.on_hotkey(Hotkey::Speak),
            4 => self.open_panel(1),
            5 => self.open_panel(2),
            6 => self.open_panel(3),
            7 if docked => self.pop_out(),
            7 => self.tuck(),
            8 => {
                let q = !cfg.quiet;
                self.cfg.borrow_mut().quiet = q;
                self.save_cfg();
                self.refresh_state();
            }
            9 => self.set_hidden(!cfg.hidden),
            10 => self.quit(),
            11 => self.set_auto_tuck(!cfg.auto_tuck),
            12 => self.on_hotkey(Hotkey::Fix),
            13 => self.open_panel(4),
            14 => self.toggle_voice(),
            t @ 100..=199 => {
                if let Some(name) = sprite::THEMES.get((t - 100) as usize) {
                    self.set_theme(name);
                }
            }
            _ => {}
        }
    }

    pub(super) fn set_auto_tuck(&self, on: bool) {
        self.cfg.borrow_mut().auto_tuck = on;
        self.save_cfg();
        self.idle_restart();
        if let Some(p) = self.panel.get() {
            p.set_auto_tuck(on);
        }
    }

    pub(super) fn on_os_event(&self, ev: OsEvent) {
        match ev {
            OsEvent::Hotkey(h) => self.on_hotkey(h),
            // opened again, or the tray icon: Jaimi first (small), the panel only when Jaimi is already out
            OsEvent::TrayClick | OsEvent::Summoned => {
                if self.cfg.borrow().hidden {
                    self.set_hidden(false);
                    self.call_out();
                } else if self.docked_edge().is_some() || ev == OsEvent::Summoned {
                    self.call_out();
                } else {
                    self.toggle_panel();
                }
            }
            OsEvent::TrayMenu => self.show_menu(),
            OsEvent::Quit => self.shutdown(),
            OsEvent::Deactivated(_) => {}
            OsEvent::Music(now) => self.on_music(now),
            OsEvent::Volume(level) => self.on_volume(level),
            OsEvent::SpeechDone(id) => {
                if self.flags.speaking.get() == id {
                    self.flags.speaking.set(0);
                    self.refresh_state();
                    self.idle_restart();
                }
            }
        }
    }

    pub(super) fn on_hotkey(&self, h: Hotkey) {
        match h {
            Hotkey::Ask => self.toggle_panel(),
            Hotkey::Lookup => os::copy_selection(|sel| with_app(|a| a.lookup_selection(sel))),
            Hotkey::Speak => {
                if self.flags.speaking.get() != 0 {
                    self.stop_speaking();
                } else {
                    os::copy_selection(|sel| with_app(|a| a.speak_selection(sel)));
                }
            }
            Hotkey::Fix => os::copy_selection(|sel| with_app(|a| a.fix_selection(sel))),
            Hotkey::Talk => self.toggle_voice(),
        }
    }
}
