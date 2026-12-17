// Generates lib/glade.ts, the hero's pixel glade: node scripts/glade.mjs
// Seeded, so a rerun writes the same scene; edit the constants and rerun to change it.
import { writeFileSync } from "node:fs";

const W = 192;
const H = 112;

const C = {
  sky0: "#120A14",
  sky1: "#1C1220",
  sky2: "#2A1D2F",
  halo: "#33243A",
  hill: "#2C1E31",
  hillEdge: "#3A2A40",
  pineFar: "#1A1020",
  pineNear: "#0E0710",
  grassTop: "#4F8A45",
  grass: "#2F5A32",
  grassDeep: "#1F3A24",
  grassNight: "#172B1B",
  lit: "#3B6B3A",
  moon: "#FFF2DD",
  moonShade: "#E8D3B9",
  crater: "#BBA8B8",
  cap: "#C4174E",
  capShade: "#7A1238",
  capLight: "#F2809A",
  spot: "#FFF2DD",
  stem: "#FFF2DD",
  stemShade: "#BBA8B8",
  wood: "#8a5a3c",
  woodDark: "#5c3a26",
  window: "#F2C14E",
  windowGlow: "#c98f2a",
  stone: "#5b6280",
  stoneDark: "#3a3f52",
  star: "#FFF2DD",
  starWarm: "#F2C14E",
  starCool: "#C79BE8",
};

let seed = 20261217;
function rand() {
  seed |= 0;
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}

const BAYER = [
  [0, 8, 2, 10],
  [12, 4, 14, 6],
  [3, 11, 1, 9],
  [15, 7, 13, 5],
];
const dither = (x, y, t) => BAYER[y & 3][x & 3] / 16 < t;

const grid = Array.from({ length: H }, () => Array(W).fill(null));
const set = (x, y, c) => {
  x = Math.round(x);
  y = Math.round(y);
  if (x >= 0 && x < W && y >= 0 && y < H) grid[y][x] = c;
};

// Sky: deep at the top, warming toward the horizon through two dithered bands.
for (let y = 0; y < H; y++)
  for (let x = 0; x < W; x++) {
    const t = y / 70;
    let c = C.sky0;
    if (t > 0.25) c = dither(x, y, (t - 0.25) / 0.35) ? C.sky1 : C.sky0;
    if (t > 0.6) c = dither(x, y, (t - 0.6) / 0.4) ? C.sky2 : C.sky1;
    if (t >= 1) c = C.sky2;
    grid[y][x] = c;
  }

// Stars: most still, some kept apart so they can twinkle.
const twinkles = [];
for (let i = 0; i < 70; i++) {
  const x = Math.floor(rand() * W);
  const y = Math.floor(rand() * 54);
  const r = rand();
  const fill = r < 0.7 ? C.star : r < 0.85 ? C.starWarm : C.starCool;
  if (Math.hypot(x - 152, y - 22) < 15) continue;
  if (i % 4 === 0) twinkles.push({ x, y, fill });
  else set(x, y, fill);
}

// Moon with a dithered halo.
const MX = 152;
const MY = 22;
for (let y = MY - 16; y <= MY + 16; y++)
  for (let x = MX - 16; x <= MX + 16; x++) {
    const d = Math.hypot(x - MX, y - MY);
    if (d <= 9) set(x, y, Math.hypot(x - MX - 3, y - MY + 3) > 10 ? C.moonShade : C.moon);
    else if (d <= 12 && dither(x, y, 0.55)) set(x, y, C.halo);
    else if (d <= 15 && dither(x, y, 0.2)) set(x, y, C.halo);
  }
for (const [cx, cy, r] of [
  [149, 19, 1.6],
  [155, 26, 1.2],
  [156, 18, 0.8],
])
  for (let y = -2; y <= 2; y++) for (let x = -2; x <= 2; x++) if (Math.hypot(x, y) <= r) set(cx + x, cy + y, C.crater);

// Far hills.
const hillY = (x) => 62 + 5 * Math.sin(x / 21) + 3 * Math.sin(x / 8 + 1.3);
for (let x = 0; x < W; x++) {
  const top = Math.round(hillY(x));
  for (let y = top; y < H; y++) set(x, y, y === top ? C.hillEdge : C.hill);
}

function pine(cx, base, h, c) {
  for (let i = 0; i < h; i++) {
    const y = base - i;
    const tier = (i % 6) / 6;
    const half = Math.max(0, Math.round(((h - i) / h) * (h / 3.2) * (0.75 + 0.35 * (1 - tier))));
    for (let x = -half; x <= half; x++) set(cx + x, y, c);
  }
  set(cx, base + 1, c);
  set(cx, base + 2, c);
}

// A row of far pines, then big dark ones framing the edges.
for (let x = 4; x < W; x += 6 + Math.floor(rand() * 7)) pine(x, Math.round(hillY(x)) + 8, 12 + Math.floor(rand() * 12), C.pineFar);
pine(6, 96, 58, C.pineNear);
pine(-4, 100, 44, C.pineNear);
pine(186, 96, 60, C.pineNear);
pine(196, 102, 40, C.pineNear);

// Ground: a grass edge, lit around the fire, darker toward the front.
const groundY = (x) => 84 + 2 * Math.sin(x / 17) + Math.sin(x / 5);
const FX = 104;
const FY = 99;
for (let x = 0; x < W; x++) {
  const top = Math.round(groundY(x));
  for (let y = top; y < H; y++) {
    const depth = (y - top) / (H - top);
    let c = depth < 0.35 ? C.grass : dither(x, y, (depth - 0.35) / 0.4) ? C.grassDeep : C.grass;
    if (depth > 0.75) c = dither(x, y, (depth - 0.75) / 0.25) ? C.grassNight : C.grassDeep;
    const lit = Math.hypot((x - FX) / 34, (y - FY) / 9);
    if (lit < 1 && dither(x, y, (1 - lit) * 0.8)) c = C.lit;
    set(x, y, c);
  }
  set(x, top, C.grassTop);
  if (rand() < 0.35) set(x, top - 1, C.grassTop);
}

function mushroom(cx, base, w, h) {
  for (let y = 0; y < h; y++) {
    set(cx, base - y, C.stem);
    if (w > 5) set(cx + 1, base - y, C.stemShade);
  }
  const top = base - h;
  const rx = w / 2;
  for (let y = -Math.ceil(rx * 0.6); y <= 0; y++)
    for (let x = -rx; x <= rx; x++) {
      if ((x / rx) ** 2 + (y / (rx * 0.6)) ** 2 > 1) continue;
      set(cx + x, top + y, y === 0 ? C.capShade : x < 0 && y < -1 ? C.capLight : C.cap);
    }
  set(cx + Math.round(rx / 3), top - 1, C.spot);
  if (w > 6) set(cx - Math.round(rx / 2), top - 2, C.spot);
}

// The mushroom house: a cream stem with a door and a lit round window under a spotted cap.
const HX = 40;
const HB = 94;
for (let y = HB - 18; y <= HB; y++)
  for (let x = HX - 9; x <= HX + 9; x++) {
    const bulge = Math.round(1.5 * Math.sin(((y - (HB - 18)) / 18) * Math.PI));
    if (Math.abs(x - HX) > 8 + bulge) continue;
    set(x, y, x > HX + 4 + bulge ? C.stemShade : C.stem);
  }
for (let y = HB - 8; y <= HB; y++)
  for (let x = HX - 3; x <= HX + 3; x++) {
    if (y === HB - 8 && Math.abs(x - HX) > 1) continue;
    if (y === HB - 7 && Math.abs(x - HX) > 2) continue;
    set(x, y, Math.abs(x - HX) === 3 || y === HB - 8 ? C.woodDark : C.wood);
  }
set(HX + 2, HB - 4, C.window);
for (let y = -3; y <= 3; y++)
  for (let x = -3; x <= 3; x++) {
    const d = Math.hypot(x, y);
    if (d <= 2.2) set(HX + 4 + x, HB - 11 + y, d < 1 ? C.window : C.windowGlow);
    else if (d <= 3.2) set(HX + 4 + x, HB - 11 + y, C.woodDark);
  }
const CX = HX;
const CY = HB - 18;
for (let y = -15; y <= 2; y++)
  for (let x = -24; x <= 24; x++) {
    if ((x / 24) ** 2 + (y / 15) ** 2 > 1) continue;
    let c = C.cap;
    if (y > -1) c = C.capShade;
    else if ((x + 10) ** 2 / 90 + (y + 9) ** 2 / 20 < 1) c = C.capLight;
    set(CX + x, CY + y, c);
  }
for (const [sx, sy, r] of [
  [-12, -6, 3],
  [3, -11, 2.4],
  [14, -4, 2.8],
  [-2, -3, 1.6],
  [19, -9, 1.4],
])
  for (let y = -3; y <= 3; y++) for (let x = -3; x <= 3; x++) if (Math.hypot(x, y) <= r) set(CX + sx + x, CY + sy + y, C.spot);
for (let x = -3; x <= 3; x++) set(HX + x * 3, HB + 2 + (x & 1), C.stoneDark);

mushroom(76, 97, 7, 4);
mushroom(82, 99, 5, 3);
mushroom(160, 98, 9, 5);
mushroom(170, 101, 5, 3);
mushroom(18, 102, 6, 3);

// Fire pit: a ring of stones and two crossed logs. The flames are a sprite on top.
for (let x = -7; x <= 7; x++) set(FX + x, FY + 1, Math.abs(x) % 3 === 0 ? C.stoneDark : C.stone);
for (let i = -5; i <= 5; i++) {
  set(FX + i, FY - Math.round(i / 3), C.wood);
  set(FX + i, FY + Math.round(i / 3), C.woodDark);
}

// Merge each colour into one path of horizontal runs.
const paths = new Map();
for (let y = 0; y < H; y++) {
  let x = 0;
  while (x < W) {
    const c = grid[y][x];
    let end = x + 1;
    while (end < W && grid[y][end] === c) end++;
    if (c) paths.set(c, (paths.get(c) ?? "") + `M${x} ${y}h${end - x}v1h${x - end}z`);
    x = end;
  }
}

const flies = Array.from({ length: 12 }, () => ({
  x: Math.round(20 + rand() * 152),
  y: Math.round(58 + rand() * 40),
}));

const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" shape-rendering="crispEdges">${[...paths]
  .map(([fill, d]) => `<path fill="${fill}" d="${d}"/>`)
  .join("")}</svg>\n`;
writeFileSync(new URL("../public/glade.svg", import.meta.url), svg);

const out = `// Generated by scripts/glade.mjs with public/glade.svg; edit that and rerun instead of this file.
export const GLADE_W = ${W};
export const GLADE_H = ${H};
export const FIRE = { x: ${FX}, y: ${FY} } as const;
export const TWINKLES: { x: number; y: number; fill: string }[] = ${JSON.stringify(twinkles)};
export const FLIES: { x: number; y: number }[] = ${JSON.stringify(flies)};
`;
writeFileSync(new URL("../lib/glade.ts", import.meta.url), out);
console.log(`public/glade.svg ${svg.length} bytes, ${paths.size} colours; lib/glade.ts ${out.length} bytes`);
