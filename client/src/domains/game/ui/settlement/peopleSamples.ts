import { type PeopleMeta, type SettlementLevelMeta, SettlementStage } from "../../session/protocol";
import type { Inhabited } from "../../state/people";

/** People and levels for the stories, by the default scenario's figures. */

export const LEVELS = {
  foothold: {
    stage: SettlementStage.Foothold,
    people: 0,
    cost: {},
    turns: 1,
    housing: 1500,
    districts: { from: 1, to: 2, per: 500 },
    electricity: 1,
    recruitsAbove: null,
  },
  colony: {
    stage: SettlementStage.Colony,
    people: 1000,
    cost: { credits: 300, metals: 150 },
    turns: 4,
    housing: 3000,
    districts: { from: 4, to: 6, per: 1500 },
    electricity: 2,
    recruitsAbove: 1000,
  },
  town: {
    stage: SettlementStage.Town,
    people: 5000,
    cost: { credits: 800, metals: 400 },
    turns: 6,
    housing: 8000,
    districts: { from: 7, to: 10, per: 4000 },
    electricity: 4,
    recruitsAbove: 1000,
  },
  city: {
    stage: SettlementStage.City,
    people: 20000,
    cost: { credits: 2000, metals: 1000 },
    turns: 10,
    housing: 20000,
    districts: { from: 11, to: 18, per: 4000 },
    electricity: 8,
    recruitsAbove: 1000,
  },
} satisfies Record<string, SettlementLevelMeta>;

/** What `count` people eat, drink and pay, fed unless they are said to starve. */
export const people = (count: number, overrides: Partial<PeopleMeta> = {}): PeopleMeta => {
  const meals = { food: Math.ceil(count / 1000), water: Math.ceil(count / 2000) };
  const taxes = { credits: Math.floor(count / 400) };
  return {
    count,
    change: Math.round(count * 0.04),
    wants: [],
    starving: false,
    housing: { level: LEVELS.colony.housing, districts: 1500, buildings: 0 },
    meals,
    changes: overrides.starving ? taxes : { ...taxes, food: -meals.food, water: -meals.water },
    ...overrides,
  };
};

/** A colony on its way to a town. */
export const GROWING: Inhabited = {
  people: people(3796),
  level: LEVELS.colony,
  raise: { next: LEVELS.town, missing: 1204, lacking: [], works: null, grid: { from: 2, to: 0 } },
};
/** One with the people for it. */
export const READY: Inhabited = {
  people: people(5230, { housing: { level: 3000, districts: 2000, buildings: 2000 } }),
  level: LEVELS.colony,
  raise: { next: LEVELS.town, missing: 0, lacking: [], works: null, grid: { from: 2, to: 0 } },
};
export const RISING: Inhabited = {
  ...READY,
  raise: { next: LEVELS.town, missing: 0, lacking: [], works: { turnsLeft: 2, turnsTotal: 6, endsTurn: 41 } },
};
/** Not enough food comes in for more of them. */
export const HELD_BACK: Inhabited = { ...GROWING, people: people(3796, { change: 0, wants: ["food"] }) };
/** As many as it houses. */
export const FULL: Inhabited = { ...GROWING, people: people(4500, { change: 0, wants: ["housing"] }) };
export const STARVING: Inhabited = {
  ...GROWING,
  people: people(3796, { change: -190, wants: ["food"], starving: true }),
};
/** In the dark, where nobody more comes. */
export const DARK: Inhabited = { ...GROWING, people: people(3796, { change: 0, wants: ["electricity"] }) };
/** A city, with nothing left to be raised to. */
export const CITY: Inhabited = {
  people: people(24600, { housing: { level: 20000, districts: 3000, buildings: 5000 } }),
  level: LEVELS.city,
  raise: null,
};
