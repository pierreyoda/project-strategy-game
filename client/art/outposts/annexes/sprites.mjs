// Run from client/ with: node art/outposts/annexes/sprites.mjs [renders folder]
// It writes the sprites of the chosen designs, and prints their entries in `emissions.ts`.
import { writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { frames } from "./frames.mjs";

const local = (path) => fileURLToPath(new URL(path, import.meta.url));
const renders = process.argv[2] ?? local("renders");
const to = local("../../../raw-assets/entities/buildings{m}{tps}");
const chosen = { small_arms_factory: "A", vehicle_factory: "C", oil_silo: "A" };

for (const [building, design] of Object.entries(chosen))
  for (const level of [1, 2, 3]) {
    const { base, mark, smoke } = await frames(renders, `${building}_${design}_${level}`, level);
    await writeFile(`${to}/${building}_${level}.png`, base);
    await writeFile(`${to}/${building}_${level}_mark.png`, mark);
    if (smoke.length) console.log(`${building}_${level}:`, smoke);
  }
