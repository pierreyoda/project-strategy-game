# Building sprites

## Industrial buildings

Run `node art/buildings/industry/build.mjs` from `client/` to build 33 base and nation-mask pairs across three levels per building. The generator writes three comparison sheets.

- [Mine, Solar Power Plant and Water Pump](industry/compare.png)
- [Oil Well, Oil-fired Plant, Uranium Mine and Fission Reactor](industry/energy-compare.png)
- [Workshop, Recycling Plant, Farm and Habitat](industry/civic-compare.png)

The third field in each row of `industry`, `energy` and `civic` selects A or B. When changing a selection, copy the printed particle coordinates into `src/domains/map/particles/emissions.ts`. These eleven buildings use the PNG sheets in `industry/`. Keep their older SVGs for reference only.

## Research Lab

Run `node art/buildings/lab/build.mjs` from `client/` to rebuild the three numbered observatories and their nation masks.
The source crops in `lab/` use the Workshop footprints. If the art moves, update the telescope and glass highlights
in [emissions.ts](../../src/domains/map/particles/emissions.ts).

## Outposts

Run `node art/outposts/build.mjs` from `client/` to rebuild six base and nation-mask pairs and the
[blue nation preview](../outposts/compare.png). The [sprite sheet](../outposts/selected.png) uses
[concept](../outposts/concepts.png) B for the fort, extraction node and three logistics levels, and A for
the observation post. The builder maps each concept's bounds to the full tile frame. The older procedural
drawings in `outposts.mjs` are retained for reference.

## Other buildings and original SVGs

Procedural sources of the sprites in `raw-assets/entities/buildings{m}{tps}/`, drawn in the same grammar as the
settlement sprites documented on the "Settlements" and "Buildings" artboards of the UI-kit design canvas.

- `gen.mjs` - the generator; run it from `client/` as `node art/buildings/gen.mjs art/buildings/svg`.
- `svg/` - its output: `*_full.svg` (preview with nation colour), `*_base.svg` and `*_mark.svg` (the two frames
  the client loads), `*.frag.svg` (the drawing as an SVG fragment on the kit's CSS variables, for the canvas).
- `kit/` - the same for the oil well, oil-fired plant, uranium mine, fission reactor, workshop, recycling plant, farm
  and habitat: a drawing library, a file per building, and their own generator, run as
  `node art/buildings/kit/gen.mjs art/buildings/svg`. It writes no `*.frag.svg`.

No sprite has smoke, steam or flames drawn on it: the map animates them, from the points listed in
`src/domains/map/particles/emissions.ts`. The kit's generator prints the entries of its buildings; moving a chimney
means updating them.

The PNGs are rasterised with `rsvg-convert` (`brew install librsvg`) at the frame's native 1110x1280; the base frame
holds everything but the nation colour, the mark frame only the nation-coloured surface, in white, so the renderer
can tint it.
