import { BASE, OPTIONS, jaimi, wave } from "./_jaimi.js";
import { wrap } from "../../core/index.js";

export const meta = {
  ...BASE,
  name: "Jaimi: talk",
  desc: "Speaking: the mouth opens and closes in syllables, the body gives a small hop on the open ones, the sprout nods along.",
  tags: ["mascot", "jaimi", "talk", "speak", "tts", "loop"],
  duration: 1.0,
  options: { ...OPTIONS },
};
const D = meta.duration;
const SYL = [[0, 0.17, "o"], [0.17, 0.29, "dash"], [0.29, 0.42, "wide"], [0.42, 0.54, "o"], [0.54, 0.66, "dash"], [0.66, 0.83, "wide"], [0.83, 1, "dash"]];

export function draw(p, time, o) {
  const t = wrap(time, D), s = SYL.find(([a, b]) => t >= a && t < b) || SYL[0], open = s[2] !== "dash";
  jaimi(p, o, { y: open ? -4 : -3, W: open ? 22 : 24, Hc: open ? 7 : 6, sway: Math.round(1.2 * wave(t, D, 3, -0.8)), eyes: t > 0.86 && t < 0.95 ? "blink" : "open", mouth: s[2] });
}
