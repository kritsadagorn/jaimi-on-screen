//! The dial: round buttons that bloom around Jaimi while the pointer rests on it.
//!
//! A button is known by its pixel icon's name (ui/parts.slint, Px). To add one: a feature name in `DEFAULT_DIAL`
//! (src/app/mod.rs), its icon in `dial_icon`, its name in `dial_label`, what it does in `dial_action`.

use super::*;

/// The icon of a feature (habit.txt counts features by these names).
pub(crate) fn dial_icon(feature: &str) -> &'static str {
    match feature {
        "ask" => "ask",
        "dict" => "dict",
        "tts" => "speak",
        "fix" => "swap",
        "timer" => "time",
        "tools" => "grid",
        _ => "note",
    }
}

/// The name shown beside a button under the pointer.
pub(crate) fn dial_label(icon: &str) -> &'static str {
    match icon {
        "ask" => tr!("Ask Jaimi"),
        "dict" => tr!("Look up the selected word"),
        "speak" => tr!("Read the selection aloud"),
        "swap" => tr!("Fix keyboard language"),
        "time" => tr!("Timers and reminders"),
        "grid" => tr!("Everyday tools"),
        _ => tr!("Take a note"),
    }
}

impl App {
    pub(super) fn open_dial(&self) {
        // not while the speech bubble is out: the buttons would land on it
        if self.flags.dial_open.get()
            || self.flags.panel_open.get()
            || self.flags.busy.get()
            || self.cfg.borrow().hidden
        {
            return;
        }
        let (pos, m) = {
            let g = self.geo.borrow();
            let Mode::Float { pos } = g.mode else { return };
            if g.drag.is_some() || g.tween.is_some() {
                return;
            }
            (pos, g.m)
        };
        self.shrink_timer.stop();
        self.idle.stop();
        let s = m.s();
        let c = (pos.0 + s / 2, pos.1 + s / 2);
        let wa = os::work_area(c);
        let hour = today(now()).hour;
        let order = match self.memory.borrow().as_ref() {
            Some(mem) => mem.habit.order(hour, &DEFAULT_DIAL),
            None => DEFAULT_DIAL.to_vec(),
        };
        let d = geo::dial(c, wa, m, order.len());
        let items: Vec<DialItem> = order
            .iter()
            .zip(d.items.iter())
            .map(|(f, (dx, dy))| {
                let id = dial_icon(f);
                DialItem { id: id.into(), label: dial_label(id).into(), dx: *dx, dy: *dy }
            })
            .collect();
        self.dial_items.set_vec(items);
        let st = &self.stage;
        st.set_ring(d.radius);
        st.set_ring_from(d.from);
        st.set_ring_span(d.span);
        let reach = d.radius + 24.0 * m.u + 18.0 * m.u;
        self.geo.borrow_mut().dial = Some(d);
        self.apply_view();
        st.set_dial_open(true);
        self.flags.dial_open.set(true);
        self.dial_seen.set(Instant::now());
        self.refresh_state();
        // close when the pointer has wandered off for a moment
        let w = self.weak();
        self.dial_timer.start(TimerMode::Repeated, Duration::from_millis(40), move || {
            let Some(a) = w.upgrade() else { return };
            let near = match os::cursor() {
                Some((x, y)) => ((x - c.0) as f32).hypot((y - c.1) as f32) <= reach,
                // no pointer position (Linux development): keep it open a while
                None => a.dial_seen.get().elapsed() < Duration::from_secs(6),
            };
            if near {
                a.dial_seen.set(Instant::now());
            } else if a.dial_seen.get().elapsed() > DIAL_LEAVE {
                a.close_dial();
            }
        });
    }

    /// Fold the buttons back into Jaimi, then shrink the window.
    pub(super) fn close_dial(&self) {
        if !self.flags.dial_open.replace(false) {
            return;
        }
        self.dial_timer.stop();
        self.stage.set_dial_open(false);
        let w = self.weak();
        self.shrink_timer.start(TimerMode::SingleShot, Duration::from_millis(220), move || {
            if let Some(a) = w.upgrade() {
                if !a.flags.dial_open.get() {
                    a.geo.borrow_mut().dial = None;
                    a.apply_view();
                }
            }
        });
        self.refresh_state();
        if !self.geo.borrow().hover {
            self.idle_restart();
        }
    }

    /// Close at once (a drag, a menu, hiding).
    pub(super) fn close_dial_now(&self) {
        self.dwell.stop();
        if self.flags.dial_open.replace(false) {
            self.dial_timer.stop();
            self.stage.set_dial_open(false);
            self.refresh_state();
        }
        if self.geo.borrow().dial.is_some() {
            self.shrink_timer.stop();
            self.geo.borrow_mut().dial = None;
            self.apply_view();
        }
    }

    /// The names again, in a new language.
    pub(super) fn repaint_dial_labels(&self) {
        for i in 0..self.dial_items.row_count() {
            if let Some(mut it) = self.dial_items.row_data(i) {
                it.label = dial_label(&it.id).into();
                self.dial_items.set_row_data(i, it);
            }
        }
    }

    pub(super) fn dial_action(&self, id: &str) {
        self.close_dial();
        match id {
            "ask" => {
                self.learn("ask");
                self.open_panel(0);
            }
            "dict" => os::copy_selection(|sel| {
                with_app(|a| match sel {
                    Some(w) if w.chars().count() <= 60 => a.lookup_selection(Some(w)),
                    _ => a.open_panel_with(tr!("define ")),
                })
            }),
            "speak" => os::copy_selection(|sel| with_app(|a| a.speak_selection(sel))),
            "swap" => os::copy_selection(|sel| with_app(|a| a.fix_selection(sel))),
            "time" => {
                self.learn("timer");
                self.open_panel(1);
            }
            "grid" => {
                self.learn("tools");
                self.open_panel(4);
            }
            _ => {
                self.learn("note");
                self.open_panel_with(tr!("note: "));
            }
        }
    }
}
