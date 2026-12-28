import { unitTypeName } from "../../map/entities";
import type { OffsetCoords } from "../../map/hexMap";
import type {
  AlertFigure,
  AlertLevel,
  AlertMeta,
  AlertPanel,
  AlertPlace,
  AlertRow,
  SettlementPage,
} from "../session/protocol";
import { buildingName } from "./tileDetails";
import type { WorldState } from "./worldState";

/**
 * What there is to alert the player to, laid out for them. When an alert is raised, how pressing it is and
 * what it says are its script's to decide (`scripts/alerts/`); which ones the player has put away, and where a
 * click goes next, are decided here.
 */

/** A line of an alert's details, its subject named. */
export type AlertRowView = {
  name: string;
  /** Where a building or a division stands, to tell it from another of its kind. */
  at: OffsetCoords | null;
  note: string | null;
  figure: AlertFigure | null;
};

export type AlertPlaceView =
  | { type: "panel"; panel: AlertPanel }
  | { type: "settlement"; settlement: number; page: SettlementPage; name: string }
  | { type: "unit"; unit: number; tile: number; name: string }
  /** Called after the settlement that stands there, if any does. */
  | { type: "tile"; tile: number; name: string | null };

export type AlertView = Pick<AlertMeta, "id" | "level" | "icon" | "title" | "figure" | "text"> & {
  rows: readonly AlertRowView[];
  /** Where clicks lead, one after the other; none when there is nowhere to go. */
  places: readonly AlertPlaceView[];
};

/** From the most pressing to the least. */
const LEVELS: readonly AlertLevel[] = ["critical", "warning", "notice"];

/** What is going wrong now stays in sight until it is seen to. */
export const canPutAway = ({ level }: Pick<AlertMeta, "level">): boolean => level !== "critical";

/** What the player put away, by alert: how pressing it was, and where it led. */
export type PutAway = ReadonlyMap<string, { level: AlertLevel; places: ReadonlySet<string> }>;
export const NOTHING_PUT_AWAY: PutAway = new Map();

/** The same, as JSON can hold it. */
export type PutAwayEntry = { alert: string; level: AlertLevel; places: readonly string[] };
export const putAwayEntries = (putAway: PutAway): PutAwayEntry[] =>
  [...putAway].map(([alert, { level, places }]) => ({ alert, level, places: [...places] }));
export const putAwayFrom = (entries: readonly PutAwayEntry[]): PutAway =>
  new Map(entries.map(({ alert, level, places }) => [alert, { level, places: new Set(places) }]));

const placeKey = (place: AlertPlace): string => {
  switch (place.type) {
    case "panel":
      return place.panel;
    case "settlement":
      return `${place.settlement} ${place.page}`;
    case "unit":
      return `unit ${place.unit}`;
    case "tile":
      return `tile ${place.col} ${place.row}`;
  }
};

const asItStands = ({ level, opens }: AlertMeta) => ({ level, places: new Set(opens.map(placeKey)) });

/** Put an alert away. Nothing for one that is not raised, or that cannot be. */
export const withPutAway = (putAway: PutAway, alerts: readonly AlertMeta[], id: string): PutAway => {
  const alert = alerts.find((raised) => raised.id === id);
  return alert && canPutAway(alert) ? new Map([...putAway, [id, asItStands(alert)]]) : putAway;
};

/**
 * What stays away now that `alerts` are raised. One that is more pressing than when it was put away, or that
 * leads somewhere it did not, is back; and so will be one that is over, the next time it is raised.
 */
export const stillPutAway = (putAway: PutAway, alerts: readonly AlertMeta[]): PutAway =>
  new Map(
    alerts.flatMap((alert) => {
      const before = putAway.get(alert.id);
      const now = asItStands(alert);
      return before &&
        LEVELS.indexOf(now.level) >= LEVELS.indexOf(before.level) &&
        [...now.places].every((place) => before.places.has(place))
        ? [[alert.id, now] as const]
        : [];
    }),
  );

const rowOf = (world: WorldState, { subject, note, figure }: AlertRow): AlertRowView | null => {
  switch (subject.type) {
    case "text":
      return { name: subject.text, at: null, note, figure };
    case "settlement": {
      const settlement = world.meta.settlements.find(({ id }) => id === subject.settlement);
      return settlement ? { name: settlement.name, at: null, note, figure } : null;
    }
    case "building": {
      const building = world.buildings.get(subject.building);
      return building
        ? {
            name: buildingName(building.type),
            at: { col: building.tile % world.columns, row: Math.floor(building.tile / world.columns) },
            note,
            figure,
          }
        : null;
    }
    case "division": {
      const { division, col, row } = subject;
      return { name: unitTypeName(division), at: { col, row }, note, figure };
    }
  }
};

const placeOf = (world: WorldState, place: AlertPlace): AlertPlaceView | null => {
  if (place.type === "panel") {
    return place;
  }
  if (place.type === "unit") {
    const unit = world.units.get(place.unit);
    return unit?.owner === world.meta.viewer ? { ...place, tile: unit.tile, name: unitTypeName(unit.type) } : null;
  }
  if (place.type === "tile") {
    const tile = place.row * world.columns + place.col;
    const standing = [...world.settlements.values()].find((settlement) => settlement.tile === tile);
    const name = world.meta.settlements.find(({ id }) => id === standing?.id)?.name ?? null;
    return { type: "tile", tile, name };
  }
  // only the viewer's own have pages to open
  const settlement = world.meta.settlements.find(({ id, holdings }) => id === place.settlement && holdings);
  return settlement ? { ...place, name: settlement.name } : null;
};

/**
 * The alerts to show, the most pressing first and otherwise as their scripts raised them, but for those put
 * away. A line or a place about something the viewer does not have is left out: a script got it wrong, and
 * the rest still stands.
 */
export const alertsOf = (world: WorldState, putAway: PutAway): AlertView[] =>
  world.meta.alerts
    .filter(({ id }) => !putAway.has(id))
    .map(({ rows, opens, ...alert }) => ({
      ...alert,
      rows: rows.map((row) => rowOf(world, row)).filter((row) => row !== null),
      places: opens.map((place) => placeOf(world, place)).filter((place) => place !== null),
    }))
    .sort((first, second) => LEVELS.indexOf(first.level) - LEVELS.indexOf(second.level));

/** What is open of what alerts lead to. */
export type OpenPlaces = {
  panels: readonly AlertPanel[];
  settlement: number | null;
  page: SettlementPage;
  /** The one selected. */
  unit: number | null;
  /** The one the map was last sent to. */
  tile: number | null;
};

const isOpen = (place: AlertPlaceView, open: OpenPlaces): boolean => {
  switch (place.type) {
    case "panel":
      return open.panels.includes(place.panel);
    case "settlement":
      return place.settlement === open.settlement && place.page === open.page;
    case "unit":
      return place.unit === open.unit;
    case "tile":
      return place.tile === open.tile;
  }
};

/**
 * Where clicks on an alert go from here: first the place after the one that is open, and the others in turn. The
 * first of them all when none is open.
 */
export const placesAhead = (places: readonly AlertPlaceView[], open: OpenPlaces): AlertPlaceView[] => {
  const next = 1 + places.findLastIndex((place) => isOpen(place, open));
  return [...places.slice(next), ...places.slice(0, next)];
};
