//! Jaimi's pixel animation: the mascot's states from the atlas, in the current color and turned for an edge.

use super::*;

/// with a matching outline for the highlight.
pub(super) struct Player {
    pub(super) atlas: Atlas,
    pub(super) frames: Vec<Vec<u8>>,
    pub(super) images: Vec<Image>,
    pub(super) outlines: Vec<Image>,
    pub(super) upright: Vec<Image>,
    pub(super) turns: u8,
    pub(super) base: &'static str,
    pub(super) state: &'static str,
    pub(super) once: bool,
    pub(super) tick: usize,
    pub(super) shown: Option<usize>,
}

impl Player {
    pub(super) fn new(atlas: Atlas, theme: &str) -> Self {
        let mut p = Player {
            atlas,
            frames: vec![],
            images: vec![],
            outlines: vec![],
            upright: vec![],
            turns: 0,
            base: "idle",
            state: "idle",
            once: false,
            tick: 0,
            shown: None,
        };
        p.set_theme(theme);
        p
    }

    pub(super) fn n(&self) -> u32 {
        self.atlas.meta.cell[0]
    }

    pub(super) fn set_theme(&mut self, theme: &str) {
        self.frames = self.atlas.frames(theme);
        let n = self.n();
        self.upright = self.frames.iter().map(|f| rgba_image(f, n)).collect();
        self.rebuild();
    }

    /// True when the turn changed (the frame on screen must be replaced).
    pub(super) fn set_turns(&mut self, t: u8) -> bool {
        if t == self.turns {
            return false;
        }
        self.turns = t;
        self.rebuild();
        true
    }

    pub(super) fn rebuild(&mut self) {
        let n = self.n();
        let turned: Vec<Vec<u8>> = self.frames.iter().map(|f| sprite::rotate(f, n as usize, self.turns)).collect();
        self.images = turned.iter().map(|f| rgba_image(f, n)).collect();
        self.outlines = turned.iter().map(|f| rgba_image(&icons::outline(f, n as usize), n)).collect();
        self.shown = None;
    }

    pub(super) fn set_base(&mut self, s: &'static str) {
        if self.base != s {
            self.base = s;
            if !self.once {
                (self.state, self.tick) = (s, 0);
            }
        }
    }

    pub(super) fn once(&mut self, s: &'static str) {
        (self.state, self.once, self.tick) = (s, true, 0);
    }

    pub(super) fn fps(&self) -> u32 {
        self.atlas.meta.states.get(self.state).map_or(12, |s| s.fps.max(1))
    }

    /// One animation tick; the cell to show if it changed.
    pub(super) fn step(&mut self) -> Option<usize> {
        let len = self.atlas.meta.states[self.state].frames.len();
        if self.once && self.tick >= len {
            (self.state, self.once, self.tick) = (self.base, false, 0);
        }
        let frames = &self.atlas.meta.states[self.state].frames;
        let cell = frames[self.tick % frames.len()];
        self.tick += 1;
        (self.shown != Some(cell)).then(|| {
            self.shown = Some(cell);
            cell
        })
    }

    /// Upright first frame of the current state, for the panel's header.
    pub(super) fn avatar(&self) -> Image {
        let cell = self.atlas.meta.states.get(self.base).map_or(0, |s| s.frames[0]);
        self.upright[cell].clone()
    }
}
