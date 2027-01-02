import type { AttackForecast } from "../../session/protocol";
import type { AttackView } from "../../state/combat";
import { TIERS } from "../../state/testWorld";
import type { UnitView } from "../../state/worldState";

/** Attacks for the stories, by the default scenario's figures. */

const unit = (id: number, owner: number, type: string, overrides: Partial<UnitView>): UnitView => ({
  id,
  owner,
  type,
  tile: id,
  strength: { companies: 5, suppressed: 0, lost: 0 },
  movement: 4,
  movementLeft: 2,
  sight: 2,
  attack: 4,
  defence: 3,
  hasAttacked: false,
  dugIn: false,
  upkeep: {},
  turnsUnsupplied: 0,
  tier: null,
  experience: 0,
  ...overrides,
});
const MOTORIZED = unit(0, 0, "motorized_division", {});
const infantry = (suppressed: number, lost: number, dugIn = false) =>
  unit(1, 1, "infantry_division", {
    strength: { companies: 8, suppressed, lost },
    movement: 2,
    attack: 2,
    defence: 2,
    dugIn,
  });
const chances = (...percents: [companies: number, percent: number][]) =>
  percents.map(([companies, percent]) => ({ companies, percent }));

const IN_FOREST_FORECAST: AttackForecast = {
  odds: 1,
  factors: [
    { factor: "strength", shift: 2 },
    { factor: "forest", shift: -1 },
  ],
  attack: 20,
  defence: 10,
  attackerLoses: chances([0, 6], [1, 88], [2, 6]),
  defenderLoses: chances([0, 6], [1, 88], [2, 6]),
  destroyed: 0,
  fallsBack: 66,
  overruns: 0,
  worn: 3,
  cornered: false,
};

/** Infantry in a forest that was attacked already. */
export const IN_FOREST: AttackView = {
  attacker: MOTORIZED,
  target: infantry(2, 1),
  truce: null,
  forecast: IN_FOREST_FORECAST,
  refusal: null,
};
/** Fresh, dug in on a fort. */
export const ON_FORT: AttackView = {
  attacker: MOTORIZED,
  target: infantry(0, 0, true),
  truce: null,
  forecast: {
    ...IN_FOREST_FORECAST,
    odds: -2,
    factors: [
      { factor: "strength", shift: 1 },
      { factor: "fort", shift: -2 },
      { factor: "dug_in", shift: -1 },
    ],
    defence: 16,
    attackerLoses: chances([1, 6], [2, 24], [3, 70]),
    defenderLoses: chances([0, 94], [1, 6]),
    fallsBack: 0,
    worn: 0,
  },
  refusal: null,
};
/** Veterans against hardened infantry. */
export const SEASONED: AttackView = {
  attacker: { ...MOTORIZED, tier: TIERS[2], experience: 97 },
  target: { ...infantry(0, 0), tier: TIERS[1] },
  truce: null,
  forecast: {
    ...IN_FOREST_FORECAST,
    odds: 3,
    factors: [
      { factor: "strength", shift: 1 },
      { factor: "experience", shift: 2 },
    ],
    defence: 16,
    worn: 0,
  },
  refusal: null,
};
/** What is left of one, with nowhere to go. */
export const CORNERED: AttackView = {
  attacker: MOTORIZED,
  target: infantry(1, 5),
  truce: null,
  forecast: {
    ...IN_FOREST_FORECAST,
    odds: 5,
    factors: [
      { factor: "strength", shift: 4 },
      { factor: "armor", shift: 2 },
      { factor: "hills", shift: -1 },
    ],
    defence: 4,
    attackerLoses: chances([0, 100]),
    defenderLoses: chances([2, 70], [3, 30]),
    destroyed: 30,
    fallsBack: 69,
    overruns: 9,
    cornered: true,
  },
  refusal: null,
};
export const DONE: AttackView = {
  attacker: { ...MOTORIZED, hasAttacked: true, movementLeft: 0 },
  target: infantry(2, 1),
  truce: null,
  forecast: null,
  refusal: "the unit has attacked already this turn",
};
