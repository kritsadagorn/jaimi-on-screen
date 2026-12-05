// Jaimi: the on-screen agent's mascot. A squat pastel radish with a two-leaf sprout, drawn flat the way the
// reference is: a chunky stepped body, a darker rim (2 px top and bottom, 1 px at the sides), two highlights,
// blush, a tiny dark face. No black outline, no gradients, no glow, so the app can recolor a theme by swapping
// exact colors. Shared by every mascot/jaimi-* state.
import { hex } from "../../core/index.js";
import { shadow } from "../critters/_lib.js";

// body: rim, blush, fill, highlight. leaf: stem, leaf. Swapped 1:1 per theme at runtime.
export const BODY = ["#db9da9", "#e899a4", "#f5bec8", "#ffe3e7"];
export const LEAF = ["#5b825c", "#6f986f"];
export const FACE = "#51434a";
export const PAPER = "#ebeee6";
export const BASE = { size: [32, 32], origin: [16, 31], loop: true, fps: 12, bg: "zen" };
export const OPTIONS = { body: BODY, leaf: LEAF, shadow: true, seed: 1 };

const SHADE = hex("#6d7566");
export const REST = { W: 22, Hc: 7 };

/** Widths of the body rows, top to bottom: two bands step in 3 px a side to a straight middle band. */
export function rows(W, Hc) {
  const A = W - 12, B = W - 6;
  return [A, A, B, B, B, ...Array(Hc).fill(W), B, B, B, A, A];
}

// the sprout, stem at column 7 and the bottom row; L left leaf, R right leaf, s stem
const SPROUT = {
  rest: [
    "...........###",
    "####.......###",
    "####...#######",
    "######.####...",
    "..####.####...",
    "..####.##.....",
    "........ss....",
  ],
  perk: [
    "..........##..",
    ".###......###.",
    ".###....#####.",
    "..####.####...",
    "...###.###....",
    "...###.##.....",
    "........ss....",
    "........ss....",
  ],
  droop: [
    "..............",
    "........###...",
    ".......######.",
    "##.....##..###",
    "#####..##.....",
    "..####.##.....",
    "........ss....",
  ],
};

/**
 * Draw Jaimi. s: {
 *   y      bottom of the body, local px (rest -3: floating 2 px over the floor)
 *   W, Hc  body width (even) and height of its straight middle band; squash is wider and shorter
 *   sway   sprout lean in px at its top (-2..2), sprout "rest" | "perk" | "droop"
 *   eyes   "open" | "wide" | "blink" | "happy" | "sleep",  look [dx, dy]
 *   mouth  "dash" | "o" | "wide" | "smile" | "none",  blush 0 | 1
 *   lift   floor shadow shrink, px of height above rest
 * }
 */
export function jaimi(p, o, s) {
  const [RIM, BLUSH, FILL, HI] = o.body.map(hex), [LD, LM] = o.leaf.map(hex), F = hex(FACE);
  const W = s.W ?? REST.W, Hc = s.Hc ?? REST.Hc, R = rows(W, Hc), H = R.length;
  const bottom = Math.round(s.y ?? -3), top = bottom - H + 1;
  const inside = (x, y) => {
    const r = y - top;
    if (r < 0 || r >= H) return false;
    return x >= -R[r] / 2 && x <= R[r] / 2 - 1;
  };

  // floor shadow: a soft ellipse that shrinks and fades as Jaimi rises
  if (o.shadow !== false) {
    const lift = Math.max(0, -3 - bottom), sw = W * 0.42 - lift * 0.6;
    shadow(p, -0.5, -0.5, Math.max(3, sw), 1.6, SHADE, Math.max(0.12, 0.34 - lift * 0.035));
  }

  // body: fill, the rim where the shape ends within 2 px above or below or 1 px to the side
  const rim = (x, y) => !inside(x, y - 2) || !inside(x, y + 2) || !inside(x - 1, y) || !inside(x + 1, y);
  const fill = (x, y) => inside(x, y) && !rim(x, y);
  for (let y = top; y <= bottom; y++) for (let x = -W / 2; x < W / 2; x++) if (inside(x, y)) p.px(x, y, rim(x, y) ? RIM : FILL);

  // highlights: a short band near the top, a small block on the upper left
  const hw = Math.max(2, Math.round(W * 0.18));
  for (let x = -hw + 1; x <= 0; x++) if (fill(x, top + 3)) p.px(x, top + 3, HI);
  const bx = -Math.round(W * 0.36);
  for (const [dx, dy] of [[0, 0], [1, 0], [0, 1], [1, 1]]) if (inside(bx + dx - 1, top + 5 + dy)) p.px(bx + dx, top + 5 + dy, HI);

  // face: big for its size like the reference, a little below the middle of the body, moves with look
  const [lx, ly] = s.look || [0, 0], ey = top + Math.round(H * 0.36) + ly, ex = Math.max(4, Math.round(W * 0.2));
  const eyes = s.eyes || "open";
  for (const x0 of [-ex - 1 + lx, ex - 1 + lx]) {
    const put = (rowsArr, ax, ay) => rowsArr.forEach((r, j) => [...r].forEach((c, i) => c === "#" && p.px(x0 + ax + i, ey + ay + j, F)));
    if (eyes === "open") put(["##", "##", "##", "##"], 0, 0);
    else if (eyes === "wide") put(["##", "##", "##", "##", "##"], 0, -1);
    else if (eyes === "blink") put(["##"], 0, 3);
    else if (eyes === "happy") put([".##.", "#..#"], -1, 2);
    else if (eyes === "sleep") put(["#..#", ".##."], -1, 2);
  }
  if (s.blush ?? 1)
    for (const x0 of [-ex - 4, ex + 1]) for (let i = 0; i < 3; i++) for (const y of [ey + 4, ey + 5]) if (fill(x0 + i, y)) p.px(x0 + i, y, BLUSH);
  const my = ey + 5, mouth = s.mouth || "dash";
  const mput = (rowsArr, ax, c = F) => rowsArr.forEach((r, j) => [...r].forEach((ch, i) => ch !== "." && p.px(ax + i, my + j, ch === "b" ? BLUSH : c)));
  if (mouth === "dash") mput(["##"], -1);
  else if (mouth === "o") mput(["##", "##"], -1);
  else if (mouth === "wide") mput(["####", ".bb."], -2);
  else if (mouth === "smile") mput(["#..#", ".##."], -2);

  // sprout: leaves lean by sway, more at the top; a perked sprout stands a row taller
  const sp = SPROUT[s.sprout || "rest"], n = sp.length, sway = s.sway || 0;
  sp.forEach((r, j) => {
    const lean = Math.round(sway * (n - 1 - j) / (n - 1)), y = top - n + j;
    [...r].forEach((c, i) => {
      if (c === ".") return;
      const leaf = c === "s" ? LD : LM;
      p.px(i - 8 + lean, y, leaf);
    });
  });
}

/** A pixel stamp: "#" main color, "+" second color, dithered by alpha a so it keeps exact colors. */
export function stamp(p, rowsArr, x, y, c, c2, a = 1) {
  const X = Math.round(x - rowsArr[0].length / 2), Y = Math.round(y - rowsArr.length / 2);
  rowsArr.forEach((r, j) => [...r].forEach((ch, i) => ch !== "." && p.dot(X + i, Y + j, ch === "+" ? c2 : c, a)));
}

/** Loop phase helper: sin wave with n cycles per loop of length D. */
export const wave = (t, D, n = 1, off = 0) => Math.sin((t / D) * Math.PI * 2 * n + off);
