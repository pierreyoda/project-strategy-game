import sharp from "sharp";
import { mkdir, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const file = (name) => fileURLToPath(new URL(name, import.meta.url));
const edges = [0, 1, 2, 3, 4, 5]; // NE E SE SW W NW
const point = (i, r) => [Math.cos(((i - 1) * Math.PI) / 3) * r, Math.sin(((i - 1) * Math.PI) / 3) * r];
const circle = (r, fill, y = 0) => `<circle cy="${y}" r="${r}" fill="${fill}"/>`;
const ink = "#233343",
  asphalt = "#485766",
  ivory = "#ffefc9",
  amber = "#ffcf60";
const stroke = (d, w, color, extra = "") =>
  `<path d="${d}" stroke="${color}" stroke-width="${w}" fill="none" ${extra}/>`;
const rotate = (i, body) => `<g transform="rotate(${(i - 1) * 60})">${body}</g>`;
const svg = (body, w = 444, h = 512) =>
  Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}">${body}</svg>`);

function draw(mask) {
  const exits = edges.filter((i) => mask & (1 << i));
  if (!exits.length) return "";
  const [a, b] = exits;
  const pair = exits.length === 2,
    junction = exits.length >= 3;
  const end = (i) => point(i, 111.8);
  // The straight approaches ensure both tangents agree at every boundary.
  const curve = pair ? `M${end(a)} L${point(a, 84)} Q0 0 ${point(b, 84)} L${end(b)}` : "";
  const path = curve || exits.map((i) => `M0 0 L${end(i)}`).join(" ");
  const layer = (w, c) => stroke(path, w, c) + (pair ? "" : circle((junction ? 16 : 6) + w / 2, c));
  let body = `<g opacity=".23" transform="translate(0 2)">${layer(32, "#302c24")}</g>`;
  for (const [w, c] of [
    [30, "#705e49"],
    [28, ink],
    [25, "#b8aa91"],
    [23.5, ivory],
    [20, ink],
    [17, asphalt],
    [12, "#526272"],
  ]) {
    body += layer(w, c);
  }
  if (pair) {
    const straight = Math.abs(a - b) === 3;
    const length = straight ? 223.6 : Math.abs(a - b) === 2 || Math.abs(a - b) === 4 ? 208.81 : 171.54;
    const pitch = length / (straight ? 10 : 8);
    body += stroke(curve, 1.9, amber, `stroke-dasharray="9 ${pitch - 9}" stroke-dashoffset="${-(pitch - 9) / 2}"`);
  } else {
    for (const i of exits) {
      body += rotate(
        i,
        stroke("M52 0H107", 1.9, amber, 'stroke-dasharray="9 13"') +
          stroke("M37 -7V-1", 2, ivory) +
          stroke("M41 -7V-1", 1, ivory) +
          [-1, 1]
            .map(
              (s) =>
                `<g transform="translate(57 ${s * 12})"><rect x="-7" y="-3" width="14" height="6" rx="2" fill="${ink}"/><rect x="-5" y="-1.5" width="10" height="3" rx="1" fill="#40dcee"/><path d="M-4 -1H4" stroke="#dcffff"/></g>`,
            )
            .join(""),
      );
    }
    if (junction) {
      body += stroke("M19 0A19 19 0 1 1 -19 0A19 19 0 1 1 19 0", 1.6, amber, 'stroke-dasharray="6 4"');
      body +=
        circle(12, ink) + circle(10, ivory) + circle(7, "#937849") + circle(6, "#85b451") + circle(3, "#c6da68", -1);
    } else {
      body +=
        stroke("M-8 0H8", 2, ivory, `transform="rotate(${a * 60 + 30})"`) + rotate(a, stroke("M16 0H26", 2, amber));
    }
  }
  return `<g transform="translate(222 256) scale(2)">${body}</g>`;
}

const roadDir = file("../../raw-assets/roads{m}{tps}/");
await mkdir(roadDir, { recursive: true });
const frames = [];
for (let mask = 0; mask < 64; mask++) {
  const frame = await sharp(svg(draw(mask)))
    .png()
    .toBuffer();
  const data = await sharp(frame).raw().toBuffer();
  for (const edge of edges) {
    const [x, y] = point(edge, 108);
    assert.equal(data[(Math.round(256 + y * 2) * 444 + Math.round(222 + x * 2)) * 4 + 3] > 200, !!(mask & (1 << edge)));
  }
  if (mask) await writeFile(`${roadDir}road_${mask}.png`, frame);
  frames.push(frame);
}
await sharp({ create: { width: 444 * 8, height: 512 * 8, channels: 4, background: "#0000" } })
  .composite(frames.map((input, i) => ({ input, left: (i % 8) * 444, top: (i >> 3) * 512 })))
  .png()
  .toFile(file("roads.png"));
await writeFile(
  file("roads.svg"),
  svg(
    frames
      .map(
        (_, i) =>
          `<svg id="road-${i}" x="${(i % 8) * 444}" y="${(i >> 3) * 512}" width="444" height="512" overflow="hidden">${draw(i)}</svg>`,
      )
      .join(""),
    3552,
    4096,
  ),
);

// Demonstration map in staggered rows. Every connection sets two reciprocal bits.
const network = new Map();
const center = ([x, y]) => [111 + x * 222 + (y % 2) * 111, 128 + y * 192];
function route(...tiles) {
  for (let i = 1; i < tiles.length; i++) {
    const a = tiles[i - 1],
      b = tiles[i],
      [x, y] = center(a),
      [u, v] = center(b);
    const edge = edges.find((e) => {
      const [dx, dy] = point(e, 222);
      return Math.hypot(u - x - dx, v - y - dy) < 1;
    });
    assert.notEqual(edge, undefined);
    for (const [tile, e] of [
      [a, edge],
      [b, (edge + 3) % 6],
    ])
      network.set(String(tile), (network.get(String(tile)) || 0) | (1 << e));
  }
}
route([0, 2], [1, 2], [2, 2], [3, 2], [3, 3], [4, 3], [5, 3], [6, 3], [6, 2], [7, 2]);
route([2, 2], [2, 1], [3, 1], [4, 1], [5, 1], [5, 2], [5, 3], [5, 4], [4, 4], [3, 4], [2, 4], [1, 3], [1, 2]);
route([3, 3], [3, 4], [2, 5]);
route([4, 1], [5, 0]);
route([6, 3], [7, 4]);
const masks = Array.from({ length: 48 }, (_, i) => network.get(String([i % 8, Math.floor(i / 8)])) ?? 0);
await writeFile(file("network.json"), JSON.stringify({ columns: 8, masks }) + "\n");
const layers = [];
const add = (input, x, y) => layers.push({ input, left: x - 111, top: y - 128 });
const asset = async (name) =>
  sharp(file("../../raw-assets/" + name + ".png"))
    .resize(222, 256, { fit: "fill" })
    .png()
    .toBuffer();
const terrain = await sharp(file("../../raw-assets/ground/terrains{m}/flat.png")).png().toBuffer();
layers.push({ input: terrain, tile: true });
const features = ["pine", "flowers", "boulders", "mixed", "stones", "broadleaf", "shrubs", "knolls"];
const places = {
  "0,2": "mine_2",
  "2,1": "observation_post_1",
  "3,2": "settlement_city",
  "5,1": "solar_plant_2",
  "6,3": "logistics_node_3",
  "2,4": "fort_1",
  "7,2": "settlement_colony",
  "4,4": "habitat_2",
};
for (let y = 0; y < 6; y++)
  for (let x = 0; x < 8; x++) {
    const key = [x, y].join(),
      [u, v] = center([x, y]);
    add(
      svg(
        '<polygon points="111,0 222,64 222,192 111,256 0,192 0,64" fill="none" stroke="#38482a" stroke-width="2" opacity=".24"/>',
        222,
        256,
      ),
      u,
      v,
    );
    if (network.has(key)) add(await sharp(frames[network.get(key)]).resize(222, 256).png().toBuffer(), u, v);
    else add(await asset("features{m}{tps}/" + features[(x * 3 + y * 5 + x * y) % features.length]), u, v);
  }
for (const [key, name] of Object.entries(places)) {
  const path = "entities/" + (name.startsWith("settlement") ? "settlements" : "buildings") + "{m}{tps}/" + name;
  const xy = center(key.split(",").map(Number));
  add(await asset(path), ...xy);
  add(
    await sharp(await asset(path + "_mark"))
      .linear([0.94, 0.24, 0.13, 1], [0, 0, 0, 0])
      .png()
      .toBuffer(),
    ...xy,
  );
}
const map = await sharp({ create: { width: 1887, height: 1216, channels: 3, background: "#8ba548" } })
  .composite(layers)
  .png()
  .toBuffer();
const scene = await sharp(map).extract({ left: 0, top: 172, width: 1776, height: 862 }).resize(1332).png().toBuffer();
const board = [{ input: scene, top: 0, left: 0 }];
let labels = "";
for (const [i, [mask, name]] of [
  [2, "Terminus"],
  [18, "Straight"],
  [20, "Bend"],
  [6, "Hairpin"],
  [21, "Fork"],
  [27, "Crossing"],
  [31, "Five exits"],
  [63, "Six exits"],
].entries()) {
  const x = 83 + 166 * i;
  board.push({ input: await sharp(frames[mask]).resize(140).png().toBuffer(), left: x - 70, top: 669 });
  labels += `<text x="${x}" y="856" fill="#d0e4ea" font-family="Helvetica" font-size="17" text-anchor="middle">${name}</text>`;
}
board.push({ input: svg(labels, 1332, 890), left: 0, top: 0 });
await sharp({ create: { width: 1332, height: 890, channels: 3, background: "#101d2c" } })
  .composite(board)
  .png()
  .toFile(file("preview.png"));
