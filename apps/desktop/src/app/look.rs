//! Colors (Jaimi's theme and the light/dark setting) and the frosted glass behind cards.

use super::*;

impl App {
    pub(super) fn set_theme(&self, name: &str) {
        self.cfg.borrow_mut().theme = name.into();
        self.save_cfg();
        self.player.borrow_mut().set_theme(name);
        self.repaint_sprite();
        self.paint_windows();
        if let Some(p) = self.panel.get() {
            p.set_avatar(self.player.borrow().avatar());
        }
        if self.flags.panel_open.get() {
            self.fill_settings();
        }
    }

    /// (accent, deep accent) for the current theme.
    pub(super) fn accent(&self) -> (Color, Color) {
        let theme = self.cfg.borrow().theme.clone();
        let p = self.player.borrow();
        let meta = &p.atlas.meta;
        let pal = meta.themes.get(&theme).unwrap_or(&meta.recolor);
        let (rim, fill) = (hex(&pal.body[0]), hex(&pal.body[2]));
        let ink = Color::from_rgb_u8(0x2b, 0x2a, 0x27);
        (fill, mix(rim, ink, 0.35))
    }

    pub(super) fn paint_windows(&self) {
        let (a, deep) = self.accent();
        let dark = os::prefers_dark();
        macro_rules! paint {
            ($w:expr) => {{
                let z = $w.global::<Zen>();
                z.set_accent(a);
                z.set_accent_deep(deep);
                z.set_dark(dark);
            }};
        }
        paint!(self.stage);
        if let Some(b) = self.bubble.get() {
            paint!(b);
        }
        if let Some(p) = self.panel.get() {
            paint!(p);
        }
    }

    /// Frosted glass for a card about to open at `pos` (its window's top-left, physical px): the screen behind the
    /// card (`card` = x, y, w, h in the window's logical px), blurred, with round corners of `radius` (logical px; 0 =
    /// square, for a card that clips it itself). None when turned off or not possible.
    pub(super) fn frost(&self, pos: (i32, i32), scale: f32, card: (f32, f32, f32, f32), radius: f32) -> Option<Image> {
        if !self.cfg.borrow().glass_blur {
            return None;
        }
        let r = |v: f32| (v * scale).round() as i32;
        let rect = Rect {
            left: pos.0 + r(card.0),
            top: pos.1 + r(card.1),
            right: pos.0 + r(card.0 + card.2),
            bottom: pos.1 + r(card.1 + card.3),
        };
        let px = os::capture(rect)?;
        let (w, h) = ((rect.right - rect.left) as usize, (rect.bottom - rect.top) as usize);
        let glass = frost::frosted(&px, w, h, radius * scale);
        (!glass.is_empty()).then(|| rgba_image_wh(&glass, w as u32, h as u32))
    }
}
