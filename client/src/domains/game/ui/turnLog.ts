import { SETTLEMENT_STAGE_NAMES } from "../../map/entities";
import type { GameEvent } from "../session/protocol";
import type { GameLogEntry } from "../state/activeGame.svelte";

/**
 * What an event reads like in the turn log, or `null` for the ones not worth a line - or not the
 * viewer's to read.
 */
const describeEvent = (event: GameEvent, viewer: number): string | null => {
  switch (event.type) {
    case "turnStarted":
      return `— Turn ${event.turn} —`;
    case "log":
      // what the simulation says of an order, to the nation that gave it: a rival's is its own to know
      return event.nation === null || event.nation === viewer ? event.message : null;
    case "settlementFounded":
      return `Nation ${event.nation + 1} founded a settlement.`;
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
    case "depositExhausted":
      return event.nation === viewer ? "A deposit ran dry." : null;
    case "resourceShortage":
      return `Nation ${event.nation + 1} has run out of ${event.resource}.`;
    case "commandRejected":
      // an AI order the simulation refused: a bug report, not gameplay
      return `Nation ${event.nation + 1} was refused an order: ${event.reason}`;
    case "unitMoved":
      // every step of every unit would drown everything else
      return null;
    case "unitDestroyed":
      // a rival's losses may happen out of sight: the fight that inflicts them is what will tell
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
      return `Nation ${event.nation + 1} (${event.controller}): ${event.message}`;
  }
};

/** An entry of the turn log, in words: `null` for one that has none for the viewer. Every word of it is decided here. */
export const logLineOf = (entry: GameLogEntry, viewer: number): string | null => {
  switch (entry.kind) {
    case "event":
      return describeEvent(entry.event, viewer);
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
