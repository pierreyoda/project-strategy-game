# Asterra roads

Run `node art/roads/build.mjs` from `client/` to rebuild the transparent 8 × 8 PNG atlas, its scalable SVG counterpart and the preview. The generator checks every exit on every frame. The preview uses the existing flat ground, vegetation and entity sprites. Only the roads are in the atlas.

Use one 444 × 512 cell per point-up hex, centered on the ground, below buildings. Use the same dimensions as the hex. Keep the very small diagonal overlap to avoid cracks. Extrude cell borders when repacking for mipmaps.

Bit order matches the client’s clockwise neighbor enumeration.

| Edge | NE | E | SE | SW | W | NW |
| --- | --- | --- | --- | --- | --- | --- |
| Bit value | 1 | 2 | 4 | 8 | 16 | 32 |

Set a bit for each connected edge and the opposite bit on its neighbor. For example, east–west is 18. Zero is transparent. SVG groups use `road-<mask>`.

```js
const frame = { x: (mask % 8) * 444, y: (mask >> 3) * 512, width: 444, height: 512 };
```

A single exit ends in a turnaround. Two exits form a straight or tangent curve. Three or more share a roundabout. On a tile occupied by a building, draw the building above the road to hide its center.

## Game integration

Run `pnpm roads:build` to also write the 63 nonempty frames to `raw-assets/roads{m}{tps}/`. AssetPack preserves their full registration boxes when trimming. Pixi draws both wrapped copies using the original frame center and the exact hex dimensions.

Set `HexMapData.roadMasks` to one byte per tile. It comes from the rules as `tileRoads`, zero where the viewer has not explored, and holds two kinds of road that look and work the same:

- **Laid roads** are ordered with the road tool or by an AI script, paid for at once and laid tile by tile. `scenario.define_roads` in `scripts/scenarios/default/roads.rhai` sets the price and the pace.
- **Streets** come by themselves, for free: one from each completed district to the next site on the shortest way to a settlement of the same owner.

Neither goes over mountains or water. Units and supply go along a linked edge for half a movement point, whatever the ground and whoever laid it. Two roads side by side without a shared edge are not linked, so the drawing always shows which way is fast.

`RoadPlanRenderer.svelte` uses the same frames for a road being planned, lit in the accent color, and for one being laid, pale where work is still to be done.

The rules live in `core/src/simulation/roads/`. The example network in the preview is illustrative.
