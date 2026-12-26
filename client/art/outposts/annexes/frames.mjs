// Fits a render to the frame every building sprite is drawn in.
import { readFile } from "node:fs/promises";
import sharp from "sharp";

const [width, height] = [1110, 1280];
const clamp = (x) => Math.max(0, Math.min(1, x));

/** The sprite's place in its frame: as wide as its level allows, clear of the hex's sloping edges. */
function fit(data, w0, h0, level) {
  const w = Math.round(width * [0.69, 0.795, 0.9][level - 1]);
  const x = Math.round((width - w) / 2);
  for (let h = Math.round((w * h0) / w0); ; h -= 5) {
    let [min, max] = [0, height - h];
    for (let i = 3; i < data.length; i += 4) {
      if (data[i] < 96) continue;
      const col = (i >> 2) % w0;
      const row = Math.floor((i >> 2) / w0);
      const edge = (Math.abs(x + ((col + 0.5) * w) / w0 - width / 2) * height) / (2 * width) + 28;
      const dy = ((row + 0.5) * h) / h0;
      min = Math.max(min, edge - dy);
      max = Math.min(max, height - edge - dy);
    }
    if (Math.ceil(min) <= Math.floor(max))
      return { x, w, h, y: Math.max(Math.ceil(min), Math.min(Math.floor(max), Math.round(663 - h / 2))) };
  }
}

/** The two frames the client loads: the drawing with neutral paint, and the nation's surface in white. */
export async function frames(renders, name, level) {
  const read = (file) => sharp(`${renders}/${file}.png`).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
  const [{ data, info }, { data: nation }] = [await read(name), await read(`${name}_nation`)];
  const base = Buffer.from(data);
  const mark = Buffer.alloc(data.length);
  for (let i = 0; i < data.length; i += 4) {
    const cover = nation[i + 3] / 255;
    if (!cover) continue;
    const [r, g] = [data[i], data[i + 1]];
    mark.fill(255, i, i + 3);
    mark[i + 3] = Math.round(255 * cover * clamp((r - 95) / 130));
    const neutral = g + (r - g) * 0.22;
    for (let c = 0; c < 3; c++) base[i + c] = Math.round(data[i + c] * (1 - cover) + neutral * cover);
  }
  const { x, y, w, h } = fit(data, info.width, info.height, level);
  const place = (pixels) =>
    sharp(pixels, { raw: { width: info.width, height: info.height, channels: 4 } })
      .resize(w, h, { fit: "fill" })
      .extend({ left: x, top: y, right: width - w - x, bottom: height - h - y, background: "#0000" })
      .png()
      .toBuffer();
  const { smoke } = JSON.parse(await readFile(`${renders}/${name}.json`, "utf8"));
  return {
    full: await place(data),
    base: await place(base),
    mark: await place(mark),
    // where its chimneys end, in the frame
    smoke: smoke.map(([u, v]) => ({ x: Math.round(x + u * w), y: Math.round(y + v * h) })),
  };
}
