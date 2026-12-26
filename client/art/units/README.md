# Unit counters

Run `node art/units/counters.mjs` from `client/` to rebuild the SVGs, the production PNG pairs in
`raw-assets/entities/units{m}{tps}/` and the [comparison sheet](compare.png).
The generator uses Sharp and the client's nation palette. Set `active` to A for the nation-colored
field or B for the dark field with a nation-colored rim.

The infantry cross, motorized cross with two hollow wheels and light tank track oval are drawn on a
chamfered plate. The base holds the outline and light ink. The white mark takes the owner's color.
The map and unit panel share these frames. Company dots in the comparison illustrate the default
scenario counts. The game draws live strength at y=835 in the 1110×1280 frame.
