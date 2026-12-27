import { getContext, setContext } from "svelte";

import type { ResourceStock, StoredResource } from "../../resources";
import type { Deal, MarketMeta } from "../../session/protocol";

/**
 * The market as any order reaches it, to make up what it lacks: given once to everything the game's view shows,
 * rather than handed down through every panel there is between the two.
 */
export type MarketAccess = {
  /** `null` in a scenario without one. */
  readonly market: MarketMeta | null;
  readonly stocks: Record<StoredResource, ResourceStock>;
  /** Make a deal at once: settled once what it changed shows. */
  trade: (deal: Deal) => Promise<void>;
};

const KEY = Symbol("market");

export const giveMarketAccess = (access: MarketAccess): MarketAccess => setContext(KEY, access);

/** Nothing outside of a game, as in a story: orders then only tell what they lack. */
export const marketAccess = (): MarketAccess | undefined => getContext<MarketAccess | undefined>(KEY);
