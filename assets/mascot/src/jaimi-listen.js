import { BASE, OPTIONS, jaimi, wave } from "./_jaimi.js";
import { hex, wrap } from "../../core/index.js";

export const meta = {
  ...BASE,
  name: "Jaimi: listen",
  desc: "Heard its name: Jaimi lifts, the sprout perks up and quivers, eyes go tall, little sound arcs pulse out from both sides.",
  tags: ["mascot", "jaimi", "listen", "voice", "loop"],
  duration: 1.2,
  options: { ...OPTIONS },
};
const D = meta.duration;
const ARC = [[0, 0], [1, 1], [1, 2], [1, 3], [0, 4]];

export function draw(p, time, o) {
  const t = wrap(time, D), RIM = hex(o.body[0]);
  jaimi(p, o, { y: wave(t, D, 1) > 0.5 ? -5 : -4, sprout: "perk", sway: Math.round(0.6 * wave(t, D, 4)), eyes: "wide", mouth: "dash" });
  // two arcs a side, the inner one first, the outer one a beat later; each shows for half the loop
  for (const [k, gap, t0] of [[0, 1, 0], [1, 3, 0.3]]) {
    const u = wrap(t - t0 * D, D) / D;
    if (u > 0.55) continue;
    const a = u < 0.4 ? 1 : 0.5;
    for (const side of [-1, 1]) {
      const sz = k ? ARC : ARC.slice(1, 4).map(([x, y]) => [x - 1, y]), x0 = side > 0 ? 11 + gap : -12 - gap, y0 = -16 + (k ? 0 : 1);
      for (const [dx, dy] of sz) p.dot(x0 + side * dx, y0 + dy, RIM, a);
    }
  }
}
