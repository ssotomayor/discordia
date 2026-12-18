// Draws public/og.png (1200 × 630) from the hero: the mark, the headline and a corner of the app replica.
// Run `npm run build` first (the night forest is read from out/index.html), then `npm run og`.
// Text is drawn as glyph paths from the bundled fonts, so the image looks the same on any machine.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Resvg } from "@resvg/resvg-js";
import * as fontkit from "fontkit";

const here = (p) => fileURLToPath(new URL(`../${p}`, import.meta.url));
const W = 1200;
const H = 630;

const fonts = {
  display: fontkit.openSync(here("app/fonts/fredoka.woff2")),
  sans: fontkit.openSync(here("app/fonts/figtree.woff2")),
  mono: fontkit.openSync(here("app/fonts/jetbrainsmono.woff2")),
};

function text(str, { font = "sans", weight = 400, size, x, y, fill }) {
  let f = fonts[font];
  if (f.variationAxes?.wght) f = f.getVariation({ wght: weight });
  const run = f.layout(str);
  const s = size / f.unitsPerEm;
  let pen = 0;
  const paths = run.glyphs.map((g, i) => {
    const d = g.path.toSVG();
    const at = pen + run.positions[i].xOffset;
    pen += run.positions[i].xAdvance;
    return d ? `<path transform="translate(${at} 0)" d="${d}"/>` : "";
  });
  return {
    svg: `<g fill="${fill}" transform="translate(${x} ${y}) scale(${s} ${-s})">${paths.join("")}</g>`,
    width: pen * s,
  };
}

// Sprites, read from lib/sprites.ts so the gnomes are the site's own.
const spriteSource = readFileSync(here("lib/sprites.ts"), "utf8");
const PALETTE = JSON.parse(spriteSource.match(/PALETTE[^=]*=\s*(\{.*?\});/s)[1]);
function sprite(name, x, y, px) {
  const block = spriteSource.match(new RegExp(`${name}: \\[\\s*\\[([\\s\\S]*?)\\]`))[1];
  const rows = [...block.matchAll(/"([^"]*)"/g)].map((m) => m[1]);
  const rects = [];
  rows.forEach((row, ry) => {
    for (let rx = 0; rx < row.length; rx++) {
      const c = row[rx];
      if (c === ".") continue;
      let end = rx + 1;
      while (row[end] === c) end++;
      rects.push(`<rect x="${rx}" y="${ry}" width="${end - rx}" height="1" fill="${PALETTE[c]}"/>`);
      rx = end - 1;
    }
  });
  return { svg: `<g transform="translate(${x} ${y}) scale(${px})" shape-rendering="crispEdges">${rects.join("")}</g>`, w: rows[0].length, h: rows.length };
}

function avatar(name, tile, x, y, size) {
  const px = size / 14;
  const s = sprite(name, 0, 0, px);
  const lift = name === "botto" ? 0.5 : 3;
  const id = `clip-${name}-${x}-${y}`;
  return `<clipPath id="${id}"><rect x="${x}" y="${y}" width="${size}" height="${size}" rx="${size * 0.29}"/></clipPath>
    <rect x="${x}" y="${y}" width="${size}" height="${size}" rx="${size * 0.29}" fill="${tile}"/>
    <g clip-path="url(#${id})"><g transform="translate(${x + size / 2 - (s.w * px) / 2} ${y - lift * px})">${s.svg}</g></g>`;
}

function pick(re) {
  const html = readFileSync(here("out/index.html"), "utf8");
  const m = html.match(re);
  if (!m) throw new Error(`out/index.html has no ${re}; run npm run build first`);
  return m[1];
}

const sky = pick(/<svg class="night-sky"[^>]*>([\s\S]*?)<\/svg>/);
const forest = pick(/<svg class="night-forest"[^>]*>([\s\S]*?)<\/svg>/);
const mark = readFileSync(here("public/gromi-mark-on-dark.svg"), "utf8")
  .replace(/<\?xml[^>]*>/, "")
  .replace(/<svg[^>]*?viewBox="([^"]+)"[^>]*>/, '<svg x="72" y="58" width="112" height="121" viewBox="$1">')
  .replace(/<title>.*?<\/title>/, "");

const title1 = text("Chat you", { font: "display", weight: 700, size: 78, x: 72, y: 276, fill: "#FFF2DD" });
const title2 = text("actually own.", { font: "display", weight: 700, size: 78, x: 72, y: 352, fill: "url(#words)" });
const lede1 = text("Text, voice, bots and AI agents on a server", { size: 25, x: 74, y: 412, fill: "#BBA8B8" });
const lede2 = text("you run. Your Nostr key is your account.", { size: 25, x: 74, y: 446, fill: "#BBA8B8" });
const site = text("usegromi.xyz", { font: "mono", weight: 500, size: 22, x: 74, y: 520, fill: "#F2809A" });

// A corner of the app: the #general column, cropped by the right edge.
const WX = 650;
const WY = 132;
const message = (who, sprite, tile, color, at, lines, y, badge) => {
  const name = text(who, { weight: 600, size: 17, x: WX + 92, y: y + 16, fill: color });
  const time = text(at, { size: 14, x: WX + 92 + name.width + (badge ? 64 : 10), y: y + 16, fill: "#A48FA2" });
  const tag = badge
    ? `<rect x="${WX + 92 + name.width + 8}" y="${y + 1}" width="50" height="19" rx="5" fill="${badge.bg}"/>` +
      text(badge.label, { font: "mono", size: 11, x: WX + 92 + name.width + 14, y: y + 15, fill: badge.fg }).svg
    : "";
  const body = lines.map((l, i) => text(l, { size: 17, x: WX + 92, y: y + 44 + i * 25, fill: "#E3D3C6" }).svg).join("");
  return avatar(sprite, tile, WX + 38, y, 44) + name.svg + tag + time.svg + body;
};

const windowSvg = `
  <g>
    <rect x="${WX}" y="${WY}" width="640" height="560" rx="20" fill="#120A14" stroke="#46334D"/>
    <circle cx="${WX + 24}" cy="${WY + 22}" r="6" fill="#FF5F57"/>
    <circle cx="${WX + 44}" cy="${WY + 22}" r="6" fill="#FEBC2E"/>
    <circle cx="${WX + 64}" cy="${WY + 22}" r="6" fill="#28C840"/>
    <rect x="${WX + 10}" y="${WY + 44}" width="620" height="500" rx="16" fill="#1C1220" stroke="#3A2A40"/>
    ${text("#", { font: "display", weight: 600, size: 22, x: WX + 34, y: WY + 84, fill: "#A48FA2" }).svg}
    ${text("general", { font: "display", weight: 600, size: 20, x: WX + 56, y: WY + 84, fill: "#FFF2DD" }).svg}
    ${text("Where the tavern gathers", { size: 15, x: WX + 140, y: WY + 84, fill: "#A48FA2" }).svg}
    <rect x="${WX + 10}" y="${WY + 104}" width="620" height="1" fill="#3A2A40"/>
    ${message("Juniper", "waver", "#2F3A2A", "#6FAE5E", "21:05", ["who's up for raid night? full moon,", "and the cave trolls are restless"], WY + 128)}
    ${message("Bramble", "keeper", "#3A2A40", "#F2C14E", "21:12", ["@Pip what did I miss while I was in", "the Snoring Corner?"], WY + 228)}
    ${message("Pip", "talker", "#33263F", "#C9A8F2", "21:12", ["Juniper is planning raid night, Fennel", "topped the raid report with 2,840, and", "Mossbot paid out the harvest."], WY + 328, { label: "AGENT", bg: "rgba(201,168,242,.14)", fg: "#C9A8F2" })}
  </g>`;

const waver = sprite("waver", WX + 70, WY - 60, 3);
const botto = sprite("botto", WX + 300, WY - 51, 3);

const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#0f0a1c"/><stop offset=".35" stop-color="#1a1026"/>
      <stop offset=".6" stop-color="#241430"/><stop offset="1" stop-color="#140C16"/>
    </linearGradient>
    <linearGradient id="words" x1="0" y1="0" x2="1" y2="0" gradientUnits="objectBoundingBox">
      <stop offset="0" stop-color="#F2C14E"/><stop offset=".45" stop-color="#FFBD97"/><stop offset="1" stop-color="#F2809A"/>
    </linearGradient>
    <radialGradient id="glow" cx=".3" cy=".1" r=".6">
      <stop offset="0" stop-color="#C4174E" stop-opacity=".22"/><stop offset="1" stop-color="#C4174E" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="${W}" height="${H}" fill="url(#bg)"/>
  <svg width="${W}" height="560" viewBox="0 0 1440 560" preserveAspectRatio="xMidYMin slice">${sky}</svg>
  <rect width="${W}" height="${H}" fill="url(#glow)"/>
  <svg x="-130" y="${H - 300}" width="${W + 130}" height="300" viewBox="0 0 1440 340" preserveAspectRatio="xMidYMax slice">${forest}</svg>
  ${waver.svg}${botto.svg}
  ${windowSvg}
  ${mark}
  ${title1.svg}${title2.svg}${lede1.svg}${lede2.svg}${site.svg}
</svg>`;

const png = new Resvg(svg, { fitTo: { mode: "width", value: W }, font: { loadSystemFonts: false } }).render().asPng();
writeFileSync(here("public/og.png"), png);
console.log(`public/og.png, ${png.length} bytes`);
