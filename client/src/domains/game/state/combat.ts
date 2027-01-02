import type { MapNote, NoteLine } from "../../map/mapNotes";
import { nationName } from "../nations";
import type {
  AttackForecast,
  CombatMeta,
  Fight,
  FightSide,
  ProjectionMeta,
  Replacement,
  ResourceAmounts,
  UnitOrders,
} from "../session/protocol";
import { truceWith } from "./raiders";
import { type Shortfall, lackingOf, stocksOf } from "./stocks";
import { type UnitView, type WorldState, neighborsOf } from "./worldState";

/** One of the viewer's units and an enemy within its reach: what attacking it would come to, or why it cannot. */
export type AttackView = {
  attacker: UnitView;
  target: UnitView;
  /** The raiders whose truce attacking them would end, by name; `null` when there is none to end. */
  truce: string | null;
} & ({ forecast: AttackForecast; refusal: null } | { forecast: null; refusal: string });

/** The enemy a unit has within its reach on a tile, by its ID; `null` for a tile with none. */
export const targetOn = (world: WorldState, orders: UnitOrders | null, tile: number): number | null =>
  orders?.targets.find(({ unit }) => world.units.get(unit)?.tile === tile)?.unit ?? null;

export const attackViewOf = (
  world: WorldState,
  orders: UnitOrders | null,
  attacker: UnitView,
  target: number | null,
): AttackView | null => {
  const within = orders?.targets.find(({ unit }) => unit === target);
  const enemy = within && world.units.get(within.unit);
  if (!enemy) {
    return null;
  }
  const { meta } = world;
  const truce = truceWith(meta, enemy.owner) === null ? null : nationName(meta.nations, enemy.owner);
  const { forecast, refusal } = within;
  return forecast
    ? { attacker, target: enemy, truce, forecast, refusal: null }
    : { attacker, target: enemy, truce, forecast, refusal };
};

/** An enemy the selected unit can attack, as the map marks it. */
export type MapTarget = { tile: number; odds: number };

export const mapTargetsOf = (world: WorldState, orders: UnitOrders | null): MapTarget[] =>
  (orders?.targets ?? []).flatMap(({ unit, forecast }) => {
    const tile = world.units.get(unit)?.tile;
    return forecast && tile !== undefined ? [{ tile, odds: forecast.odds }] : [];
  });

/** The rules of combat as they are for a unit: some learned to do without supply for longer. */
export const combatFor = (combat: CombatMeta | null, { tier }: Pick<UnitView, "tier">): CombatMeta | null =>
  combat && {
    ...combat,
    noAttack: combat.noAttack + (tier?.bonuses.noAttack ?? 0),
    suppressed: combat.suppressed + (tier?.bonuses.suppressed ?? 0),
    losing: combat.losing + (tier?.bonuses.losing ?? 0),
  };

/**
 * Whether a unit of the viewer's has something left to do this turn: somewhere to go, or an enemy to attack.
 *
 * Presentation only, for the map to dim those that are done and `nextUnit` to pass over them: it mirrors
 * `combat::AttackRefusal` in the `core` crate, which the simulation goes by.
 */
export const canStillAct = (world: WorldState, unit: UnitView): boolean => {
  const combat = combatFor(world.meta.combat, unit);
  const { companies, suppressed, lost } = unit.strength;
  if (unit.movementLeft > 0) {
    return true;
  }
  if (
    !combat ||
    unit.attack === 0 ||
    unit.hasAttacked ||
    unit.turnsUnsupplied >= combat.noAttack ||
    companies - suppressed - lost <= 0
  ) {
    return false;
  }
  const around = neighborsOf(world, unit.tile);
  return [...world.units.values()].some(({ owner, tile }) => owner !== unit.owner && around.includes(tile));
};

/** Replacing a company a unit lost: what it takes, or why it cannot be. */
export type ReplacementView =
  | { refusal: string }
  | {
      refusal: null;
      cost: ResourceAmounts;
      people: number;
      /** What the unit has learned, as it would be with them. */
      experience: number;
      /** What the nation's stocks lack to pay for it, nothing when they can. */
      lacking: Shortfall[];
    };

/** `null` for a unit that lost none. */
export const replacementOf = (meta: ProjectionMeta, replacement: Replacement | undefined): ReplacementView | null => {
  switch (replacement?.type) {
    case "refused":
      return { refusal: replacement.reason };
    case "offered": {
      const { cost, people, experience } = replacement;
      return { refusal: null, cost, people, experience, lacking: lackingOf(cost, stocksOf(meta, meta.viewer)) };
    }
    default:
      return null;
  }
};

/** What a fight cost one side, as it is written over it. */
const tollOf = ({ lost, suppressed, destroyed }: FightSide): NoteLine[] => {
  if (destroyed) {
    return [{ text: "Destroyed", tone: "danger", size: "small" }];
  }
  return [
    ...(lost > 0 ? [{ text: `−${lost}`, tone: "danger", size: "large" } as const] : []),
    ...(suppressed > 0 ? [{ text: `${suppressed} suppressed`, tone: "warning", size: "small" } as const] : []),
  ];
};

/** What the map says of a fight that was just fought: what it cost each side, and where the defender went. */
export const fightNoteOf = ({ attacker, defender, fellBack, cornered }: Fight): Pick<MapNote, "words" | "trail"> => {
  const toll = tollOf(defender);
  const gone = fellBack !== null;
  return {
    words: [
      { tile: attacker.tile, lines: tollOf(attacker) },
      {
        tile: fellBack ?? defender.tile,
        lines: [
          ...(cornered ? [{ text: "Cornered", tone: "warning", size: "small" } as const] : []),
          ...(toll.length === 0 && !gone ? [{ text: "Holds", tone: "neutral", size: "small" } as const] : toll),
        ],
      },
      ...(gone
        ? [{ tile: defender.tile, lines: [{ text: "Falls back", tone: "warning", size: "small" } as const] }]
        : []),
    ].filter(({ lines }) => lines.length > 0),
    trail: gone ? { from: defender.tile, to: fellBack } : null,
  };
};
