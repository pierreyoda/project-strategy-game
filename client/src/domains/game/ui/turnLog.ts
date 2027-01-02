import type { IconName } from "../../../shared/ui/icons";
import { SETTLEMENT_STAGE_NAMES } from "../../map/entities";
import { nationName, type NationNames } from "../nations";
import type { Bearing, Fight, FightSide, GameEvent, TechnologyMeta, TierMeta } from "../session/protocol";
import type { GameLogEntry } from "../state/activeGame.svelte";

/** What the scenario calls its technologies and its tiers of experience, by their IDs. */
export type ScriptedNames = {
  technologies: readonly Pick<TechnologyMeta, "id" | "name">[];
  tiers: readonly Pick<TierMeta, "id" | "name">[];
};

const NO_NAMES: ScriptedNames = { technologies: [], tiers: [] };

/** "lost 1 company, had 2 suppressed and fell back": what a fight did to one side, `null` for nothing to tell. */
const tollText = (
  { nation, lost, suppressed, destroyed }: FightSide,
  stance: string | null,
  viewer: number,
): string | null => {
  if (destroyed) {
    // one of the viewer's own is told of on a line to itself
    return nation === viewer ? null : "lost the division";
  }
  const companies = (count: number) => `${count} ${count === 1 ? "company" : "companies"}`;
  const told = [
    lost > 0 && `lost ${companies(lost)}`,
    suppressed > 0 && (lost > 0 ? `had ${suppressed} suppressed` : `had ${companies(suppressed)} suppressed`),
    stance,
  ].filter((part) => typeof part === "string");
  return told.length < 2 ? (told[0] ?? null) : `${told.slice(0, -1).join(", ")} and ${told.at(-1)}`;
};

/** A fight, to one of the two who fought it: "Our attack: they lost 2 companies and fell back. We lost 1 company." */
const fightText = ({ attacker, defender, fellBack, cornered }: Fight, viewer: number): string | null => {
  const ours = attacker.nation === viewer;
  if (!ours && defender.nation !== viewer) {
    return null;
  }
  const stance = fellBack !== null ? "fell back" : cornered ? "could not fall back" : "held";
  const [told, cost] = [tollText(defender, stance, viewer), tollText(attacker, null, viewer)];
  return [
    ours ? "Our attack" : "One of our divisions was attacked",
    told ? `: ${ours ? "they" : "we"} ${told}.` : ".",
    cost ? ` ${ours ? "We" : "They"} ${cost}.` : "",
  ].join("");
};

/** "to the north-east". */
export const sideText = (side: Bearing): string => `to the ${side}`;

/**
 * What an event reads like in the turn log, or `null` for the ones not worth a line - or not the
 * viewer's to read.
 */
const describeEvent = (
  event: GameEvent,
  viewer: number,
  nations: NationNames,
  { technologies, tiers }: ScriptedNames,
): string | null => {
  switch (event.type) {
    case "turnStarted":
      return `— Turn ${event.turn} —`;
    case "log":
      // what the simulation says of an order, to the nation that gave it: a rival's is its own to know
      return event.nation === null || event.nation === viewer ? event.message : null;
    case "settlementFounded":
      return `${nationName(nations, event.nation)} founded a settlement.`;
    // how a nation's buildings fare is its own to know: a rival's are not told
    case "constructionStarted":
      if (event.nation !== viewer) {
        return null;
      }
      return event.settlement === null
        ? "A construction was started away from the settlements."
        : "A construction was started.";
    case "upgradeStarted":
      return event.nation === viewer ? `An upgrade to level ${event.level} was started.` : null;
    case "buildingCompleted":
      if (event.nation !== viewer) {
        return null;
      }
      return event.level === 1 ? "A building was completed." : `A building reached level ${event.level}.`;
    case "buildingHalted":
      if (event.nation !== viewer) {
        return null;
      }
      return event.cause === "unpaid"
        ? "A building halted: its upkeep could not be paid."
        : "A building halted: there was no electricity left for it.";
    case "outpostCutOff":
      return event.nation === viewer ? "An outpost was cut off: out of supply, it no longer works." : null;
    case "outpostResupplied":
      return event.nation === viewer ? "An outpost is back in supply." : null;
    // to the two it is about, the simulation says so by name
    case "settlementTaken":
      return event.nation === viewer || event.from === viewer
        ? null
        : `${nationName(nations, event.nation)} took a settlement from ${nationName(nations, event.from)}.`;
    // where a rival has its outposts is its own to know
    case "outpostTaken":
      if (event.nation === viewer) {
        return `An outpost of ${nationName(nations, event.from)} was taken.`;
      }
      return event.from === viewer ? `An outpost was lost to ${nationName(nations, event.nation)}.` : null;
    // what raiders do is told to whom they do it to
    case "lairFounded":
      if (event.nation !== viewer) {
        return null;
      }
      return `${nationName(nations, event.from)} settled close by${event.side ? `, ${sideText(event.side)}` : ""}.`;
    case "raidGathering":
      if (event.nation !== viewer) {
        return null;
      }
      return `${nationName(nations, event.from)} gather ${sideText(event.side)}: a raid sets out in ${event.turns} turns.`;
    case "raidOver":
      if (event.nation !== viewer) {
        return null;
      }
      return `The raid is over: ${nationName(nations, event.from)} ${event.beaten ? "were beaten" : "went home"}.`;
    case "settlementSacked":
      return event.nation === viewer ? `${nationName(nations, event.from)} sacked one of our settlements.` : null;
    case "outpostRazed":
      return event.nation === viewer ? `${nationName(nations, event.from)} razed one of our outposts.` : null;
    case "lairCleared":
      return event.nation === viewer ? `We destroyed a lair of ${nationName(nations, event.from)}.` : null;
    case "nationFell":
      return `${nationName(nations, event.nation)} has fallen: it lost its last settlement.`;
    case "gameWon":
      return `${nationName(nations, event.nation)} has won: no other nation is left.`;
    case "buildingDemolished":
      return event.nation === viewer ? "A building was demolished." : null;
    case "settlementUpgradeStarted":
      return event.nation === viewer
        ? `A settlement is being raised to a ${SETTLEMENT_STAGE_NAMES[event.stage].toLowerCase()}.`
        : null;
    case "settlementUpgraded":
      return event.nation === viewer
        ? `A settlement is now a ${SETTLEMENT_STAGE_NAMES[event.stage].toLowerCase()}.`
        : null;
    case "settlementDark":
      return event.nation === viewer ? "A settlement went dark: its works wait." : null;
    case "famineStarted":
      return event.nation === viewer ? "Famine: people leave a settlement that cannot feed them all." : null;
    case "technologyDiscovered": {
      const name = technologies.find(({ id }) => id === event.technology)?.name ?? event.technology;
      return event.nation === viewer ? `${name} was discovered.` : null;
    }
    case "incidentRaised":
      return event.nation === viewer ? `${event.title}: an event waits for an answer.` : null;
    case "incidentAnswered":
      return event.nation === viewer ? `${event.title}: “${event.option}”` : null;
    case "depositExhausted":
      return event.nation === viewer ? "A deposit ran dry." : null;
    case "resourceShortage":
      return `${nationName(nations, event.nation)} has run out of ${event.resource}.`;
    case "commandRejected":
      // an AI order the simulation refused: a bug report, not gameplay
      return `${nationName(nations, event.nation)} was refused an order: ${event.reason}`;
    case "unitMoved":
      // every step of every unit would drown everything else
      return null;
    case "unitAttacked":
      return fightText(event, viewer);
    case "unitStarved":
      return event.nation === viewer
        ? `Out of supply next to an enemy, a division lost ${event.lost} ${event.lost === 1 ? "company" : "companies"}.`
        : null;
    case "companyReplaced":
      return event.nation === viewer ? "A division had a company replaced." : null;
    case "tierReached": {
      const name = (tiers.find(({ id }) => id === event.tier)?.name ?? event.tier).toLowerCase();
      if (event.nation !== viewer) {
        return null;
      }
      return event.rose ? `A division is now ${name}.` : `With recruits in its ranks, a division is back to ${name}.`;
    }
    case "unitDestroyed":
      // a rival's losses may happen out of sight: the fight that inflicts them is what tells
      return event.nation === viewer ? "One of our units was destroyed." : null;
    case "raisingStarted":
      return event.nation === viewer ? "A settlement is raising a division." : null;
    case "unitRaised":
      return event.nation === viewer ? "A division is ready." : null;
    case "unitUnpaid":
      return event.nation === viewer ? "A division went unpaid: it no longer recovers, and will slow down." : null;
    case "unitDisbanded":
      return event.nation === viewer ? "A division was disbanded." : null;
    case "controllerLog":
      // a controller's own diagnostics: the viewer's to read when it plays for the viewer's nation
      // (their automation, once there is any - a disloyal general will need hiding again), and
      // otherwise a look into a rival's planning, shown only to whoever is writing the scripts
      if (event.nation !== viewer && !import.meta.env.DEV) {
        return null;
      }
      return `${nationName(nations, event.nation)} (${event.controller}): ${event.message}`;
  }
};

/** An entry of the turn log, in words: `null` for one that has none for the viewer. Every word of it is decided here. */
export const logLineOf = (
  entry: GameLogEntry,
  viewer: number,
  nations: NationNames,
  names: ScriptedNames = NO_NAMES,
): string | null => {
  switch (entry.kind) {
    case "event":
      return describeEvent(entry.event, viewer, nations, names);
    case "rejected":
      return entry.rejection.message;
    case "turnRefused":
      return `The turn cannot end: ${entry.refusal.message}.`;
    case "turnCancelled":
      return "The turn was interrupted.";
    case "alertsScript":
      return entry.message;
  }
};

/** Journal symbols follow simulation events, never the translated text of an order. */
function journalIcon(entry: GameLogEntry): IconName {
  if (entry.kind !== "event") return entry.kind === "turnCancelled" ? "turn" : "warning";
  switch (entry.event.type) {
    case "turnStarted":
      return "turn";
    case "settlementFounded":
    case "settlementUpgraded":
    case "settlementUpgradeStarted":
    case "constructionStarted":
    case "buildingCompleted":
    case "upgradeStarted":
    case "buildingDemolished":
      return "settlement";
    case "unitAttacked":
      return "attack";
    case "raisingStarted":
    case "companyReplaced":
    case "tierReached":
    case "unitDisbanded":
    case "unitRaised":
      return "division";
    case "settlementTaken":
    case "outpostTaken":
    case "gameWon":
      return "territory";
    case "outpostResupplied":
      return "supply";
    case "technologyDiscovered":
      return "research";
    case "incidentRaised":
    case "incidentAnswered":
      return "notifications";
    case "raidGathering":
    case "settlementSacked":
    case "outpostRazed":
      return "raid";
    case "raidOver":
      return "defense";
    case "lairFounded":
    case "lairCleared":
      return "lair";
    case "controllerLog":
    case "log":
      return "info";
    default:
      return "warning";
  }
}

export function journalRows(
  entries: readonly GameLogEntry[],
  viewer: number,
  nations: NationNames,
  names: ScriptedNames = NO_NAMES,
) {
  // Filter first so hidden events neither count toward the badge nor displace visible ones.
  return entries
    .flatMap((entry) => {
      const text = logLineOf(entry, viewer, nations, names);
      return text === null ? [] : [{ text, icon: journalIcon(entry) }];
    })
    .slice(-8);
}
