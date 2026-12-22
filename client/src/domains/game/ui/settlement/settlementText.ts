import type { SettlementView } from "../../state/settlement";
import type { TileView } from "../../state/tileDetails";
import { RESOURCE_NAMES } from "../../resources";

const turns = (count: number): string => `${count} ${count === 1 ? "turn" : "turns"}`;

/** What a tile of a settlement's is, in a few words: what its button is called. */
export const tileLabel = ({ details, slot, figures }: Pick<TileView, "details" | "slot" | "figures">): string => {
  switch (slot.state) {
    case "settlement":
      return slot.settlement.name;
    case "built":
      return `${slot.building.name}, level ${slot.building.level}${figures.short ? ", without electricity" : ""}`;
    case "construction":
      return `${slot.building.name}, being built, ${turns(slot.turnsLeft)} left`;
    case "laying":
      return `District being laid out, ${turns(slot.turnsLeft)} left`;
    case "free":
      return details.district ? "Free district" : `${depositName(details)}, nothing built`;
    case "land":
      return `${details.terrainName}, no district yet`;
    case "foreign":
      return `${slot.building ? slot.building.name : details.terrainName}, of ${slot.owner.name}`;
    case "none":
      return details.terrainName;
  }
};

/** "Metals deposit". */
export const depositName = ({ deposit }: TileView["details"]): string =>
  deposit ? `${RESOURCE_NAMES[deposit.resource]} deposit` : "Deposit";

/** How many districts a settlement has, and how many of them wait for something: "4 · 1 free". */
export const districtsText = ({ total, free, underWay }: SettlementView["districts"]): string =>
  [total === 0 ? "None" : String(total), free > 0 && `${free} free`, underWay > 0 && `${underWay} under way`]
    .filter(Boolean)
    .join(" · ");
