/**
 * Generates the sprites of the buildings drawn in this folder, three levels each, as `../gen.mjs` does its own.
 *
 * Usage, from `client/`:
 *   node art/buildings/kit/gen.mjs art/buildings/svg
 * then the `*_base.svg` and `*_mark.svg` to PNGs, as described in `../README.md`.
 *
 * Emits, per building and level, `<name>_<level>_full.svg` (everything, nation colour included, for previews),
 * `_base.svg` and `_mark.svg`, and prints what each sprite gives off and where: the entries of the client's
 * `EMISSIONS` table (`src/domains/map/particles/emissions.ts`), to update along with the art.
 */
import { mkdirSync, writeFileSync } from "node:fs";

import { farm } from "./farm.mjs";
import { fissionReactor } from "./fission_reactor.mjs";
import { habitat } from "./habitat.mjs";
import { Draw } from "./lib.mjs";
import { oilPlant } from "./oil_plant.mjs";
import { oilWell } from "./oil_well.mjs";
import { recyclingPlant } from "./recycling_plant.mjs";
import { uraniumMine } from "./uranium_mine.mjs";
import { workshop } from "./workshop.mjs";

const BUILDINGS = {
  oil_well: oilWell,
  oil_plant: oilPlant,
  uranium_mine: uraniumMine,
  fission_reactor: fissionReactor,
  workshop,
  recycling_plant: recyclingPlant,
  farm,
  habitat,
};

const out = process.argv[2] || "out";
mkdirSync(out, { recursive: true });

const emissions = {};
for (const [name, levels] of Object.entries(BUILDINGS)) {
  levels.forEach((draw, index) => {
    const key = `${name}_${index + 1}`;
    for (const mode of ["full", "base", "mark"]) {
      const d = new Draw(mode, `${name}${index}`);
      draw(d);
      writeFileSync(
        `${out}/${key}_${mode}.svg`,
        `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1110 1280" width="1110" height="1280">${d.svg()}</svg>\n`,
      );
      if (d.emissions.length > 0) {
        emissions[key] = d.emissions;
      }
    }
  });
}
console.log(JSON.stringify(emissions, null, 2));
