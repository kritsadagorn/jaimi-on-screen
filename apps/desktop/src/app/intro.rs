//! Hello on start: Jaimi appears pixel by pixel (an ordered dither, the way old consoles faded in), a few pixel
//! sparks fly out, a happy hop and a soft chime. The very first time, a bubble says hi and offers to open with
//! Windows.

use super::*;

/// The order Jaimi's pixels appear in: a 4x4 Bayer matrix, one step per value.
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
pub(crate) const STEPS: u8 = 16;
const STEP: Duration = Duration::from_millis(24);

/// `rgba` (an `n` x `n` sprite) with only the pixels of the first `level` dither steps (0 = none, 16 = all).
pub(crate) fn dither(rgba: &[u8], n: usize, level: u8) -> Vec<u8> {
    let mut out = rgba.to_vec();
    for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i % n, i / n);
        if BAYER[y % 4][x % 4] >= level {
            px[3] = 0;
        }
    }
    out
}

impl App {
    /// Say hello after `delay` (longer at sign-in, while the desktop is still appearing).
    pub(super) fn intro(&self, delay: Duration) {
        self.flags.appearing.set(true);
        let w = self.weak();
        slint::Timer::single_shot(delay, move || {
            let Some(a) = w.upgrade() else { return };
            a.startup_sound();
            if a.docked_edge().is_some() {
                // tucked into an edge, the dissolve would hardly show: come out of the edge instead
                a.flags.appearing.set(false);
                a.repaint_sprite();
                let _ = a.stage.show();
                a.call_out();
                a.welcome_later();
            } else {
                a.stage.set_frame(Image::default());
                a.stage.set_outline(Image::default());
                let _ = a.stage.show();
                a.dissolve_step(1);
            }
        });
    }

    fn dissolve_step(&self, level: u8) {
        if level > STEPS {
            self.flags.appearing.set(false);
            self.repaint_sprite();
            self.sparks();
            self.player.borrow_mut().once("happy");
            self.refresh_state();
            self.idle_restart();
            self.welcome_later();
            return;
        }
        {
            let p = self.player.borrow();
            let n = p.n() as usize;
            let cell = p.atlas.meta.states.get(p.base).map_or(0, |s| s.frames[0]);
            let turned = sprite::rotate(&p.frames[cell], n, p.turns);
            self.stage.set_frame(rgba_image(&dither(&turned, n, level), n as u32));
        }
        let w = self.weak();
        slint::Timer::single_shot(STEP, move || {
            if let Some(a) = w.upgrade() {
                a.dissolve_step(level + 1);
            }
        });
    }

    /// A ring of pixel sparks flying out of Jaimi, once.
    pub(super) fn sparks(&self) {
        self.stage.set_burst(true);
        let w = self.weak();
        slint::Timer::single_shot(Duration::from_millis(700), move || {
            if let Some(a) = w.upgrade() {
                a.stage.set_burst(false);
            }
        });
    }

    /// The opening chime, unless sounds are unwelcome right now.
    fn startup_sound(&self) {
        let c = self.cfg.borrow();
        if c.start_sound && !c.quiet && !c.hidden && !os::busy() {
            os::play_wav(sound::startup());
        }
    }

    /// The first time only: say hi, and offer to open with Windows (unless it already does).
    fn welcome_later(&self) {
        if self.cfg.borrow().welcomed {
            return;
        }
        self.cfg.borrow_mut().welcomed = true;
        self.save_cfg();
        if os::autostart() {
            return;
        }
        let w = self.weak();
        slint::Timer::single_shot(Duration::from_millis(900), move || {
            if let Some(a) = w.upgrade() {
                a.show_bubble(
                    tr!("Hi, I'm Jaimi"),
                    tr!("I'll wait at the edge of your screen. Point at me for shortcuts, click me to ask. Open me when Windows starts?"),
                    "",
                    &[Act::OpenAtStartup, Act::NotNow],
                    BubbleFor::Welcome,
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dither_reveals_every_pixel_once() {
        let n = 8;
        let solid = vec![255u8; n * n * 4];
        let shown = |level| dither(&solid, n, level).chunks(4).filter(|p| p[3] > 0).count();
        assert_eq!(shown(0), 0);
        assert_eq!(shown(STEPS), n * n);
        // each step adds the same share of the pixels
        for level in 1..=STEPS {
            assert_eq!(shown(level) - shown(level - 1), n * n / 16);
        }
    }
}
