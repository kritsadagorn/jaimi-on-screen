//! Jaimi's sprite atlas (assets/mascot/out): every unique 32x32 frame once, states as lists of frame indexes,
//! and themes as exact color swaps.

use serde::Deserialize;
use std::collections::HashMap;

pub const PNG: &[u8] = include_bytes!("../../../assets/mascot/out/jaimi.png");
pub const JSON: &str = include_str!("../../../assets/mascot/out/jaimi.json");
/// Theme order for cycling; names are keys of `themes` in jaimi.json.
pub const THEMES: [&str; 6] = ["pink", "mint", "sky", "lemon", "lilac", "stone"];

#[derive(Deserialize)]
pub struct Meta {
    pub cell: [u32; 2],
    pub columns: u32,
    pub count: u32,
    pub recolor: Palette,
    pub themes: HashMap<String, Palette>,
    pub states: HashMap<String, State>,
}

#[derive(Deserialize, Clone)]
pub struct Palette {
    pub body: Vec<String>,
    pub leaf: Vec<String>,
}

#[derive(Deserialize)]
pub struct State {
    pub fps: u32,
    pub frames: Vec<usize>,
}

pub struct Atlas {
    pub meta: Meta,
    rgba: Vec<u8>,
    width: u32,
}

impl Atlas {
    pub fn load() -> Result<Self, String> {
        let meta: Meta = serde_json::from_str(JSON).map_err(|e| format!("jaimi.json: {e}"))?;
        let decoder = png::Decoder::new(std::io::Cursor::new(PNG));
        let mut reader = decoder.read_info().map_err(|e| format!("jaimi.png: {e}"))?;
        let mut rgba = vec![0; reader.output_buffer_size().ok_or("jaimi.png: too big")?];
        let info = reader.next_frame(&mut rgba).map_err(|e| format!("jaimi.png: {e}"))?;
        if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
            return Err(format!("jaimi.png: expected 8-bit RGBA, got {:?} {:?}", info.color_type, info.bit_depth));
        }
        rgba.truncate(info.buffer_size());
        Ok(Atlas { meta, rgba, width: info.width })
    }

    /// Every cell, recolored to `theme` (RGBA, cell width x height).
    pub fn frames(&self, theme: &str) -> Vec<Vec<u8>> {
        let map = self.swaps(theme);
        (0..self.meta.count as usize).map(|i| self.cell(i, &map)).collect()
    }

    fn swaps(&self, theme: &str) -> Vec<([u8; 3], [u8; 3])> {
        let Some(t) = self.meta.themes.get(theme) else {
            return vec![];
        };
        let from = self.meta.recolor.body.iter().chain(&self.meta.recolor.leaf);
        let to = t.body.iter().chain(&t.leaf);
        from.zip(to).filter_map(|(a, b)| Some((rgb(a)?, rgb(b)?))).collect()
    }

    fn cell(&self, i: usize, swaps: &[([u8; 3], [u8; 3])]) -> Vec<u8> {
        let [w, h] = self.meta.cell;
        let (cx, cy) = ((i as u32 % self.meta.columns) * w, (i as u32 / self.meta.columns) * h);
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in cy..cy + h {
            let row = ((y * self.width + cx) * 4) as usize;
            for px in self.rgba[row..row + (w * 4) as usize].as_chunks::<4>().0 {
                let c = [px[0], px[1], px[2]];
                let c = if px[3] == 255 { swaps.iter().find(|(f, _)| *f == c).map_or(c, |(_, t)| *t) } else { c };
                out.extend_from_slice(&[c[0], c[1], c[2], px[3]]);
            }
        }
        out
    }
}

/// Turn a square RGBA image by quarter turns clockwise (1 = 90 degrees, 2 = 180, 3 = 270).
pub fn rotate(rgba: &[u8], n: usize, turns: u8) -> Vec<u8> {
    let mut out = vec![0; rgba.len()];
    for y in 0..n {
        for x in 0..n {
            let (nx, ny) = match turns % 4 {
                0 => (x, y),
                1 => (n - 1 - y, x),
                2 => (n - 1 - x, n - 1 - y),
                _ => (y, n - 1 - x),
            };
            out[(ny * n + nx) * 4..][..4].copy_from_slice(&rgba[(y * n + x) * 4..][..4]);
        }
    }
    out
}

pub fn rgb(hex: &str) -> Option<[u8; 3]> {
    let h = hex.strip_prefix('#')?;
    let v = u32::from_str_radix(h, 16).ok()?;
    (h.len() == 6).then_some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_matches_its_json() {
        let a = Atlas::load().unwrap();
        assert_eq!(a.meta.cell, [32, 32]);
        for s in ["idle", "listen", "think", "talk", "sleep", "happy", "music"] {
            let st = &a.meta.states[s];
            assert!(st.fps > 0 && !st.frames.is_empty(), "{s}");
            assert!(st.frames.iter().all(|&i| i < a.meta.count as usize), "{s}");
        }
        for t in THEMES {
            assert!(a.meta.themes.contains_key(t), "{t}");
        }
    }

    #[test]
    fn rotation() {
        // a 2x2 image: red at top-left
        let img = [255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(&rotate(&img, 2, 1)[4..8], &[255, 0, 0, 255], "clockwise: top-left goes top-right");
        assert_eq!(&rotate(&img, 2, 2)[12..16], &[255, 0, 0, 255]);
        assert_eq!(&rotate(&img, 2, 3)[8..12], &[255, 0, 0, 255], "counter-clockwise: goes bottom-left");
        assert_eq!(rotate(&img, 2, 4), img);
    }

    #[test]
    fn themes_swap_exact_colors() {
        let a = Atlas::load().unwrap();
        let pink = a.frames("pink");
        let mint = a.frames("mint");
        let fill = rgb(&a.meta.recolor.body[2]).unwrap();
        let mint_fill = rgb(&a.meta.themes["mint"].body[2]).unwrap();
        let count = |f: &[u8], c: [u8; 3]| f.as_chunks::<4>().0.iter().filter(|p| p[3] == 255 && p[..3] == c).count();
        let i = a.meta.states["idle"].frames[0];
        assert!(count(&pink[i], fill) > 100);
        assert_eq!(count(&mint[i], fill), 0);
        assert_eq!(count(&mint[i], mint_fill), count(&pink[i], fill));
    }
}
