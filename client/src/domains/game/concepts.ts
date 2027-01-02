import type { IconName } from "../../shared/ui/icons";
import { type HeldResource, RESOURCE_NAMES } from "./resources";

/**
 * What the game can explain about itself, one card at a time.
 *
 * A concept is a word the interface uses - population, electricity, a fission reactor - with what it
 * means in a line or two, where the other concepts in that line are marked. The concept cards of
 * `shared/ui` draw from this; nothing here knows how they look. Client only: the simulation has no
 * use for explanations, and the wording is the interface's to change.
 */
/**
 * A concept the interface can explain, and the words of that explanation that lead to other concepts.
 *
 * This is the shape the concept cards of `ui/concepts` draw from; `GameConcept` below is what the
 * concepts of this game are.
 */
export type ConceptId = string;

/** A run of a concept's summary: plain words, or another concept that opens from them. */
export type ConceptSegment = { text: string } | { concept: ConceptId; text?: string };

export type Concept = {
  id: ConceptId;
  title: string;
  /** What kind of thing it is - "Resource", "Building"... - shown beside the title. */
  kind?: string;
  icon?: IconName;
  /** What it is, in a line or two, with the concepts it leads to marked. */
  summary: readonly ConceptSegment[];
};

/** How a card finds the concepts its links name: a registry, a map, a function - whatever the caller has. */
export type ConceptLookup = (id: ConceptId) => Concept | undefined;

/**
 * Parse a summary written as prose with `[[id]]` or `[[id|shown words]]` marking the concepts in it.
 *
 * Writing "Burns [[uranium]] into electricity" beats building segment arrays by hand, and keeps the
 * sentence readable where it is defined.
 */
export const conceptText = (markup: string): ConceptSegment[] => {
  const segments: ConceptSegment[] = [];
  // `[` excluded from ids and shown words, for a link left unclosed not to swallow the next one
  const pattern = /\[\[([^[\]|]+)(?:\|([^[\]]+))?\]\]/g;
  let last = 0;
  for (const match of markup.matchAll(pattern)) {
    if (match.index > last) {
      segments.push({ text: markup.slice(last, match.index) });
    }
    const [, concept, text] = match;
    segments.push(text ? { concept, text } : { concept });
    last = match.index + match[0].length;
  }
  if (last < markup.length) {
    segments.push({ text: markup.slice(last) });
  }
  return segments;
};

export type GameConceptKind = "Resource" | "Building" | "Mechanic" | "People" | "World";

export type GameConcept = Concept & {
  kind: GameConceptKind;
  /** The resource this concept is, for a card to show the figures of. */
  resource?: HeldResource;
};

/** Every resource is a concept too: the toolbar's figures each open their own card. */
export type GameConceptId =
  | HeldResource
  | "population"
  | "housing"
  | "mayor"
  | "morale"
  | "stability"
  | "shortage"
  | "supply"
  | "road"
  | "outpost"
  | "division"
  | "attack"
  | "capture"
  | "victory"
  | "zone-of-control"
  | "dug-in"
  | "experience"
  | "upkeep"
  | "market"
  | "research"
  | "event"
  | "raiders"
  | "settlement"
  | "fission-reactor"
  | "deposit"
  | "fog-of-war"
  | "nation";

const resource = (id: HeldResource, summary: string): GameConcept => ({
  id,
  title: RESOURCE_NAMES[id],
  kind: "Resource",
  icon: id,
  resource: id,
  summary: conceptText(summary),
});

export const GAME_CONCEPTS: Record<GameConceptId, GameConcept> = {
  population: {
    id: "population",
    title: "Population",
    kind: "People",
    icon: "population",
    summary: conceptText(
      "Who lives in a [[settlement]]. They pay taxes in [[credits]], eat [[food]] and drink [[water]]. More come each turn while some of both is left over, with free [[housing]] and [[electricity]]; unfed, they leave. [[division|Divisions]] are raised out of them.",
    ),
  },
  housing: {
    id: "housing",
    title: "Housing",
    kind: "Mechanic",
    summary: conceptText(
      "Room for the [[population]] of a [[settlement]]: its own, more at each level, that of its districts, and that of habitats while they run. Full, nobody more comes; short, people leave.",
    ),
  },
  mayor: {
    id: "mayor",
    title: "Mayor",
    kind: "People",
    icon: "mayor",
    summary: conceptText(
      "Who runs a [[settlement]], from the day it is founded. Their traits change what it makes, what it pays and how its [[population]] fares.",
    ),
  },
  morale: {
    id: "morale",
    title: "Morale",
    kind: "People",
    summary: conceptText("How the [[population]] feels about its lot."),
  },
  stability: {
    id: "stability",
    title: "Stability",
    kind: "People",
    summary: conceptText(
      "Whether a [[nation]] holds together. Fed by [[morale]], spent by [[shortage|shortages]] and war.",
    ),
  },
  credits: resource(
    "credits",
    "What everything is paid with: buildings, units, and the [[upkeep]] of both, every turn.",
  ),
  food: resource(
    "food",
    "Eaten by the [[population]] every turn. What a turn leaves over lets more people come, what is stored does not; a [[shortage]] has them leave.",
  ),
  water: resource(
    "water",
    "Drunk by the [[population]] every turn, and used by farms to make [[food]]. More people come only while some is left over.",
  ),
  electricity: resource(
    "electricity",
    "Made and used within the turn, never stored. [[settlement|Settlements]] draw it first, then buildings, the oldest first: in a [[shortage]], the last ones go without.",
  ),
  metals: resource(
    "metals",
    "Mined from [[deposit|deposits]]; what buildings are made of, and what factories turn into [[small_arms]] and [[vehicles]]. The [[market]] trades them too.",
  ),
  oil: resource(
    "oil",
    "Pumped from [[deposit|deposits]]; fuels the plants that burn it for [[electricity]]. There is room for only so much of it: full, wells pump no more than is used. A silo beside a logistics node, an [[outpost]], makes room for more. The [[market]] trades it, at a price.",
  ),
  uranium: resource(
    "uranium",
    "Mined from [[deposit|deposits]]; the only fuel a [[fission-reactor]] takes. Run dry and every reactor goes dark the turn after. The [[market]] trades it, at a price.",
  ),
  small_arms: resource(
    "small_arms",
    "What [[division|divisions]] are raised with, three for each of their people. Made out of [[metals]] by a small arms factory, beside a fort, an [[outpost]]. There is room for only so many: full, the factory leaves its metals alone. Each one makes room for more. The [[market]] trades them, at a price.",
  ),
  vehicles: resource(
    "vehicles",
    "What every [[division]] but infantry and mountaineers is raised with, heavy tanks with the most. Made out of [[metals]] by a vehicle factory, beside a fort, an [[outpost]]. There is room for only so many: full, the factory leaves its metals alone. Each one makes room for more. The [[market]] trades them, at a price.",
  ),
  shortage: {
    id: "shortage",
    title: "Shortage",
    kind: "Mechanic",
    icon: "warning",
    summary: conceptText(
      "Less of a resource than is asked of it. Whatever it fed stops: production, growth, reactors. Short of [[electricity]], a turn does not end until enough is switched off.",
    ),
  },
  supply: {
    id: "supply",
    title: "Supply",
    kind: "Mechanic",
    icon: "supply",
    summary: conceptText(
      "Spreads over land from every [[settlement]], less far through hills and forests, farther along [[road|roads]], and a logistics node carries it on. It does not get through an enemy's [[zone-of-control|zone of control]]. Out of it, an [[outpost]] stops, and a [[division]] recovers nothing, then slows down and cannot [[attack]], then has every company suppressed, and in the end loses some next to an enemy.",
    ),
  },
  road: {
    id: "road",
    title: "Road",
    kind: "Building",
    icon: "road",
    summary: conceptText(
      "Each tile along it takes half a movement point, whatever the ground, for units and for [[supply]]. Laid a tile a turn and paid for at once, dearer over hills, ice and forests, never over mountains. Any [[nation]] can use it. A [[settlement]] has its own to its districts.",
    ),
  },
  outpost: {
    id: "outpost",
    title: "Outpost",
    kind: "Building",
    icon: "outpost",
    summary: conceptText(
      "Stands on its own, two tiles or more from any [[settlement]], on empty ground in [[supply]]: it holds its tile, watches around itself, and stops when cut off. An enemy can [[capture]] it. Some buildings go with one, on a tile next to it. Each outpost a [[nation]] has makes the next dearer.",
    ),
  },
  division: {
    id: "division",
    title: "Division",
    kind: "World",
    icon: "division",
    summary: conceptText(
      "Raised in a [[settlement]] from a colony up, out of its [[population]], with [[small_arms|small arms]], and [[vehicles]] for all but infantry and mountaineers. Only mountaineers get over mountains. Its companies [[attack]] and hold ground. Suppressed, one does neither until it recovers, a few a turn; lost, it has to be replaced, one a turn. Disbanded, a division gives back half the equipment it has left. Its [[upkeep]] is paid last.",
    ),
  },
  attack: {
    id: "attack",
    title: "Attack",
    kind: "Mechanic",
    icon: "attack",
    summary: conceptText(
      "A [[division]] can attack an enemy next to it once a turn, after moving or not, and moves no more once it has. The odds set what its companies count for against the enemy's: 0 between equals, 3 at three to one. Forests, hills, mountains, settlements, forts and being [[dug-in|dug in]] lower them, and tanks raise them on open ground. Chance then moves what comes of it by up to 2 either way.",
    ),
  },
  capture: {
    id: "capture",
    title: "Capture",
    kind: "Mechanic",
    icon: "territory",
    summary: conceptText(
      "A [[division]] with three companies or more fit to fight takes the enemy [[settlement]] it enters, which ends its move, with the land and buildings around. All works there are lost, some of its [[population]] leaves, and it gets another [[mayor]]. An [[outpost]] is taken as it stands.",
    ),
  },
  victory: {
    id: "victory",
    title: "Victory",
    kind: "Mechanic",
    icon: "territory",
    summary: conceptText(
      "A [[nation]] that loses its last [[settlement]] is out of the game, with its divisions and its [[outpost|outposts]]. The last nation left wins.",
    ),
  },
  "zone-of-control": {
    id: "zone-of-control",
    title: "Zone of control",
    kind: "Mechanic",
    icon: "defense",
    summary: conceptText(
      "The tiles next to a [[division]] with three companies or more fit to fight. An enemy that enters one goes no further that turn, and no [[supply]] of its [[nation]]'s gets through. A division that has just fallen back holds none.",
    ),
  },
  experience: {
    id: "experience",
    title: "Experience",
    kind: "Mechanic",
    icon: "experience",
    summary: conceptText(
      "What a [[division]] learns from the losses it inflicts and suffers, the enemies it destroys, and the [[settlement|settlements]], [[outpost|outposts]] and lairs it takes. Each tier it reaches gives it better odds in an [[attack]], and more. Chevrons tell its tier on the map, a rival's included. Recruits who replace a company it lost take a little of it away.",
    ),
  },
  "dug-in": {
    id: "dug-in",
    title: "Dug in",
    kind: "Mechanic",
    icon: "defense",
    summary: conceptText(
      "A [[division]] that spends a whole turn without moving or attacking digs in: the odds of an [[attack]] on it are 1 lower, until it does either again.",
    ),
  },
  upkeep: {
    id: "upkeep",
    title: "Upkeep",
    kind: "Mechanic",
    summary: conceptText(
      "What a building or a [[division]] costs every turn. The [[population]] comes first, then the buildings, and divisions last. Unpaid, a building stops, and a division gets by as if out of [[supply]].",
    ),
  },
  market: {
    id: "market",
    title: "Market",
    kind: "Mechanic",
    icon: "balance",
    summary: conceptText(
      "Trades [[metals]], [[oil]], [[uranium]], [[small_arms]] and [[vehicles]] for [[credits]], at once. Buying raises a price and selling lowers it, for your [[nation]] alone, and each eases back a little every turn. Selling brings in far less than buying costs.",
    ),
  },
  research: {
    id: "research",
    title: "Research",
    kind: "Mechanic",
    icon: "research",
    summary: conceptText(
      "What a [[nation]] learns, one technology after the other: better buildings, new [[division|divisions]], and more out of what it has. Its [[population|people]] make a few points a turn, laboratories many more. With nothing to research, they are lost.",
    ),
  },
  event: {
    id: "event",
    title: "Event",
    kind: "Mechanic",
    icon: "notifications",
    summary: conceptText(
      "Something that happens to a [[nation]], and has to be answered before the turn ends. What each option does is known beforehand, odds included. What it changes for a while shows on the [[settlement]] it changes.",
    ),
  },
  raiders: {
    id: "raiders",
    title: "Raiders",
    kind: "World",
    icon: "raid",
    summary: conceptText(
      "Bandits and aliens, who live in lairs and fight everyone, each other included. They come in groups, and a [[nation]] is told a few turns ahead. An empty [[settlement]] they enter is sacked: some of its [[population]] leaves, and part of the stockpiles and a building are gone. An [[outpost]] is razed. They grow stronger with time, bandits with the riches of the nation next to them, aliens with its industry. Bandits can be paid to leave a nation alone for a while, aliens cannot. Strong raiders guard each lair, too much for a scout. A [[division]] that gets past them and enters it clears it, for a reward, and no other comes near a settlement or an outpost.",
    ),
  },
  settlement: {
    id: "settlement",
    title: "Settlement",
    kind: "World",
    icon: "settlement",
    summary: conceptText(
      "Where a [[nation]]'s [[population]] lives. With enough of it, a foothold can be raised to a colony, a town, then a city: more [[housing]], for more [[electricity]] every turn. Its level and its people let it have more districts, on the tiles next to it, then on those around them. An enemy that enters it [[capture|takes it]].",
    ),
  },
  "fission-reactor": {
    id: "fission-reactor",
    title: "Fission reactor",
    kind: "Building",
    summary: conceptText(
      "Burns [[uranium]] into electricity each turn. Costs credits in [[upkeep]]; goes cold the turn there is none left.",
    ),
  },
  deposit: {
    id: "deposit",
    title: "Deposit",
    kind: "World",
    summary: conceptText(
      "A tile's hoard of [[water]], [[metals]], [[oil]] or [[uranium]], mined down a little every turn until it is gone.",
    ),
  },
  "fog-of-war": {
    id: "fog-of-war",
    title: "Fog of war",
    kind: "Mechanic",
    icon: "map",
    summary: conceptText(
      "What a [[nation]] cannot see right now. Explored once, a tile stays on the map as it was last seen.",
    ),
  },
  nation: {
    id: "nation",
    title: "Nation",
    kind: "World",
    summary: conceptText(
      "A player, human or not: its [[settlement|settlements]], units, stockpiles and [[stability]]. The last one left has the [[victory]].",
    ),
  },
};

/** The lookup the concept cards take, for anything in the game to open a chain. */
export const lookupGameConcept = (id: ConceptId): GameConcept | undefined => GAME_CONCEPTS[id as GameConceptId];
