import { SettlementStage } from "../../../map/entities";
import type { DivisionChoice, SettlementDivisions } from "../../state/divisions";

/** Divisions for the stories, by the default scenario's figures. */

const TERMS = [
  {
    type: "infantry_division",
    companies: 4,
    movement: 2,
    sight: 2,
    credits: [1, 150],
    metals: 60,
    people: 1000,
    turns: 5,
  },
  {
    type: "motorized_division",
    companies: 3,
    movement: 4,
    sight: 3,
    credits: [2, 250],
    metals: 150,
    people: 800,
    turns: 6,
  },
  {
    type: "light_tank_division",
    companies: 3,
    movement: 3,
    sight: 2,
    credits: [3, 350],
    metals: 250,
    people: 600,
    turns: 7,
  },
];

/** What each asks of a settlement that can spare `count` people. */
const choices = (count: number): DivisionChoice[] =>
  TERMS.map(({ type, credits: [upkeep, price], metals, people, ...figures }) => ({
    ...figures,
    template: type,
    type,
    upkeep: { credits: upkeep },
    cost: { credits: price, metals },
    people,
    missing: Math.max(people - count, 0),
  }));

/** A colony of 3,796 people. */
export const ABLE: SettlementDivisions = {
  raising: null,
  recruits: { count: 2796, kept: 1000 },
  from: null,
  choices: choices(2796),
};
/** One too small for some of them. */
export const FEW: SettlementDivisions = { ...ABLE, recruits: { count: 640, kept: 1000 }, choices: choices(640) };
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
