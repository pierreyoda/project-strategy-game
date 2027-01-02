import type { MapNote, NoteLine } from "../../map/mapNotes";
import { nationColor } from "../nations";
import { RESOURCE_NAMES, formatQuantity } from "../resources";
import type { Aftermath, GameEvent, UnitOrders } from "../session/protocol";
import { buildingName } from "./tileDetails";
import type { WorldState } from "./worldState";

/**
 * Something of a rival's the selected unit can take by going there, or a lair it can clear: what would become of it, or
 * why it cannot.
 */
export type PrizeView = { tile: number; name: string; kind: "settlement" | "outpost" | "lair" } & (
  { aftermath: Aftermath; refusal: null } | { aftermath: null; refusal: string }
);

/** What a settlement is called, or else the kind of a building. */
const placeName = (world: WorldState, settlement: number | null, building: number | null): string =>
  settlement === null
    ? buildingName((building !== null && world.buildings.get(building)?.type) || null)
    : (world.meta.settlements.find(({ id }) => id === settlement)?.name ?? "Settlement");

/** What there is to take on a tile, `null` for one with nothing the unit can get to. */
export const prizeOn = (world: WorldState, orders: UnitOrders | null, tile: number): PrizeView | null => {
  const prize = orders?.prizes.find((found) => found.tile === tile);
  if (!prize) {
    return null;
  }
  const { aftermath, refusal, settlement, outpost, lair } = prize;
  const place = {
    tile,
    name: placeName(world, settlement, outpost ?? lair),
    kind: settlement !== null ? ("settlement" as const) : lair !== null ? ("lair" as const) : ("outpost" as const),
  };
  return aftermath ? { ...place, aftermath, refusal: null } : { ...place, aftermath, refusal };
};

/** The tiles the map puts a flag on: those the unit can take. */
export const flaggedTilesOf = (orders: UnitOrders | null): number[] =>
  (orders?.prizes ?? []).filter(({ aftermath }) => aftermath !== null).map(({ tile }) => tile);

/** What the viewer has just taken, cleared or lost to raiders, and whose the land was before the world is brought up to date. */
export type Capture = { tile: number; from: number; lines: NoteLine[]; land: Uint16Array };

/** How what was found in a lair is written. */
const FOUND = { tone: "neutral", size: "small" } as const;

/** What an event has the viewer take, or lose to raiders, if anything. To be read before the projection that goes with it is applied. */
export const captureOf = (world: WorldState, event: GameEvent): Capture | null => {
  if (event.type === "outpostRazed" && event.nation === world.meta.viewer) {
    const text = `${placeName(world, null, event.building)} razed`;
    const lines: NoteLine[] = [{ text, tone: "danger", size: "large" }];
    return { tile: event.tile, from: event.from, lines, land: world.tileOwner.slice() };
  }
  if (event.type === "lairCleared" && event.nation === world.meta.viewer) {
    return {
      tile: event.tile,
      from: event.from,
      lines: [
        { text: `${placeName(world, null, event.building)} cleared`, tone: "neutral", size: "large" },
        ...event.came.flatMap((came): NoteLine[] =>
          came.type === "gain"
            ? [{ text: `+${formatQuantity(came.amount)} ${RESOURCE_NAMES[came.resource].toLowerCase()}`, ...FOUND }]
            : came.type === "research"
              ? [{ text: `+${formatQuantity(came.points)} research`, ...FOUND }]
              : [],
        ),
      ],
      land: world.tileOwner.slice(),
    };
  }
  if ((event.type !== "settlementTaken" && event.type !== "outpostTaken") || event.nation !== world.meta.viewer) {
    return null;
  }
  const isSettlement = event.type === "settlementTaken";
  const name = isSettlement ? placeName(world, event.settlement, null) : placeName(world, null, event.building);
  const left = isSettlement ? event.left : 0;
  return {
    tile: event.tile,
    from: event.from,
    lines: [
      { text: `${name} taken`, tone: "neutral", size: "large" },
      ...(left > 0
        ? [{ text: `−${left.toLocaleString("en-US")} people`, tone: "danger", size: "small" } as const]
        : []),
    ],
    land: world.tileOwner.slice(),
  };
};

/** What the map says of it once the world is up to date: the land that changed hands lights up. */
export const captureNoteOf = (
  world: WorldState,
  { tile, from, lines, land }: Capture,
): Pick<MapNote, "words" | "trail" | "glow"> => {
  const { viewer } = world.meta;
  const tiles = [...world.tileOwner.keys()].filter(
    (index) => land[index] === from && world.tileOwner[index] === viewer,
  );
  return { words: [{ tile, lines }], trail: null, glow: { tiles, color: nationColor(viewer) } };
};
