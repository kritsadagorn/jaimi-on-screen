import { BASE, OPTIONS, jaimi, wave, stamp } from "./_jaimi.js";
import { hex, wrap } from "../../core/index.js";

export const meta = {
  ...BASE,
  name: "Jaimi: think",
  desc: "Working on it: Jaimi looks up and to one side then the other, the sprout leans slowly, three dots fill in above its head.",
  tags: ["mascot", "jaimi", "think", "busy", "loop"],
  duration: 2.4,
  options: { ...OPTIONS },
};
const D = meta.duration;

export function draw(p, time, o) {
  const t = wrap(time, D), RIM = hex(o.body[0]), FILL = hex(o.body[2]);
  const look = t < 1.2 ? [1, -1] : [-1, -1];
  jaimi(p, o, { y: wave(t, D, 1) > 0 ? -4 : -3, sway: Math.round(1.6 * wave(t, D, 1)), eyes: t > 1.14 && t < 1.26 ? "blink" : "open", look, mouth: "dash" });
  for (let i = 0; i < 3; i++) {
    const t0 = 0.3 + i * 0.36, on = t > t0 && t < 2.1, hop = t > t0 && t < t0 + 0.12 ? -1 : 0;
    if (on) stamp(p, ["##", "##"], 7 + i * 3, -28 + hop, RIM, FILL);
  }
}
