//! Jaimi on the desktop (the Stage window): where it is, how it moves, tucks into an edge and pops out,
//! and what the pointer does to it.

use super::*;

impl App {
    pub(super) fn place_from_config(&self) {
        let cfg = self.cfg.borrow();
        let main = os::work_area((0, 0));
        let m = Metrics::for_scale(os::scale_at((main.left + 10, main.top + 10)));
        let s = m.s();
        let pos = match (cfg.x, cfg.y) {
            (Some(x), Some(y)) => (x, y),
            _ => (main.right - s - 24, main.bottom - s - 24),
        };
        // a monitor may be gone since last time: pull Jaimi onto the nearest screen
        let wa = os::work_area((pos.0 + s / 2, pos.1 + s / 2));
        let m = Metrics::for_scale(os::scale_at((pos.0 + s / 2, pos.1 + s / 2)));
        let s = m.s();
        let pos = (pos.0.clamp(wa.left, wa.right - s), pos.1.clamp(wa.top, wa.bottom - s));
        let mode = match Edge::parse(&cfg.dock) {
            Some(edge) => Mode::Dock { edge, at: geo::clamp_at(edge, cfg.dock_at, wa, s), u: m.u_tucked() as f32 },
            None => Mode::Float { pos },
        };
        drop(cfg);
        let mut g = self.geo.borrow_mut();
        (g.m, g.wa, g.mode) = (m, wa, mode);
        drop(g);
        self.apply_view();
    }

    /// Size and place the stage window for the current mode, and put the sprite in it.
    pub(super) fn apply_view(&self) {
        let mut g = self.geo.borrow_mut();
        let (m, s) = (g.m, g.m.s());
        let (sprite, win, turns) = match g.mode {
            Mode::Float { pos } => (pos, g.dial.as_ref().map_or(geo::float_rect(pos, m), |d| d.win), 0),
            Mode::Dock { edge, at, u } => {
                (geo::sprite_at(edge, at, g.wa, s, u.round() as i32), geo::lane(edge, at, g.wa, m), edge.turns())
            }
        };
        // the song, on an arc outside the dial's
        let music = match (&g.mode, &g.dial) {
            (Mode::Float { pos }, Some(d)) if self.has_song() => {
                Some(geo::music_arc((pos.0 + s / 2, pos.1 + s / 2), d, g.wa, m))
            }
            _ => None,
        };
        let win = music.map_or(win, |a| geo::union(win, a.bounds));
        (g.win, g.sprite, g.card) = (win, sprite, music.map(|a| a.bounds));
        drop(g);
        if let Some(a) = music {
            self.stage.set_music_dir(a.dir);
            self.stage.set_music_step(a.step);
            self.stage.set_music_ring(a.radius);
        }
        if self.player.borrow_mut().set_turns(turns) {
            self.repaint_sprite();
        }
        let st = &self.stage;
        st.set_view_w((win.right - win.left) as f32);
        st.set_view_h((win.bottom - win.top) as f32);
        st.set_img_x((sprite.0 - win.left) as f32);
        st.set_img_y((sprite.1 - win.top) as f32);
        st.set_img_size(s as f32);
        st.set_cx((sprite.0 + s / 2 - win.left) as f32);
        st.set_cy((sprite.1 + s / 2 - win.top) as f32);
        st.set_u(m.u);
        let wa = self.geo.borrow().wa;
        let (l, t, r, b) = geo::visible(win, wa);
        set_seen(st, (l, t, r, b));
        st.window().set_position(PhysicalPosition::new(win.left, win.top));
    }

    pub(super) fn docked_edge(&self) -> Option<Edge> {
        match self.geo.borrow().mode {
            Mode::Dock { edge, .. } => Some(edge),
            Mode::Float { .. } => None,
        }
    }

    pub(super) fn repaint_sprite(&self) {
        if self.flags.appearing.get() {
            return;
        }
        let mut p = self.player.borrow_mut();
        p.shown = None;
        if let Some(cell) = p.step() {
            self.stage.set_frame(p.images[cell].clone());
            self.stage.set_outline(p.outlines[cell].clone());
        }
    }

    pub(super) fn wire_stage(&self) {
        let st = &self.stage;
        st.on_pressed(|| with_app(|a| a.on_pressed()));
        st.on_dragged(|dx, dy| with_app(|a| a.on_dragged(dx, dy)));
        st.on_released(|| with_app(|a| a.on_released()));
        st.on_clicked(|| with_app(|a| a.on_clicked()));
        st.on_hover(|h| with_app(|a| a.on_hover(h)));
        st.on_music(|id| {
            let id = id.to_string();
            slint::Timer::single_shot(Duration::ZERO, move || with_app(|a| a.music_button(&id)));
        });
        st.on_dial_wheel(|d| with_app(|a| a.dial_wheel(d)));
        st.on_music_wheel(|d| with_app(|a| a.music_wheel(d)));
        st.on_chose(|id| {
            let id = id.to_string();
            slint::Timer::single_shot(Duration::ZERO, move || with_app(|a| a.dial_action(&id)));
        });
        // menus run their own message loop: open them outside the pointer event that asked for them
        st.on_right_clicked(|| {
            slint::Timer::single_shot(Duration::ZERO, || with_app(|a| a.show_menu()));
        });
        // Jaimi has no close button: a close request comes from Task Manager or taskkill, and means quit
        st.window().on_close_requested(|| {
            let _ = slint::quit_event_loop();
            slint::CloseRequestResponse::KeepWindowShown
        });
    }

    pub(super) fn start_move(&self, mv: Move, dur: Duration, ease: Ease, then: Then) {
        self.geo.borrow_mut().tween = Some(Tween { start: Instant::now(), dur, ease, mv, then });
        if !self.mover.running() {
            let w = self.weak();
            let fps = self.cfg.borrow().fps.clamp(10, 240);
            self.mover.start(TimerMode::Repeated, Duration::from_micros(1_000_000 / u64::from(fps)), move || {
                if let Some(a) = w.upgrade() {
                    a.step_move();
                }
            });
        }
        self.step_move();
    }

    pub(super) fn step_move(&self) {
        let mut g = self.geo.borrow_mut();
        let Some(tw) = g.tween.as_ref() else {
            drop(g);
            self.mover.stop();
            return;
        };
        let p = (tw.start.elapsed().as_secs_f32() / tw.dur.as_secs_f32().max(0.001)).min(1.0);
        let e = tw.ease.at(p);
        let (mv, then) = (tw.mv, tw.then);
        match (mv, &mut g.mode) {
            (Move::Depth { from, to }, Mode::Dock { u, .. }) => *u = from + (to - from) * e,
            (Move::Glide { from, to }, Mode::Float { pos }) => {
                *pos = (
                    from.0 + ((to.0 - from.0) as f32 * e).round() as i32,
                    from.1 + ((to.1 - from.1) as f32 * e).round() as i32,
                )
            }
            _ => {}
        }
        if p >= 1.0 {
            g.tween = None;
        }
        drop(g);
        self.apply_view();
        if p >= 1.0 {
            self.mover.stop();
            self.after_move(then);
        }
    }

    pub(super) fn after_move(&self, then: Then) {
        match then {
            Then::Nothing => {}
            Then::Out => {
                let mut g = self.geo.borrow_mut();
                g.mode = Mode::Float { pos: g.sprite };
                let hover = g.hover;
                drop(g);
                self.apply_view();
                self.remember_place();
                self.player.borrow_mut().once("happy");
                self.refresh_state();
                if hover {
                    self.open_dial();
                } else {
                    self.idle_restart();
                }
            }
            Then::TuckIn { edge, at, u0 } => {
                let mut g = self.geo.borrow_mut();
                g.mode = Mode::Dock { edge, at, u: u0 };
                let to = if g.hover { g.m.u_peek() } else { g.m.u_tucked() } as f32;
                drop(g);
                self.apply_view();
                self.start_move(Move::Depth { from: u0, to }, Duration::from_millis(240), Ease::InCubic, Then::Nothing);
                self.remember_place();
                self.refresh_state();
            }
        }
    }

    /// Out of the edge, with a little bounce.
    pub(super) fn pop_out(&self) {
        let (u, gap) = {
            let g = self.geo.borrow();
            let Mode::Dock { u, .. } = g.mode else { return };
            if g.tween.as_ref().is_some_and(|t| t.then == Then::Out) {
                return;
            }
            (u, g.m.gap() as f32)
        };
        self.idle.stop();
        self.start_move(Move::Depth { from: u, to: gap }, Duration::from_millis(420), Ease::OutBack, Then::Out);
    }

    /// "Here I am": out of the edge if tucked, a happy hop and the highlight for a moment.
    pub(super) fn call_out(&self) {
        self.stage.set_lit(true);
        if self.docked_edge().is_some() {
            self.pop_out();
        } else {
            self.player.borrow_mut().once("happy");
            self.refresh_state();
            self.idle_restart();
        }
        let w = self.weak();
        self.flash_timer.start(TimerMode::SingleShot, Duration::from_millis(1400), move || {
            if let Some(a) = w.upgrade() {
                let hover = a.geo.borrow().hover;
                a.stage.set_lit(hover);
            }
        });
    }

    /// Back into the nearest edge: glide over to it, then slip in.
    pub(super) fn tuck(&self) {
        let g = self.geo.borrow();
        let Mode::Float { pos } = g.mode else { return };
        if g.tween.is_some() {
            return;
        }
        let (m, s) = (g.m, g.m.s());
        let wa = os::work_area((pos.0 + s / 2, pos.1 + s / 2));
        drop(g);
        self.close_dial_now();
        self.geo.borrow_mut().wa = wa;
        let (edge, at, dist) = geo::nearest(pos, s, wa);
        let gap = m.gap();
        if dist > gap + 4 {
            let to = geo::sprite_at(edge, at, wa, s, gap);
            let ms = (dist as f32 * 0.8).clamp(200.0, 520.0) as u64;
            let then = Then::TuckIn { edge, at, u0: gap as f32 };
            self.start_move(Move::Glide { from: pos, to }, Duration::from_millis(ms), Ease::InOutCubic, then);
        } else {
            self.after_move(Then::TuckIn { edge, at, u0: dist as f32 });
        }
    }

    pub(super) fn on_pressed(&self) {
        self.stage.set_squish(true);
        let mut g = self.geo.borrow_mut();
        let start = g.sprite;
        g.drag = Some(Drag { cursor: os::cursor(), start, moved: false });
        // a new press: whatever the last one was, it says nothing about this one
        g.dragged = false;
    }

    pub(super) fn on_dragged(&self, dx: f32, dy: f32) {
        let mut g = self.geo.borrow_mut();
        let s = g.m.s();
        let sprite = g.sprite;
        let mode = g.mode;
        let Some(d) = g.drag.as_mut() else { return };
        let first = !d.moved;
        if first {
            if dx.hypot(dy) < DRAG_SLOP {
                return;
            }
            d.moved = true;
            if matches!(mode, Mode::Dock { .. }) {
                // out of the edge: the whole Jaimi, centered under the pointer
                let c = os::cursor().unwrap_or((sprite.0 + s / 2, sprite.1 + s / 2));
                d.start = (c.0 - s / 2, c.1 - s / 2);
                d.cursor = os::cursor();
            }
        }
        let new = match (d.cursor, os::cursor()) {
            (Some(c0), Some(c)) => (d.start.0 + c.0 - c0.0, d.start.1 + c.1 - c0.1),
            _ => (sprite.0 + dx as i32, sprite.1 + dy as i32),
        };
        g.mode = Mode::Float { pos: new };
        g.tween = None;
        drop(g);
        if first {
            self.stage.set_squish(false);
            self.mover.stop();
            self.idle.stop();
            self.close_dial_now();
            // the speech bubble would be left pointing at nothing
            self.close_panel();
            self.refresh_state();
        }
        self.apply_view();
    }

    pub(super) fn on_released(&self) {
        self.stage.set_squish(false);
        let mut g = self.geo.borrow_mut();
        let moved = g.drag.take().is_some_and(|d| d.moved);
        g.dragged = moved;
        let Mode::Float { pos } = g.mode else { return };
        if !moved {
            return;
        }
        let s = g.m.s();
        let c = (pos.0 + s / 2, pos.1 + s / 2);
        let wa = os::work_area(c);
        g.m = Metrics::for_scale(os::scale_at(c));
        g.wa = wa;
        let s = g.m.s();
        let (edge, at, dist) = geo::nearest(pos, s, wa);
        if dist <= SNAP {
            drop(g);
            self.after_move(Then::TuckIn { edge, at, u0: dist as f32 });
            return;
        }
        g.mode = Mode::Float { pos: (pos.0.clamp(wa.left, wa.right - s), pos.1.clamp(wa.top, wa.bottom - s)) };
        drop(g);
        self.apply_view();
        self.remember_place();
        self.idle_restart();
    }

    /// A press and release on Jaimi. Slint sends this before the release itself (`on_released`), so a drag still in
    /// progress counts too: letting go after dragging Jaimi somewhere is not a click.
    pub(super) fn on_clicked(&self) {
        if is_drag(&self.geo.borrow()) {
            return;
        }
        match self.geo.borrow().mode {
            Mode::Dock { .. } => {}
            Mode::Float { .. } => {
                slint::Timer::single_shot(Duration::ZERO, || with_app(|a| a.toggle_panel()));
                return;
            }
        }
        self.pop_out();
    }

    pub(super) fn on_hover(&self, h: bool) {
        let mut g = self.geo.borrow_mut();
        if g.drag.as_ref().is_some_and(|d| d.moved) {
            return;
        }
        g.hover = h;
        let mode = g.mode;
        let busy_moving = g.tween.as_ref().is_some_and(|t| t.then != Then::Nothing);
        let (peek, tucked) = (g.m.u_peek() as f32, g.m.u_tucked() as f32);
        drop(g);
        self.stage.set_lit(h);
        match mode {
            Mode::Dock { u, .. } if !busy_moving => {
                let to = if h { peek } else { tucked };
                self.start_move(Move::Depth { from: u, to }, Duration::from_millis(160), Ease::OutCubic, Then::Nothing);
            }
            Mode::Dock { .. } => {}
            Mode::Float { .. } if h => {
                self.idle.stop();
                let w = self.weak();
                self.dwell.start(TimerMode::SingleShot, HOVER_DWELL, move || {
                    if let Some(a) = w.upgrade()
                        && a.geo.borrow().hover
                    {
                        a.open_dial();
                    }
                });
            }
            Mode::Float { .. } => {
                self.dwell.stop();
                self.idle_restart();
            }
        }
        self.refresh_state();
    }

    pub(super) fn remember_place(&self) {
        let g = self.geo.borrow();
        let mut c = self.cfg.borrow_mut();
        match g.mode {
            Mode::Float { pos } => {
                (c.x, c.y) = (Some(pos.0), Some(pos.1));
                c.dock.clear();
            }
            Mode::Dock { edge, at, .. } => (c.dock, c.dock_at) = (edge.name().into(), at),
        }
        drop(c);
        drop(g);
        self.save_cfg();
    }

    /// Out and nothing going on for a while: back into the edge (if the user wants that).
    pub(super) fn idle_restart(&self) {
        if !self.cfg.borrow().auto_tuck {
            self.idle.stop();
            return;
        }
        let w = self.weak();
        self.idle.start(TimerMode::SingleShot, IDLE_TUCK, move || {
            if let Some(a) = w.upgrade() {
                a.idle_check();
            }
        });
    }

    pub(super) fn idle_check(&self) {
        let quiet = {
            let g = self.geo.borrow();
            let f = &self.flags;
            matches!(g.mode, Mode::Float { .. })
                && !g.hover
                && g.drag.is_none()
                && g.tween.is_none()
                && !f.dial_open.get()
                && !f.panel_open.get()
                && !f.bubble_open.get()
                && !f.thinking.get()
                && f.speaking.get() == 0
        };
        if quiet {
            self.tuck();
        } else if matches!(self.geo.borrow().mode, Mode::Float { .. }) {
            self.idle_restart();
        }
    }

    /// Pick the mascot's state from what's going on, and the animation speed.
    pub(super) fn refresh_state(&self) {
        let (docked, hover) = {
            let g = self.geo.borrow();
            (matches!(g.mode, Mode::Dock { .. }), g.hover)
        };
        let f = &self.flags;
        let music = self.music_playing();
        let state = if docked {
            if hover {
                "listen"
            } else if music {
                "music"
            } else {
                "idle"
            }
        } else if f.listening.get() {
            "listen"
        } else if f.speaking.get() != 0 {
            "talk"
        } else if f.thinking.get() || f.transcribing.get() {
            "think"
        } else if f.panel_open.get() || (f.dial_open.get() && !music) {
            "listen"
        } else if self.cfg.borrow().quiet {
            "sleep"
        } else if music {
            "music"
        } else {
            "idle"
        };
        let mut p = self.player.borrow_mut();
        let changed = p.base != state;
        p.set_base(state);
        // tucked away: a slow, lazy sway is enough
        let ms = if docked && !hover && !p.once && state != "music" { 250 } else { 1000 / u64::from(p.fps()) };
        let avatar = p.avatar();
        drop(p);
        if changed && let Some(panel) = self.panel.get() {
            panel.set_avatar(avatar);
        }
        if self.anim_ms.replace(ms) != ms || !self.anim.running() {
            let w = self.weak();
            self.anim.start(TimerMode::Repeated, Duration::from_millis(ms), move || {
                if let Some(a) = w.upgrade() {
                    if a.flags.appearing.get() {
                        return;
                    }
                    let mut p = a.player.borrow_mut();
                    if let Some(cell) = p.step() {
                        a.stage.set_frame(p.images[cell].clone());
                        a.stage.set_outline(p.outlines[cell].clone());
                    }
                    let once = p.once;
                    drop(p);
                    if !once && a.anim_ms.get() < 200 {
                        // a one-shot (happy) just ended: maybe back to the slow tucked pace
                        let g = a.geo.borrow();
                        let docked = matches!(g.mode, Mode::Dock { .. }) && !g.hover;
                        drop(g);
                        if docked {
                            a.refresh_state();
                        }
                    }
                }
            });
        }
    }

    pub(super) fn set_hidden(&self, hidden: bool) {
        self.cfg.borrow_mut().hidden = hidden;
        self.save_cfg();
        if hidden {
            self.close_dial_now();
            let _ = self.stage.hide();
        } else if !self.flags.busy.get() {
            let _ = self.stage.show();
        }
    }

    /// A full-screen app (video, game, slides) is in front: get out of the way until it's gone.
    pub(super) fn check_busy(&self) {
        let busy = os::busy();
        if self.flags.busy.replace(busy) == busy {
            return;
        }
        if busy {
            self.close_dial_now();
            if !matches!(*self.bubble_for.borrow(), BubbleFor::Alarm(_)) {
                self.close_bubble();
            }
            let _ = self.stage.hide();
        } else {
            if !self.cfg.borrow().hidden {
                let _ = self.stage.show();
            }
            self.check_alarms();
        }
    }
}

/// Whether the press that just ended moved Jaimi (still being dragged, or let go after a drag).
/// The part of the stage window on the screen, `(left, top, right, bottom)` in the window (`geo::visible`): a
/// button's name stays inside it.
pub(crate) fn set_seen(st: &Stage, (l, t, r, b): (i32, i32, i32, i32)) {
    st.set_seen_left(l as f32);
    st.set_seen_top(t as f32);
    st.set_seen_right(r as f32);
    st.set_seen_bottom(b as f32);
}

fn is_drag(g: &Geo) -> bool {
    g.dragged || g.drag.as_ref().is_some_and(|d| d.moved)
}
