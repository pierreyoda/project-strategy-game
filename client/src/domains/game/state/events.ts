import { unitTypeName } from "../../map/entities";
import type { ResourceStock, StoredResource } from "../resources";
import type { Consequence, EffectMeta, LastingMeta, ProjectionMeta, WaitingEvent } from "../session/protocol";
import { type Shortfall, lackingOf } from "./stocks";
import type { WorldState } from "./worldState";

/**
 * The events that happen to the viewer, laid out for them. What happens, what can be made of it and what that comes
 * to are the simulation's to say, out of the scenario's scripts: here, everything is only given its name.
 */

/**
 * Something an event does, what it happens to named: `null` for what the event is about, which goes without saying.
 */
export type ConsequenceView =
  | Extract<Consequence, { type: "gain" | "lose" | "research" | "truce" | "unknown" | "nothing" | "follow" }>
  | { type: "people"; change: number; settlement: string | null }
  | { type: "lasting"; turns: number; effects: readonly EffectMeta[]; settlement: string | null; everywhere: boolean }
  | { type: "unit"; name: string; settlement: string | null }
  | { type: "companies"; change: number; unit: string | null }
  | { type: "replaceMayor"; settlement: string | null }
  | {
      type: "chance";
      percent: number;
      then: readonly ConsequenceView[];
      otherwise: readonly ConsequenceView[];
    };

export type EventOptionView = {
  id: string;
  text: string;
  cost: WaitingEvent["options"][number]["cost"];
  /** What the stocks lack to pay for it: nothing when they can. */
  lacking: readonly Shortfall[];
  /** Why it cannot be chosen, whatever its cost; `null` when it can. */
  closed: string | null;
  does: readonly ConsequenceView[];
};

export type EventView = Omit<WaitingEvent, "options"> & {
  /** What it is about, `null` for the nation as a whole. */
  about: string | null;
  /** Where that is, for the map to show it. */
  tile: number | null;
  options: readonly EventOptionView[];
};

/** What came of an answer that left something to chance: known once it is given, and not before. */
export type EventOutcome = Pick<EventView, "icon" | "title" | "about" | "tile"> & {
  /** The words of the option that was chosen. */
  chosen: string;
  came: readonly ConsequenceView[];
};

const divisionName = (world: WorldState, unit: number): string => unitTypeName(world.units.get(unit)?.type ?? null);

const settlementName = (meta: ProjectionMeta, settlement: number): string =>
  meta.settlements.find(({ id }) => id === settlement)?.name ?? "a settlement";

/** What an event does, in names, `about` being what it happens to. */
export const consequencesOf = (
  world: WorldState,
  about: Pick<WaitingEvent, "settlement" | "unit">,
  list: readonly Consequence[],
): ConsequenceView[] => {
  const { meta } = world;
  const at = (settlement: number) => (settlement === about.settlement ? null : settlementName(meta, settlement));
  return list.map((consequence): ConsequenceView => {
    switch (consequence.type) {
      case "people":
        return { type: "people", change: consequence.change, settlement: at(consequence.settlement) };
      case "lasting": {
        const { settlement, turns, effects } = consequence;
        return {
          type: "lasting",
          turns,
          effects,
          settlement: settlement === null ? null : at(settlement),
          everywhere: settlement === null,
        };
      }
      case "unit": {
        const template = meta.unitTemplates.find(({ id }) => id === consequence.template);
        return { type: "unit", name: unitTypeName(template?.type ?? null), settlement: at(consequence.settlement) };
      }
      case "companies": {
        const { change, unit } = consequence;
        return { type: "companies", change, unit: unit === about.unit ? null : divisionName(world, unit) };
      }
      case "replaceMayor":
        return { type: "replaceMayor", settlement: at(consequence.settlement) };
      case "truce": {
        const raiders = meta.nations.find((nation) => nation.raiders === consequence.raiders);
        return { ...consequence, raiders: raiders?.name ?? consequence.raiders };
      }
      case "chance":
        return {
          type: "chance",
          percent: consequence.percent,
          then: consequencesOf(world, about, consequence.then),
          otherwise: consequencesOf(world, about, consequence.otherwise),
        };
      default:
        return consequence;
    }
  });
};

const viewerOf = (meta: ProjectionMeta | null) => meta?.nations.find(({ id }) => id === meta.viewer);

/** The events that wait for the viewer's answer, the oldest first. */
export const eventsOf = (world: WorldState, stocks: Record<StoredResource, ResourceStock>): EventView[] =>
  (viewerOf(world.meta)?.waiting ?? []).map((event) => {
    const { settlement, unit, options } = event;
    return {
      ...event,
      about:
        settlement !== null ? settlementName(world.meta, settlement) : unit !== null ? divisionName(world, unit) : null,
      tile:
        settlement !== null
          ? (world.settlements.get(settlement)?.tile ?? null)
          : unit !== null
            ? (world.units.get(unit)?.tile ?? null)
            : null,
      options: options.map(({ id, text, cost, closed, does }) => ({
        id,
        text,
        cost,
        lacking: lackingOf(cost, stocks),
        closed,
        does: consequencesOf(world, event, does),
      })),
    };
  });

/** Whether an option can be chosen now. */
export const canChoose = ({ closed, lacking }: Pick<EventOptionView, "closed" | "lacking">): boolean =>
  closed === null && lacking.length === 0;

/** Whether what comes of it is not known before it is chosen: there is something to tell after. */
export const leavesToChance = (does: readonly Pick<Consequence, "type">[]): boolean =>
  does.some(({ type }) => type === "chance" || type === "unknown");

/** What events left to move a settlement's figures for a while, its own first, then what they did all over its nation. */
export const lastingOn = (meta: ProjectionMeta | null, settlement: number): LastingMeta[] => {
  const lasting = viewerOf(meta)?.lasting ?? [];
  return [
    ...lasting.filter((left) => left.settlement === settlement),
    ...lasting.filter((left) => left.settlement === null),
  ];
};
