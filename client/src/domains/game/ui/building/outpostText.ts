import { RESOURCES, RESOURCE_NAMES, formatQuantity } from "../../resources";
import type { OutpostLevelMeta, ResourceAmounts } from "../../session/protocol";

/** How far an outpost sees that is not there to watch, like `outposts::OUTPOST_SIGHT` in the `core` crate. */
const PLAIN_SIGHT = 2;

/** What an outpost does while it works, in a line: "Stops rivals next to it, sees 3 tiles around". */
export const outpostText = ({ supply, sight, opensLand, stopsRivals, shelters }: OutpostLevelMeta): string => {
  const does = [
    opensLand && "opens the land next to it to mines and pumps",
    supply !== null && `carries supply ${supply} points further`,
    stopsRivals && "stops rivals next to it",
    shelters > 0 && `takes ${shelters} off the odds of attacks on it`,
  ].filter((effect) => effect !== false);
  // worth a word when it sees further than any other, or when that is all it does
  if (sight > PLAIN_SIGHT || does.length === 0) {
    does.push(`sees ${sight} ${sight === 1 ? "tile" : "tiles"} around`);
  }
  const [first, ...rest] = does;
  return [first.charAt(0).toUpperCase() + first.slice(1), ...rest].join(", ");
};

/** What a building stores: "Room for 150 more oil". */
export const storesText = (stores: ResourceAmounts): string => {
  const room = RESOURCES.flatMap((resource) => {
    const more = stores[resource] ?? 0;
    return more === 0 ? [] : [`${formatQuantity(more)} more ${RESOURCE_NAMES[resource].toLowerCase()}`];
  });
  return `Room for ${room.join(" and ")}`;
};

/** What a building does besides making and taking, `null` for one that does nothing else. */
export const doesText = ({
  outpost,
  stores,
}: {
  outpost?: OutpostLevelMeta;
  stores?: ResourceAmounts;
}): string | null => (outpost ? outpostText(outpost) : stores ? storesText(stores) : null);
