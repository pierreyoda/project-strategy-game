import type { SettlementStage } from "../../map/entities";
import type { PayrollMeta, ProjectionMeta, ResourceAmounts, UnitTemplateMeta } from "../session/protocol";
import { type Lock, lockOn } from "./research";
import { type Shortfall, fittingOf, lackingOf, stocksOf } from "./stocks";
import type { TileWorks } from "./tileDetails";
import type { UnitView } from "./worldState";

const NO_PAYROLL: PayrollMeta = { paid: {}, unpaid: [], short: [] };

/** What the viewer's divisions take of the next turn, nothing before a game nor for a viewer that is no nation. */
export const payrollOf = (meta: ProjectionMeta | null): PayrollMeta =>
  meta?.nations.find(({ id }) => id === meta.viewer)?.payroll ?? NO_PAYROLL;

/** What one of the viewer's divisions costs, and whether it gets it. */
export type UnitPay = {
  /** Every turn. */
  upkeep: ResourceAmounts;
  /** Whether it went without the last turn. */
  unpaid: boolean;
  /** Whether there is nothing left for it the next one. */
  short: boolean;
  /** What disbanding it gives back, as far as there is room now. */
  returned: ResourceAmounts;
};

/** `returned` is what the simulation says disbanding it gives back, room aside. */
export const unitPayOf = (
  meta: ProjectionMeta,
  { id, upkeep }: Pick<UnitView, "id" | "upkeep">,
  returned: ResourceAmounts,
): UnitPay => {
  const { unpaid, short } = payrollOf(meta);
  return {
    upkeep,
    unpaid: unpaid.includes(id),
    short: short.includes(id),
    returned: fittingOf(returned, stocksOf(meta, meta.viewer)),
  };
};

/** A division a settlement can raise, as its template defines it. */
export type DivisionChoice = Pick<
  UnitTemplateMeta,
  "type" | "movement" | "sight" | "companies" | "climbs" | "upkeep"
> & {
  /** What `raiseUnit` names it by. */
  template: string;
  cost: ResourceAmounts;
  /** Those it takes from the settlement, for good. */
  people: number;
  turns: number;
  /** How many more people than the settlement can spare it takes, 0 once there are enough. */
  missing: number;
  /** What the nation's stocks lack to pay for it, nothing when they can. */
  lacking: Shortfall[];
  /** What the nation has to learn first, left out when there is nothing. */
  lock?: Lock;
};

/** The divisions of a settlement of the viewer's: the one it raises, and those it could. */
export type SettlementDivisions = {
  /** The one under way, `null` when it raises none. */
  raising: (TileWorks & { type: string | null; endsTurn: number }) | null;
  /** The people it can raise them out of, and those that stay whatever it raises; `null` at a level that raises none. */
  recruits: { count: number; kept: number } | null;
  /** The next level, when it raises some and this one does not. */
  from: SettlementStage | null;
  /** The quickest first. */
  choices: DivisionChoice[];
};

/** Gather them, `null` for a settlement that is not the viewer's, and in a scenario where nobody raises any. */
export const divisionsOf = (meta: ProjectionMeta, settlement: number): SettlementDivisions | null => {
  const holdings = meta.settlements.find(({ id }) => id === settlement)?.holdings;
  if (!holdings || meta.unitTemplates.every(({ recruitment }) => recruitment === null)) {
    return null;
  }
  const { level, nextLevel, raising, recruits } = holdings;
  const stocks = stocksOf(meta, meta.viewer);
  const lockFor = (template: string): { lock?: Lock } => {
    const lock = lockOn(meta, { type: "unit", template });
    return lock ? { lock } : {};
  };
  return {
    raising: raising && {
      type: meta.unitTemplates[raising.kind]?.type ?? null,
      turnsLeft: raising.turnsLeft,
      turnsTotal: raising.turnsTotal,
      endsTurn: meta.turn + raising.turnsLeft - 1,
    },
    recruits: recruits === null ? null : { count: recruits, kept: level.recruitsAbove ?? 0 },
    from: recruits === null && nextLevel && nextLevel.recruitsAbove !== null ? nextLevel.stage : null,
    choices: meta.unitTemplates
      .flatMap(({ id, type, movement, sight, companies, climbs, upkeep, recruitment }) =>
        recruitment
          ? [
              {
                template: id,
                type,
                movement,
                sight,
                companies,
                climbs,
                upkeep,
                ...recruitment,
                missing: Math.max(recruitment.people - (recruits ?? 0), 0),
                lacking: lackingOf(recruitment.cost, stocks),
                ...lockFor(id),
              },
            ]
          : [],
      )
      .sort((one, other) => one.turns - other.turns),
  };
};
