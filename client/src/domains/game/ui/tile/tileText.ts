import { formatChange, formatQuantity } from "../../resources";
import type { TileDeposit, TileDetails } from "../../state/tileDetails";

/** A colour of the nation table, as CSS takes it. */
export const cssColor = (color: number): string => `#${color.toString(16).padStart(6, "0")}`;

const GROUND_TEXTS = { seat: "at", district: "district of", land: "next to", near: "two tiles from" } as const;

/** Which settlement of the viewer's a tile of its own goes with: " · next to Landfall". */
const groundText = ({ ground, settlement }: TileDetails): string =>
  ground && !settlement ? ` · ${GROUND_TEXTS[ground.as]} ${ground.name}` : "";

/** Whose the tile is, from the viewer's side: theirs, someone's, or within someone's reach. */
export const ownershipText = (details: TileDetails, viewer: number): string | null => {
  if (details.owner) {
    return details.owner.nation === viewer
      ? `Your territory${groundText(details)}`
      : `Territory of ${details.owner.name}`;
  }
  if (details.sphere) {
    return details.sphere.nation === viewer ? "Within your sphere" : `Sphere of ${details.sphere.name}`;
  }
  return null;
};

/** The colour of the nation the tile's ownership line names, if any. */
export const ownershipColor = (details: TileDetails): string | null => {
  const nation = details.owner ?? details.sphere;
  return nation ? cssColor(nation.color) : null;
};

/** What is left of a deposit, and for how long. */
export const depositText = ({ level, left, recharge, turnsLeft }: TileDeposit): string => {
  if (level === 0) {
    return "Exhausted";
  }
  if (recharge) {
    return `${formatChange(recharge)} per turn, springs back`;
  }
  return `${formatQuantity(left)} left · ${turnsLeft === null ? "not exploited" : `${turnsLeft} turns`}`;
};
