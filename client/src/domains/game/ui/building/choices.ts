import { DISTRICT_SPRITE, type EntitySprite, buildingDrawing } from "../../../map/entities";
import type { OutpostLevelMeta, ResourceAmounts } from "../../session/protocol";
import type { GridEffect } from "../../state/grid";
import type { Lock } from "../../state/research";
import type { Shortfall } from "../../state/stocks";
import { type SlotFigures, type SlotOption, buildingName } from "../../state/tileDetails";

/** Something a tile can take, building or district alike, as the panels offer it. */
export type Choice = {
  /** What it is ordered by: a template, or the district. */
  order: { template: string } | "district";
  name: string;
  sprite: EntitySprite | null;
  cost: ResourceAmounts;
  /** What the nation's stocks lack to pay for it, left out when they can. */
  lacking?: readonly Shortfall[];
  /** What has to be learned first, left out when nothing has. */
  lock?: Lock;
  turns: number;
  favoured?: string;
  output?: ResourceAmounts;
  upkeep?: ResourceAmounts;
  /** The people it houses. */
  housing?: number;
  grid?: GridEffect;
  /** What the nation has more room for with it. */
  stores?: ResourceAmounts;
  /** What an outpost does. */
  outpost?: OutpostLevelMeta;
  /** Why it cannot be ordered here, `undefined` when it can. */
  refusal?: string;
};

const ofOption = (option: SlotOption): Choice => ({
  order: { template: option.template },
  name: buildingName(option.type),
  sprite: buildingDrawing(option.sprite, 1)?.sprite ?? null,
  cost: option.cost ?? {},
  lacking: option.lacking,
  lock: option.lock,
  turns: option.turns ?? 0,
  favoured: option.favoured,
  output: option.output,
  upkeep: option.upkeep,
  housing: option.housing,
  grid: option.grid,
  stores: option.stores,
  outpost: option.outpost,
  refusal: option.refusal,
});

/**
 * Everything the tile can take, what suits it best first: the extractor of its deposit, then what a
 * settlement makes of it, and outposts last, after what goes with one next to it.
 */
export const choicesOf = ({ options = [], district, outposts = [] }: SlotFigures): Choice[] => [
  ...options.filter(({ favoured }) => favoured !== undefined).map(ofOption),
  ...options.filter(({ favoured }) => favoured === undefined).map(ofOption),
  ...(district
    ? [
        {
          order: "district" as const,
          name: "District",
          sprite: DISTRICT_SPRITE,
          cost: district.cost,
          lacking: district.lacking,
          turns: district.turns,
          housing: district.housing,
        },
      ]
    : []),
  ...outposts.map(ofOption),
];

export const choiceKey = ({ order }: Choice): string => (order === "district" ? "district" : order.template);
