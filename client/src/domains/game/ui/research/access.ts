import { getContext, setContext } from "svelte";

import type { ResearchView } from "../../state/research";

/**
 * Research as any order it holds back reaches it: given once to everything the game's view shows, like the market is
 * (see `market/access.ts`).
 */
export type ResearchAccess = {
  /** `null` in a scenario without any. */
  readonly research: ResearchView | null;
  /** Research these, one after the other, and nothing else: settled once what it changed shows. */
  order: (queue: readonly string[]) => Promise<void>;
  /** Open the research screen on a technology. */
  show: (technology: string) => void;
};

const KEY = Symbol("research");

export const giveResearchAccess = (access: ResearchAccess): ResearchAccess => setContext(KEY, access);

/** Nothing outside of a game, as in a story: orders then only tell what they need. */
export const researchAccess = (): ResearchAccess | undefined => getContext<ResearchAccess | undefined>(KEY);
