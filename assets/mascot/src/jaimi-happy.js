import { BASE, OPTIONS, jaimi, stamp } from "./_jaimi.js";
import { hex, wrap } from "../../core/index.js";

export const meta = {
  ...BASE,
  name: "Jaimi: happy",
  desc: "Done, or saying hi: Jaimi squashes, hops with a stretch, lands with a squash and wobbles back, eyes smiling, sparkles either side at the top.",
  tags: ["mascot", "jaimi", "happy", "hop", "done", "loop"],
  duration: 1.2,
  options: { ...OPTIONS },
};
const D = meta.duration;
// [until t, bottom y, W, Hc]: crouch, launch stretched, hang, fall, land squashed, wobble, settle
const KEYS = [[0.12, -3, 22, 7], [0.24, -3, 24, 5], [0.32, -5, 20, 9], [0.42, -6, 20, 8], [0.52, -6, 22, 7], [0.6, -5, 22, 7], [0.68, -3, 20, 8], [0.78, -2, 26, 4], [0.88, -3, 24, 6], [0.98, -3, 22, 8], [1.2, -3, 22, 7]];
const STAR = ["..#..", ".#+#.", "#+++#", ".#+#.", "..#.."], SMALL = [".#.", "#+#", ".#."];

export function draw(p, time, o) {
  const t = wrap(time, D), [, y, W, Hc] = KEYS.find(([u]) => t < u) || KEYS.at(-1), air = t >= 0.24 && t < 0.68;
  jaimi(p, o, { y, W, Hc, sprout: air ? "perk" : "rest", sway: t >= 0.68 && t < 0.88 ? (t < 0.78 ? 1 : -1) : 0, eyes: "happy", mouth: "wide" });
  if (t >= 0.32 && t < 0.62) {
    const big = t >= 0.4 && t < 0.54, RIM = hex(o.body[0]), HI = hex(o.body[3]);
    for (const [sx, sy] of [[-12, -25], [12, -27]]) stamp(p, big ? STAR : SMALL, sx, sy, RIM, HI);
  }
}
