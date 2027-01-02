import { describe, expect, it } from "vitest";

import type { AlertPlaceView, OpenPlaces } from "../../state/alerts";
import { clickText, figureText, iconOf } from "./alertText";

describe("the words of an alert that are the interface's", () => {
  const closed: OpenPlaces = { panels: [], settlement: null, page: "districts", unit: null, tile: null };
  const grid: AlertPlaceView = { type: "panel", panel: "electricity" };
  const at = (name: string, page: "people" | "balance" = "people"): AlertPlaceView => ({
    type: "settlement",
    settlement: name.length,
    page,
    name,
  });

  it("say where clicks go", () => {
    expect(clickText([], closed)).toBeNull();
    expect(clickText([grid], closed)).toBe("Click for the electricity panel");
    expect(clickText([grid], { ...closed, panels: ["electricity"] })).toBe("Click to close the electricity panel");
    expect(clickText([{ type: "panel", panel: "research" }], closed)).toBe("Click for the research screen");
    expect(clickText([at("Landfall")], closed)).toBe("Click for Landfall's people");
    expect(clickText([at("Landfall"), at("Northgate")], closed)).toBe(
      "Click for Landfall's people, again for Northgate's",
    );
    expect(clickText([at("Landfall"), at("Northgate", "balance")], closed)).toBe(
      "Click for Landfall's people, again for Northgate's balance",
    );
    expect(clickText([at("Landfall"), grid], closed)).toBe(
      "Click for Landfall's people, again for the electricity panel",
    );
    expect(clickText([at("Landfall"), at("Northgate"), at("Highmoor")], closed)).toBe(
      "Click for Landfall's people, again for the 2 others",
    );
  });

  it("name the divisions clicks go to, twins apart", () => {
    const division = (unit: number, name: string): AlertPlaceView => ({ type: "unit", unit, tile: unit, name });
    const infantry = division(1, "Infantry division");
    expect(clickText([infantry], closed)).toBe("Click for the infantry division");
    expect(clickText([infantry, division(2, "Light tank division")], closed)).toBe(
      "Click for the infantry division, again for the light tank division",
    );
    expect(clickText([infantry, division(3, "Infantry division")], closed)).toBe(
      "Click for the infantry division, again for the other",
    );
  });

  it("name the places clicks go to, as far as they have a name", () => {
    const place = (tile: number, name: string | null): AlertPlaceView => ({ type: "tile", tile, name });
    expect(clickText([place(1, "Landfall"), place(2, "Northgate")], closed)).toBe(
      "Click for Landfall, again for Northgate",
    );
    expect(clickText([place(1, null)], closed)).toBe("Click for the place");
  });

  it("write figures as the rest of the interface does", () => {
    expect(figureText({ type: "amount", value: 5000, of: 5000 })).toBe("5,000 of 5,000");
    expect(figureText({ type: "amount", value: 1200, of: null })).toBe("1,200");
    expect(figureText({ type: "change", change: 5 })).toBe("+5");
    expect(figureText({ type: "change", change: -2 })).toBe("−2");
  });

  it("fall back on a warning sign for an icon there is not", () => {
    expect(iconOf("unpowered")).toBe("unpowered");
    expect(iconOf("unheard of")).toBe("warning");
    expect(iconOf("toString"), "no name of an object's own").toBe("warning");
  });
});
