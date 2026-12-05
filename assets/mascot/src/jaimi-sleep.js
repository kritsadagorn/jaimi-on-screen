import { BASE, OPTIONS, jaimi, wave, stamp } from "./_jaimi.js";
import { hex, wrap } from "../../core/index.js";

export const meta = {
  ...BASE,
  name: "Jaimi: sleep",
  desc: "Dozing (mic off or do-not-disturb): Jaimi settles onto the floor, breathing slowly wide and tall, the sprout drooped, small Zs drift up.",
  tags: ["mascot", "jaimi", "sleep", "zzz", "loop"],
  duration: 4,
  options: { ...OPTIONS },
};
const D = meta.duration;
const Z = [["###", "..#", ".#.", "###"], ["####", "...#", "..#.", ".#..", "####"]];

export function draw(p, time, o) {
  const t = wrap(time, D), RIM = hex(o.body[0]), out = wave(t, D, 1) < -0.2;
  jaimi(p, o, { y: -1, W: out ? 24 : 22, Hc: out ? 6 : 7, sprout: "droop", eyes: "sleep", mouth: "none", sway: out ? -1 : 0 });
  for (const j of [0, 0.5]) {
    const u = wrap(t / D + j, 1), x = 10 + u * 4, y = -20 - u * 9, a = Math.min(1, u * 5) * Math.min(1, (1 - u) * 3);
    stamp(p, Z[u < 0.45 ? 0 : 1], x, y, RIM, RIM, a);
  }
}
