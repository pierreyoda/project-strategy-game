# Client asset map

Run commands from `client/`. The boundary between art production and the app build is **`raw-assets/`**. Its PNGs are checked in. Vite packs them automatically, but does not regenerate them from SVGs or original tiles.

```text
Original tile PNGs → shrink-tiles.ts → 100 preserved tile masters
Seeded brush strokes → ground:build → 7 repeating ground textures
Road paths → roads:build → 63 transparent road overlays
Terrain art sheets → features:build → 27 transparent overlays
Building sheets and empty district SVG → 68 base and mark frames
Outpost generator → SVG → Sharp → 12 base and mark frames
NATO counters (SVG) and formation sheets → Sharp → 24 base and mark frames
Raiders' placeholder plates (SVG) → Sharp → 28 base and mark frames
Deposit sheets → art/deposits/build.mjs → 12 deposits
Resource lens generator → SVG → rsvg-convert → 24 chips
Settlement PNGs                                  → 10 base and mark frames

All raw-assets/ PNGs → AssetPack → public/assets/manifest.json + images and atlas JSON
                    → Pixi Assets → map layers and UI portraits
```

## Leader portraits

The settlement dock imports [portraits.webp](src/domains/game/ui/leaders/portraits.webp) directly through Vite. Its upper half contains 48 lit busts and its lower half contains matching red, green and blue masks for skin, hair and uniform trim. The [portrait renderer](src/domains/game/ui/leaders/portrait.ts) combines the game seed with the leader's number and gender to select the sculpt, orientation and palette. A woman gets one of the 24 women's busts and a man one of the 24 men's. Nation color affects only the trim.

Run `sh art/mayors/models/bake.sh` to rebuild from the two Blender casts with Sharp and Blender 5.3. Set `BLENDER` to the executable if it is outside PATH. Normal client builds use the baked sheet.

## From source to screen

Paths to loaders and components below are relative to [src/domains/map](src/domains/map/).

| Raw directory and PNG count | How to regenerate | Runtime use |
| --- | --- | --- |
| `tiles/*{m}{tps}` · 100 | [shrink-tiles.ts](scripts/shrink-tiles.ts) resizes external 1110×1280 originals to 512 px tall with Sharp. | AssetPack emits autumn, desert, ice, lava, nature and water bundles. The map uses the separate ground and feature bundles below. |
| `ground/terrains{m}` · 7 | [build-ground.ts](scripts/build-ground.ts) wraps seeded brush strokes across the edges. | `groundTextures.ts` maps terrain kinds to loose images and enables repeat. `HexMapRenderer.svelte` uses `groundShader.ts` to blend the ground. |
| `features{m}{tps}` · 27 | [build-features.ts](scripts/build-features.ts) crops three transparent sheets, sizes each feature and fades the tips inside the hex. | `terrainTextures.ts` loads the features sheet. `tileset.ts` selects raised terrain, decorations and forests for `HexMapRenderer.svelte`. |
| `roads{m}{tps}` · 63 | [Road generator](art/roads/build.mjs) draws every nonempty six-edge mask. | `terrainTextures.ts` loads the roads sheet. `HexMapRenderer.svelte` centers one frame per connected tile over terrain and below entities. `RoadPlanRenderer.svelte` draws roads being planned or laid with the same frames. |
| `entities/buildings{m}{tps}` · 110 | [Building generators](art/buildings/README.md) produce 34 pairs, the [outpost generator](art/outposts/build.mjs) six, and the [outpost annexes](art/outposts/annexes/README.md) nine. The six lairs are [placeholders](art/raiders/README.md). | Building level metadata supplies the sprite key. A null key omits the drawing. |
| `entities/units{m}{tps}` · 40 | [Unit generator](art/units/README.md) produces six pairs per style. The raiders' four are [placeholders](art/raiders/README.md). | `USE_NATO_COUNTERS` selects the style. The renderer adds company dots. |
| `entities/settlements{m}{tps}` · 10 | [Ivory sprite builder](art/settlements/build.mjs) extracts five base and nation-mask pairs from [ivory.png](art/settlements/ivory.png). | Stage selects `settlement_<stage>`, from foothold to capital. |
| `deposits{m}{tps}` · 36 | [Deposit generator](art/deposits/README.md) produces four resources × three richness levels × three views. | `deposits.ts` selects `<resource>_<level>.png` for DepositRenderer and DepositPortrait. DepositLensRenderer uses `chip_<resource>_<level>[_depleting].png`. |

### Updating terrain

The [terrain catalog](art/terrain/catalog.png) shows the seven ground textures and every overlay. The shader blends neighboring grounds. The renderer picks an upright overlay by tile coordinates, preserving the same variation on redraw. A forest replaces the usual hill or grassland detail. Open ocean and smooth ice use only the ground texture.

```sh
pnpm ground:build
pnpm features:build
pnpm roads:build
node art/terrain/preview.mjs
```

The [three source sheets](art/terrain/) each hold nine images in reading order. Keep [terrainArt.ts](src/domains/map/terrainArt.ts) and the scales in the feature builder aligned with those cells. [tileset.ts](src/domains/map/tileset.ts) assigns the resulting names to terrain types. The feature builder prunes obsolete PNGs from its generated bundle. The purchased masters in `raw-assets/tiles/` remain independent.

### Replacing the raiders' placeholders

The bandits' and the aliens' lairs and units are plates with their name on. Save the real picture over the placeholder, under the same name, do the same with its `_mark`, and take its line off the list in [placeholders.mjs](art/raiders/placeholders.mjs). No code changes. [The notes](art/raiders/README.md) list the names and the frame to draw in.

### Updating sprites

Run `node art/deposits/build.mjs` to rebuild the map deposits. The SVG generator below is only needed for resource lens chips.

For settlements, run `node art/settlements/build.mjs` from `client/`. The builder and [preview](art/settlements/ivory.mjs) share [layout.mjs](art/settlements/layout.mjs) for crops, scale and vertical placement. The builder converts coral paint into a white alpha mask before resizing to the 1110×1280 frame. For the Mine, Solar Power Plant, Water Pump, Oil Well, Oil-fired Plant, Uranium Mine, Fission Reactor, Workshop, Recycling Plant, Farm and Habitat, run `node art/buildings/industry/build.mjs`. Skip their old SVGs when rasterizing other buildings. For the outposts, run `node art/outposts/build.mjs`. For the Small Arms Factory, Vehicle Factory and Oil Silo, follow [their notes](art/outposts/annexes/README.md).


```sh
node art/buildings/gen.mjs art/buildings/svg
node art/buildings/kit/gen.mjs art/buildings/svg
node art/units/counters.mjs
node art/units/formations.mjs
node art/deposits/deposits.mjs art/deposits/svg
```

Both unit generators write their PNGs automatically. The other commands write SVGs. Rasterize the changed frames separately with `rsvg-convert` from librsvg. For example, for a building pair run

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
