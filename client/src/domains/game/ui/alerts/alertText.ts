import { type IconName, icons } from "../../../../shared/ui/icons";
import { formatChange, formatQuantity } from "../../resources";
import type { AlertFigure, AlertPanel, SettlementPage } from "../../session/protocol";
import type { AlertPlaceView, OpenPlaces } from "../../state/alerts";

/** What the interface adds to the words of an alert's script: its figures, and what a click does. */

/** The icon a script asks for by name: a warning sign for one there is not. */
export const iconOf = (name: string): IconName => (Object.hasOwn(icons, name) ? (name as IconName) : "warning");

export const figureText = (figure: AlertFigure): string => {
  if (figure.type === "change") {
    return formatChange(figure.change);
  }
  const value = formatQuantity(figure.value);
  return figure.of === null ? value : `${value} of ${formatQuantity(figure.of)}`;
};

const PANEL_NAMES: Record<AlertPanel, string> = { electricity: "the electricity panel" };
const PAGE_NAMES: Record<SettlementPage, string> = {
  districts: "districts",
  balance: "balance",
  people: "people",
  divisions: "divisions",
  mayor: "mayor",
};

const placeName = (place: AlertPlaceView): string =>
  place.type === "panel" ? PANEL_NAMES[place.panel] : `${place.name}'s ${PAGE_NAMES[place.page]}`;

/**
 * What clicks do, given where they lead from here: "Click for Landfall's people, again for Northgate's". `null`
 * when they lead nowhere.
 */
export const clickText = ([next, after, ...others]: readonly AlertPlaceView[], open: OpenPlaces): string | null => {
  if (!next) {
    return null;
  }
  const first =
    next.type === "panel" && open.panels.includes(next.panel)
      ? `Click to close ${placeName(next)}`
      : `Click for ${placeName(next)}`;
  if (!after) {
    return first;
  }
  if (others.length > 0) {
    return `${first}, again for the ${others.length + 1} others`;
  }
  // the same side of another settlement goes without saying
  const same = next.type === "settlement" && after.type === "settlement" && next.page === after.page;
  return `${first}, again for ${same ? `${after.name}'s` : placeName(after)}`;
};
