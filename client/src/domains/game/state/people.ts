import type {
  HousingMeta,
  Need,
  PeopleMeta,
  ProjectionMeta,
  ResourceChanges,
  SettlementLevelMeta,
} from "../session/protocol";
import { type GridEffect, effectOfWorks, gridOf } from "./grid";
import { type Shortfall, lackingOf, stocksOf } from "./stocks";
import type { TileWorks } from "./tileDetails";

/** How many people a settlement houses, whatever houses them. */
export const housedBy = ({ level, districts, buildings }: HousingMeta): number => level + districts + buildings;

/** Raising a settlement to its next level: what it takes, and what is still missing of the people for it. */
export type SettlementRaise = {
  next: SettlementLevelMeta;
  /** How many more people it takes than live there: 0 once there are enough. */
  missing: number;
  /** What the nation's stocks lack to pay for it, nothing when they can. */
  lacking: Shortfall[];
  /** The works under way, once it is ordered. */
  works: (TileWorks & { endsTurn: number }) | null;
  /** What it does to the viewer's electricity. */
  grid?: GridEffect;
};

/** Who lives in a settlement of the viewer's, the level it has and the next one: the same for every panel. */
export type Inhabited = {
  people: PeopleMeta;
  level: SettlementLevelMeta;
  /** `null` at the last level. */
  raise: SettlementRaise | null;
};

/** What is known of the people and the level of a settlement, `null` for one that is not the viewer's. */
export const inhabitedOf = (meta: ProjectionMeta, settlement: number): Inhabited | null => {
  const holdings = meta.settlements.find(({ id }) => id === settlement)?.holdings;
  if (!holdings) {
    return null;
  }
  const { people, level, nextLevel, turnsLeft, turnsTotal } = holdings;
  const works = turnsTotal > 0 ? { turnsLeft, turnsTotal, endsTurn: meta.turn + turnsLeft - 1 } : null;
  return {
    people,
    level,
    raise: nextLevel && {
      next: nextLevel,
      missing: Math.max(nextLevel.people - people.count, 0),
      lacking: lackingOf(nextLevel.cost, stocksOf(meta, meta.viewer)),
      works,
      // once under way, the grid counts it among the works coming
      grid: works ? undefined : effectOfWorks(gridOf(meta, meta.viewer), level.electricity - nextLevel.electricity),
    },
  };
};

/** The people of all of the viewer's settlements together, as the toolbar and its card show them. */
export type NationPeople = {
  count: number;
  /** How many more there are next turn, or fewer. */
  change: number;
  housing: number;
  /** What they pay, less what they eat and drink. */
  changes: ResourceChanges;
  /** What the people of any of them want for, in the order the first of them says it. */
  wants: Need[];
  settlements: { id: number; name: string; count: number; change: number }[];
};

const NOBODY: NationPeople = { count: 0, change: 0, housing: 0, changes: {}, wants: [], settlements: [] };

/** Add up what core forecasts of each settlement of the viewer's. */
export const nationPeopleOf = (meta: ProjectionMeta | null): NationPeople => {
  const own = (meta?.settlements ?? []).flatMap(({ id, name, holdings }) =>
    holdings ? [{ id, name, people: holdings.people }] : [],
  );
  return own.reduce<NationPeople>((sum, { id, name, people }) => {
    const changes = { ...sum.changes };
    for (const [resource, change] of Object.entries(people.changes) as [keyof ResourceChanges, number][]) {
      changes[resource] = (changes[resource] ?? 0) + change;
    }
    return {
      count: sum.count + people.count,
      change: sum.change + people.change,
      housing: sum.housing + housedBy(people.housing),
      changes,
      wants: [...new Set([...sum.wants, ...people.wants])],
      settlements: [...sum.settlements, { id, name, count: people.count, change: people.change }],
    };
  }, NOBODY);
};
