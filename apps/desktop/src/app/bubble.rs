//! The bubble: a short message beside Jaimi (a word, a reminder, an answer) that closes by itself.

use super::*;

/// A button on a bubble. What it does depends on what the bubble is for (`BubbleFor`): see `bubble_action`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Act {
    Listen,
    OpenPanel,
    AskAi,
    Snooze,
    Dismiss,
    OwnVoices,
    OpenAtStartup,
    NotNow,
}

impl Act {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Act::Listen => tr!("Listen"),
            Act::OpenPanel => tr!("Open in panel"),
            Act::AskAi => tr!("Ask AI"),
            Act::Snooze => tr!("Snooze 5 min"),
            Act::Dismiss => tr!("Got it"),
            Act::OwnVoices => tr!("Jaimi's voices"),
            Act::OpenAtStartup => tr!("Yes, open with Windows"),
            Act::NotNow => tr!("Not now"),
        }
    }

    /// A pixel icon (ui/parts.slint, Px), or none.
    pub(crate) fn icon(self) -> &'static str {
        match self {
            Act::Listen => "speak",
            Act::OpenPanel | Act::AskAi => "ask",
            Act::Snooze => "time",
            Act::OwnVoices => "speak",
            Act::OpenAtStartup => "spark",
            Act::Dismiss | Act::NotNow => "",
        }
    }
}

impl App {
    pub(super) fn bubble(&self) -> &Bubble {
        self.bubble.get_or_init(|| {
            os::next_window(Kind::Bubble);
            let b = Bubble::new().expect("bubble window");
            icons::install!(b);
            b.on_act(|i| {
                slint::Timer::single_shot(Duration::ZERO, move || with_app(|a| a.bubble_action(i as usize)));
            });
            b.on_hover(|h| with_app(|a| a.bubble_hover(h)));
            b
        })
    }

    /// Where Jaimi will be once any move under way is over (a bubble goes next to that).
    pub(super) fn sprite_target(&self) -> (Rect, Option<Edge>) {
        let g = self.geo.borrow();
        let s = g.m.s();
        let (x, y) = match (g.mode, g.tween.as_ref().map(|t| (t.mv, t.then))) {
            (Mode::Dock { edge, at, .. }, Some((Move::Depth { to, .. }, Then::Out))) => {
                geo::sprite_at(edge, at, g.wa, s, to.round() as i32)
            }
            _ => g.sprite,
        };
        let edge = match g.mode {
            Mode::Dock { edge, .. } if !g.tween.as_ref().is_some_and(|t| t.then == Then::Out) => Some(edge),
            _ => None,
        };
        let w = if edge.is_some() { g.win } else { Rect { left: x, top: y, right: x + s, bottom: y + s } };
        drop(g);
        let r =
            Rect { left: x.max(w.left), top: y.max(w.top), right: (x + s).min(w.right), bottom: (y + s).min(w.bottom) };
        (r, edge)
    }

    pub(super) fn show_bubble(&self, heading: &str, body: &str, foot: &str, actions: &[Act], what: BubbleFor) {
        let b = self.bubble();
        self.paint_windows();
        b.set_mark(
            match what {
                BubbleFor::Alarm(_) => "bell",
                BubbleFor::Word { .. } | BubbleFor::NotFound(_) => "dict",
                BubbleFor::NoVoice => "speak",
                BubbleFor::Welcome => "heart",
                _ => "spark",
            }
            .into(),
        );
        b.set_heading(heading.into());
        b.set_body(body.into());
        b.set_foot(foot.into());
        let (a0, a1) = (actions.first(), actions.get(1));
        b.set_act0(a0.map_or("", |a| a.label()).into());
        b.set_act1(a1.map_or("", |a| a.label()).into());
        b.set_icon0(a0.map_or("", |a| a.icon()).into());
        b.set_icon1(a1.map_or("", |a| a.icon()).into());
        let sticky = matches!(what, BubbleFor::Alarm(_));
        *self.bubble_for.borrow_mut() = what;

        let (r, dock) = self.sprite_target();
        let c = center(r);
        let s = os::scale_at(c);
        let (w, h) = ((b.get_want_w() * s).round() as i32, (b.get_want_h() * s).round() as i32);
        let wa = os::work_area(c);
        // the card sits a margin inside its window; let it nearly touch Jaimi
        let m = (14.0 * s) as i32;
        let (x, y) = match dock {
            Some(Edge::Left) => (r.right - m, c.1 - h / 2),
            Some(Edge::Right) => (r.left - w + m, c.1 - h / 2),
            Some(Edge::Top) => (c.0 - w / 2, r.bottom - m),
            _ if r.top - h + m >= wa.top => (c.0 - w / 2, r.top - h + m),
            _ => (c.0 - w / 2, r.bottom - m),
        };
        let x = x.clamp(wa.left, (wa.right - w).max(wa.left));
        let y = y.clamp(wa.top, (wa.bottom - h).max(wa.top));
        b.window().set_position(PhysicalPosition::new(x, y));
        // a bubble already on screen would end up in its own backdrop: plain glass then
        let card = (18.0, 14.0, b.get_want_w() - 36.0, b.get_want_h() - 36.0);
        let glass = if self.flags.bubble_open.get() { None } else { self.frost((x, y), s, card, 16.0) };
        b.global::<Zen>().set_blur(glass.is_some());
        b.set_backdrop(glass.unwrap_or_default());
        let _ = b.show();
        b.set_shown(true);
        os::raise(b.window());
        self.flags.bubble_open.set(true);
        if sticky {
            self.bubble_timer.stop();
        } else {
            let chars = heading.chars().count() + body.chars().count();
            self.close_bubble_in(Duration::from_secs_f32((2.5 + chars as f32 / 15.0).clamp(3.0, 20.0)));
        }
    }

    pub(super) fn close_bubble_in(&self, d: Duration) {
        let w = self.weak();
        self.bubble_timer.start(TimerMode::SingleShot, d, move || {
            if let Some(a) = w.upgrade() {
                a.close_bubble();
            }
        });
    }

    pub(super) fn close_bubble(&self) {
        if self.flags.bubble_open.replace(false) {
            self.bubble_timer.stop();
            if let Some(b) = self.bubble.get() {
                // the card fades down, then the window goes (unless a new bubble took its place meanwhile)
                b.set_shown(false);
                let w = self.weak();
                slint::Timer::single_shot(Duration::from_millis(150), move || {
                    let Some(a) = w.upgrade() else { return };
                    if a.flags.bubble_open.get() {
                        return;
                    }
                    if let Some(b) = a.bubble.get() {
                        let _ = b.hide();
                        b.set_backdrop(Image::default());
                    }
                });
            }
            *self.bubble_for.borrow_mut() = BubbleFor::Info;
            self.idle_restart();
        }
    }

    pub(super) fn bubble_hover(&self, h: bool) {
        if matches!(*self.bubble_for.borrow(), BubbleFor::Alarm(_)) || !self.flags.bubble_open.get() {
            return;
        }
        if h {
            self.bubble_timer.stop();
        } else {
            self.close_bubble_in(Duration::from_secs(2));
        }
    }

    pub(super) fn bubble_action(&self, i: usize) {
        let what = std::mem::replace(&mut *self.bubble_for.borrow_mut(), BubbleFor::Info);
        match (what, i) {
            (BubbleFor::Word { speak, word, title, body }, 0) => {
                self.speak(&speak);
                // keep the card (and what it's about) open while it reads
                *self.bubble_for.borrow_mut() = BubbleFor::Word { word, speak, title, body };
                return;
            }
            (BubbleFor::Word { word, title, body, .. }, _) => {
                self.close_bubble();
                self.open_panel(0);
                self.say(ChatLine { mine: true, body: tr!("define {}", word).into(), ..Default::default() });
                self.say(ChatLine {
                    title: title.into(),
                    body: body.into(),
                    note: dict_credit().into(),
                    speakable: true,
                    ..Default::default()
                });
                return;
            }
            (BubbleFor::Alarm(alarms), 0) => {
                let at = now().unix + 300;
                for a in alarms {
                    self.schedule.borrow_mut().add(at, a.timer, &a.what);
                }
                self.save_schedule();
                self.check_alarms();
            }
            (BubbleFor::NotFound(word), 0) => {
                self.close_bubble();
                self.open_panel(0);
                let q = tr!("What does \"{}\" mean?", word);
                self.say(ChatLine { mine: true, body: q.clone().into(), ..Default::default() });
                self.ask_ai(&q);
                return;
            }
            (BubbleFor::Welcome, 0) => {
                os::set_autostart(true);
                if let Some(p) = self.panel.get() {
                    p.set_autostart(os::autostart());
                }
                self.player.borrow_mut().once("happy");
            }
            (BubbleFor::NoVoice, 0) => {
                self.close_bubble();
                self.open_settings_tab(2);
                return;
            }
            (BubbleFor::Answer, 0) => self.open_panel(0),
            _ => {}
        }
        self.close_bubble();
    }
}
