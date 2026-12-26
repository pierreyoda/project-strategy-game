import { describe, expect, it } from "vitest";

import type { AlertMeta, AlertPlace, SettlementMeta } from "../session/protocol";
import {
  type AlertPlaceView,
  NOTHING_PUT_AWAY,
  type OpenPlaces,
  type PutAway,
  alertsOf,
  placesAhead,
  stillPutAway,
  withPutAway,
} from "./alerts";
import { PLANT, RIVAL, type TestTile, VIEWER, holdingsOf, worldOf } from "./testWorld";

const alert = (id: string, overrides: Partial<AlertMeta> = {}): AlertMeta => ({
  id,
  level: "warning",
  icon: "warning",
  title: id,
  figure: null,
  text: null,
  rows: [],
  opens: [],
  ...overrides,
});

const GRID: AlertPlace = { type: "panel", panel: "electricity" };
const people = (settlement: number): AlertPlace => ({ type: "settlement", settlement, page: "people" });

const LANDFALL = 0;
const NORTHGATE = 2;
const ABROAD = 3;
/** Two settlements of the viewer's, the second with a plant next to it, and a rival's. */
const TILES: TestTile[] = [
  { owner: VIEWER, settlement: true },
  { owner: VIEWER, building: [PLANT, 1, 0, 0, 0] },
  { owner: VIEWER, settlement: true },
  { owner: RIVAL, settlement: true },
];
const SETTLEMENTS: SettlementMeta[] = [
  { id: LANDFALL, name: "Landfall", holdings: holdingsOf() },
  { id: NORTHGATE, name: "Northgate", holdings: holdingsOf() },
  { id: ABROAD, name: "Abroad", holdings: null },
];
const shown = (alerts: AlertMeta[], putAway: PutAway = NOTHING_PUT_AWAY) =>
  alertsOf(worldOf(TILES.length, { settlements: SETTLEMENTS, alerts }, TILES), putAway);

describe("what the player is shown of the alerts", () => {
  it("puts the most pressing first, and otherwise keeps the order they were raised in", () => {
    const raised = [
      alert("idle", { level: "notice" }),
      alert("full"),
      alert("short", { level: "critical" }),
      alert("low"),
    ];
    expect(shown(raised).map(({ id }) => id)).toStrictEqual(["short", "full", "low", "idle"]);
  });

  it("names what its lines and its places are about", () => {
    const [view] = shown([
      alert("a", {
        rows: [
          { subject: { type: "settlement", settlement: NORTHGATE }, note: null, figure: null },
          { subject: { type: "building", building: 0 }, note: "in 2 turns", figure: { type: "change", change: 5 } },
          { subject: { type: "text", text: "Anything" }, note: null, figure: { type: "amount", value: 3, of: null } },
        ],
        opens: [GRID, people(LANDFALL)],
      }),
    ]);
    expect(view.rows).toStrictEqual([
      { name: "Northgate", at: null, note: null, figure: null },
      { name: "plant", at: { col: 1, row: 0 }, note: "in 2 turns", figure: { type: "change", change: 5 } },
      { name: "Anything", at: null, note: null, figure: { type: "amount", value: 3, of: null } },
    ]);
    expect(view.places).toStrictEqual([GRID, { ...people(LANDFALL), name: "Landfall" }]);
  });

  it("leaves out what the viewer does not have, and keeps the rest", () => {
    const [view] = shown([
      alert("a", {
        rows: [
          { subject: { type: "settlement", settlement: 99 }, note: null, figure: null },
          { subject: { type: "building", building: 99 }, note: null, figure: null },
          { subject: { type: "text", text: "Kept" }, note: null, figure: null },
        ],
        opens: [people(99), people(ABROAD), people(NORTHGATE)],
      }),
    ]);
    expect(view.rows.map(({ name }) => name)).toStrictEqual(["Kept"]);
    expect(view.places).toStrictEqual([{ ...people(NORTHGATE), name: "Northgate" }]);
  });
});

describe("an alert put away", () => {
  const FULL = alert("full", { opens: [people(LANDFALL)] });
  const away = withPutAway(NOTHING_PUT_AWAY, [FULL], "full");
  const isAway = (...then: AlertMeta[][]) => then.reduce(stillPutAway, away).has("full");

  it("is not shown, for as long as nothing about it is new", () => {
    expect(shown([FULL, alert("low")], away).map(({ id }) => id)).toStrictEqual(["low"]);
    expect(isAway([FULL], [{ ...FULL, figure: "another", text: "in other words" }])).toBe(true);
    expect(isAway([{ ...FULL, level: "notice" }]), "less pressing").toBe(true);
  });

  it("is back once it is more pressing", () => {
    expect(isAway([{ ...FULL, level: "critical" }])).toBe(false);
    expect(isAway([{ ...FULL, level: "notice" }], [FULL]), "than when it was last raised").toBe(false);
  });

  it("is back once it leads somewhere it did not", () => {
    expect(isAway([{ ...FULL, opens: [people(LANDFALL), people(NORTHGATE)] }])).toBe(false);
    expect(isAway([{ ...FULL, opens: [people(NORTHGATE)] }]), "as many places, but another").toBe(false);
  });

  it("is back once it is over and raised again, in whole or for one of its places", () => {
    expect(isAway([], [FULL])).toBe(false);

    const both = { ...FULL, opens: [people(LANDFALL), people(NORTHGATE)] };
    const bothAway = withPutAway(NOTHING_PUT_AWAY, [both], "full");
    const oneLeft = stillPutAway(bothAway, [FULL]);
    expect(oneLeft.has("full")).toBe(true);
    expect(stillPutAway(oneLeft, [both]).has("full")).toBe(false);
  });

  it("cannot be one that is going wrong now, nor one that is not raised", () => {
    const short = alert("short", { level: "critical" });
    expect(withPutAway(NOTHING_PUT_AWAY, [short], "short").size).toBe(0);
    expect(withPutAway(NOTHING_PUT_AWAY, [short], "unheard of").size).toBe(0);
  });
});

describe("where a click on an alert goes", () => {
  const at = (settlement: number, name: string): AlertPlaceView => ({
    type: "settlement",
    settlement,
    page: "people",
    name,
  });
  const landfall = at(LANDFALL, "Landfall");
  const northgate = at(NORTHGATE, "Northgate");
  const grid: AlertPlaceView = { type: "panel", panel: "electricity" };
  const closed: OpenPlaces = { panels: [], settlement: null, page: "districts" };

  it("is the first place, then each of the others, then the first again", () => {
    const places = [landfall, northgate];
    expect(placesAhead(places, closed)).toStrictEqual([landfall, northgate]);
    expect(placesAhead(places, { ...closed, settlement: LANDFALL, page: "people" })).toStrictEqual([
      northgate,
      landfall,
    ]);
    expect(placesAhead(places, { ...closed, settlement: NORTHGATE, page: "people" })).toStrictEqual([
      landfall,
      northgate,
    ]);
  });

  it("is the first place when a settlement is open on another of its sides", () => {
    expect(placesAhead([landfall, northgate], { ...closed, settlement: LANDFALL })[0]).toBe(landfall);
  });

  it("is always the same with a single place, and nowhere without any", () => {
    expect(placesAhead([grid], closed)).toStrictEqual([grid]);
    expect(placesAhead([grid], { ...closed, panels: ["electricity"] })).toStrictEqual([grid]);
    expect(placesAhead([], closed)).toStrictEqual([]);
  });
});
