//! Frosted glass: a soft, blurred copy of what's behind a card, shaped like the card. Windows can't blur behind
//! the layered windows Jaimi draws with, so the app grabs the screen under a card as it opens and blurs it here.
//! The pixels live in memory only while the card is open; nothing is saved.

/// Shrink by this much, blur the small picture, stretch back: a wide blur for very little work.
const STEP: usize = 8;

/// `rgba` (w x h, opaque) blurred and cut to a rounded rectangle with corner radius `r` (px; 0 = square).
/// RGBA, straight alpha.
pub fn frosted(rgba: &[u8], w: usize, h: usize, r: f32) -> Vec<u8> {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return vec![];
    }
    // 1. average STEP x STEP blocks
    let (sw, sh) = (w.div_ceil(STEP), h.div_ceil(STEP));
    let mut small = vec![[0f32; 3]; sw * sh];
    for (sy, row) in small.chunks_mut(sw).enumerate() {
        for (sx, out) in row.iter_mut().enumerate() {
            let (mut acc, mut n) = ([0f32; 3], 0f32);
            for y in sy * STEP..((sy + 1) * STEP).min(h) {
                for x in sx * STEP..((sx + 1) * STEP).min(w) {
                    let p = &rgba[(y * w + x) * 4..];
                    for c in 0..3 {
                        acc[c] += p[c] as f32;
                    }
                    n += 1.0;
                }
            }
            *out = acc.map(|v| v / n);
        }
    }
    // 2. two box-blur passes each way on the small picture
    for _ in 0..2 {
        small = box_blur(&small, sw, sh, 2, true);
        small = box_blur(&small, sw, sh, 2, false);
    }
    // 3. stretch back (bilinear), and cut the corners round (anti-aliased)
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let fy = ((y as f32 + 0.5) / STEP as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let (y0, ty) = (fy.floor() as usize, fy.fract());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..w {
            let fx = ((x as f32 + 0.5) / STEP as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let (x0, tx) = (fx.floor() as usize, fx.fract());
            let x1 = (x0 + 1).min(sw - 1);
            let o = &mut out[(y * w + x) * 4..(y * w + x) * 4 + 4];
            for c in 0..3 {
                let top = small[y0 * sw + x0][c] * (1.0 - tx) + small[y0 * sw + x1][c] * tx;
                let bot = small[y1 * sw + x0][c] * (1.0 - tx) + small[y1 * sw + x1][c] * tx;
                o[c] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
            }
            o[3] = (coverage(x, y, w, h, r) * 255.0).round() as u8;
        }
    }
    out
}

fn box_blur(src: &[[f32; 3]], w: usize, h: usize, rad: usize, horizontal: bool) -> Vec<[f32; 3]> {
    let mut dst = vec![[0f32; 3]; w * h];
    let (len, lines) = if horizontal { (w, h) } else { (h, w) };
    let at = |line: usize, i: usize| if horizontal { line * w + i } else { i * w + line };
    for line in 0..lines {
        for i in 0..len {
            let (lo, hi) = (i.saturating_sub(rad), (i + rad).min(len - 1));
            let mut acc = [0f32; 3];
            for j in lo..=hi {
                let p = src[at(line, j)];
                for c in 0..3 {
                    acc[c] += p[c];
                }
            }
            let n = (hi - lo + 1) as f32;
            dst[at(line, i)] = acc.map(|v| v / n);
        }
    }
    dst
}

/// How much of pixel (x, y) is inside a w x h rectangle with round corners of radius r.
fn coverage(x: usize, y: usize, w: usize, h: usize, r: f32) -> f32 {
    if r <= 0.0 {
        return 1.0;
    }
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let cx = px.clamp(r, w as f32 - r);
    let cy = py.clamp(r, h as f32 - r);
    let d = (px - cx).hypot(py - cy);
    (r - d + 0.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_color_stays_flat_and_corners_are_cut() {
        let (w, h) = (40, 30);
        let src: Vec<u8> = (0..w * h).flat_map(|_| [100, 150, 200, 255]).collect();
        let out = frosted(&src, w, h, 8.0);
        let px = |x: usize, y: usize| &out[(y * w + x) * 4..(y * w + x) * 4 + 4];
        assert_eq!(px(20, 15), &[100, 150, 200, 255]);
        assert_eq!(px(0, 0)[3], 0, "outside the round corner");
        assert_eq!(px(8, 0)[3], 255, "straight edge");
    }

    #[test]
    fn sharp_edges_go_soft() {
        let (w, h) = (64, 8);
        let src: Vec<u8> =
            (0..w * h).flat_map(|i| if i % w < w / 2 { [0, 0, 0, 255] } else { [255, 255, 255, 255] }).collect();
        let out = frosted(&src, w, h, 0.0);
        assert!(out.chunks(4).all(|p| p[3] == 255), "no corners to cut: opaque");
        let at = |x: usize| out[(4 * w + x) * 4];
        assert!(at(30) > 40 && at(33) < 215, "{} {}", at(30), at(33));
        assert!(at(2) < at(30) && at(33) < at(61));
    }
}
