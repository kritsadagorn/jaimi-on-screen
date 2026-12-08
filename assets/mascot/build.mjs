#!/usr/bin/env node
// Build Jaimi's sprites from source with pixelfx (https://github.com/patch-gg/pixelfx, MIT).
//
//   node assets/mascot/build.mjs            sprites + icons + previews
//   node assets/mascot/build.mjs --review   also a review sheet of every state (preview/review.png)
//
// pixelfx is a dev tool only, checked out (gitignored) at tools/pixelfx: git clone https://github.com/patch-gg/pixelfx tools/pixelfx
// Source of truth is assets/mascot/src; it is copied into tools/pixelfx/src/fx/mascot before rendering.
//
// Output (what the app ships):
//   out/jaimi.png   every unique frame once, 32x32 cells in a grid (transparent)
//   out/jaimi.json  states -> fps + frame index list, the key colors for runtime recolor, themes, cell size, pivot
//   icon/           app and tray icons (PNG 16..256 + jaimi.ico)
import { readdirSync, copyFileSync, mkdirSync, writeFileSync, existsSync, rmSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const PFX = join(HERE, "..", "..", "tools", "pixelfx");
if (!existsSync(join(PFX, "tools", "render.mjs"))) {
  console.error("pixelfx not found. Run: git clone https://github.com/patch-gg/pixelfx tools/pixelfx");
  process.exit(1);
}
const MASCOT = join(PFX, "src", "fx", "mascot");
rmSync(MASCOT, { recursive: true, force: true });
mkdirSync(MASCOT, { recursive: true });
for (const f of readdirSync(join(HERE, "src"))) if (f.endsWith(".js")) copyFileSync(join(HERE, "src", f), join(MASCOT, f));

const { loadEffect, renderFrames, upscale, canvas, writeVideo } = await import(pathToFileURL(join(PFX, "tools", "lib", "fxlib.mjs")).href);
const { encodePNG } = await import(pathToFileURL(join(PFX, "tools", "lib", "png.mjs")).href);
const { BODY, LEAF, FACE, PAPER } = await import(pathToFileURL(join(MASCOT, "_jaimi.js")).href);

const STATES = ["idle", "listen", "think", "talk", "sleep", "happy", "music"];
// body: rim, blush, fill, highlight. leaf: stem, leaf.
const THEMES = {
  pink: { body: BODY, leaf: LEAF },
  mint: { body: ["#93c4b2", "#eba1a8", "#c2e6d7", "#e9f7f0"], leaf: LEAF },
  sky: { body: ["#98b6da", "#eba1b4", "#c6daf2", "#ebf2fc"], leaf: LEAF },
  lemon: { body: ["#d8be78", "#eda08f", "#f5e2a8", "#fff6da"], leaf: LEAF },
  lilac: { body: ["#b7a4d8", "#e89ab9", "#dacdf2", "#f2ecfc"], leaf: LEAF },
  stone: { body: ["#b0aba2", "#dda7a7", "#dbd8d1", "#f3f1ec"], leaf: ["#5f6b5f", "#7d8a7c"] },
};
const W = 32, H = 32, PAPER_RGB = [1, 3, 5].map((i) => parseInt(PAPER.slice(i, i + 2), 16));
const out = (...p) => (mkdirSync(join(HERE, ...p.slice(0, -1)), { recursive: true }), join(HERE, ...p));
const onPaper = (rgba) => {
  const o = new Uint8ClampedArray(rgba.length);
  for (let i = 0; i < rgba.length; i += 4) {
    const a = rgba[i + 3] / 255;
    for (let c = 0; c < 3; c++) o[i + c] = Math.round(rgba[i + c] * a + PAPER_RGB[c] * (1 - a));
    o[i + 3] = 255;
  }
  return o;
};

// ---- app atlas: unique frames once, states as index lists
const cells = [], seen = new Map(), states = {}, renders = {};
for (const st of STATES) {
  const fx = await loadEffect(`mascot/jaimi-${st}`);
  const r = renderFrames(fx, { bg: "none" });
  renders[st] = { fx, r };
  states[st] = { fps: r.fps, loop: true, frames: r.frames.map((f) => {
    const key = Buffer.from(f.clear.buffer).toString("base64");
    if (!seen.has(key)) seen.set(key, cells.push(f.clear) - 1);
    return seen.get(key);
  }) };
}
const COLS = 16, ROWS = Math.ceil(cells.length / COLS), atlas = canvas(COLS * W, ROWS * H, [0, 0, 0, 0]);
cells.forEach((c, i) => atlas.paste(c, W, H, (i % COLS) * W, ((i / COLS) | 0) * H));
writeFileSync(out("out", "jaimi.png"), atlas.png());
writeFileSync(out("out", "jaimi.json"), JSON.stringify({
  image: "jaimi.png", cell: [W, H], columns: COLS, count: cells.length, pivot: [16, 31],
  recolor: { body: BODY, leaf: LEAF, fixed: [FACE], note: "swap the exact body/leaf colors for a theme's colors in the same order; the face and the translucent floor shadow stay" },
  themes: THEMES, states,
}, null, 1));
const total = STATES.reduce((n, s) => n + states[s].frames.length, 0);
console.log(`atlas: ${cells.length} unique frames of ${total} -> out/jaimi.png`);

// ---- icons. 16 px is drawn by hand (the tray); bigger sizes use the idle pose without its shadow, centered
const MINI = [
  "................",
  "...........ggg..",
  "..ggg.....gggg..",
  "...gggg..ggg....",
  ".....gg.gg......",
  "........s.......",
  ".....oooooo.....",
  "...oofhhffffoo..",
  "...offffffffo...",
  "..ofhffffffffo..",
  "..offkffffkffo..",
  "..offkffffkffo..",
  "..obbffkkffbbo..",
  "...offffffffo...",
  "...ooffffffoo...",
  ".....oooooo.....",
];
const hexRGBA = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)).concat(255);
const MINI_PAL = { o: BODY[0], b: BODY[1], f: BODY[2], h: BODY[3], k: FACE, g: LEAF[1], s: LEAF[0] };
const mini = new Uint8ClampedArray(16 * 16 * 4);
MINI.forEach((r, y) => [...r].forEach((c, x) => c !== "." && mini.set(hexRGBA(MINI_PAL[c]), (y * 16 + x) * 4)));
const full = (() => {
  const f = renderFrames(renders.idle.fx, { bg: "none", options: { shadow: false } }).frames[0].clear;
  let x0 = W, y0 = H, x1 = 0, y1 = 0;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (f[(y * W + x) * 4 + 3]) (x0 = Math.min(x0, x)), (x1 = Math.max(x1, x)), (y0 = Math.min(y0, y)), (y1 = Math.max(y1, y));
  const o = new Uint8ClampedArray(W * H * 4), dx = Math.floor((W - (x1 - x0 + 1)) / 2) - x0, dy = Math.floor((H - (y1 - y0 + 1)) / 2) - y0;
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) o.set(f.subarray((y * W + x) * 4, (y * W + x) * 4 + 4), ((y + dy) * W + x + dx) * 4);
  return o;
})();
const icons = [[16, encodePNG(16, 16, mini)], [32, encodePNG(32, 32, full)], [48, encodePNG(48, 48, upscale(mini, 16, 16, 3))]];
for (const k of [2, 4, 8]) icons.push([W * k, encodePNG(W * k, H * k, upscale(full, W, H, k))]);
for (const [s, png] of icons) writeFileSync(out("icon", `jaimi-${s}.png`), png);
writeFileSync(out("icon", "jaimi.ico"), icoFrom(icons.filter(([s]) => [16, 32, 48, 256].includes(s))));
console.log(`icons: icon/jaimi-{${icons.map(([s]) => s).join(",")}}.png + jaimi.ico (16, 32, 48, 256)`);

// ---- previews on the reference's paper color: animated GIFs, a theme strip
const paperR = (r) => ({ ...r, frames: r.frames.map((f) => ({ ...f, color: onPaper(f.clear) })) });
for (const st of STATES) writeVideo(out("preview", `jaimi-${st}.gif`), paperR(renders[st].r), 6, { loops: st === "idle" || st === "sleep" ? 1 : 3 });
{
  const names = Object.keys(THEMES), k = 4, img = canvas(names.length * W * k, H * k, [...PAPER_RGB, 255]);
  names.forEach((n, i) => {
    const f = renderFrames(renders.idle.fx, { bg: "none", options: THEMES[n] }).frames[0].clear;
    img.paste(upscale(onPaper(f), W, H, k), W * k, H * k, i * W * k, 0);
  });
  writeFileSync(out("preview", "themes.png"), img.png());
  console.log("previews: preview/jaimi-<state>.gif, preview/themes.png");
}

// ---- review sheet: one row per state, up to 12 frames, 4x, plus the icons
if (process.argv.includes("--review")) {
  const k = 4, max = 12, img = canvas(max * W * k, (STATES.length + 1) * H * k, [...PAPER_RGB, 255]);
  STATES.forEach((st, row) => {
    const r = renders[st].r, n = r.frames.length, m = Math.min(max, n);
    for (let j = 0; j < m; j++) img.paste(upscale(onPaper(r.frames[Math.floor((j * n) / m)].clear), W, H, k), W * k, H * k, j * W * k, row * H * k);
  });
  img.paste(upscale(onPaper(mini), 16, 16, 8), 128, 128, 0, STATES.length * H * k);
  img.paste(upscale(onPaper(mini), 16, 16, 1), 16, 16, 140, STATES.length * H * k);
  img.paste(upscale(onPaper(full), W, H, 4), 128, 128, 170, STATES.length * H * k);
  img.paste(onPaper(full), W, H, 310, STATES.length * H * k);
  writeFileSync(out("preview", "review.png"), img.png());
  console.log("review: preview/review.png");
}

function icoFrom(list) {
  const head = Buffer.alloc(6 + 16 * list.length);
  head.writeUInt16LE(0, 0); head.writeUInt16LE(1, 2); head.writeUInt16LE(list.length, 4);
  let off = head.length;
  list.forEach(([s, png], i) => {
    const e = 6 + i * 16;
    head.writeUInt8(s >= 256 ? 0 : s, e); head.writeUInt8(s >= 256 ? 0 : s, e + 1);
    head.writeUInt16LE(1, e + 4); head.writeUInt16LE(32, e + 6);
    head.writeUInt32LE(png.length, e + 8); head.writeUInt32LE(off, e + 12);
    off += png.length;
  });
  return Buffer.concat([head, ...list.map(([, p]) => Buffer.from(p))]);
}
