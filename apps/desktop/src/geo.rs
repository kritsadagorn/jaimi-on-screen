//! Where Jaimi's window goes. Pure geometry in physical pixels, so it can be tested without a screen.
//!
//! Floating, the window is the sprite plus room for its glow. Tucked into a screen edge, the window is a "lane"
//! running from the edge inward, and the sprite slides along it: `u` is how far the sprite's edge-facing side is
//! inside the screen (negative = partly behind the edge). Tucked shows only the leaves, peeking shows down to the
//! eyes, out is a small gap from the edge. Popping out and tucking in are just `u` animating, clipped by the
//! lane at the edge, so Jaimi really comes out of the edge.

use crate::os::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    pub fn parse(s: &str) -> Option<Edge> {
        Some(match s {
            "left" => Edge::Left,
            "right" => Edge::Right,
            "top" => Edge::Top,
            "bottom" => Edge::Bottom,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Edge::Left => "left",
            Edge::Right => "right",
            Edge::Top => "top",
            Edge::Bottom => "bottom",
        }
    }
    /// Quarter turns (clockwise) that point the leaves away from this edge, into the screen.
    pub fn turns(self) -> u8 {
        match self {
            Edge::Bottom => 0,
            Edge::Left => 1,
            Edge::Top => 2,
            Edge::Right => 3,
        }
    }
    pub fn along_x(self) -> bool {
        matches!(self, Edge::Top | Edge::Bottom)
    }
}

/// Sprite rows (from the top) that show when tucked: the leaves and the crown of the head.
pub const TUCK_ROW: i32 = 14;
/// ...and when the pointer is on it: down to the eyes.
pub const PEEK_ROW: i32 = 22;

/// Sizes for one display: sprite zoom `k` (the 32 px art drawn k times) and the UI scale `u`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub k: i32,
    pub u: f32,
}

impl Metrics {
    /// For a display scale (1.0 = 100 %): 2x art at 100 %, 3x at 150 %, 4x at 200 %.
    pub fn for_scale(scale: f32) -> Metrics {
        Metrics { k: ((2.0 * scale - 0.01).round() as i32).max(2), u: scale.max(1.0) }
    }
    /// sprite size
    pub fn s(&self) -> i32 {
        32 * self.k
    }
    /// room around the sprite for its glow
    pub fn margin(&self) -> i32 {
        (self.s() as f32 * 0.45).round() as i32
    }
    /// how far from the edge Jaimi stands when out
    pub fn gap(&self) -> i32 {
        (14.0 * self.u).round() as i32
    }
    pub fn u_tucked(&self) -> i32 {
        -(32 - TUCK_ROW) * self.k
    }
    pub fn u_peek(&self) -> i32 {
        -(32 - PEEK_ROW) * self.k
    }
    /// lane depth: the sprite out at `gap`, plus room for the bounce and the glow
    fn depth(&self) -> i32 {
        self.s() + self.gap() + (12.0 * self.u).round() as i32 + self.margin()
    }
}

/// Keep the along-edge coordinate on the screen.
pub fn clamp_at(edge: Edge, at: i32, wa: Rect, s: i32) -> i32 {
    if edge.along_x() {
        at.clamp(wa.left, (wa.right - s).max(wa.left))
    } else {
        at.clamp(wa.top, (wa.bottom - s).max(wa.top))
    }
}

/// The sprite's top-left on screen, tucked into `edge` at depth `u`.
pub fn sprite_at(edge: Edge, at: i32, wa: Rect, s: i32, u: i32) -> (i32, i32) {
    let at = clamp_at(edge, at, wa, s);
    match edge {
        Edge::Bottom => (at, wa.bottom - u - s),
        Edge::Top => (at, wa.top + u),
        Edge::Left => (wa.left + u, at),
        Edge::Right => (wa.right - u - s, at),
    }
}

/// The window while tucked into `edge`: from the edge inward, as wide as the sprite plus its glow.
pub fn lane(edge: Edge, at: i32, wa: Rect, m: Metrics) -> Rect {
    let (s, g, d) = (m.s(), m.margin(), m.depth());
    let at = clamp_at(edge, at, wa, s);
    match edge {
        Edge::Bottom => Rect { left: at - g, top: wa.bottom - d, right: at + s + g, bottom: wa.bottom },
        Edge::Top => Rect { left: at - g, top: wa.top, right: at + s + g, bottom: wa.top + d },
        Edge::Left => Rect { left: wa.left, top: at - g, right: wa.left + d, bottom: at + s + g },
        Edge::Right => Rect { left: wa.right - d, top: at - g, right: wa.right, bottom: at + s + g },
    }
}

/// The window while floating: the sprite and its glow.
pub fn float_rect(pos: (i32, i32), m: Metrics) -> Rect {
    let (s, g) = (m.s(), m.margin());
    Rect { left: pos.0 - g, top: pos.1 - g, right: pos.0 + s + g, bottom: pos.1 + s + g }
}

/// The edge nearest to a floating sprite: (edge, along-edge coordinate, how far the sprite is from it).
pub fn nearest(pos: (i32, i32), s: i32, wa: Rect) -> (Edge, i32, i32) {
    let d = [
        (pos.0 - wa.left, Edge::Left),
        (wa.right - (pos.0 + s), Edge::Right),
        (pos.1 - wa.top, Edge::Top),
        (wa.bottom - (pos.1 + s), Edge::Bottom),
    ];
    let (dist, edge) = d.into_iter().min_by_key(|(d, _)| *d).unwrap();
    let at = if edge.along_x() { pos.0 } else { pos.1 };
    (edge, clamp_at(edge, at, wa, s), dist)
}

/// The dial around a floating Jaimi.
#[derive(Clone, Debug, PartialEq)]
pub struct DialGeom {
    /// window rect on screen
    pub win: Rect,
    pub radius: f32,
    /// the drawn part of the ring (degrees, clockwise from the right)
    pub from: f32,
    pub span: f32,
    /// the middle slot's angle, and from one slot to the next (degrees)
    pub center: f32,
    pub step: f32,
    /// the slots that show, `lo` to `hi` (0 is the middle one); the other buttons wait just past the ends
    pub lo: i32,
    pub hi: i32,
    /// half a step on a fan with an even number of buttons, so they sit evenly about the middle
    pub bias: f32,
    /// how many buttons
    pub n: usize,
}

/// Where a button is, from Jaimi's center.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// degrees, clockwise from the right; not wrapped, so the stage turns it the short way
    pub angle: f32,
    pub dx: f32,
    pub dy: f32,
    /// in a slot (or waiting past the ends, unseen)
    pub shown: bool,
}

/// How many buttons show at once on a whole ring or along an edge, and in a corner. The rest come round with the
/// mouse wheel.
pub const RING_SLOTS: usize = 7;
pub const CORNER_SLOTS: usize = 5;

impl DialGeom {
    /// More buttons than slots: the wheel turns the dial.
    pub fn turns(&self) -> bool {
        self.hi - self.lo + 1 < self.n as i32
    }

    /// Where each button is (in the order given, the most used first) after the dial has turned `scroll` slots.
    /// The first sits in the middle and the next ones either side of it, so turning either way brings in the rest.
    pub fn slots(&self, scroll: i32) -> Vec<Slot> {
        let n = self.n as i32;
        let k = self.hi - self.lo + 1;
        // the hidden ones half past each end
        let base = self.lo - (n - k) / 2;
        (0..n)
            .map(|o| {
                let c = if o == 0 {
                    0
                } else if o % 2 == 1 {
                    (o + 1) / 2
                } else {
                    n - o / 2
                };
                let p = (c - scroll - base).rem_euclid(n.max(1)) + base;
                let angle = self.center + (p.clamp(self.lo - 1, self.hi + 1) as f32 + self.bias) * self.step;
                let r = angle.to_radians();
                Slot {
                    angle,
                    dx: self.radius * r.cos(),
                    dy: self.radius * r.sin(),
                    shown: (self.lo..=self.hi).contains(&p),
                }
            })
            .collect()
    }
}

/// Lay out `n` buttons around Jaimi (`center`). A full ring when there's room; near an edge or a corner the
/// buttons fan out on the open side, on a wider ring if they need it. With more buttons than slots the wheel turns
/// the dial ([`DialGeom::slots`]); a full ring then leaves a gap at the bottom where they come and go. The window has
/// room for a button's name beside it (on the outside, or centered above or below), but never goes past the work
/// area: a name that would, is moved in by the stage (`stage.slint`).
pub fn dial(center: (i32, i32), wa: Rect, m: Metrics, n: usize) -> DialGeom {
    let u = m.u;
    let b = 48.0 * u; // a button under the pointer
    let (gap, text) = (30.0 * u, 170.0 * u);
    let label = gap + text;
    let r0 = 78.0 * u;
    let need = (r0 + b / 2.0 + 6.0 * u) as i32;
    let (c0, c1) = center;
    let blocked = [
        (c0 - wa.left < need, (1.0, 0.0)),
        (wa.right - c0 < need, (-1.0, 0.0)),
        (c1 - wa.top < need, (0.0, 1.0)),
        (wa.bottom - c1 < need, (0.0, -1.0)),
    ];
    let away = blocked.iter().filter(|(b, _)| *b).fold((0.0f32, 0.0f32), |a, (_, v)| (a.0 + v.0, a.1 + v.1));
    let count = blocked.iter().filter(|(b, _)| *b).count();
    // the slots that show: lo..=hi about the middle one
    let range = |k: usize| (-(k as i32) / 2, (k as i32 - 1) / 2);
    let (center, step, (lo, hi), bias, radius, from, span) = if count == 0 || n < 2 {
        let k = n.clamp(1, RING_SLOTS);
        let turns = n > k;
        // the first at the top; when more come round, one slot at the bottom stays empty for them to come and go
        let step = 360.0 / if turns { k + 1 } else { k } as f32;
        let (lo, hi) = range(k);
        let (from, span) =
            if turns { (-90.0 + (lo as f32 - 0.5) * step, k as f32 * step) } else { (-90.0, 360.0 - 360.0 / 40.0) };
        (-90.0, step, (lo, hi), 0.0, r0, from, span)
    } else {
        let dir = if away == (0.0, 0.0) { -90.0 } else { away.1.atan2(away.0).to_degrees() };
        // along one edge: a half circle; in a corner: a quarter with fewer slots, on a wider ring so they still fit
        let (span, most) = if count == 1 { (180.0f32, RING_SLOTS) } else { (90.0, CORNER_SLOTS) };
        let k = n.min(most);
        let step = span / (k - 1) as f32;
        let fit = (b + 6.0 * u) / step.to_radians();
        let bias = if k % 2 == 0 { 0.5 } else { 0.0 };
        (dir, step, range(k), bias, r0.max(fit), dir - span / 2.0 - 6.0, span + 12.0)
    };
    let items: Vec<(f32, f32)> = (lo..=hi)
        .map(|p| {
            let a = (center + (p as f32 + bias) * step).to_radians();
            (radius * a.cos(), radius * a.sin())
        })
        .collect();
    let (s, g) = (m.s() as f32, m.margin() as f32);
    let half = s / 2.0 + g;
    let (mut l, mut t, mut r, mut bt) = (-half, -half, half, half);
    for &(dx, dy) in &items {
        let (mut bl, mut btop, mut br, mut bb) = (dx - b / 2.0, dy - b / 2.0, dx + b / 2.0, dy + b / 2.0);
        if dx.abs() > radius * 0.35 {
            if dx > 0.0 { br = dx + label } else { bl = dx - label }
        } else {
            if dy < 0.0 {
                btop = dy - gap - 30.0 * u
            } else {
                bb = dy + gap + 30.0 * u
            }
            (bl, br) = (bl.min(dx - text / 2.0), br.max(dx + text / 2.0));
        }
        // the button's shadow
        (bl, btop, br, bb) = (bl - 10.0 * u, btop - 8.0 * u, br + 10.0 * u, bb + 14.0 * u);
        (l, t, r, bt) = (l.min(bl), t.min(btop), r.max(br), bt.max(bb));
    }
    let win = Rect {
        left: (c0 + l.floor() as i32).max(wa.left.min(c0 - half as i32)),
        top: (c1 + t.floor() as i32).max(wa.top.min(c1 - half as i32)),
        right: (c0 + r.ceil() as i32).min(wa.right.max(c0 + half as i32)),
        bottom: (c1 + bt.ceil() as i32).min(wa.bottom.max(c1 + half as i32)),
    };
    DialGeom { win, radius, from, span, center, step, lo, hi, bias, n }
}

/// The part of `win` that is on the work area, in the window's own coordinates: where things like a button's name
/// may go and still be seen.
pub fn visible(win: Rect, wa: Rect) -> (i32, i32, i32, i32) {
    let (w, h) = (win.right - win.left, win.bottom - win.top);
    (
        (wa.left - win.left).clamp(0, w),
        (wa.top - win.top).clamp(0, h),
        (wa.right - win.left).clamp(0, w),
        (wa.bottom - win.top).clamp(0, h),
    )
}

/// The music layer: previous, the cover (play or pause) and next on a second arc outside the dial's, toward where the
/// dial opens (under it when it's a whole ring), and the song's name beyond the cover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MusicArc {
    /// Where the cover is, from Jaimi's center: degrees clockwise from the right.
    pub dir: f32,
    /// From the cover to each button: previous at `dir - step`, next at `dir + step` (signed so that previous is on
    /// the left, or above on an upright arc).
    pub step: f32,
    pub radius: f32,
    /// Everything in it on the screen, shadows included.
    pub bounds: Rect,
}

/// How far outside the dial's ring the music arc is, at 100 %.
pub const MUSIC_GAP: f32 = 80.0;
/// The widest the song's name gets, at 100 %.
pub const SONG_W: f32 = 240.0;

/// The cover button's size: the 16-pixel cover in whole screen pixels (2 or more each), and a rim (`stage.slint`).
pub fn cover_size(u: f32) -> f32 {
    16.0 * (3.0 * u).floor().max(2.0) + 8.0 * u
}

/// Lay out the music arc for the dial `d` around `center`: on the dial's open side, or for a whole ring under it (over
/// it, or beside it, when the screen ends there).
pub fn music_arc(center: (i32, i32), d: &DialGeom, wa: Rect, m: Metrics) -> MusicArc {
    let u = m.u;
    let radius = d.radius + MUSIC_GAP * u;
    let cover = cover_size(u);
    // the cover and a button (48 under the pointer) side by side, a little apart
    let step = ((cover / 2.0 + 24.0 * u + 12.0 * u) / radius).to_degrees();
    let at = |a: f32, r: f32| (center.0 as f32 + r * a.to_radians().cos(), center.1 as f32 + r * a.to_radians().sin());
    let arc = |dir: f32| {
        // previous on the left (or above, on an upright arc)
        let (a, b) = (at(dir - step, radius), at(dir + step, radius));
        let upright = dir.to_radians().cos().abs() > dir.to_radians().sin().abs();
        let flip = if upright { a.1 > b.1 } else { a.0 > b.0 };
        let step = if flip { -step } else { step };
        let (mut l, mut t, mut r, mut bt) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        let mut grow = |x0: f32, y0: f32, x1: f32, y1: f32| {
            (l, t, r, bt) = (l.min(x0), t.min(y0), r.max(x1), bt.max(y1));
        };
        for (k, half) in [(-1.0, 24.0 * u), (0.0, cover / 2.0), (1.0, 24.0 * u)] {
            let (x, y) = at(dir + k * step, radius);
            // with the shadow
            grow(x - half - 12.0 * u, y - half - 10.0 * u, x + half + 12.0 * u, y + half + 16.0 * u);
        }
        // the song's name beyond the cover: beside it, or over or under it (as `stage.slint` puts it)
        let (cx, cy) = at(dir, radius);
        let (w, h, gap) = (SONG_W * u, 28.0 * u, cover / 2.0 + 8.0 * u);
        let c = dir.to_radians().cos();
        let (x0, y0) = if c.abs() > 0.6 {
            (if c > 0.0 { cx + gap } else { cx - gap - w }, cy - h / 2.0)
        } else {
            (cx - w / 2.0, if dir.to_radians().sin() > 0.0 { cy + gap } else { cy - gap - h })
        };
        grow(x0 - 10.0 * u, y0 - 10.0 * u, x0 + w + 10.0 * u, y0 + h + 12.0 * u);
        let bounds =
            Rect { left: l.floor() as i32, top: t.floor() as i32, right: r.ceil() as i32, bottom: bt.ceil() as i32 };
        MusicArc { dir, step, radius, bounds }
    };
    let fits = |b: Rect| b.left >= wa.left && b.top >= wa.top && b.right <= wa.right && b.bottom <= wa.bottom;
    let choices: Vec<f32> = if d.span > 300.0 { vec![90.0, -90.0, 0.0, 180.0] } else { vec![d.from + d.span / 2.0] };
    let mut best = choices.iter().map(|&dir| arc(dir)).find(|a| fits(a.bounds)).unwrap_or_else(|| arc(choices[0]));
    // what doesn't fit is on the screen's edge (the song's name moves in by itself)
    let b = &mut best.bounds;
    (b.left, b.top, b.right, b.bottom) =
        (b.left.max(wa.left), b.top.max(wa.top), b.right.min(wa.right), b.bottom.min(wa.bottom));
    best
}

/// The smallest rectangle holding both.
pub fn union(a: Rect, b: Rect) -> Rect {
    Rect {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

/// The speech bubble's window, as laid out by `panel.slint` (physical px).
#[derive(Clone, Copy, Debug)]
pub struct SpeechDims {
    pub win_h: i32,
    /// the bubble's edge nearest Jaimi, in the window: when Jaimi is on the left, and when it's on the right
    pub tip_left: i32,
    pub tip_right: i32,
    /// the bubble's highest top and its largest height
    pub card_top: i32,
    pub max_h: i32,
    /// room between Jaimi and the bubble
    pub gap: i32,
    /// how far past Jaimi's middle the bubble's anchored edge sits
    pub anchor: i32,
}

/// Where the speech bubble goes for Jaimi's sprite at `r`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speech {
    pub x: i32,
    pub y: i32,
    /// Jaimi is left of the bubble
    pub tail_left: bool,
    /// the bubble grows upward from below Jaimi's middle (Jaimi is in the lower half of the screen)
    pub grow_up: bool,
    /// Jaimi's middle, in the window
    pub tail_y: i32,
}

/// The bubble sits on the side of Jaimi with more room, its anchored edge just past Jaimi's middle, and grows toward
/// the middle of the screen. Its clear margins may hang off the work area; the bubble itself stays on it.
pub fn speech(r: Rect, wa: Rect, d: &SpeechDims) -> Speech {
    let c = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let tail_left = c.0 <= (wa.left + wa.right) / 2;
    let grow_up = c.1 > (wa.top + wa.bottom) / 2;
    let x = if tail_left { r.right + d.gap - d.tip_left } else { r.left - d.gap - d.tip_right };
    let y = if grow_up { c.1 + d.anchor - (d.card_top + d.max_h) } else { c.1 - d.anchor - d.card_top };
    let x = x.clamp(wa.left - d.tip_left, (wa.right - d.tip_right).max(wa.left - d.tip_left));
    let below = d.win_h - d.card_top - d.max_h;
    let y = y.clamp(wa.top - d.card_top, (wa.bottom - d.win_h + below).max(wa.top - d.card_top));
    Speech { x, y, tail_left, grow_up, tail_y: c.1 - y }
}

/// Easing curves for Jaimi's moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
    /// overshoots a little and settles: popping out
    OutBack,
    OutCubic,
    InCubic,
    InOutCubic,
}

impl Ease {
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::OutBack => {
                let (c1, c3) = (1.70158, 2.70158);
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
            Ease::OutCubic => 1.0 - (1.0 - t).powi(3),
            Ease::InCubic => t * t * t,
            Ease::InOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WA: Rect = Rect { left: 0, top: 48, right: 1920, bottom: 1080 };
    const M: Metrics = Metrics { k: 2, u: 1.0 };

    fn inside(outer: Rect, x: i32, y: i32) -> bool {
        x >= outer.left && x <= outer.right && y >= outer.top && y <= outer.bottom
    }

    #[test]
    fn metrics_follow_the_display_scale() {
        assert_eq!(Metrics::for_scale(1.0).k, 2);
        assert_eq!(Metrics::for_scale(1.25).k, 2);
        assert_eq!(Metrics::for_scale(1.5).k, 3);
        assert_eq!(Metrics::for_scale(2.0).k, 4);
        assert_eq!(M.u_tucked(), -36);
    }

    #[test]
    fn tucked_sprite_shows_only_the_leaves_inside_its_lane() {
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let lane = lane(edge, 500, WA, M);
            // the lane sits on the edge, inside the work area
            assert!(
                lane.left >= WA.left && lane.right <= WA.right && lane.top >= WA.top && lane.bottom <= WA.bottom,
                "{edge:?}"
            );
            let (x, y) = sprite_at(edge, 500, WA, M.s(), M.u_tucked());
            // what shows: the sprite clipped to the lane, 28 px deep (rows 0..14 at 2x)
            let vis = Rect {
                left: x.max(lane.left),
                top: y.max(lane.top),
                right: (x + M.s()).min(lane.right),
                bottom: (y + M.s()).min(lane.bottom),
            };
            let depth = if edge.along_x() { vis.bottom - vis.top } else { vis.right - vis.left };
            assert_eq!(depth, TUCK_ROW * M.k, "{edge:?}");
            // out: the whole sprite is inside the lane, a gap from the edge
            let (x, y) = sprite_at(edge, 500, WA, M.s(), M.gap());
            assert!(inside(lane, x, y) && inside(lane, x + M.s(), y + M.s()), "{edge:?}");
        }
    }

    #[test]
    fn nearest_edge() {
        assert_eq!(nearest((1800, 500), 64, WA), (Edge::Right, 500, 56));
        assert_eq!(nearest((300, 60), 64, WA).0, Edge::Top);
        assert_eq!(nearest((1900, 1070), 64, WA), (Edge::Bottom, 1856, -54), "along-edge clamped");
    }

    #[test]
    fn dial_is_a_ring_in_the_open_and_a_fan_by_an_edge() {
        let centers = [(900, 500), (900, 1080 - 14 - 32), (1920 - 46, 1080 - 46)];
        let at = |d: &DialGeom| -> Vec<(f32, f32)> { d.slots(0).iter().map(|s| (s.dx, s.dy)).collect() };
        let open = dial(centers[0], WA, M, 5);
        assert_eq!(open.span, 351.0);
        assert!(at(&open).iter().all(|(dx, dy)| (dx.hypot(*dy) - 78.0).abs() < 0.1));
        // first button straight up
        assert!(at(&open)[0].0.abs() < 0.01 && at(&open)[0].1 < 0.0);
        assert!(!open.turns() && open.slots(0).iter().all(|s| s.shown));

        // out of the bottom edge: every button above Jaimi
        let bottom = dial(centers[1], WA, M, 5);
        assert!(at(&bottom).iter().all(|(_, dy)| *dy < 1.0), "{:?}", at(&bottom));
        // in a corner: on the open side, spread wider so the buttons don't overlap
        let corner = dial(centers[2], WA, M, 5);
        assert!(at(&corner).iter().all(|(dx, dy)| *dx < 1.0 && *dy < 1.0), "{:?}", at(&corner));
        let all = at(&corner);
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!((a.0 - b.0).hypot(a.1 - b.1) >= 48.0);
            }
        }
        // the window holds every button
        for (c, d) in centers.iter().zip([open, bottom, corner]) {
            for (dx, dy) in &at(&d) {
                let (x, y) = (c.0 + *dx as i32, c.1 + *dy as i32);
                assert!(inside(d.win, x - 24, y - 24) && inside(d.win, x + 24, y + 24), "{c:?} {dx} {dy} {:?}", d.win);
            }
            assert!(inside(d.win, c.0 - 32, c.1 - 32) && inside(d.win, c.0 + 32, c.1 + 32), "Jaimi in the window");
        }
        // never past the screen (only as far as Jaimi itself is, glow included), at any edge or corner: a name that
        // won't fit outside is moved in by the stage
        let half = M.s() / 2 + M.margin();
        for c in [(60, 500), (1860, 500), (900, 60), (900, 1020), (60, 60), (1860, 60), (60, 1020), (1860, 1020)] {
            let d = dial(c, WA, M, 7);
            let w = d.win;
            assert!(
                w.left >= WA.left.min(c.0 - half)
                    && w.top >= WA.top.min(c.1 - half)
                    && w.right <= WA.right.max(c.0 + half)
                    && w.bottom <= WA.bottom.max(c.1 + half),
                "{c:?} {w:?}"
            );
        }
        // with room, a name centered over or under its button has room on both sides
        let open = dial(centers[0], WA, M, 5);
        assert!(open.win.left <= centers[0].0 - 85 && open.win.right >= centers[0].0 + 85, "{:?}", open.win);
    }

    #[test]
    fn the_wheel_brings_the_other_buttons_round() {
        let shown = |d: &DialGeom, s: i32| -> Vec<usize> {
            d.slots(s).iter().enumerate().filter(|(_, x)| x.shown).map(|(i, _)| i).collect()
        };
        for (c, k) in [((900, 500), 7), ((900, 1080 - 46), 7), ((1920 - 46, 1080 - 46), 5)] {
            let d = dial(c, WA, M, 12);
            assert!(d.turns());
            // the most used first: the first k, the first in the middle
            assert_eq!(shown(&d, 0), (0..k).collect::<Vec<_>>(), "{c:?}");
            let mid = d.slots(0)[0].angle;
            assert!((mid - d.center).abs() < 0.01, "{c:?}");
            // a turn either way brings in one more and lets one go; twelve turns come back round
            for s in [1, -1, 5, -7] {
                let now = shown(&d, s);
                assert_eq!(now.len(), k, "{c:?} {s}");
                assert_eq!(shown(&d, s + 12), now);
            }
            assert_ne!(shown(&d, 1), shown(&d, -1));
            // a button moves one slot a turn
            let (a, b) = (d.slots(0), d.slots(1));
            for (x, y) in a.iter().zip(&b) {
                if x.shown && y.shown {
                    assert!(((x.angle - y.angle).abs() - d.step).abs() < 0.01, "{c:?} {x:?} {y:?}");
                }
            }
            // shown ones never overlap, whatever the turn
            for s in -6..6 {
                let on: Vec<Slot> = d.slots(s).into_iter().filter(|x| x.shown).collect();
                for (i, a) in on.iter().enumerate() {
                    for b in &on[i + 1..] {
                        assert!((a.dx - b.dx).hypot(a.dy - b.dy) >= 52.0, "{c:?} {s} {a:?} {b:?}");
                    }
                }
            }
        }
        // a whole ring leaves its bottom free: nothing shown straight under Jaimi, and the ring isn't drawn there
        let d = dial((900, 500), WA, M, 12);
        for s in -6..6 {
            assert!(d.slots(s).iter().filter(|x| x.shown).all(|x| !(x.dx.abs() < 30.0 && x.dy > 0.0)));
        }
        let gap_mid = d.from + d.span + (360.0 - d.span) / 2.0;
        assert!((gap_mid.rem_euclid(360.0) - 90.0).abs() < 0.01, "{d:?}");
        // a corner fan is smaller than it was with seven
        assert!(dial((1920 - 46, 1080 - 46), WA, M, 12).radius < 150.0);
    }

    #[test]
    fn music_arc_follows_the_dial() {
        let dist = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
        let check = |c: (i32, i32), want: &dyn Fn(f32, f32) -> bool| {
            let d = dial(c, WA, M, 7);
            let a = music_arc(c, &d, WA, M);
            let pos = |k: f32| {
                let r = (a.dir + k * a.step).to_radians();
                (a.radius * r.cos(), a.radius * r.sin())
            };
            let (prev, cover, next) = (pos(-1.0), pos(0.0), pos(1.0));
            assert!(want(cover.0, cover.1), "{c:?} cover at {cover:?}");
            // clear of every dial button and of each other
            for b in d.slots(0).iter().filter(|s| s.shown).map(|s| (s.dx, s.dy)) {
                for p in [prev, cover, next] {
                    assert!(dist(b, p) >= 24.0 + 30.0, "{c:?} {b:?} {p:?}");
                }
            }
            assert!(dist(prev, cover) >= 24.0 + 28.0 && dist(cover, next) >= 24.0 + 28.0);
            let b = a.bounds;
            assert!(
                b.left >= WA.left && b.top >= WA.top && b.right <= WA.right && b.bottom <= WA.bottom,
                "{c:?} {b:?}"
            );
            (prev, next)
        };
        // a whole ring: under it, previous on the left
        let (prev, next) = check((900, 500), &|x, y| x.abs() < 0.1 && y > 0.0);
        assert!(prev.0 < next.0);
        // by the right edge the dial opens left, and so does the music
        let (prev, next) = check((1920 - 46, 500), &|x, y| x < 0.0 && y.abs() < 0.1);
        assert!(prev.1 < next.1, "previous above on an upright arc");
        // in the bottom right corner: up and left
        check((1920 - 46, 1080 - 46), &|x, y| x < 0.0 && y < 0.0);
        // a whole ring with no room under it: over it
        check((900, 1080 - 150), &|x, y| x.abs() < 0.1 && y < 0.0);
    }

    #[test]
    fn speech_bubble_points_at_jaimi_from_the_open_side() {
        // the window as panel.slint lays it out at 100 %: 14 px of side room, 296 px bubble
        let d = SpeechDims {
            win_h: 12 + 328 + 24,
            tip_left: 14,
            tip_right: 14 + 296,
            card_top: 12,
            max_h: 328,
            gap: 4,
            anchor: 26,
        };
        // Jaimi at the bottom right: bubble on its left, growing up, the tail at Jaimi's middle
        let r = Rect { left: 1820, top: 950, right: 1884, bottom: 1014 };
        let sp = speech(r, WA, &d);
        assert!(!sp.tail_left && sp.grow_up);
        assert_eq!(sp.x + d.tip_right, r.left - 4, "bubble just left of Jaimi");
        assert_eq!(sp.y + sp.tail_y, 982);
        let bottom = sp.y + d.card_top + d.max_h;
        assert_eq!(bottom, 982 + 26, "bubble's bottom just under Jaimi's middle");
        // Jaimi at the top left (under a top taskbar): bubble on its right, growing down, kept on the screen
        let r = Rect { left: 30, top: 62, right: 94, bottom: 126 };
        let sp = speech(r, WA, &d);
        assert!(sp.tail_left && !sp.grow_up);
        assert_eq!(sp.x + d.tip_left, 98);
        assert!(sp.y + d.card_top >= WA.top, "bubble below the taskbar");
        assert!((sp.y + d.card_top..sp.y + d.card_top + d.max_h).contains(&(sp.y + sp.tail_y)));
    }

    #[test]
    fn easing_ends() {
        for e in [Ease::OutBack, Ease::OutCubic, Ease::InCubic, Ease::InOutCubic] {
            assert!(e.at(0.0).abs() < 1e-5 && (e.at(1.0) - 1.0).abs() < 1e-5, "{e:?}");
        }
        assert!(Ease::OutBack.at(0.7) > 1.0, "overshoots");
    }
}
