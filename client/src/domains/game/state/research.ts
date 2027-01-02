import type { GameEvent, ProjectionMeta, ResearchMeta, TechnologyMeta, Unlock } from "../session/protocol";

/*
 * What the viewer can research and what it takes, for the interface to show and to order: the queue is the
 * simulation's to accept, by the very same rules (see `simulation/research.rs` in the `core` crate).
 */

/** What there is to research, and what the viewer has of it. */
export type ResearchView = {
  /** In the order the scenario defines them. */
  technologies: readonly TechnologyMeta[];
  own: ResearchMeta;
};

/** The viewer's research, `null` before a game, and in one without any. */
export const researchOf = (meta: ProjectionMeta | null): ResearchView | null => {
  const own = meta?.nations.find(({ id }) => id === meta.viewer)?.research;
  return meta && own ? { technologies: meta.technologies, own } : null;
};

/** The key opening the research screen and closing it, as its tooltip shows it. */
export const RESEARCH_HOTKEY = "T";

/** Whether a key press is the screen's: read as `isRoadKey` reads the road tool's. */
export const isResearchKey = (event: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey">): boolean =>
  !event.ctrlKey && !event.metaKey && !event.altKey && event.key.toUpperCase() === RESEARCH_HOTKEY;

/** Where a technology stands. */
export type TechnologyStatus =
  | "known"
  /** The one points go to. */
  | "current"
  | "queued"
  /** Everything it needs is known: it can be researched at once. */
  | "open"
  /** Something it needs is not. */
  | "closed";

const technologyNamed = ({ technologies }: ResearchView, id: string): TechnologyMeta | undefined =>
  technologies.find((technology) => technology.id === id);

export const statusOf = (research: ResearchView, { id, needs }: TechnologyMeta): TechnologyStatus => {
  const { known, queue } = research.own;
  if (known.includes(id)) {
    return "known";
  }
  if (queue.includes(id)) {
    return queue[0] === id ? "current" : "queued";
  }
  return needs.every((need) => known.includes(need)) ? "open" : "closed";
};

/** The points a technology still takes, 0 once it is known. */
export const leftOf = ({ own }: ResearchView, { id, cost }: TechnologyMeta): number =>
  own.known.includes(id) ? 0 : cost - (own.progress[id] ?? 0);

/** What is still to learn for a technology, itself last, like `Technologies::route_to`: nothing once it is known. */
export const routeTo = (research: ResearchView, id: string): TechnologyMeta[] => {
  const route = new Set<TechnologyMeta>();
  const add = (id: string) => {
    const technology = technologyNamed(research, id);
    if (technology && !route.has(technology) && !research.own.known.includes(id)) {
      route.add(technology);
      technology.needs.forEach(add);
    }
  };
  add(id);
  // a need is always of an earlier tier; the sort leaves those of one in the order they are defined
  return research.technologies
    .filter((technology) => route.has(technology))
    .sort((one, other) => one.tier - other.tier);
};

/** How many turns so many points take, at the pace of the next one: `null` when it gives none. */
const turnsFor = ({ own }: ResearchView, points: number): number | null =>
  // in hundredths, which add up exactly
  own.points > 0 ? Math.ceil(Math.round(points * 100) / Math.round(own.points * 100)) : null;

const sumOf = (research: ResearchView, technologies: readonly TechnologyMeta[]): number =>
  technologies.reduce((sum, technology) => sum + leftOf(research, technology), 0);

/** Those in the queue, one after the other. */
export const queueOf = (research: ResearchView): TechnologyMeta[] =>
  research.own.queue.flatMap((id) => technologyNamed(research, id) ?? []);

/**
 * How many turns from now a technology is known: when its turn comes for one in the queue, and else if it was
 * researched at once with all it needs. `null` when no points are made.
 */
export const turnsTo = (research: ResearchView, id: string): number | null => {
  const queue = queueOf(research);
  const place = queue.findIndex((queued) => queued.id === id);
  return turnsFor(research, sumOf(research, place < 0 ? routeTo(research, id) : queue.slice(0, place + 1)));
};

/** The queue with a technology first, after all it needs; what was there waits behind. */
export const researchedNow = (research: ResearchView, id: string): string[] => {
  const route = routeTo(research, id).map((technology) => technology.id);
  return [...route, ...research.own.queue.filter((queued) => !route.includes(queued))];
};

/** The queue with a technology last, after what it needs that was not in it. */
export const researchedLater = (research: ResearchView, id: string): string[] => {
  const { queue } = research.own;
  const route = routeTo(research, id).map((technology) => technology.id);
  return [...queue, ...route.filter((missing) => !queue.includes(missing))];
};

/** The queue without a technology, nor what waits for it. */
export const researchedWithout = (research: ResearchView, id: string): string[] => {
  const gone = new Set([id]);
  // what needs it always comes after it
  for (const { id: queued, needs } of queueOf(research)) {
    if (needs.some((need) => gone.has(need))) {
      gone.add(queued);
    }
  }
  return research.own.queue.filter((queued) => !gone.has(queued));
};

/** Whether nothing is being researched while something could be: what the turn makes would go to nothing. */
export const isIdle = (research: ResearchView): boolean =>
  research.own.queue.length === 0 &&
  research.technologies.some((technology) => statusOf(research, technology) === "open");

/** The technology an event says the viewer discovered, if it does. */
export const discoveryOf = (meta: ProjectionMeta, event: GameEvent): TechnologyMeta | null =>
  event.type === "technologyDiscovered" && event.nation === meta.viewer
    ? (meta.technologies.find(({ id }) => id === event.technology) ?? null)
    : null;

/** The technologies discovered together, and how many of them the player has read of. */
export type Discoveries = { technologies: readonly TechnologyMeta[]; read: number };

export const NO_DISCOVERIES: Discoveries = { technologies: [], read: 0 };

/** One of them, for the player to be told of it. */
export type DiscoveryReport = {
  technology: TechnologyMeta;
  /** Which one it is, from 1, and how many they are. */
  place: number;
  count: number;
  /** What the next one is called, `null` for the last. */
  next: string | null;
};

/** The first the player has not read of, `null` once they have of them all. */
export const discoveryReportOf = ({ technologies, read }: Discoveries): DiscoveryReport | null => {
  const technology = technologies.at(read);
  return technology
    ? { technology, place: read + 1, count: technologies.length, next: technologies.at(read + 1)?.name ?? null }
    : null;
};

/** With the one reported read of: after the last, those to come are counted anew. */
export const afterReport = ({ technologies, read }: Discoveries): Discoveries =>
  read + 1 < technologies.length ? { technologies, read: read + 1 } : NO_DISCOVERIES;

/** What keeps something from being ordered: a technology to learn first. */
export type Lock = {
  /** Its ID, and what it is called. */
  technology: string;
  name: string;
  status: TechnologyStatus;
  /** How many turns from now it is known, or would be if it was queued now. */
  turns: number | null;
};

const unlocks = ({ unlocks }: TechnologyMeta, wanted: Unlock): boolean =>
  unlocks.some(
    (unlock) =>
      unlock.template === wanted.template &&
      unlock.type === wanted.type &&
      (unlock.type !== "building" || wanted.type !== "building" || unlock.level === wanted.level),
  );

/** What is being researched, for the toolbar: how much of it is done, and for how long yet. */
export type Project = { name: string; done: number; cost: number; turns: number | null };

/** `null` with nothing in the queue. */
export const projectOf = (research: ResearchView): Project | null => {
  const current = queueOf(research).at(0);
  return current
    ? {
        name: current.name,
        done: research.own.progress[current.id] ?? 0,
        cost: current.cost,
        turns: turnsTo(research, current.id),
      }
    : null;
};

/** Whether there is nothing left to learn. */
export const isLearned = ({ technologies, own }: ResearchView): boolean =>
  technologies.every(({ id }) => own.known.includes(id));

/** What keeps the viewer from having a level of a building or a division, `null` when nothing does. */
export const lockOn = (meta: ProjectionMeta, wanted: Unlock): Lock | null => {
  const research = researchOf(meta);
  const technology = research?.technologies.find((technology) => unlocks(technology, wanted));
  if (!research || !technology || research.own.known.includes(technology.id)) {
    return null;
  }
  const { id, name } = technology;
  const queue = researchedLater(research, id);
  const turns = turnsTo({ ...research, own: { ...research.own, queue } }, id);
  return { technology: id, name, status: statusOf(research, technology), turns };
};
