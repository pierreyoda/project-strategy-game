import type { IconName } from "../../../../shared/ui/icons";
import {
  BUILDING_TYPE_NAMES,
  type EntitySprite,
  UNIT_SPRITES,
  buildingDrawing,
  isUnitType,
  unitTypeName,
} from "../../../map/entities";
import { RESOURCES, formatChange, formatQuantity } from "../../resources";
import type {
  BuildingLevelMeta,
  EffectFigure,
  EffectMeta,
  ProjectionMeta,
  TechnologyMeta,
  Unlock,
} from "../../session/protocol";
import type { Lock } from "../../state/research";
import { type EffectLine, effectLines } from "../settlement/effectText";

/** What the tree is written from, besides the research itself. */
export type Templates = Pick<ProjectionMeta, "buildingTemplates" | "unitTemplates">;

/** A figure behind its icon: "5 → 8" of metals. */
export type GainFigure = { icon: IconName; text: string };

/** One thing a technology brings, in words and with its picture. */
export type Gain = {
  /** Names it among those of its technology. */
  key: string;
  /** In a few words, for a card: "Mine 2", "+5% taxes". */
  short: string;
  /** On a line of its own: "Mine", "Taxes". */
  name: string;
  /** What kind of thing it is: "Level 2", "New division". */
  note: string;
  /** Its picture, `null` for what has none: its icon stands for it. */
  sprite: EntitySprite | null;
  /** Whether it is of a division, whose art fills less of its frame than a building's. */
  division: boolean;
  icon: IconName;
  figures: GainFigure[];
};

/** "5 → 8", or "+5" of what there was none of; `null` when nothing changes. */
const changeText = (from: number, to: number): string | null =>
  from === to ? null : from === 0 ? formatChange(to) : `${formatQuantity(from)} → ${formatQuantity(to)}`;

/** What a level does better than the one below it, or at all when it is the first. */
const levelFigures = (level: BuildingLevelMeta, below: BuildingLevelMeta | undefined): GainFigure[] => {
  const figure = (icon: IconName, of: (level: BuildingLevelMeta) => number): GainFigure[] => {
    const text = changeText(below ? of(below) : 0, of(level));
    return text === null ? [] : [{ icon, text }];
  };
  const made = RESOURCES.flatMap((resource) => figure(resource, ({ production }) => production[resource] ?? 0));
  const others = [
    ...figure("population", ({ housing }) => housing),
    ...figure("supply", ({ outpost }) => outpost?.supply ?? 0),
    ...figure("visibility", ({ outpost }) => outpost?.sight ?? 0),
  ];
  // the room for what it makes goes without saying
  const kept = RESOURCES.flatMap((resource) => figure(resource, ({ stores }) => stores[resource] ?? 0));
  return made.length > 0 ? [...made, ...others] : [...others, ...kept];
};

const unlockGain = ({ buildingTemplates, unitTemplates }: Templates, unlock: Unlock): Gain => {
  if (unlock.type === "unit") {
    const template = unitTemplates.find(({ id }) => id === unlock.template);
    const type = template?.type ?? unlock.template;
    const name = unitTypeName(type);
    return {
      key: `unit ${unlock.template}`,
      short: name,
      name,
      note: "New division",
      sprite: isUnitType(type) ? UNIT_SPRITES[type] : null,
      division: true,
      icon: "division",
      figures: template
        ? [
            { icon: "attack", text: formatQuantity(template.attack) },
            { icon: "defense", text: formatQuantity(template.defence) },
            { icon: "movement", text: formatQuantity(template.movement) },
          ]
        : [],
    };
  }
  const template = buildingTemplates.find(({ id }) => id === unlock.template);
  const levels = template?.levels ?? [];
  const level = levels.at(unlock.level - 1);
  const type = template?.type ?? unlock.template;
  const name = BUILDING_TYPE_NAMES[type] ?? type;
  return {
    key: `building ${unlock.template} ${unlock.level}`,
    short: unlock.level === 1 ? name : `${name} ${unlock.level}`,
    name,
    note: unlock.level === 1 ? "New building" : `Level ${unlock.level}`,
    sprite: (level && buildingDrawing(level.sprite, unlock.level)?.sprite) ?? null,
    division: false,
    icon: "settlement",
    figures: level ? levelFigures(level, unlock.level > 1 ? levels[unlock.level - 2] : undefined) : [],
  };
};

const EFFECT_ICONS: Partial<Record<EffectFigure, IconName>> = {
  cost: "credits",
  turns: "turn",
  taxes: "credits",
  growth: "population",
  leaving: "population",
  housing: "population",
  electricity: "electricity",
  supply: "supply",
  sight: "visibility",
};

/** What stands for an effect: the resource it is of, when it is of one, or else the figure it moves. */
const effectIcon = ({ figure, of }: EffectLine): IconName => {
  const [only, ...others] = of;
  if (only === "districts") {
    return "district";
  }
  const resource = others.length === 0 && RESOURCES.find((resource) => resource === only);
  return resource || (EFFECT_ICONS[figure] ?? "upgrade");
};

const effectGains = (effects: readonly EffectMeta[]): Gain[] =>
  effectLines(effects).map((line) => {
    const { change, what } = line;
    const about = what.replace(/^(of|for) /, "");
    const icon = effectIcon(line);
    return {
      key: `effect ${change} ${what}`,
      short: `${change} ${what}`,
      name: about.charAt(0).toUpperCase() + about.slice(1),
      note: "For the whole nation",
      sprite: null,
      division: false,
      icon,
      figures: [{ icon, text: change }],
    };
  });

/** Everything a technology brings: what it unlocks first, then what it makes better. */
export const gainsOf = (templates: Templates, { unlocks, effects }: TechnologyMeta): Gain[] => [
  ...unlocks.map((unlock) => unlockGain(templates, unlock)),
  ...effectGains(effects),
];

/** "1 turn", "12 turns", and a dash for what no points are made for. */
export const turnsText = (turns: number | null): string =>
  turns === null ? "—" : turns === 1 ? "1 turn" : `${formatQuantity(turns)} turns`;

/** How far a technology is: "28 / 50". */
export const pointsText = (done: number, cost: number): string => `${formatQuantity(done)} / ${formatQuantity(cost)}`;

/** What has to be learned first: "Needs Drilling". */
export const lockText = ({ name }: Lock): string => `Needs ${name}`;

/** What a tier's technologies cost: "50 points", or "10 to 15 points" when they differ. */
export const costText = (technologies: readonly TechnologyMeta[]): string => {
  const costs = technologies.map(({ cost }) => cost);
  const [least, most] = [Math.min(...costs), Math.max(...costs)];
  return `${least === most ? "" : `${formatQuantity(least)} to `}${formatQuantity(most)} points`;
};
