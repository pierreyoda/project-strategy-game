import { RESOURCES, RESOURCE_NAMES, formatChange, isStored } from "../../resources";
import type { SackReport } from "../../state/raiders";

/** What a sack cost, a line for each thing: "People" and "−600", "Workshop" and "Razed". */
export const sackLines = ({
  left,
  stolen,
  razed,
}: Pick<SackReport, "left" | "stolen" | "razed">): { name: string; figure: string }[] => {
  const people = left > 0 ? [{ name: "People", figure: formatChange(-left) }] : [];
  const gone = RESOURCES.filter(isStored)
    .map((resource) => ({ name: RESOURCE_NAMES[resource], taken: stolen[resource] ?? 0 }))
    .filter(({ taken }) => taken > 0)
    .map(({ name, taken }) => ({ name, figure: formatChange(-taken) }));
  const kinds = [...new Set(razed)].map((name) => {
    const count = razed.filter((one) => one === name).length;
    return { name, figure: count === 1 ? "Razed" : `${count} razed` };
  });
  const lines = [...people, ...gone, ...kinds];
  return lines.length > 0 ? lines : [{ name: "Losses", figure: "None" }];
};
