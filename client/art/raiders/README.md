# Raiders: placeholders, and how to put the real art in

The lairs and units of the bandits and the aliens have no art yet. Each is a plate with its name on it, drawn by
`node art/raiders/placeholders.mjs` (from `client/`) straight into `raw-assets/entities/`.

| Picture                                          | Plate            |
| ------------------------------------------------ | ---------------- |
| `buildings{m}{tps}/bandit_camp_1` to `_3`        | CAMP 1 to CAMP 3 |
| `buildings{m}{tps}/alien_nest_1` to `_3`         | NEST 1 to NEST 3 |
| `units{m}{tps}/bandit_band`, `bandit_gun_trucks` | BAND, GUN TRUCKS |
| `units{m}{tps}/alien_swarm`, `alien_brute`       | SWARM, BRUTE     |

Every unit has two pictures, for `USE_NATO_COUNTERS` in [entities.ts](../../src/domains/map/entities.ts): `<name>` for
the counters, and `<name>_formation` for the painted units, which is the one shown today.

## To replace one

1. Save the picture over the placeholder, under the same name: a transparent PNG of 1110 × 1280, the hex filling it.
2. Save its `_mark` over the other one: white wherever the side's color goes, transparent elsewhere. Without any, delete
   the placeholder's: the picture is then shown in its own colors.
3. Take its line off the list in [placeholders.mjs](placeholders.mjs), or the next run draws over it.

No code changes: the map and the panels load these pictures by name. A unit's strength is drawn over its picture, in a row
at y = 951 for the painted ones and y = 835 for the counters, so keep its feet above that.

Smoke and fire wait for the real art, since they are placed on its chimneys and campfires: list them in
[emissions.ts](../../src/domains/map/particles/emissions.ts), and take the lair off the ones without any in its test.
