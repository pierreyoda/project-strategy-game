import { RoadGround, type RoadPlan, type RoadRoute } from "../session/protocol";

/** What the tool asks the simulation: where roads can go is its to say, and which way is best. */
export type RoadQuestions = {
  /** What each tile of the map is to a road, as `RoadGround` values. */
  ground: () => Promise<Uint8Array>;
  /** The best road through some tiles, the first being where it starts. */
  route: (stops: readonly number[]) => Promise<RoadRoute | null>;
};

/** The road being laid out, as the map and the panels show it. */
export type RoadToolState = {
  readonly on: boolean;
  /** Per tile, `RoadGround` values: `null` until the simulation has answered. */
  readonly ground: Uint8Array | null;
  /** Where the road starts: `null` until it is picked. */
  readonly start: number | null;
  /** Where the road drawn ends: under the pointer for as long as no end is picked. */
  readonly end: number | null;
  /** Whether that end was picked, and stays when the pointer goes. */
  readonly settled: boolean;
  /** The road drawn, and what it asks: the last one found, while the next is being looked for. */
  readonly plan: RoadPlan | null;
  /** Whether `plan` is the road through the tiles picked now, for it to be ordered. */
  readonly ready: boolean;
  /** Why there is no road through the tiles picked. */
  readonly refusal: string | null;
  /** The tile under the pointer, when no road can go there, with what it is. */
  readonly barred: { tile: number; ground: RoadGround } | null;
};

/**
 * Laying a road out on the map: where it starts, the tiles it passes by, where it ends, and the way the
 * simulation finds through them. The order itself is `activeGame`'s to give.
 */
export type RoadTool = RoadToolState & {
  open: () => void;
  close: () => void;
  /** Pick a tile: the start, then the end, or one to pass by. Another end replaces the first. */
  pick: (tile: number, passBy: boolean) => void;
  /** The tile under the pointer, `null` once it leaves the map. */
  hover: (tile: number | null) => void;
  /** Forget the road, and pick another start. */
  drop: () => void;
  /** One step back: forget the road, or without any, put the tool away. */
  back: () => void;
  /** The world has changed: ask again. */
  refresh: () => void;
};

const sameStops = (first: readonly number[], second: readonly number[]) =>
  first.length === second.length && first.every((stop, index) => stop === second[index]);

export const createRoadTool = (ask: RoadQuestions): RoadTool => {
  let on = $state(false);
  let ground = $state.raw<Uint8Array | null>(null);
  let start = $state<number | null>(null);
  let passed = $state.raw<readonly number[]>([]);
  let end = $state<number | null>(null);
  let over = $state<number | null>(null);
  /** The latest answer, with what was asked, and of which world. */
  let answer = $state.raw<{ stops: readonly number[]; world: number; route: RoadRoute | null } | null>(null);
  /** Counts the worlds the tool was told of: what was answered of an older one is asked again. */
  let world = $state(0);

  /** One question at a time: the pointer goes over tiles faster than ways are found on a large map. */
  let asking = false;

  const takesRoad = (tile: number) => ground !== null && ground[tile] <= RoadGround.Start;

  /** The tiles the road goes through, as things stand: fewer than two make no road. */
  const stops = $derived.by((): readonly number[] => {
    if (!on || start === null) {
      return [];
    }
    const chosen = [start, ...passed];
    const last = end ?? (over !== null && takesRoad(over) ? over : null);
    return last === null || last === chosen[chosen.length - 1] ? chosen : [...chosen, last];
  });
  const current = $derived(answer !== null && answer.world === world && sameStops(answer.stops, stops));
  const plan = $derived(answer?.route?.kind === "plan" && stops.length > 1 ? answer.route : null);

  const findWay = async () => {
    if (asking) {
      return;
    }
    asking = true;
    try {
      // what was asked may no longer be what is wanted once it is answered
      while (stops.length > 1 && !current) {
        const asked = { stops, world };
        const route = await ask.route(asked.stops);
        // shown even so, for the road to keep up with the pointer; but never once it was dropped
        answer = asked.stops[0] === start ? { ...asked, route } : null;
      }
      if (stops.length < 2) {
        answer = null;
      }
    } finally {
      asking = false;
    }
  };

  const drop = () => {
    start = null;
    passed = [];
    end = null;
    answer = null;
  };

  const close = () => {
    on = false;
    ground = null;
    drop();
  };

  const refresh = async () => {
    world++;
    if (!on) {
      return;
    }
    const asked = world;
    const surveyed = await ask.ground();
    if (asked !== world || !on) {
      return;
    }
    ground = surveyed;
    await findWay();
  };

  return {
    get on() {
      return on;
    },
    get ground() {
      return ground;
    },
    get start() {
      return start;
    },
    get end() {
      return stops.length > 1 ? stops[stops.length - 1] : null;
    },
    get settled() {
      return end !== null;
    },
    get plan() {
      return plan;
    },
    get ready() {
      return plan !== null && current;
    },
    get refusal() {
      return current && answer?.route?.kind === "refused" ? answer.route.reason : null;
    },
    get barred() {
      return on && ground !== null && over !== null && !takesRoad(over)
        ? { tile: over, ground: ground[over] as RoadGround }
        : null;
    },
    open: () => {
      on = true;
      void refresh();
    },
    close,
    pick: (tile, passBy) => {
      if (!on) {
        return;
      }
      // a finger comes down without having been over the tile first
      over = tile;
      if (!takesRoad(tile)) {
        return;
      }
      if (start === null) {
        if (ground?.[tile] === RoadGround.Start) {
          start = tile;
        }
      } else if (tile === (passed.at(-1) ?? start)) {
        return;
      } else if (passBy && end === null) {
        passed = [...passed, tile];
      } else {
        end = tile;
      }
      void findWay();
    },
    hover: (tile) => {
      over = tile;
      void findWay();
    },
    drop,
    back: () => (start === null ? close() : drop()),
    refresh: () => void refresh(),
  };
};
