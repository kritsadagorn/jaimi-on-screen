import { BASE, OPTIONS, FACE, jaimi, rows, stamp } from "./_jaimi.js";
import { hex, wrap } from "../../core/index.js";

export const meta = {
  ...BASE,
  name: "Jaimi: music",
  desc: "Something is playing: headphones on, Jaimi bobs on every beat with its eyes shut and a smile, the sprout sways the other way, little notes float up from one ear cup, then the other.",
  tags: ["mascot", "jaimi", "music", "headphones", "loop"],
  duration: 2,
  options: { ...OPTIONS },
};
const D = meta.duration;
// four beats a loop (120 a minute): a quick dip on the beat, back up after it
const BEAT = D / 4;
const NOTE = [".#.", ".##", ".#.", "##.", "##."];
// the cushions: a lighter grey that no theme swaps
const PAD = "#9a8b93";

function headphones(p, W, Hc, bottom) {
  const R = rows(W, Hc), top = bottom - R.length + 1, BAND = hex(FACE), CUP = hex(PAD);
  const ey = top + Math.round(R.length * 0.36);
  // the band: up from each cup, in on a diagonal a pixel clear of the head, across the top above it
  const x0 = -W / 2 - 1;
  const path = [];
  for (let y = ey - 2; y >= top + 3; y--) path.push([x0, y]);
  for (let i = 1; i <= 4; i++) path.push([x0 + i, top + 3 - i]);
  for (let x = x0 + 5; x <= -1; x++) path.push([x, top - 2]);
  for (const [x, y] of path) {
    p.px(x, y, BAND);
    p.px(-x - 1, y, BAND);
  }
  // the cups at ear height, a cushion stripe on the side touching the head
  for (const side of [-1, 1]) {
    const c0 = side < 0 ? -W / 2 - 2 : W / 2 - 1;
    for (let y = ey - 1; y <= ey + 3; y++)
      for (let i = 0; i < 3; i++) p.px(c0 + i, y, (side < 0 ? i === 2 : i === 0) && y > ey - 1 && y < ey + 3 ? CUP : BAND);
  }
}

export function draw(p, time, o) {
  const t = wrap(time, D), beat = Math.floor(t / BEAT), u = (t - beat * BEAT) / BEAT;
  // dip and squash right on the beat, then rise
  const down = u < 0.25;
  const W = down ? 24 : 22, Hc = down ? 6 : 7, y = down ? -2 : -3;
  const lean = beat % 2 ? 1 : -1;
  jaimi(p, o, { y, W, Hc, sprout: "rest", sway: down ? -lean : lean * 2, eyes: "happy", mouth: "smile" });
  headphones(p, W, Hc, y);
  // a note rises from one cup over two beats while the next one starts on the other side
  const RIM = hex(o.body[0]), HI = hex(o.body[3]);
  for (const k of [0, 1]) {
    const v = wrap(t - k * 2 * BEAT, D) / (2 * BEAT);
    if (v >= 1) continue;
    if (v > 0.85) continue;
    // the stamp is 3 px wide: keep it inside the 32 px cell
    const x = k ? 13 + Math.round(v) : -14 - Math.round(v);
    stamp(p, NOTE, x, -15 - Math.round(v * 8), RIM, HI);
  }
}
