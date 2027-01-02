# Raider formations and lairs

From `client/`, run `node art/raiders/build.mjs` to fit the selected transparent crops
in `source/` into the map's 1110 × 1280 frame and separate their nation-color masks.
Keep the crop margins. The first two footprints follow infantry and motorized units,
with an extra 12% for the swarm. Camp and nest levels use the workshop baselines.

Run `node art/units/counters.mjs` to rebuild the NATO-style alternatives with the regular units.
`USE_NATO_COUNTERS` selects the plain unit key or the painted `_formation` key.
The renderer adds strength dots at y = 835 or 951 respectively.

If a lair moves, update its light sources in
[emissions.ts](../../src/domains/map/particles/emissions.ts) in the same frame.
