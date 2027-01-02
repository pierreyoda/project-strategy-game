import { RESOURCE_NAMES, formatChange, formatQuantity } from "../../resources";
import type { LastingMeta, ResourceAmounts } from "../../session/protocol";
import type { ConsequenceView, EventOptionView } from "../../state/events";
import { amountTexts, shortfallText, turnsToPay } from "../../state/stocks";
import { type EffectLine, effectLines } from "../settlement/effectText";

/** What events do, in words: written from the figures themselves, so that whatever a scenario defines reads. */

/** Something that happens: "+20%" of "housing", for so long. */
export type ConsequenceLine = {
  figure: string;
  what: string;
  /** "for 12 turns", `null` for what is done once. */
  time: string | null;
  tone: "good" | "bad" | "neutral";
};

/** What is drawn of it, so many times out of 100. */
export type ChanceLine = { percent: number; lines: readonly EventLine[] };
export type EventLine = ConsequenceLine | { sides: readonly ChanceLine[] };

const turnsText = (turns: number) => `${turns} ${turns === 1 ? "turn" : "turns"}`;
const inText = (place: string | null) => (place === null ? "" : ` in ${place}`);

/** What moves in all a nation's settlements: what is said of "the settlement itself" is said of each. */
const everywhereText = ({ figure, what }: Pick<EffectLine, "figure" | "what">) =>
  figure === "electricity" ? "electricity used by each settlement" : `${what} in every settlement`;

const line = (
  figure: string,
  what: string,
  tone: ConsequenceLine["tone"] = "neutral",
  time: string | null = null,
): ConsequenceLine => ({ figure, what, time, tone });

const linesOf = (consequence: ConsequenceView): EventLine[] => {
  switch (consequence.type) {
    case "gain": {
      const { resource, amount, lost } = consequence;
      const name = RESOURCE_NAMES[resource].toLowerCase();
      const wasted = lost > 0 ? `, no room for ${formatQuantity(lost)} more` : "";
      return [line(formatChange(amount), `${name}${wasted}`, amount > 0 ? "good" : "neutral")];
    }
    case "lose":
      return [line(formatChange(-consequence.amount), RESOURCE_NAMES[consequence.resource].toLowerCase(), "bad")];
    case "people": {
      const { change, settlement } = consequence;
      return [line(formatChange(change), `people${inText(settlement)}`, change > 0 ? "good" : "bad")];
    }
    case "lasting": {
      const { turns, effects, settlement, everywhere } = consequence;
      return effectLines(effects).map((effect) =>
        line(
          effect.change,
          everywhere ? everywhereText(effect) : `${effect.what}${inText(settlement)}`,
          effect.good ? "good" : "bad",
          `for ${turnsText(turns)}`,
        ),
      );
    }
    case "unit":
      return [line("+1", `${consequence.name.toLowerCase()}${inText(consequence.settlement)}`, "good")];
    case "companies": {
      const { change, unit } = consequence;
      const companies = Math.abs(change) === 1 ? "company" : "companies";
      const whose = unit === null ? "" : ` of the ${unit.toLowerCase()}`;
      return [line(formatChange(change), `${companies}${whose}`, change > 0 ? "good" : "bad")];
    }
    case "replaceMayor":
      return [line("New", `mayor${inText(consequence.settlement)}`)];
    case "research": {
      const { points, lost } = consequence;
      const wasted = lost > 0 ? `, nothing to put ${formatQuantity(lost)} more into` : "";
      return [line(formatChange(points), `research${wasted}`, points > 0 ? "good" : "neutral")];
    }
    case "truce": {
      const { raiders, turns, strength } = consequence;
      return [
        line("Truce", `with the ${raiders.toLowerCase()}`, "good", `for ${turnsText(turns)}`),
        ...(strength > 0 ? [line(formatChange(strength), "strength to their lair", "bad")] : []),
      ];
    }
    case "chance": {
      const { percent, then, otherwise } = consequence;
      const sides = [
        { percent, lines: eventLines(then) },
        { percent: 100 - percent, lines: eventLines(otherwise) },
      ];
      return [{ sides: sides.filter((side) => side.percent > 0) }];
    }
    case "unknown":
      return [line("?", "nobody can tell")];
    case "nothing":
      return [line("–", "nothing changes")];
    case "follow":
      return [line("…", "to be continued", "neutral", `in ${turnsText(consequence.turns)}`)];
  }
};

/** What is to happen, one line after the other: that nothing does, when there is nothing to say. */
export const eventLines = (does: readonly ConsequenceView[]): EventLine[] => {
  const lines = does.flatMap(linesOf);
  return lines.length > 0 ? lines : [line("–", "nothing changes")];
};

/** What an event left for a while, in a few words: "+20%" of "housing", for so many turns still. */
export type LastingLine = Pick<ConsequenceLine, "figure" | "what" | "tone"> & { title: string; turns: number };

export const lastingLines = (lasting: readonly LastingMeta[]): LastingLine[] =>
  lasting.flatMap(({ title, turns, settlement, effects }) =>
    effectLines(effects).map((effect) => ({
      figure: effect.change,
      what: settlement === null ? everywhereText(effect) : effect.what,
      tone: effect.good ? "good" : "bad",
      title,
      turns,
    })),
  );

/** "160 credits, 40 metals", `null` for what is free. */
export const costText = (cost: ResourceAmounts): string | null => amountTexts(cost).join(", ") || null;

/** Why an option cannot be chosen now: "45 more credits, in 3 turns". `null` when it can. */
export const refusalText = ({ closed, lacking }: Pick<EventOptionView, "closed" | "lacking">): string | null => {
  if (closed !== null) {
    return closed;
  }
  if (lacking.length === 0) {
    return null;
  }
  const turns = turnsToPay(lacking);
  const when = lacking.some(({ noRoom }) => noRoom)
    ? "no room for it"
    : turns === null
      ? "never at this income"
      : `in ${turnsText(turns)}`;
  return `${lacking.map(shortfallText).join(", ")}: ${when}`;
};

/** What the button that ends the turn says while events wait: the first of them, and how many are left. */
export const answerText = (events: readonly { title: string; about: string | null }[]) => {
  const [first] = events;
  const name = first.about === null ? first.title : `${first.title}, ${first.about}`;
  return {
    action: events.length === 1 ? "Answer event" : `Answer ${events.length} events`,
    name: events.length === 1 ? name : first.title,
  };
};
