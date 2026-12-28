# Unit counters

Run `node art/units/counters.mjs` from `client/` to rebuild the SVGs, the production PNG pairs in
`raw-assets/entities/units{m}{tps}/` and the [comparison sheet](compare.png).
The generator uses Sharp and the client's nation palette. Set `active` to A for the nation-colored
field or B for the dark field with a nation-colored rim.

The infantry cross, motorized cross with two hollow wheels and light tank track oval are drawn on a
chamfered plate. The base holds the outline and light ink. The white mark takes the owner's color.
Mountaineers pair the infantry cross with a peak. Heavy tanks use a wider oval with a central bar.
Recon uses a single diagonal from lower left to upper right.
The map and unit panel share these frames. Company dots in the comparison are illustrative. The game draws live strength at y=835 in the 1110×1280 frame.

## Painted formations

Set `USE_NATO_COUNTERS` in [entities.ts](../../src/domains/map/entities.ts) to `false` for the
painted units or `true` for the NATO cards.
Map sprites and panel portraits share this choice.

Run `node art/units/formations.mjs` from `client/` to rebuild the twelve `_formation` frames from
[formation.png](formation.png), [alpine-armor.png](alpine-armor.png) and [pathfinder.png](pathfinder.png).
The source crops include placement margins. Infantry and mountaineer heights are 56% and 58% of hex
height. Recon, truck, light tank and heavy tank widths are 52.6%, 60%, 66% and 75.2% of hex height.
Each crop's horizontal center and 57% height point sit at the hex center. The generator extracts the cobalt paint as a white
alpha mask before scaling and adds the ground shadow to the base only.

The renderer draws live companies on the lower left of the hex. In the study's 866 × 1000
coordinates the first dot is at (172, 743) and subsequent dots are 75 units apart. A division has
eight companies at most, all on one line: a second line would hang over the next tile.
