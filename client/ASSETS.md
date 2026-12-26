# Client asset map

Run commands from `client/`. The boundary between art production and the app build is **`raw-assets/`**. Its 249 PNGs are checked in. Vite packs them automatically, but does not regenerate them from SVGs or original tiles.

```text
Original tile PNGs → shrink-tiles.ts → 100 tile masters ┬→ ground:build   →  7 repeating textures
                                                      └→ features:build → 22 overlays
Building and unit generators → SVG → rsvg-convert → 74 base and mark frames
Deposit generator            → SVG → rsvg-convert → 36 deposits and chips
Settlement PNGs                                  → 10 base and mark frames

All raw-assets/ PNGs → AssetPack → public/assets/manifest.json + images and atlas JSON
                    → Pixi Assets → map layers and UI portraits
```

## From source to screen

Paths to loaders and components below are relative to [src/domains/map](src/domains/map/).

| Raw directory and PNG count | How to regenerate | Runtime use |
| --- | --- | --- |
| `tiles/*{m}{tps}` · 100 | [shrink-tiles.ts](scripts/shrink-tiles.ts) resizes external 1110×1280 originals to 512 px tall with Sharp. | AssetPack emits autumn, desert, ice, lava, nature and water bundles. The current map loaders use the derivatives below. No direct loader for these six was found. |
| `ground/terrains{m}` · 7 | [ground-from-tiles.ts](scripts/ground-from-tiles.ts) crops plain tile centers and blends shifted copies to hide seams. | `groundTextures.ts` maps terrain kinds to loose images and enables repeat. `HexMapRenderer.svelte` uses `groundShader.ts` to blend the ground. |
| `features{m}{tps}` · 22 | [feather-tiles.ts](scripts/feather-tiles.ts) fades the outer 12% of the hex apothem into the ground. | `terrainTextures.ts` loads the features sheet. `tileset.ts` selects raised terrain, decorations and forests for `HexMapRenderer.svelte`. |
| `entities/buildings{m}{tps}` · 68 | [Building generators](art/buildings/README.md) produce 34 pairs. | Building level metadata supplies the sprite key. A null key omits the drawing. |
| `entities/units{m}{tps}` · 6 | [Unit generator](art/units/README.md) produces three pairs. | Unit type selects the counter. The renderer adds company dots. |
| `entities/settlements{m}{tps}` · 10 | [Ivory sprite builder](art/settlements/build.mjs) extracts five base and nation-mask pairs from [ivory.png](art/settlements/ivory.png). | Stage selects `settlement_<stage>`, from outpost to capital. |
| `deposits{m}{tps}` · 36 | [Deposit generator](art/deposits/README.md) produces four resources × three richness levels × three views. | `deposits.ts` selects `<resource>_<level>.png` for DepositRenderer and DepositPortrait. DepositLensRenderer uses `chip_<resource>_<level>[_depleting].png`. |

### Updating terrain

```sh
# Only when importing new originals, organized by tile set
node scripts/shrink-tiles.ts /path/to/originals

# Starting from the checked-in masters
pnpm ground:build
pnpm features:build
```

Keep `FEATURE_FRAMES` in the feather script synchronized with [TERRAIN_TILES](src/domains/map/tileset.ts) by hand. The feather script recreates its output directory. To review seams, run `node scripts/ground-from-tiles.ts /tmp/ground-preview` for 2×2 contact sheets.

### Updating sprites

For settlements, run `node art/settlements/build.mjs` from `client/`. The builder and [preview](art/settlements/ivory.mjs) share [layout.mjs](art/settlements/layout.mjs) for crops, scale and vertical placement. The builder converts coral paint into a white alpha mask before resizing to the 1110×1280 frame. For the Mine, Solar Power Plant, Water Pump, Oil Well, Oil-fired Plant, Uranium Mine, Fission Reactor, Workshop, Recycling Plant, Farm and Habitat, run `node art/buildings/industry/build.mjs`. Skip their old SVGs when rasterizing other buildings.


```sh
node art/buildings/gen.mjs art/buildings/svg
node art/buildings/kit/gen.mjs art/buildings/svg
node art/units/counters.mjs art/units/svg
node art/deposits/deposits.mjs art/deposits/svg
```

These commands write SVGs. Rasterize the changed frames separately with `rsvg-convert` from librsvg. For example, for a building pair run

```sh
rsvg-convert art/buildings/svg/farm_1_base.svg -o 'raw-assets/entities/buildings{m}{tps}/farm_1.png'
rsvg-convert art/buildings/svg/farm_1_mark.svg -o 'raw-assets/entities/buildings{m}{tps}/farm_1_mark.png'
```

Drop `_base` from the PNG name and retain `_mark`. Full previews and SVG fragments stay outside the pack. Entity and ground-deposit frames use 1110×1280. Chips use 512×224, twice their SVG size. See [deposits.mjs](art/deposits/deposits.mjs) for conversion commands.

[entities.ts](src/domains/map/entities.ts) resolves keys. [entityTextures.ts](src/domains/map/entityTextures.ts) merges linked sheets and looks up each pair. A missing base warns once and skips the sprite. A missing mark is allowed. [MapEntityRenderer](src/domains/map/components/MapEntityRenderer.svelte) and [EntityPortrait](src/domains/map/components/EntityPortrait.svelte) use the same frames, tinting the white mark with the owner's color.

## Packing and loading

1. [Renderer Vite config](vite.renderer.config.ts), also used by [Storybook](.storybook/main.ts), runs [AssetPack](vite.assetpack.ts) once per build or watches during development. Start with `pnpm start` or `pnpm storybook`. Both `.assetpack/` and `public/assets/` are ignored by Git.
2. `{m}` names a manifest bundle. `{tps}` packs frames into sprite sheets. Ground stays loose so it can repeat. Sheets use 8 px padding to limit mipmap bleed and disable rotation so canvas portraits can copy frames directly.
3. [assets.ts](src/domains/map/assets.ts) fetches `./assets/manifest.json` once, enables mipmaps and initializes Pixi. It prefers WebP over PNG and 2× on displays with device pixel ratio above 1, otherwise 1×. Components request bundles by name, so hashed output filenames never belong in game code.

## Generated at runtime or bundled separately

- [groundNoise.ts](src/domains/map/groundNoise.ts) generates repeating light and dark patches. [particleShapes.ts](src/domains/map/particles/particleShapes.ts) draws a particle sheet at runtime. When moving a chimney or resource detail, update [emissions.ts](src/domains/map/particles/emissions.ts) so smoke, ripples and glints still align.
- [index.css](src/index.css) imports Barlow and Rajdhani from Fontsource. Svelte components import Lucide icons directly. These bypass the Pixi manifest.
