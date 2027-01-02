import type { IconName } from "../../../../shared/ui/icons";
import {
  BUILDING_TYPE_NAMES,
  type EntitySprite,
  UNIT_SPRITES,
  buildingDrawing,
  isUnitType,
  unitTypeName,
} from "../../../map/entities";
import { RESOURCES, RESOURCE_NAMES, formatChange, formatQuantity, isStored } from "../../resources";
import type {
  BuildingLevelMeta,
  EffectFigure,
  EffectMeta,
  ProjectionMeta,
  TechnologyMeta,
  Unlock,
} from "../../session/protocol";
import { type Lock, type ResearchView, isLearned, projectOf } from "../../state/research";
import { type EffectLine, effectLines } from "../settlement/effectText";

/** What the tree is written from, besides the research itself. */
export type Templates = Pick<ProjectionMeta, "buildingTemplates" | "unitTemplates">;

/** A figure behind its icon, and what it is of: "5 → 8", of "Metals a turn". */
export type GainFigure = { icon: IconName; name: string; text: string };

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
  /** A division's art fills less of its frame than a building's, and a bonus has none. */
  kind: "building" | "division" | "bonus";
  icon: IconName;
  figures: GainFigure[];
};

/** "5 → 8", or "+5" of what there was none of; `null` when nothing changes. */
const changeText = (from: number, to: number): string | null =>
  from === to ? null : from === 0 ? formatChange(to) : `${formatQuantity(from)} → ${formatQuantity(to)}`;

/** What a level does better than the one below it, or at all when it is the first. */
const levelFigures = (level: BuildingLevelMeta, below: BuildingLevelMeta | undefined): GainFigure[] => {
  const figure = (icon: IconName, name: string, of: (level: BuildingLevelMeta) => number): GainFigure[] => {
    const text = changeText(below ? of(below) : 0, of(level));
    return text === null ? [] : [{ icon, name, text }];
  };
  const made = RESOURCES.flatMap((resource) =>
    figure(
      resource,
      isStored(resource) ? `${RESOURCE_NAMES[resource]} a turn` : RESOURCE_NAMES[resource],
      ({ production }) => production[resource] ?? 0,
    ),
  );
  const others = [
    ...figure("population", "Housing", ({ housing }) => housing),
    ...figure("supply", "Supply reach", ({ outpost }) => outpost?.supply ?? 0),
    ...figure("visibility", "Sight", ({ outpost }) => outpost?.sight ?? 0),
  ];
  // the room for what it makes goes without saying
  const kept = RESOURCES.flatMap((resource) =>
    figure(resource, `${RESOURCE_NAMES[resource]} stored`, ({ stores }) => stores[resource] ?? 0),
  );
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
      kind: "division",
      icon: "division",
      figures: template
        ? [
            { icon: "attack", name: "Attack", text: formatQuantity(template.attack) },
            { icon: "defense", name: "Defense", text: formatQuantity(template.defence) },
            { icon: "movement", name: "Movement", text: formatQuantity(template.movement) },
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
    kind: "building",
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
    const name = about.charAt(0).toUpperCase() + about.slice(1);
    const icon = effectIcon(line);
    return {
      key: `effect ${change} ${what}`,
      short: `${change} ${what}`,
      name,
      note: "For the whole nation",
      sprite: null,
      kind: "bonus",
      icon,
      figures: [{ icon, name, text: change }],
    };
  });

/** Everything a technology brings: what it unlocks first, then what it makes better. */
export const gainsOf = (templates: Templates, { unlocks, effects }: TechnologyMeta): Gain[] => [
  ...unlocks.map((unlock) => unlockGain(templates, unlock)),
  ...effectGains(effects),
];

/** A line of what something brings: "Workshop" and "Level 2", or "Credits a turn" and its figure. */
export type GainLine = { name: string; note: string | null; figures: readonly GainFigure[] };

/** What something a technology brings is, then each of its figures: all of a division's share a line. */
export const gainLines = ({ kind, name, note, figures }: Gain): GainLine[] => {
  if (kind === "bonus") {
    return [{ name: `${name}, ${note.toLowerCase()}`, note: null, figures }];
  }
  const lines = kind === "division" && figures.length > 0 ? [figures] : figures.map((figure) => [figure]);
  return [
    { name, note, figures: [] },
    ...lines.map((figures) => ({
      name: figures.map(({ name }, index) => (index === 0 ? name : name.toLowerCase())).join(" · "),
      note: null,
      figures,
    })),
  ];
};

/** What is researched next: "Motorization, 8 turns". */
export const nextText = (research: ResearchView): string => {
  const project = projectOf(research);
  if (project === null) {
    return isLearned(research) ? "Nothing left to learn" : "Nothing";
  }
  // without any points, there is no telling when
  return project.turns === null ? project.name : `${project.name}, ${turnsText(project.turns)}`;
};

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
