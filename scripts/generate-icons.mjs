// Renders Echo's app and tray icons from SVG sources.
// Usage: npm run icons  (then `tauri icon` derives .ico and sized PNGs)
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Resvg } from "@resvg/resvg-js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const iconDir = join(root, "src-tauri", "icons");

// Five bars, tallest in the middle: a voice waveform that is also an "E"-like
// rhythm. Coordinates are in a 100×100 box.
const bars = [
  { x: 23, h: 22 },
  { x: 36.5, h: 40 },
  { x: 50, h: 58 },
  { x: 63.5, h: 40 },
  { x: 77, h: 22 },
];
const barWidth = 8.5;
const barMarkup = (fill) =>
  bars
    .map(
      ({ x, h }) =>
        `<rect x="${x - barWidth / 2}" y="${50 - h / 2}" width="${barWidth}" height="${h}" rx="${barWidth / 2}" fill="${fill}"/>`,
    )
    .join("");

const appIcon = `
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="1024" height="1024">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#7C6CFF"/>
      <stop offset="1" stop-color="#4B3BD6"/>
    </linearGradient>
    <linearGradient id="sheen" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#fff" stop-opacity="0.18"/>
      <stop offset="0.5" stop-color="#fff" stop-opacity="0"/>
    </linearGradient>
  </defs>
  <rect x="4" y="4" width="92" height="92" rx="22" fill="url(#bg)"/>
  <rect x="4" y="4" width="92" height="92" rx="22" fill="url(#sheen)"/>
  ${barMarkup("#FFFFFF")}
</svg>`;

const trayIcon = (fill) => `
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="64" height="64">
  <rect x="2" y="2" width="96" height="96" rx="24" fill="${fill}"/>
  ${barMarkup("#FFFFFF")}
</svg>`;

function render(svg, path) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, new Resvg(svg).render().asPng());
  console.log("wrote", path);
}

render(appIcon, join(iconDir, "source.png"));
render(trayIcon("#6D5DFC"), join(iconDir, "tray", "idle.png"));
render(trayIcon("#E5484D"), join(iconDir, "tray", "recording.png"));
render(trayIcon("#E8A23B"), join(iconDir, "tray", "processing.png"));
