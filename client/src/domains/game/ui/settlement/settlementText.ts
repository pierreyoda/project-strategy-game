import type { DistrictCap, Need, PeopleMeta } from "../../session/protocol";
import { SETTLEMENT_STAGE_NAMES } from "../../../map/entities";
import { RESOURCE_NAMES, formatQuantity } from "../../resources";
import type { DivisionChoice, SettlementDivisions } from "../../state/divisions";
import { lackingText } from "../../state/stocks";
import type { SettlementView } from "../../state/settlement";
import type { TileView } from "../../state/tileDetails";

const turns = (count: number): string => `${count} ${count === 1 ? "turn" : "turns"}`;

/** What a tile of a settlement's is, in a few words: what its button is called. */
export const tileLabel = ({ details, slot, figures }: Pick<TileView, "details" | "slot" | "figures">): string => {
  switch (slot.state) {
    case "settlement":
      return slot.settlement.name;
    case "built":
      return `${slot.building.name}, level ${slot.building.level}${
        slot.building.cutOff ? ", cut off" : figures.short ? ", without electricity" : ""
      }`;
    case "construction":
      return `${slot.building.name}, being built, ${turns(slot.turnsLeft)} left`;
    case "laying":
      return `District being laid out, ${turns(slot.turnsLeft)} left`;
    case "free":
      return details.district ? "Free district" : `${depositName(details)}, nothing built`;
    case "land":
      return `${details.terrainName}, no district yet`;
    case "open":
      return `${details.terrainName}, room for an outpost`;
    case "foreign":
      return `${slot.building ? slot.building.name : details.terrainName}, of ${slot.owner.name}`;
    case "none":
      return details.terrainName;
  }
};

/** "Metals deposit". */
export const depositName = ({ deposit }: TileView["details"]): string =>
  deposit ? `${RESOURCE_NAMES[deposit.resource]} deposit` : "Deposit";

/** The most districts a level takes: "4 to 6", from what it takes at once to what its people bring. */
export const capText = ({ from, to }: DistrictCap): string => (from === to ? String(to) : `${from} to ${to}`);

/**
 * How many districts a settlement has, out of how many it can have unless its land runs out before that, and
 * how many of them wait for something: "3 of 4 · 1 free".
 */
export const districtsText = ({ total, free, underWay, most }: Omit<SettlementView["districts"], "moreAt">): string =>
  [
    most !== null ? `${total} of ${most}` : total === 0 ? "None" : String(total),
    free > 0 && `${free} free`,
    underWay > 0 && `${underWay} under way`,
  ]
    .filter(Boolean)
    .join(" · ");

/**
 * Why a settlement cannot raise a division; `null` when nothing is in the way. It mirrors
 * `recruiting::terms_of` in the `core` crate, for a button to say it before the order is refused.
 */
export const raiseRefusal = (
  { raising, recruits, from }: Pick<SettlementDivisions, "raising" | "recruits" | "from">,
  { missing, lacking }: Pick<DivisionChoice, "missing" | "lacking">,
): string | null => {
  if (recruits === null) {
    return from === null ? "It raises no division" : `It takes a ${SETTLEMENT_STAGE_NAMES[from].toLowerCase()}`;
  }
  if (raising) {
    return "It raises one at a time";
  }
  return missing > 0 ? `It takes ${formatQuantity(missing)} more people` : lackingText(lacking);
};

const listed = new Intl.ListFormat("en", { type: "conjunction" });

/** What people want for: "food and housing". */
export const needsText = (needs: readonly Need[]): string => listed.format(needs);

/** What becomes of a settlement's people next turn, and why. */
export const growthText = ({
  count,
  change,
  wants,
  starving,
}: Pick<PeopleMeta, "count" | "change" | "wants" | "starving">): {
  text: string;
  tone: "good" | "warning" | "danger";
} => {
  if (count === 0) {
    return { text: "Nobody lives here.", tone: "good" };
  }
  if (starving) {
    const unfed = needsText(wants.filter((need) => need === "food" || need === "water"));
    return {
      text: `Not enough ${unfed} for all of them: some leave each turn until there is for the rest.`,
      tone: "danger",
    };
  }
  if (change < 0) {
    return { text: "There are more of them than it houses: some leave each turn.", tone: "danger" };
  }
  if (wants.length === 0) {
    return { text: "Nothing keeps more from coming.", tone: "good" };
  }
  // what they grow on is what is left of a turn, never what is stored
  const missing = listed.format(wants.map((need) => (need === "food" || need === "water" ? `${need} to spare` : need)));
  return change > 0
    ? { text: `More would come with more ${missing}.`, tone: "warning" }
    : { text: `Nobody more comes for want of ${missing}.`, tone: "warning" };
};
