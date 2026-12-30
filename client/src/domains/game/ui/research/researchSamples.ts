import type { ResourceAmounts, TechnologyMeta, Unlock } from "../../session/protocol";
import type { ResearchView } from "../../state/research";
import { researchOfNone } from "../../state/testWorld";
import type { Templates } from "./technologyText";

/** The default scenario's tree, for the stories and the tests of how it is drawn. */

type Figures = {
  production?: ResourceAmounts;
  housing?: number;
  stores?: ResourceAmounts;
  supply?: number;
};
type BuildingTemplate = Templates["buildingTemplates"][number];

/** A building drawn as `art` at each level, which comes to `figures` there. */
const building = (id: string, figures: Figures[], art = id): BuildingTemplate => ({
  id,
  type: id,
  deposit: null,
  beside: null,
  levels: figures.map(({ production = {}, housing = 0, stores = {}, supply }, index) => ({
    sprite: `${art}_${index + 1}`,
    cost: {},
    turns: 1,
    maintenance: {},
    production,
    housing,
    stores,
    outpost: supply === undefined ? null : { supply, sight: 2, opensLand: false, stopsRivals: false, shelters: 0 },
  })),
});
const makes = (resource: keyof ResourceAmounts, ...amounts: number[]): Figures[] =>
  amounts.map((amount) => ({ production: { [resource]: amount } }));

const unit = (id: string, attack: number, defence: number, movement: number): Templates["unitTemplates"][number] => ({
  id,
  type: id,
  movement,
  sight: 2,
  companies: 5,
  attack,
  defence,
  armored: false,
  climbs: false,
  upkeep: {},
  recruitment: null,
});

export const templates: Templates = {
  buildingTemplates: [
    building("mine", makes("metals", 5, 8, 12)),
    building("water_pump", makes("water", 4, 7, 10)),
    building("solar_plant", makes("electricity", 3, 5, 8)),
    building("oil_well", makes("oil", 4, 7, 10)),
    building("oil_plant", makes("electricity", 5, 9, 14)),
    building("uranium_mine", makes("uranium", 1, 2, 3)),
    building("fission_reactor", makes("electricity", 14, 24, 36)),
    building("workshop", makes("credits", 12, 22, 34)),
    building("recycling_plant", makes("metals", 3, 5, 8)),
    building("farm", makes("food", 6, 11, 17)),
    building("habitat", [{ housing: 2000 }, { housing: 5000 }, { housing: 10_000 }]),
    building("research_lab", makes("research", 5, 10, 16), "workshop"),
    building("logistics_node", [{ supply: 5 }, { supply: 8 }, { supply: 10 }]),
    building("oil_silo", [{ stores: { oil: 150 } }, { stores: { oil: 300 } }, { stores: { oil: 500 } }]),
    building("small_arms_factory", makes("small_arms", 300, 525, 750)),
    building("vehicle_factory", makes("vehicles", 1, 2, 3)),
  ],
  unitTemplates: [
    unit("mountaineer_division", 3, 2, 2),
    unit("motorized_division", 4, 3, 4),
    unit("light_tank_division", 5, 3, 3),
    unit("heavy_tank_division", 6, 4, 2),
  ],
};

const COSTS = [15, 50, 130, 280, 480];
type Brought = Unlock | TechnologyMeta["effects"][number];

const level = (template: string, level: number): Unlock => ({ type: "building", template, level });
const division = (template: string): Unlock => ({ type: "unit", template: `${template}_division` });
const bonus = (
  figure: TechnologyMeta["effects"][number]["figure"],
  of: TechnologyMeta["effects"][number]["of"],
  percent: number,
  units = 0,
) => ({ figure, of, percent, units });

const technology = (tier: number, name: string, needs: string[], ...brought: Brought[]): TechnologyMeta => ({
  id: idOf(name),
  name,
  tier,
  needs: needs.map(idOf),
  cost: name === "Scientific method" ? 10 : COSTS[tier - 1],
  unlocks: brought.filter((one): one is Unlock => "type" in one),
  effects: brought.filter((one): one is TechnologyMeta["effects"][number] => "figure" in one),
});
const idOf = (name: string): string => name.toLowerCase().replaceAll(/[ -]/g, "_");

export const technologies: TechnologyMeta[] = [
  technology(1, "Scientific method", [], level("research_lab", 1)),
  technology(1, "Mechanized mining", [], level("mine", 2)),
  technology(1, "Irrigation", [], level("farm", 2), level("water_pump", 2)),
  technology(1, "Census", [], bonus("taxes", null, 5)),
  technology(1, "Mountain drill", [], division("mountaineer")),
  technology(2, "Assembly lines", ["Mechanized mining"], level("workshop", 2), level("recycling_plant", 2)),
  technology(2, "Motorization", ["Mechanized mining"], division("motorized")),
  technology(
    2,
    "Power grid",
    ["Mechanized mining", "Scientific method"],
    level("solar_plant", 2),
    level("oil_plant", 2),
  ),
  technology(2, "Supply corps", ["Mountain drill"], level("logistics_node", 2), level("oil_silo", 2)),
  technology(2, "Urban planning", ["Irrigation", "Census"], level("habitat", 2), bonus("cost", "districts", -10)),
  technology(3, "Peer review", ["Scientific method", "Census"], level("research_lab", 2)),
  technology(3, "Deep drilling", ["Assembly lines"], level("oil_well", 2), level("uranium_mine", 2)),
  technology(3, "Standard arms", ["Assembly lines", "Mountain drill"], level("small_arms_factory", 2)),
  technology(3, "Armor", ["Motorization", "Assembly lines"], division("light_tank"), level("vehicle_factory", 2)),
  technology(3, "Central bank", ["Census", "Assembly lines"], bonus("production", "credits", 10)),
  technology(3, "Preventive medicine", ["Urban planning", "Scientific method"], bonus("growth", null, 0, 1)),
  technology(
    4,
    "Automation",
    ["Peer review", "Assembly lines", "Power grid"],
    level("mine", 3),
    level("workshop", 3),
    level("recycling_plant", 3),
  ),
  technology(4, "Reactor design", ["Power grid", "Peer review", "Deep drilling"], level("fission_reactor", 2)),
  technology(4, "Heavy armor", ["Armor", "Deep drilling"], division("heavy_tank")),
  technology(4, "Supply doctrine", ["Supply corps", "Motorization"], level("logistics_node", 3), level("oil_silo", 3)),
  technology(4, "Precision farming", ["Preventive medicine", "Power grid"], level("farm", 3), level("water_pump", 3)),
  technology(4, "High-rises", ["Preventive medicine", "Urban planning"], level("habitat", 3)),
  technology(4, "Optics", ["Standard arms"], bonus("sight", null, 0, 1)),
  technology(5, "Computing", ["Peer review", "Central bank", "Automation"], level("research_lab", 3)),
  technology(5, "Smart grid", ["Reactor design", "Automation"], level("solar_plant", 3), level("oil_plant", 3)),
  technology(5, "Breeder reactors", ["Reactor design"], level("fission_reactor", 3), level("uranium_mine", 3)),
  technology(5, "Enhanced recovery", ["Automation", "Deep drilling"], level("oil_well", 3)),
  technology(
    5,
    "Total mobilization",
    ["Heavy armor", "Standard arms", "Supply doctrine"],
    level("small_arms_factory", 3),
    level("vehicle_factory", 3),
  ),
];

/** The first turn: nothing known, nothing queued. */
export const atStart: ResearchView = { technologies, own: researchOfNone({ points: 0.8 }) };

/** Some of it known, one under way, one put aside with points in it, and more to come. */
export const midway: ResearchView = {
  technologies,
  own: researchOfNone({
    points: 10,
    known: ["scientific_method", "irrigation", "mechanized_mining", "census", "assembly_lines"],
    progress: { power_grid: 28, deep_drilling: 45.5 },
    queue: ["power_grid", "urban_planning", "peer_review", "automation"],
  }),
};

/** The same with nothing queued, and the points of the last turn lost. */
export const idle: ResearchView = { technologies, own: { ...midway.own, queue: [], lost: 10 } };

/** Nothing left to learn. */
export const learned: ResearchView = {
  technologies,
  own: researchOfNone({ points: 34.5, known: technologies.map(({ id }) => id), lost: 34.5 }),
};
