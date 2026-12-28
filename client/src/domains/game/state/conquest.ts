import type { MapNote, NoteLine } from "../../map/mapNotes";
import { nationColor } from "../nations";
import type { Aftermath, GameEvent, UnitOrders, UnitPrize } from "../session/protocol";
import { buildingName } from "./tileDetails";
import type { WorldState } from "./worldState";

/** Something of a rival's the selected unit can take by going there: what would become of it, or why it cannot. */
export type PrizeView = { tile: number; name: string; kind: "settlement" | "outpost" } & (
  { aftermath: Aftermath; refusal: null } | { aftermath: null; refusal: string }
);

const placeName = (world: WorldState, { settlement, outpost }: Pick<UnitPrize, "settlement" | "outpost">): string =>
  settlement === null
    ? buildingName((outpost !== null && world.buildings.get(outpost)?.type) || null)
    : (world.meta.settlements.find(({ id }) => id === settlement)?.name ?? "Settlement");

/** What there is to take on a tile, `null` for one with nothing the unit can get to. */
export const prizeOn = (world: WorldState, orders: UnitOrders | null, tile: number): PrizeView | null => {
  const prize = orders?.prizes.find((found) => found.tile === tile);
  if (!prize) {
    return null;
  }
  const { aftermath, refusal } = prize;
  const place = {
    tile,
    name: placeName(world, prize),
    kind: prize.settlement === null ? ("outpost" as const) : ("settlement" as const),
  };
  return aftermath ? { ...place, aftermath, refusal: null } : { ...place, aftermath, refusal };
};

/** The tiles the map puts a flag on: those the unit can take. */
export const flaggedTilesOf = (orders: UnitOrders | null): number[] =>
  (orders?.prizes ?? []).filter(({ aftermath }) => aftermath !== null).map(({ tile }) => tile);

/** What the viewer has just taken, and whose the land was before the world is brought up to date. */
export type Capture = { tile: number; from: number; lines: NoteLine[]; land: Uint16Array };

/** What an event has the viewer take, if anything. To be read before the projection that goes with it is applied. */
export const captureOf = (world: WorldState, event: GameEvent): Capture | null => {
  if ((event.type !== "settlementTaken" && event.type !== "outpostTaken") || event.nation !== world.meta.viewer) {
    return null;
  }
  const isSettlement = event.type === "settlementTaken";
  const name = placeName(world, {
    settlement: isSettlement ? event.settlement : null,
    outpost: isSettlement ? null : event.building,
  });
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
