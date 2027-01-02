/**
 * What the map draws on top of its tiles: settlements for now, units and infrastructure later.
 *
 * Nothing here knows what a nation or a turn is. An entity arrives with its drawing and its color
 * already chosen, so the renderer stays a renderer: the rules deciding which stage a settlement is
 * at, and whose it is, live in the `game` domain.
 */

import type { OffsetCoords } from "./hexMap";

/** Entity sets in `raw-assets/entities/`, each one a bundle of PixiJS's `Assets` packed in a sprite sheet by AssetPack. */
export type EntitySet = "settlements" | "buildings" | "units";

/**
 * The drawing of an entity, as frame names in the sprite sheet of its entity set.
 *
 * The art is split in two: `base` holds everything painted in the shared palette of the tile sets,
 * `mark` the few surfaces that take the owner's color - banners, hull stripes, the dome's ring. The
 * mark is drawn white so that tinting it gives the color itself rather than a muddied blend, and it
 * is a separate frame rather than a recolored copy of the whole sprite: one set of art serves every
 * nation.
 */
export type EntitySprite = {
  entitySet: EntitySet;
  base: string;
  /** Left out by an entity that is not painted in anyone's colors. */
  mark?: string;
};

/** The frame every sprite is drawn in, in pixels: fitted to the hex it stands on, whose centre is its own. */
export const SPRITE_FRAME = { width: 1110, height: 1280 };

/** Where a sprite is drawn when it shares its tile, rather than fitted to the hex. */
export type EntityPlacement = {
  /** Its size, 1 for its own, about the centre of its frame. */
  scale: number;
  /** How far from the centre of the hex, in the frame's pixels. */
  x: number;
  y: number;
};

/**
 * The shape standing in for a sprite while hexes are too small on screen to read one.
 *
 * Zoomed out, a settlement has to answer "whose, and how big" in a few pixels; its silhouette cannot.
 * The token is drawn in the owner's color at a size that grows with the stage, which is exactly those
 * two questions and nothing else.
 */
export type EntityToken = {
  /** Side of the token, as a share of the distance from a hex's center to its corners. */
  side: number;
};

/**
 * An entity to draw, placed on a tile.
 *
 * Pure data, rebuilt from the world's state rather than mutated: there are few enough of these that
 * handing the renderer a new list costs less than tracking which ones moved.
 */
export type MapEntity = {
  id: number;
  /** Row-major tile index. */
  tile: number;
  sprite: EntitySprite;
  /** `null` for an entity with nothing to say zoomed out, which is drawn up close only. */
  token: EntityToken | null;
  /** Color of the sprite's mark and of the token, in the owner's colors. */
  tint: number;
  /** Left out by an entity that has its tile to itself. Moves its sprite, not its token nor its strength row. */
  placement?: EntityPlacement;
  /** Steps of strength to draw at the foot of a unit's counter. Left out by anything that is not a unit. */
  strength?: EntityStrength;
  /** How many chevrons to draw in the corner of a unit, for how seasoned it is: none when left out. */
  chevrons?: number;
  /** Whether the entity has nothing left to do this turn, which dims its sprite. */
  spent?: boolean;
  /** Whether it is still being built, which fades it as the panels' portraits are. */
  ghost?: boolean;
  /** Whether it stands without working, which greys it. */
  disabled?: boolean;
  /** Whether it is seen at work, and gives off the smoke, steam or flames its art has a place for. */
  emits?: boolean;
};

/**
 * A unit's strength, like `Strength` in the `core` crate: every company it has, whatever its state,
 * then those suppressed and those lost. The rest are active.
 */
export type EntityStrength = {
  companies: number;
  suppressed: number;
  lost: number;
};

/** What a company is doing, as a counter's strength row shows it. */
export type CompanyState = "active" | "suppressed" | "lost";

/** How far a settlement has grown, mirroring `SettlementStage` in the `core` crate. */
export const SettlementStage = {
  Foothold: 0,
  Colony: 1,
  Town: 2,
  City: 3,
} as const;
export type SettlementStage = (typeof SettlementStage)[keyof typeof SettlementStage];

export const SETTLEMENT_STAGE_NAMES: Record<SettlementStage, string> = {
  [SettlementStage.Foothold]: "Foothold",
  [SettlementStage.Colony]: "Colony",
  [SettlementStage.Town]: "Town",
  [SettlementStage.City]: "City",
};

const settlementSprite = (stage: string): EntitySprite => ({
  entitySet: "settlements",
  base: `settlement_${stage}.png`,
  mark: `settlement_${stage}_mark.png`,
});

export const SETTLEMENT_SPRITES: Record<SettlementStage, EntitySprite> = {
  [SettlementStage.Foothold]: settlementSprite("foothold"),
  [SettlementStage.Colony]: settlementSprite("colony"),
  [SettlementStage.Town]: settlementSprite("town"),
  [SettlementStage.City]: settlementSprite("city"),
};

/** Tracking the footprints the sprites themselves grow through, from a corner of the hex to most of it. */
export const SETTLEMENT_TOKENS: Record<SettlementStage, EntityToken> = {
  [SettlementStage.Foothold]: { side: 0.4 },
  [SettlementStage.Colony]: { side: 0.55 },
  [SettlementStage.Town]: { side: 0.7 },
  [SettlementStage.City]: { side: 0.85 },
};

/**
 * What the buildings the default scenario defines are called, by the type their template names them
 * with (see `BuildingView`). Templates are script-defined: a type missing here is shown as it is.
 */
export const BUILDING_TYPE_NAMES: Record<string, string> = {
  mine: "Mine",
  water_pump: "Water pump",
  solar_plant: "Solar power plant",
  oil_well: "Oil well",
  oil_plant: "Oil-fired plant",
  uranium_mine: "Uranium mine",
  fission_reactor: "Fission reactor",
  workshop: "Workshop",
  recycling_plant: "Recycling plant",
  farm: "Farm",
  habitat: "Habitat",
  research_lab: "Research lab",
  extraction_node: "Extraction node",
  logistics_node: "Logistics node",
  observation_post: "Observation post",
  fort: "Fort",
  small_arms_factory: "Small arms factory",
  vehicle_factory: "Vehicle factory",
  oil_silo: "Oil silo",
  bandit_camp: "Bandit camp",
  alien_nest: "Alien nest",
};

/** The frames of a sprite key: `{key}.png`, and `{key}_mark.png` for the owner's colours if the art has one. */
const buildingSprite = (key: string): EntitySprite => ({
  entitySet: "buildings",
  base: `${key}.png`,
  mark: `${key}_mark.png`,
});

/**
 * The token's side by level, from level 1: smaller than a settlement's at every level, so that a built
 * tile never outweighs the settlement it serves. Past the last, the last.
 */
const BUILDING_TOKEN_SIDES = [0.3, 0.42, 0.55];

/**
 * The drawing of a building, or `null` for one with no sprite to draw.
 *
 * Which sprite is the template's to say, level by level (`BuildingLevelMeta.sprite`): nothing here
 * lists the buildings or the levels there are, since scripts define both. A key the sheet has no frame
 * for is left off the map by `spriteTextures`, with a warning - a building with no art yet is better
 * missing than drawn as another.
 */
export const buildingDrawing = (
  sprite: string | null,
  level: number,
): { sprite: EntitySprite; token: EntityToken } | null => {
  if (sprite === null) {
    return null;
  }
  const step = Math.min(Math.max(Math.trunc(level), 1), BUILDING_TOKEN_SIDES.length) - 1;
  return { sprite: buildingSprite(sprite), token: { side: BUILDING_TOKEN_SIDES[step] } };
};

/**
 * An empty district: a survey plot, with no token. Zoomed out, ground marked for a building is not
 * worth a shape of its own; the building that stands on it later is.
 */
export const DISTRICT_SPRITE: EntitySprite = buildingSprite("district_empty");

/**
 * The units the `units` entity set has counters for, by the type their template names them with
 * (see `UnitView`).
 */
export const UNIT_TYPES = [
  "infantry_division",
  "motorized_division",
  "light_tank_division",
  "mountaineer_division",
  "heavy_tank_division",
  "recon_division",
  "bandit_band",
  "bandit_gun_trucks",
  "alien_swarm",
  "alien_brute",
] as const;
export type UnitType = (typeof UNIT_TYPES)[number];

export const UNIT_TYPE_NAMES: Record<UnitType, string> = {
  infantry_division: "Infantry division",
  motorized_division: "Motorized division",
  light_tank_division: "Light tank division",
  mountaineer_division: "Mountaineer division",
  heavy_tank_division: "Heavy tank division",
  recon_division: "Recon division",
  bandit_band: "Bandit band",
  bandit_gun_trucks: "Bandit gun trucks",
  alien_swarm: "Alien swarm",
  alien_brute: "Alien brute",
};
export const unitTypeName = (type: string | null): string =>
  type !== null && isUnitType(type) ? UNIT_TYPE_NAMES[type] : "Unknown unit";

export const isUnitType = (type: string): type is UnitType => (UNIT_TYPES as readonly string[]).includes(type);

/** Switch both map units and UI portraits. Set to false for the painted formations. */
export const USE_NATO_COUNTERS = false;

const unitSprite = (type: UnitType): EntitySprite => {
  const name = USE_NATO_COUNTERS ? type : `${type}_formation`;
  return { entitySet: "units", base: `${name}.png`, mark: `${name}_mark.png` };
};

export const UNIT_SPRITES: Record<UnitType, EntitySprite> = {
  infantry_division: unitSprite("infantry_division"),
  motorized_division: unitSprite("motorized_division"),
  light_tank_division: unitSprite("light_tank_division"),
  mountaineer_division: unitSprite("mountaineer_division"),
  heavy_tank_division: unitSprite("heavy_tank_division"),
  recon_division: unitSprite("recon_division"),
  bandit_band: unitSprite("bandit_band"),
  bandit_gun_trucks: unitSprite("bandit_gun_trucks"),
  alien_swarm: unitSprite("alien_swarm"),
  alien_brute: unitSprite("alien_brute"),
};

/** A settlement with a unit in it: at its own size, moved up and to the right to make room. */
export const GARRISONED_SETTLEMENT: EntityPlacement = { scale: 1, x: 60, y: -120 };

/** How small each unit is drawn in a settlement: they end up about as wide as each other, whatever their art. */
const GARRISON_SCALES: Record<UnitType, number> = {
  infantry_division: 0.64,
  motorized_division: 0.56,
  light_tank_division: 0.52,
  mountaineer_division: 0.64,
  heavy_tank_division: 0.48,
  recon_division: 0.6,
  // in the city they sack
  bandit_band: 0.56,
  bandit_gun_trucks: 0.56,
  alien_swarm: 0.56,
  alien_brute: 0.56,
};
/** Where the units' feet are in their frame, and where a settlement's garrison stands: behind the strength row. */
const [UNIT_FEET_Y, GARRISON_FEET_Y] = [310, 290];

/** A unit in a settlement: smaller, in front of it and to the left. */
export const garrisonPlacement = (type: string | null): EntityPlacement | undefined => {
  if (type === null || !isUnitType(type)) {
    return undefined;
  }
  const scale = GARRISON_SCALES[type];
  return { scale, x: -225, y: GARRISON_FEET_Y - UNIT_FEET_Y * scale };
};

/** One size for every counter: a unit's weight is read from its strength row, not from its token. */
export const UNIT_TOKEN: EntityToken = { side: 0.5 };

/**
 * The circles of a counter's strength row, one per company: the active ones first, then the
 * suppressed, then the lost - so that the row reads as a bar running down from the left.
 */
export const companyStates = ({ companies, suppressed, lost }: EntityStrength): CompanyState[] => {
  const active = companies - suppressed - lost;
  return Array.from({ length: companies }, (_, company) =>
    company < active ? "active" : company < companies - lost ? "suppressed" : "lost",
  );
};

/** The most companies a counter's strength row holds in one line, before it wraps. */
export const COMPANIES_PER_ROW = 6;

/**
 * A strength row laid out in lines of `perRow` at most: past that, as few lines as it takes, evened
 * out, the longer first - seven companies are 4 + 3, never 6 + 1.
 */
export const companyRows = <T>(companies: readonly T[], perRow = COMPANIES_PER_ROW): T[][] => {
  const rows = Math.max(Math.ceil(companies.length / perRow), 1);
  const longest = Math.ceil(companies.length / rows);
  return Array.from({ length: rows }, (_, row) => companies.slice(row * longest, (row + 1) * longest));
};

/** Where the map draws a unit's companies, in a frame of its own fitted to the hex like a sprite's. */
export type CompanyLayout = {
  width: number;
  height: number;
  /** Centre of the first line. */
  y: number;
  /** Centre of a line's first company, `null` to centre the line on the hex. */
  left: number | null;
  radius: number;
  pitch: number;
  lineHeight: number;
  perRow: number;
  /** The dark strip behind a line, reaching `padding` past the centres of its first and last companies. */
  strip: { padding: number; height: number; corner: number } | null;
};

export const COMPANY_LAYOUTS: Record<"counter" | "painted", CompanyLayout> = {
  /** Straddling the lower edge of the card. */
  counter: {
    ...SPRITE_FRAME,
    y: 835,
    left: null,
    radius: 46,
    pitch: 104,
    lineHeight: 100,
    perRow: COMPANIES_PER_ROW,
    strip: null,
  },
  /**
   * At the unit's feet, from the formation study's 866 x 1000 hex. All eight in one line: a second one
   * would be low enough for the hex to have narrowed, and would hang over the tile next to it.
   */
  painted: {
    width: 866,
    height: 1000,
    y: 743,
    left: 172,
    radius: 38,
    pitch: 75,
    lineHeight: 100,
    perRow: 8,
    strip: { padding: 50, height: 96, corner: 28 },
  },
};

/**
 * Where the map draws the chevrons of a seasoned unit, in the pixels of `SPRITE_FRAME`, from the centre of the unit:
 * one over the other, in its upper left corner, which no formation reaches.
 *
 * TODO: placeholders, until they have art of their own.
 */
export const CHEVRON_LAYOUT = {
  /** The tip of the lowest. */
  x: -335,
  y: -215,
  /** From its tip to either end, across and down. */
  arm: { x: 62, y: 44 },
  thickness: 27,
  pitch: 47,
  /** The dark edge that has them read on any ground. */
  edge: 17,
};

/** How a unit's strength reads in words: "3 of 4 companies, 1 suppressed". */
export const describeStrength = ({ companies, suppressed, lost }: EntityStrength): string => {
  const remaining = `${companies - lost} of ${companies} ${companies === 1 ? "company" : "companies"}`;
  return suppressed > 0 ? `${remaining}, ${suppressed} suppressed` : remaining;
};

/**
 * The drawing of a unit, or `null` for one the set has no counter for: like `buildingDrawing`,
 * a type the simulation names and this set does not know is left off the map rather than drawn as
 * another.
 */
export const unitDrawing = (type: string | null): { sprite: EntitySprite; token: EntityToken } | null =>
  type !== null && isUnitType(type) ? { sprite: UNIT_SPRITES[type], token: UNIT_TOKEN } : null;

/** Entity sets used by the entities, to load. */
export const ENTITY_SETS: EntitySet[] = ["settlements", "buildings", "units"];

/**
 * The entities in the order they have to be drawn: by row from north to south, then west to east.
 *
 * Settlements overhang the top of their hex, so a southern neighbor has to be drawn after - and over -
 * the one above it, the way the tiles themselves are laid down. The sort is stable, so two entities
 * on one tile keep the caller's order: a settlement listed after the buildings of its tile is drawn
 * over them. Sorting a copy leaves the caller's list alone, which is state the `game` domain owns.
 */
export const inDrawOrder = (entities: readonly MapEntity[]): MapEntity[] =>
  [...entities].sort((first, second) => first.tile - second.tile);

/** The coordinates of a row-major tile index, on a map of the given width. */
export const entityCoords = (columns: number, tile: number): OffsetCoords => ({
  col: tile % columns,
  row: Math.floor(tile / columns),
});
