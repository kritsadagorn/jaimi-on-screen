import { BASE, OPTIONS, jaimi, wave } from "./_jaimi.js";
import { wrap } from "../../core/index.js";

export const meta = {
  ...BASE,
  name: "Jaimi: idle",
  desc: "Jaimi floats and bobs a pixel over its shadow, the sprout swaying a beat behind; it blinks, glances aside, blinks twice.",
  tags: ["mascot", "jaimi", "idle", "float", "loop"],
  duration: 4,
  options: { ...OPTIONS },
};
const D = meta.duration;

export function draw(p, time, o) {
  const t = wrap(time, D), b = wave(t, D, 2);
  const blink = (t > 1.2 && t < 1.32) || (t > 3.3 && t < 3.4) || (t > 3.5 && t < 3.6);
  const look = t > 2.1 && t < 2.8 ? [1, 0] : [0, 0];
  const sway = Math.round(1.4 * wave(t, D, 2, -1.1));
  jaimi(p, o, { y: b > 0.2 ? -4 : -3, sway, eyes: blink ? "blink" : "open", look });
}
