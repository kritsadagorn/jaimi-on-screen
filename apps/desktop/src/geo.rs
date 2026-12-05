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
    /// button centers, from Jaimi's center
    pub items: Vec<(f32, f32)>,
    pub radius: f32,
    /// the drawn part of the ring (degrees, clockwise from the right)
    pub from: f32,
    pub span: f32,
}

/// Lay out `n` buttons around Jaimi (`center`). A full ring when there's room; near an edge or a corner the
/// buttons fan out on the open side, on a wider ring if they need it.
pub fn dial(center: (i32, i32), wa: Rect, m: Metrics, n: usize) -> DialGeom {
    let u = m.u;
    let b = 48.0 * u; // a button under the pointer
    let label = 30.0 * u + 170.0 * u;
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
    let (angles, radius, from, span): (Vec<f32>, f32, f32, f32) = if count == 0 || n < 2 {
        let step = 360.0 / n.max(1) as f32;
        ((0..n).map(|i| -90.0 + i as f32 * step).collect(), r0, -90.0, 360.0 - 360.0 / 40.0)
    } else {
        let dir = if away == (0.0, 0.0) { -90.0 } else { away.1.atan2(away.0).to_degrees() };
        // along one edge: a half circle; in a corner: a quarter, on a wider ring so the buttons still fit
        let span = if count == 1 { 180.0f32 } else { 90.0 };
        let fit = (b + 6.0 * u) * (n - 1) as f32 / span.to_radians();
        let step = span / (n - 1) as f32;
        let a: Vec<f32> = (0..n).map(|i| dir - span / 2.0 + i as f32 * step).collect();
        (a, r0.max(fit), dir - span / 2.0 - 6.0, span + 12.0)
    };
    let items: Vec<(f32, f32)> =
        angles.iter().map(|a| (radius * a.to_radians().cos(), radius * a.to_radians().sin())).collect();
    let (s, g) = (m.s() as f32, m.margin() as f32);
    let half = s / 2.0 + g;
    let (mut l, mut t, mut r, mut bt) = (-half, -half, half, half);
    for &(dx, dy) in &items {
        let (mut bl, mut btop, mut br, mut bb) = (dx - b / 2.0, dy - b / 2.0, dx + b / 2.0, dy + b / 2.0);
        if dx.abs() > radius * 0.35 {
            if dx > 0.0 { br = dx + label } else { bl = dx - label }
        } else if dy < 0.0 {
            btop = dy - 30.0 * u - 30.0 * u
        } else {
            bb = dy + 30.0 * u + 30.0 * u
        }
        // the button's shadow
        (bl, btop, br, bb) = (bl - 10.0 * u, btop - 8.0 * u, br + 10.0 * u, bb + 14.0 * u);
        (l, t, r, bt) = (l.min(bl), t.min(btop), r.max(br), bt.max(bb));
    }
    let win = Rect {
        left: c0 + l.floor() as i32,
        top: c1 + t.floor() as i32,
        right: c0 + r.ceil() as i32,
        bottom: c1 + bt.ceil() as i32,
    };
    DialGeom { win, items, radius, from, span }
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
        let open = dial(centers[0], WA, M, 5);
        assert_eq!(open.span, 351.0);
        assert!(open.items.iter().all(|(dx, dy)| (dx.hypot(*dy) - 78.0).abs() < 0.1));
        // first button straight up
        assert!(open.items[0].0.abs() < 0.01 && open.items[0].1 < 0.0);

        // out of the bottom edge: every button above Jaimi
        let bottom = dial(centers[1], WA, M, 5);
        assert!(bottom.items.iter().all(|(_, dy)| *dy < 1.0), "{:?}", bottom.items);
        // in a corner: on the open side, spread wider so the buttons don't overlap
        let corner = dial(centers[2], WA, M, 5);
        assert!(corner.items.iter().all(|(dx, dy)| *dx < 1.0 && *dy < 1.0), "{:?}", corner.items);
        let (a, b) = (corner.items[0], corner.items[1]);
        assert!((a.0 - b.0).hypot(a.1 - b.1) >= 48.0);
        // the window holds every button
        for (c, d) in centers.iter().zip([open, bottom, corner]) {
            for (dx, dy) in &d.items {
                let (x, y) = (c.0 + *dx as i32, c.1 + *dy as i32);
                assert!(inside(d.win, x - 24, y - 24) && inside(d.win, x + 24, y + 24), "{c:?} {dx} {dy} {:?}", d.win);
            }
            assert!(inside(d.win, c.0 - 32, c.1 - 32) && inside(d.win, c.0 + 32, c.1 + 32), "Jaimi in the window");
        }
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
