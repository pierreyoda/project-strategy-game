import type { AlertPlaceView, AlertRowView, AlertView } from "../../state/alerts";

/** Alerts for the stories: the default script's, and made-up ones to fill the row. */

const people = (settlement: number, name: string): AlertPlaceView => ({
  type: "settlement",
  settlement,
  page: "people",
  name,
});
const ELECTRICITY: AlertPlaceView = { type: "panel", panel: "electricity" };
const PLANT_COMING: AlertRowView = {
  name: "Oil-fired plant",
  at: { col: 22, row: 15 },
  note: "in 2 turns",
  figure: { type: "change", change: 5 },
};

export const LOW: AlertView = {
  id: "alerts/default/alerts/electricity",
  level: "warning",
  icon: "electricity",
  title: "Electricity is low",
  figure: "1 to spare",
  text: "9 made each turn, 8 drawn. Another building may leave some without.",
  rows: [PLANT_COMING],
  places: [ELECTRICITY],
};

export const NONE_LEFT: AlertView = {
  ...LOW,
  level: "critical",
  icon: "unpowered",
  title: "No more electricity",
  figure: "1 short",
  text: "There is not enough for everything. The turn can't end until enough is switched off.",
  rows: [
    { name: "Water pump", at: { col: 24, row: 18 }, note: "goes without", figure: { type: "change", change: -2 } },
    PLANT_COMING,
  ],
};

const full = (name: string, count: number): AlertRowView => ({
  name,
  at: null,
  note: null,
  figure: { type: "amount", value: count, of: count },
});

export const FULL: AlertView = {
  id: "alerts/default/alerts/population_full",
  level: "warning",
  icon: "population",
  title: "Population full",
  figure: "2 settlements",
  text: "Nobody more can move in: every home is taken.",
  rows: [full("Landfall", 5000), full("Northgate", 2500)],
  places: [people(1, "Landfall"), people(2, "Northgate")],
};

/** More settlements than a card lists. */
export const FULL_EVERYWHERE: AlertView = {
  ...FULL,
  figure: "9 settlements",
  rows: Array.from({ length: 9 }, (_, index) => full(`Settlement ${index + 1}`, 1500)),
  places: Array.from({ length: 9 }, (_, index) => people(index + 1, `Settlement ${index + 1}`)),
};

const madeUp = (level: AlertView["level"], icon: string, title: string, places = 0): AlertView => ({
  id: title,
  level,
  icon,
  title,
  figure: null,
  text: null,
  rows: [],
  places: Array.from({ length: places }, (_, index) => people(index, `Settlement ${index + 1}`)),
});

/** Nine at once, to test the room. */
export const MANY: readonly AlertView[] = [
  NONE_LEFT,
  madeUp("critical", "food", "Famine", 2),
  FULL,
  madeUp("warning", "water", "Water is running out"),
  madeUp("warning", "credits", "Spending more than it earns"),
  madeUp("warning", "deposits", "A deposit is nearly dry", 3),
  madeUp("warning", "district", "Free districts", 4),
  madeUp("notice", "movement", "Units without orders", 5),
  madeUp("notice", "upgrade", "A settlement can be raised"),
];

export const ATTACKED: AlertView = {
  id: "alerts/default/alerts/attacked",
  level: "critical",
  icon: "attack",
  title: "Divisions attacked",
  figure: "2",
  text: null,
  rows: [
    {
      name: "Motorized division",
      at: { col: 24, row: 18 },
      note: "1 company lost, 1 suppressed, fell back",
      figure: null,
    },
    { name: "Light tank division", at: { col: 25, row: 18 }, note: "1 suppressed, held", figure: null },
  ],
  places: [
    { type: "unit", unit: 4, tile: 1104, name: "Motorized division" },
    { type: "unit", unit: 7, tile: 1105, name: "Light tank division" },
  ],
};
