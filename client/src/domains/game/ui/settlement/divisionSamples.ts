import { SettlementStage } from "../../../map/entities";
import type { DivisionChoice, SettlementDivisions } from "../../state/divisions";
import { lackingOf, stocksOf } from "../../state/stocks";

/** Divisions for the stories, by the default scenario's figures. */

const TERMS = [
  {
    type: "recon_division",
    companies: 4,
    movement: 5,
    sight: 4,
    climbs: false,
    credits: [1, 120],
    equipment: { small_arms: 1200, vehicles: 8 },
    people: 400,
    turns: 4,
  },
  {
    type: "infantry_division",
    companies: 8,
    movement: 2,
    sight: 2,
    climbs: false,
    credits: [1, 120],
    equipment: { small_arms: 3000 },
    people: 1000,
    turns: 5,
  },
  {
    type: "motorized_division",
    companies: 5,
    movement: 4,
    sight: 3,
    climbs: false,
    credits: [2, 165],
    equipment: { small_arms: 2400, vehicles: 15 },
    people: 800,
    turns: 6,
  },
  {
    type: "mountaineer_division",
    companies: 6,
    movement: 2,
    sight: 3,
    climbs: true,
    credits: [2, 180],
    equipment: { small_arms: 2250 },
    people: 750,
    turns: 6,
  },
  {
    type: "light_tank_division",
    companies: 5,
    movement: 3,
    sight: 2,
    climbs: false,
    credits: [3, 200],
    equipment: { small_arms: 1800, vehicles: 30 },
    people: 600,
    turns: 7,
  },
  {
    type: "heavy_tank_division",
    companies: 5,
    movement: 2,
    sight: 2,
    climbs: false,
    credits: [4, 300],
    equipment: { small_arms: 1500, vehicles: 40 },
    people: 500,
    turns: 8,
  },
];

/** What each asks of a settlement that can spare `count` people, its nation having so much equipment. */
const choices = (count: number, smallArms = 6000, vehicles = 60): DivisionChoice[] => {
  const stocks = {
    ...stocksOf(null, 0),
    credits: { quantity: 1000, income: 16, depletion: 0, limit: null },
    small_arms: { quantity: smallArms, income: 300, depletion: 0, limit: 6000 },
    vehicles: { quantity: vehicles, income: 1, depletion: 0, limit: 60 },
  };
  return TERMS.map(({ type, credits: [upkeep, price], equipment, people, ...figures }) => {
    const cost = { credits: price, ...equipment };
    return {
      ...figures,
      template: type,
      type,
      upkeep: { credits: upkeep },
      cost,
      people,
      missing: Math.max(people - count, 0),
      lacking: lackingOf(cost, stocks),
    };
  });
};

/** A colony of 3,796 people. */
export const ABLE: SettlementDivisions = {
  raising: null,
  recruits: { count: 2796, kept: 1000 },
  from: null,
  choices: choices(2796),
};
/** One too small for some of them. */
export const FEW: SettlementDivisions = { ...ABLE, recruits: { count: 640, kept: 1000 }, choices: choices(640) };
/** One whose nation has only the small arms it starts with. */
export const UNARMED: SettlementDivisions = { ...ABLE, choices: choices(2796, 3000, 0) };
/** One short of everything at once. */
export const SHORT_OF_ALL: SettlementDivisions = { ...FEW, choices: choices(640, 900, 4) };
export const RAISING: SettlementDivisions = {
  raising: { type: "motorized_division", turnsLeft: 4, turnsTotal: 6, endsTurn: 45 },
  recruits: { count: 1996, kept: 1000 },
  from: null,
  choices: choices(1996),
};
/** A foothold's. */
export const NONE_YET: SettlementDivisions = {
  raising: null,
  recruits: null,
  from: SettlementStage.Colony,
  choices: choices(0),
};
