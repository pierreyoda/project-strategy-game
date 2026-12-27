import { CanvasSource, Rectangle, Texture } from "pixi.js";
import { createParticlePass, packColor } from "../../shared/particlePass";
import { surface, wave, wrap, WIDTH, HEIGHT } from "./common";

const { cos } = Math;
type Puff = { texture: Texture; x: number; y: number; near: boolean; bank: number; offset: number; life: number };

/** Subtract the painted cloud light from the plate, then split it into overlapping
 * sprites. Cosine weights sum to one so adjoining sprites reconstruct the painting. */
export function prepareClouds(bg: HTMLImageElement) {
  const sky = surface(WIDTH, HEIGHT);
  const puffs: Puff[] = [];
  const sc = sky.getContext("2d")!;
  sc.drawImage(bg, 0, 0);
  const regions: [number, number, number, number, string, number[]?][] = [
    // High cirrus. For each column interpolate the clear sky above and below.
    [97, 260, 307, 61, "M99 293L172 277L222 262L280 267L396 308L393 319L103 309Z"],
    [217, 317, 211, 34, "M218 328L345 318L421 334L387 349L224 343Z"],
    [503, 218, 139, 56, "M505 260L595 221L637 231L609 253L578 271L510 270Z"],
    [961, 224, 182, 55, "M962 260L1100 229L1137 249L1065 270L966 278Z"],
    [1032, 253, 232, 61, "M1036 300L1137 255L1187 268L1260 294L1240 312L1045 310Z"],
    [1295, 353, 164, 88, "M1300 378L1328 359L1456 414L1441 438L1325 412L1299 399Z", [13, 37, 74]],
    // Near banks, traced up to the edge of the rocks.
    [135, 448, 163, 111, "M137 494L232 457L289 466L285 526L240 558L184 542Z", [10, 33, 68]],
    [142, 541, 213, 94, "M145 583L247 552L326 559L341 599L293 625L169 621Z", [8, 29, 60]],
    [220, 591, 202, 104, "M224 649L298 601L344 597L364 619L395 611L409 670L344 693L231 675Z", [6, 25, 55]],
    [341, 643, 309, 134, "M345 719L417 674L485 657L525 673L553 699L603 695L641 758L573 775L423 746Z", [4, 20, 48]],
    [
      590,
      696,
      484,
      121,
      "M593 741L686 768L733 740L776 744L826 720L851 732L886 748L944 713L974 723L982 743L1068 725L1054 783L904 815L726 806Z",
      [3, 18, 46],
    ],
    [992, 642, 306, 134, "M1000 742L1060 714L1127 663L1157 655L1206 675L1287 704L1283 739L1026 773Z", [4, 20, 48]],
    [
      1164,
      543,
      334,
      155,
      "M1176 672L1225 647L1280 607L1311 593L1371 575L1485 558L1471 624L1399 665L1220 688Z",
      [6, 26, 56],
    ],
    [1324, 430, 190, 154, "M1326 446L1380 452L1509 501L1480 544L1353 573L1358 484L1328 468Z", [9, 32, 68]],
  ];
  const original = sc.getImageData(0, 0, WIDTH, HEIGHT),
    base = new ImageData(original.data.slice(), WIDTH, HEIGHT);
  const matte = surface(1671, 941),
    m = matte.getContext("2d", { willReadFrequently: true })!;
  const atlas = surface(2048, 2048),
    ac = atlas.getContext("2d")!;
  const source = new CanvasSource({ resource: atlas });
  const sheet = new Texture({ source });
  let slot = 0;
  for (const [index, [x, y, w, h, shape, low]] of regions.entries()) {
    m.clearRect(0, 0, 1671, 941);
    m.filter = "blur(" + (low ? 5 : 3) + "px)";
    m.fillStyle = "white";
    m.fill(new Path2D(shape));
    const mask = m.getImageData(x, y, w, h).data,
      light = new Uint8ClampedArray(w * h * 3);
    for (let j = 0; j < h; j++)
      for (let i = 0; i < w; i++) {
        const edge = Math.min(1, Math.min(i, w - 1 - i) / 19, Math.min(j, h - 1 - j) / 10);
        const k = j * w + i,
          alpha = (mask[4 * k + 3] / 255) * edge * edge * (3 - 2 * edge);
        if (!alpha) continue;
        for (let q = 0; q < 3; q++) {
          const u = ((y + j) * 1671 + x + i) * 4 + q,
            top = (y * 1671 + x + i) * 4 + q;
          const ambient = low
            ? low[q]
            : original.data[top] * (1 - j / h) +
              (original.data[top + (index === 2 ? Math.round(h - (24 * Math.max(0, i - 73)) / 66) : h) * 1671 * 4] *
                j) /
                h;
          const v = Math.min(base.data[u], Math.round(Math.max(0, original.data[u] - ambient) * alpha));
          light[3 * k + q] = v;
          base.data[u] -= v;
        }
      }
    const a = low ? 21 : 30,
      b = low ? 16 : 13;
    for (let j = 0; j < h + b; j += b)
      for (let i = 0; i < w + a; i += a) {
        const tile = ac.createImageData(2 * a, 2 * b);
        let peak = 0;
        for (let v = -b; v < b; v++)
          for (let u = -a; u < a; u++) {
            if (i + u < 0 || i + u >= w || j + v < 0 || j + v >= h) continue;
            const f = (0.5 + 0.5 * cos((Math.PI * u) / a)) * (0.5 + 0.5 * cos((Math.PI * v) / b));
            const k = 3 * ((j + v) * w + i + u),
              p = 4 * ((v + b) * 2 * a + u + a);
            for (let q = 0; q < 3; q++) peak = Math.max(peak, (tile.data[p + q] = light[k + q] * f));
            tile.data[p + 3] = 255;
          }
        if (peak < 1.5) continue;
        const sx = 64 * (slot % 32),
          sy = 36 * Math.floor(slot / 32);
        slot++;
        ac.putImageData(tile, sx, sy);
        puffs.push({
          texture: new Texture({ source, frame: new Rectangle(sx, sy, 2 * a, 2 * b) }),
          x: x + i,
          y: y + j,
          near: !!low,
          bank: index,
          offset: i * 0.0031 + j * 0.005 + index * 0.17,
          life: wrap(i * 0.007 - j * 0.009 + index * 0.32),
        });
      }
  }
  sc.putImageData(base, 0, 0);

  const pass = createParticlePass({
    label: "clouds",
    texture: sheet,
    blendMode: "add",
    dynamicProperties: { position: true, vertex: true, color: true, rotation: false, uvs: false },
  });
  function draw(t: number) {
    for (const p of puffs) {
      const { texture, x, y, near, bank, offset, life } = p;
      const wind = near ? 5.7 : 14,
        rate = near ? 2 : 1;
      const drift = wind * (wave(t + bank * 0.11) - wave(bank * 0.11));
      const lift = (near ? 3 : 1.55) * (wave(t * rate + offset) - wave(offset));
      // Stagger the short-lived eddies within each bank; complementary
      // crossfades prevent the cloud from popping when particles respawn.
      const age = wrap(life + t * rate),
        turn = near ? 3.9 : 1.55;
      for (let n = 0; n < 2; n++) {
        const u = age - n;
        const opacity = 0.5 + 0.5 * cos(Math.PI * u);

        const px = x + drift + turn * u,
          py = y + lift - (near ? 2.3 : 0.6) * u;
        const scale = 1 + (near ? 0.055 : 0.018) * u;

        const particle = pass.claim(texture);
        particle.x = px;
        particle.y = py;
        particle.scaleX = particle.scaleY = scale;
        particle.color = packColor(0xffffff, opacity < 0.003 ? 0 : opacity);
      }
    }
    pass.commit();
  }
  return {
    sky,
    view: pass.view,
    draw,
    destroy() {
      for (const p of puffs) p.texture.destroy();
      sheet.destroy(true);
    },
  };
}
