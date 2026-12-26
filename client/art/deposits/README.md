# Deposit art

From `client/`, run `node art/deposits/build.mjs` to build the 12 deposit frames in
`raw-assets/deposits{m}{tps}/` and the [comparison sheet](compare.png).
[A](A.png) uses springs, oil seeps and rocky outcrops. [B](B.png) uses standing drops and exposed facets.
Each row holds three individual formations, ordered water, oil, metals and uranium from top to bottom.

[depositArt.ts](../../src/domains/map/depositArt.ts) selects a sheet per resource and defines the positions and
widths of one, two or three formations in the 1110×1280 frame. The map and portraits share these PNGs.
[emissions.ts](../../src/domains/map/particles/emissions.ts) uses the same layout for ripples, oil bubbles,
metal glints and uranium glow. Rebuild the PNGs after editing the layout or selections.

The resource lens uses 24 separate chips, including depletion warnings. To regenerate them, run
`node art/deposits/deposits.mjs art/deposits/svg` and rasterize only the `chip_*.svg` files at 512×224
using the command in the generator header. The other SVGs are the original deposit designs kept for reference.
