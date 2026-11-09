import sharp from "sharp";
import { readFile, mkdir } from "node:fs/promises";
const root = new URL("../", import.meta.url);
const mark = await readFile(new URL("../assets/Tackle-mark.svg", root), "utf8");
const paths = mark.slice(mark.indexOf(">") + 1, mark.lastIndexOf("</svg>"));
await mkdir(new URL("public/icons/", root), { recursive: true });
for (const [name, size] of [
  ["icon-192", 192],
  ["icon-512", 512],
  ["maskable-512", 512],
  ["apple-touch-icon", 180],
]) {
  // The existing mark's painted bounds fit in the maskable safe circle.
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 24 24"><rect width="24" height="24" fill="#0a0c12"/>${paths}</svg>`;
  await sharp(Buffer.from(svg))
    .png()
    .toFile(new URL(`public/icons/${name}.png`, root).pathname);
}
