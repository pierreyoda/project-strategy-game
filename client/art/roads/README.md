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

Set `HexMapData.roadMasks` to one byte per tile. The session derives cosmetic streets: one from each completed district to the next site on the shortest way to a settlement of the same owner, never over mountains. No road orders, movement effects or supply bonuses are implied. The example network in the preview is illustrative.
