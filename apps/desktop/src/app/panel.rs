//! The panel: Jaimi's speech bubble to talk in, with its reminders, memory, settings and tools pages.

use super::*;

/// The settings' AI choices, in their order there, as the config names them.
const PROVIDERS: [&str; 4] = ["", "local", "claude", "openai"];

impl App {
    pub(super) fn panel(&self) -> &Panel {
        self.panel.get_or_init(|| {
            os::next_window(Kind::Panel);
            let p = Panel::new().expect("panel window");
            icons::install!(p);
            p.set_lines(ModelRc::from(self.chat.clone()));
            p.set_avatar(self.player.borrow().avatar());
            // Alt+F4 on the panel: close it the usual way
            p.window().on_close_requested(|| {
                slint::Timer::single_shot(Duration::ZERO, || with_app(|a| a.close_panel()));
                slint::CloseRequestResponse::KeepWindowShown
            });
            self.wire_panel(&p);
            p
        })
    }

    pub(super) fn wire_panel(&self, p: &Panel) {
        p.set_skills(self.skill_rows());
        p.on_skill_share(|i| with_app(|a| a.share_skill(i as usize)));
        p.on_skill_delete(|i| with_app(|a| a.delete_skill(i as usize)));
        p.on_submit(|t| {
            let t = t.to_string();
            slint::Timer::single_shot(Duration::ZERO, move || with_app(|a| a.submit(&t, false)));
        });
        p.on_recall(|back| {
            let mut done = false;
            with_app(|a| done = a.recall(back));
            done
        });
        p.on_mic(|| slint::Timer::single_shot(Duration::ZERO, || with_app(|a| a.toggle_voice())));
        p.on_voice_pack(|what| {
            let what = what.to_string();
            with_app(|a| a.voice_pack(&what))
        });
        p.on_own_voice(|what| {
            let what = what.to_string();
            // after this event: removing waits a moment for the voices to be let go
            slint::Timer::single_shot(Duration::ZERO, move || with_app(|a| a.own_voice_pack(&what)));
        });
        p.on_local_ai(|what| {
            let what = what.to_string();
            with_app(|a| a.local_ai_pack(&what))
        });
        p.on_pick_local_model(|i| with_app(|a| a.pick_local_model(i.max(0) as usize)));
        p.on_typing_started(|| with_app(|a| a.warm_local_ai()));
        p.on_dismiss(|| slint::Timer::single_shot(Duration::ZERO, || with_app(|a| a.close_panel())));
        p.on_page_changed(|i| with_app(|a| a.fill_page(i)));
        p.on_speak_line(|i| {
            with_app(|a| {
                if let Some(l) = a.chat.row_data(i as usize) {
                    a.speak(&format!("{}\n{}", l.title, l.body));
                }
            })
        });
        p.on_copy_line(|i| {
            with_app(|a| {
                if let Some(l) = a.chat.row_data(i as usize) {
                    let text = if !l.copy.is_empty() {
                        l.copy.to_string()
                    } else if l.title.is_empty() {
                        l.body.to_string()
                    } else {
                        format!("{}\n{}", l.title, l.body)
                    };
                    os::set_clipboard_text(&text);
                }
            })
        });
        p.on_open_link(|url| {
            with_app(|a| match url.as_str() {
                "settings" => {
                    if let Some(p) = a.panel.get() {
                        p.set_page(3);
                    }
                    a.fill_page(3);
                }
                "voice-download" => a.install_voice(),
                "ai-download" => a.install_local_ai(),
                "mic-privacy" => os::open("ms-settings:privacy-microphone"),
                u if u.starts_with("undo-notice:") => {
                    if let Ok(id) = u["undo-notice:".len()..].parse() {
                        a.undo_notice(id);
                    }
                }
                u if u.starts_with("yearly:") => a.add_yearly(&u["yearly:".len()..]),
                "skill-save" => a.save_skill(),
                "skill-keep" => a.ask_skill_name(),
                "skill-from-question" => a.skill_from_question(),
                "cancel-all" => a.cancel_all(),
                u => os::open(u),
            })
        });
        p.on_cancel_alarm(|id| {
            with_app(|a| {
                a.schedule.borrow_mut().cancel(id as u32);
                a.save_schedule();
                a.check_alarms();
                a.fill_page(1);
            })
        });
        p.on_quick_timer(|m| {
            with_app(|a| {
                let secs = m as u32 * 60;
                a.add_alarm(now().unix + secs as i64, true, &duration_text(secs));
                a.learn("timer");
                a.player.borrow_mut().once("happy");
                a.fill_page(1);
            })
        });
        p.on_tick_off(|l, i| {
            with_app(|a| {
                let list = if l == 0 { List::Shopping } else { List::Todo };
                a.lists.borrow_mut().remove_at(list, i as usize);
                a.save_lists();
                a.fill_page(1);
            })
        });
        p.on_delete_note(|i| {
            with_app(|a| {
                a.notes.borrow_mut().remove(i as usize);
                a.save_notes();
                a.fill_page(1);
            })
        });
        p.on_toggled(|name, on| {
            with_app(|a| {
                {
                    let mut c = a.cfg.borrow_mut();
                    match name.as_str() {
                        "learn" => c.learn = on,
                        "share-memory" => c.share_memory = on,
                        "notice" => c.notice = on,
                        "speak-answers" => c.speak_answers = on,
                        "start-sound" => c.start_sound = on,
                        "music" => c.music = on,
                        _ => {}
                    }
                }
                match name.as_str() {
                    "autostart" => os::set_autostart(on),
                    "auto-tuck" => a.set_auto_tuck(on),
                    "music" => {
                        a.watch_music();
                        a.refresh_state();
                    }
                    _ => {}
                }
                a.save_cfg();
            })
        });
        p.on_open_memory(|| with_app(|a| os::open(&a.dirs.memory().display().to_string())));
        p.on_forget_all(|| {
            with_app(|a| {
                if a.flags.confirm_forget.replace(false) {
                    if let Some(m) = a.memory.borrow_mut().as_mut() {
                        let _ = m.forget_all();
                    }
                } else {
                    a.flags.confirm_forget.set(true);
                }
                a.fill_page(2);
            })
        });
        p.on_set_language(|i| with_app(|a| a.set_language(Lang::ALL.get(i as usize).copied().unwrap_or_default())));
        p.on_set_theme(|t| {
            let t = t.to_string();
            with_app(|a| a.set_theme(&t))
        });
        p.on_set_fps(|i| {
            with_app(|a| {
                let fps = FPS_CHOICES.get(i as usize).copied().unwrap_or(60);
                a.cfg.borrow_mut().fps = fps;
                a.save_cfg();
                os::set_frame_rate(fps);
            })
        });
        p.on_set_provider(|i| {
            with_app(|a| {
                a.cfg.borrow_mut().ai.provider = PROVIDERS.get(i as usize).copied().unwrap_or("").into();
                a.save_cfg();
                a.fill_settings();
            })
        });
        p.on_save_key(|k| {
            with_app(|a| {
                let name = a.cfg.borrow().ai.provider.clone();
                if name.is_empty() {
                    return;
                }
                let ok = os::set_secret(&name, k.trim());
                if let Some(p) = a.panel.get() {
                    p.set_key_draft("".into());
                }
                a.fill_settings();
                if !ok
                    && let Some(p) = a.panel.get() {
                        p.set_key_status(
                            tr!("Couldn't keep the key on this computer. Use the ANTHROPIC_API_KEY or OPENAI_API_KEY environment variable instead.").into(),
                        );
                    }
            })
        });
        p.on_save_model(|m| {
            with_app(|a| {
                a.cfg.borrow_mut().ai.model = m.trim().to_string();
                a.save_cfg();
            })
        });
        p.on_save_base_url(|u| {
            with_app(|a| {
                a.cfg.borrow_mut().ai.base_url = u.trim().to_string();
                a.save_cfg();
            })
        });
        p.on_pick_voice(|lang, i| {
            let thai = lang == "th";
            with_app(|a| a.pick_voice(thai, i.max(0) as usize))
        });
        p.on_preview_voice(|lang| {
            let thai = lang == "th";
            with_app(|a| a.preview_voice(thai))
        });
        p.on_set_speech_speed(|i| with_app(|a| a.set_speech_speed(i.max(0) as usize)));
        p.on_set_voice_tone(|i| with_app(|a| a.set_voice_tone(i.max(0) as usize)));
    }

    pub(super) fn open_panel(&self, page: i32) {
        self.open_panel_full(page, None);
    }

    pub(super) fn open_panel_with(&self, draft: &str) {
        self.open_panel_full(0, Some(draft.to_string()));
    }

    /// Jaimi answers in a speech bubble beside it: out of the edge first if it's tucked away, and without the dial.
    pub(super) fn open_panel_full(&self, page: i32, draft: Option<String>) {
        let p = self.panel();
        self.paint_windows();
        let was_open = self.flags.panel_open.replace(true);
        self.session_timer.stop();
        p.set_page(page);
        self.fill_page(page);
        // by name, and for the time of day
        self.refresh_hello();
        if let Some(d) = draft {
            p.set_draft(d.into());
        }
        if was_open {
            let _ = p.show();
            os::focus(p.window());
            if page == 0 {
                p.invoke_focus_ask();
            }
            return;
        }
        if self.docked_edge().is_some() {
            self.pop_out();
        }
        self.close_dial_now();
        self.idle.stop();
        self.refresh_state();
        // what was just hidden (the dial, a bubble) is still on the screen until the next frame and would end up in
        // the frosted glass: place and show the bubble a moment later
        slint::Timer::single_shot(Duration::from_millis(40), move || with_app(|a| a.show_panel(page)));
    }

    pub(super) fn show_panel(&self, page: i32) {
        if !self.flags.panel_open.get() {
            return; // closed again in the meantime
        }
        let p = self.panel();
        self.place_panel(p);
        let _ = p.show();
        p.set_shown(true);
        os::focus(p.window());
        if page == 0 {
            p.invoke_focus_ask();
            p.invoke_scroll_end();
        }
    }

    /// Beside Jaimi (where it will be, if it's on its way out of the edge), the tail at its middle.
    pub(super) fn place_panel(&self, p: &Panel) {
        let (r, _) = self.sprite_target();
        let c = center(r);
        let s = os::scale_at(c);
        let wa = os::work_area(c);
        let px = |v: f32| (v * s).round() as i32;
        let d = geo::SpeechDims {
            win_h: px(p.get_want_h()),
            tip_left: px(p.get_side()),
            tip_right: px(p.get_card_x() + p.get_card_w() + p.get_tail_w()),
            card_top: px(p.get_card_top()),
            max_h: px(p.get_max_h()),
            gap: px(8.0),
            anchor: px(26.0),
        };
        let sp = geo::speech(r, wa, &d);
        p.set_tail_left(sp.tail_left);
        p.set_grow_up(sp.grow_up);
        p.set_tail_y(sp.tail_y as f32 / s);
        p.window().set_position(PhysicalPosition::new(sp.x, sp.y));
        // the bubble grows over this, so frost all of it, square (the bubble clips its own corners)
        let area = (p.get_card_x(), p.get_card_top(), p.get_card_w(), p.get_max_h());
        let glass = self.frost((sp.x, sp.y), s, area, 0.0);
        p.global::<Zen>().set_blur(glass.is_some());
        p.set_backdrop(glass.unwrap_or_default());
    }

    /// Jaimi clicked (or the tray icon, or the shortcut): close the bubble if it's open and in sight; open it, or
    /// bring it back in front of the window the user went to, if not.
    pub(super) fn toggle_panel(&self) {
        let open = self.flags.panel_open.get();
        let hidden_behind = open && self.panel.get().is_some_and(|p| os::is_covered(p.window()));
        if open && !hidden_behind {
            self.close_panel();
        } else {
            if !open {
                self.learn("ask");
            }
            let page = if open { self.panel.get().map_or(0, |p| p.get_page()) } else { 0 };
            self.open_panel(page);
        }
    }

    pub(super) fn close_panel(&self) {
        self.cancel_listening();
        if !self.flags.panel_open.replace(false) {
            return;
        }
        if let Some(p) = self.panel.get() {
            // the bubble folds back into Jaimi, then the window goes
            p.set_shown(false);
            let w = self.weak();
            slint::Timer::single_shot(Duration::from_millis(170), move || {
                let Some(a) = w.upgrade() else { return };
                if a.flags.panel_open.get() {
                    return; // opened again meanwhile
                }
                if let Some(p) = a.panel.get() {
                    let _ = p.hide();
                    p.set_backdrop(Image::default());
                }
            });
        }
        self.flags.confirm_forget.set(false);
        self.idle_restart();
        let w = self.weak();
        self.session_timer.start(TimerMode::SingleShot, SESSION_IDLE, move || {
            if let Some(a) = w.upgrade() {
                a.end_session();
            }
        });
        self.refresh_state();
    }

    /// Switch the interface language, and fill in again what was written in the old one.
    pub(super) fn set_language(&self, lang: Lang) {
        self.cfg.borrow_mut().language = lang.code().into();
        self.save_cfg();
        i18n::set(lang);
        if let Some(p) = self.panel.get() {
            self.fill_page(p.get_page());
        }
        self.repaint_dial_labels();
    }

    pub(super) fn fill_page(&self, page: i32) {
        match page {
            1 => self.fill_reminders(),
            2 => self.fill_memory(),
            3 => self.fill_settings(),
            _ => {}
        }
    }

    pub(super) fn fill_reminders(&self) {
        let Some(p) = self.panel.get() else { return };
        let n = now();
        let (_, _, today_d, ..) = n.local();
        let rows: Vec<AlarmRow> = self
            .schedule
            .borrow()
            .alarms
            .iter()
            .map(|a| {
                let at = Now { unix: a.at, offset: n.offset };
                let (_, m, d, ..) = at.local();
                let time = if d == today_d { n.clock(a.at) } else { format!("{d}/{m} {}", n.clock(a.at)) };
                let what = if a.timer { tr!("Timer, {}", a.what) } else { a.what.clone() };
                let what = match super::alarms::repeat_words(n, a.at, a.repeat) {
                    Some(r) => format!("{what} · {r}"),
                    None => what,
                };
                AlarmRow { id: a.id as i32, time: time.into(), what: what.into() }
            })
            .collect();
        p.set_alarms(ModelRc::new(VecModel::from(rows)));
        let items = |l: List| -> ModelRc<SharedString> {
            ModelRc::new(VecModel::from(
                self.lists.borrow().items(l).iter().map(|x| SharedString::from(x.as_str())).collect::<Vec<_>>(),
            ))
        };
        p.set_shopping(items(List::Shopping));
        p.set_todo(items(List::Todo));
        let notes: Vec<NoteRow> = self
            .notes
            .borrow()
            .lines
            .iter()
            .map(|l| {
                let day = format!(
                    "{}/{}",
                    l.day.get(4..6).unwrap_or("").trim_start_matches('0'),
                    l.day.get(2..4).unwrap_or("")
                );
                NoteRow { day: day.into(), text: l.text.clone().into() }
            })
            .collect();
        p.set_notes(ModelRc::new(VecModel::from(notes)));
    }

    pub(super) fn fill_memory(&self) {
        let Some(p) = self.panel.get() else { return };
        let m = self.memory.borrow();
        let (fav, note, words) = match m.as_ref() {
            Some(m) => (
                m.fav
                    .entries
                    .iter()
                    .map(|e| {
                        let marks =
                            if e.level > 0 { "+".repeat(e.level as usize) } else { "-".repeat((-e.level) as usize) };
                        format!("{} {marks}", e.key)
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                String::new(),
                m.words.entries.len() as i32,
            ),
            None => (String::new(), String::new(), 0),
        };
        p.set_fav_text(fav.into());
        let _ = note;
        p.set_note_text(self.told_text().into());
        p.set_words_count(words);
        let c = self.cfg.borrow();
        p.set_learn(c.learn);
        p.set_share_memory(c.share_memory);
        p.set_notice(c.notice);
        p.set_confirm_forget(self.flags.confirm_forget.get());
    }

    pub(super) fn fill_settings(&self) {
        let Some(p) = self.panel.get() else { return };
        let c = self.cfg.borrow().clone();
        let themes: Vec<ThemeDot> = {
            let pl = self.player.borrow();
            sprite::THEMES
                .iter()
                .map(|t| ThemeDot {
                    name: (*t).into(),
                    color: pl
                        .atlas
                        .meta
                        .themes
                        .get(*t)
                        .map_or(Color::from_rgb_u8(200, 200, 200), |pal| hex(&pal.body[2])),
                })
                .collect()
        };
        p.set_themes(ModelRc::new(VecModel::from(themes)));
        let names: Vec<SharedString> = Lang::ALL.iter().map(|l| l.name().into()).collect();
        p.set_languages(ModelRc::new(VecModel::from(names)));
        p.set_language(Lang::ALL.iter().position(|l| *l == i18n::current()).unwrap_or(0) as i32);
        p.set_start_sound(c.start_sound);
        p.set_music(c.music);
        p.set_version(tr!("Jaimi {}, open source", env!("CARGO_PKG_VERSION")).into());
        p.set_theme(c.theme.clone().into());
        let provider = PROVIDERS.iter().position(|n| *n == c.ai.provider).unwrap_or(0);
        p.set_provider(provider as i32);
        p.set_model(c.ai.model.clone().into());
        p.set_base_url(c.ai.base_url.clone().into());
        let has_key = provider >= 2 && os::secret(&c.ai.provider).is_some();
        p.set_key_status(
            match (provider, has_key) {
                (0 | 1, _) => "",
                (2, true) => tr!("Key saved in Windows Credential Manager, never in a file.\nTo spend less, set the model to claude-haiku-5-5 (much cheaper)."),
                (_, true) => tr!("Key saved in Windows Credential Manager, never in a file."),
                (3, false) => tr!("No key yet (a model on this computer, like Ollama, needs none)."),
                _ => tr!("No key yet."),
            }
            .into(),
        );
        p.set_model_hint(
            if provider == 3 {
                tr!("Model, like gpt-4o-mini or llama3.2")
            } else {
                tr!("Model (empty = claude-opus-5-5)")
            }
            .into(),
        );
        p.set_speak_answers(c.speak_answers);
        p.set_autostart(os::autostart());
        p.set_auto_tuck(c.auto_tuck);
        p.set_fps(FPS_CHOICES.iter().position(|f| *f == c.fps).unwrap_or(2) as i32);
        let talks = self
            .ai_settings()
            .filter(|s| !s.local)
            .map(|s| tr!("{}, only when you ask the AI, and to sum up memory after the panel closes.", s.host()))
            .unwrap_or_else(|| tr!("Nobody. Everything runs on this computer.").to_string());
        p.set_talks_to(talks.into());
        let hk = self
            .hotkeys
            .borrow()
            .iter()
            .map(|(h, ok)| {
                let what = match h {
                    Hotkey::Ask => tr!("Ask Jaimi"),
                    Hotkey::Lookup => tr!("Look up the selected word"),
                    Hotkey::Speak => tr!("Read the selected text aloud (again to stop)"),
                    Hotkey::Fix => tr!("Fix text typed with the wrong keyboard language"),
                    Hotkey::Talk => tr!("Speak instead of typing (again to stop)"),
                };
                format!("{}  {what}{}", h.label(), if *ok { "" } else { tr!(" (taken by another app)") })
            })
            .collect::<Vec<_>>()
            .join("\n");
        p.set_hotkeys(hk.into());
        let dict = match self.dirs.dictionary() {
            Some(path) => tr!(
                "Dictionary: {} (VOLUBILIS Thai-English, CC BY-SA 4.0)",
                path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()
            ),
            None => tr!("No dictionary pack yet. Put a .jdict file next to jaimi.exe.").to_string(),
        };
        p.set_dict_status(dict.into());
        self.fill_voice_settings();
        self.fill_local_ai();
        self.fill_voices();
        self.fill_own_voice();
    }

    /// The settings page at one of its tabs (2 is Voice).
    pub(super) fn open_settings_tab(&self, tab: i32) {
        self.panel().set_settings_tab(tab);
        self.open_panel(3);
    }
}
