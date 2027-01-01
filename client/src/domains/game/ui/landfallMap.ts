import type { MapDeposit } from "../../map/deposits";
import { type MapEntity, SETTLEMENT_SPRITES, buildingDrawing, unitDrawing } from "../../map/entities";
import { LANDFALL } from "./settlement/settlementSamples";
import { YOU } from "./tile/tileSamples";

// Storybook backdrop. Landfall sits at column 9, row 6 with its ring in local hex coordinates.
const columns = 20,
  rows = 14,
  N = columns * rows,
  idx = (x: number, y: number) => (y + 6) * columns + Math.floor(x + 9);
export const map = {
  columns,
  rows,
  terrain: new Uint8Array(N),
  vegetation: new Uint8Array(N),
  elevations: new Int16Array(N),
  roadMasks: new Uint8Array(N),
};
const tint = YOU.color;
export const entities: MapEntity[] = [],
  deposits: MapDeposit[] = [];
function add(x: number, y: number, drawing: Pick<MapEntity, "sprite" | "token">, other: Partial<MapEntity> = {}) {
  const tile = idx(x, y);
  entities.push({ tile, id: tile, ...drawing, tint, ...other });
  map.vegetation[tile] = 0;
}
for (let r = 0; r < rows; r++)
  for (let c = 0; c < columns; c++) {
    const x = c - 9 + (r % 2) * 0.5,
      y = r - 6,
      i = r * columns + c,
      n = Math.sin(23 * x + y * 46.5) * 0.5 + 0.5;
    const coast = y - 1.1 + Math.sin(x * 1.1) * 1.5 + Math.cos(y * 0.96) * 0.6 + x * 0.23;
    const peak = -y * 0.82 + Math.cos(x * 1.6) + n * 1.8 - Math.sin(x * 0.75);
    const t = coast > 2.65 ? 0 : coast > 1.3 ? 1 : peak > 5.6 ? 4 : peak > 4.5 || n > 0.91 ? 3 : 2;
    map.terrain[i] = t;
    map.elevations[i] = [-600, -50, 125, 670, 1690][t] + n * 100;
    map.vegetation[i] = t > 1 && t < 4 && n < 0.43 ? 1 : 0;
  }
for (const { at, details, slot } of LANDFALL.ring) {
  const { x } = at,
    y = at.y / 0.75,
    tile = idx(x, y);
  map.terrain[tile] = details.terrain ?? 2;
  map.vegetation[tile] = 0;
  if (details.settlement) add(x, y, { sprite: SETTLEMENT_SPRITES[LANDFALL.stage], token: null });
  if (details.building) {
    const drawing = buildingDrawing(details.building.sprite, details.building.level);
    if (drawing) add(x, y, drawing, { emits: slot.state === "built", ghost: slot.state === "construction" });
  }
}
for (const [x, y, j] of [
  [-2, 0, "infantry"],
  [2, -2, "light_tank"],
  [-3.5, 1, "recon"],
  [4, 0, "motorized"],
] as const) {
  map.terrain[idx(x, y)] = 2;
  add(x, y, unitDrawing(j + "_division")!, {
    strength: { companies: 5, suppressed: 0, lost: 0 },
    tint: x === 4 ? 0xcb4731 : tint,
  });
}
for (const [x, y, resource] of [
  [-2, -2, "metals"],
  [2, 0, "oil"],
  [-3.5, 3, "water"],
  [3.5, -3, "uranium"],
] as const) {
  const tile = idx(x, y);
  map.terrain[tile] = resource === "metals" ? 3 : 2;
  map.vegetation[tile] = 0;
  deposits.push({ tile, resource, level: 2, depleting: false, exhausted: false, covered: false });
}
for (let x = -7; x <= 1; x++) {
  map.roadMasks[idx(x, 0)] = 18;
  map.terrain[idx(x, 0)] = 2;
  map.vegetation[idx(x, 0)] = 0;
}
map.roadMasks[idx(0, 0)] |= 33;
map.roadMasks[idx(-0.5, -1)] = 4;
map.roadMasks[idx(0.5, -1)] = 8;
map.roadMasks[idx(1, 0)] = 16;
