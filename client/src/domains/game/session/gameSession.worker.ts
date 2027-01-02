import type {
  BuildingsBuffers,
  DepositsBuffers,
  GameEvent,
  GameSessionRequest,
  GameSessionResponse,
  ProjectionMeta,
  ReachableData,
  SettlementsBuffers,
  TurnPhase,
  TurnRefusal,
  UnitsBuffers,
  WorldDeltaData,
  WorldProjection,
  WorldSnapshotData,
} from "./protocol";

// Imported lazily, like in `planet.worker.ts`: instantiating the WASM bridge relies on top-level
// await, during which a module worker already receives messages, before `onmessage` would be set.
const bridge = import("../../../../../wasm-pkg");

type Bridge = Awaited<typeof bridge>;
// not `InstanceType`: the bridge's constructor is private, a session only comes from `newGame`
type Session = ReturnType<Bridge["GameSession"]["newGame"]>;

/**
 * The session lives here, and only here.
 *
 * It is long-lived and stateful: unlike the planet generator, it is never terminated to interrupt
 * it, because its state *is* the game. Cancelling a turn is a message read between two steps.
 */
let session: Session | null = null;

/** Set the moment a cancellation arrives, read between two steps of the turn loop. */
let cancelRequested = false;

/** Requests are handled one after another, so that two of them never touch the session at once. */
let queue: Promise<void> = Promise.resolve();

const respond = (response: GameSessionResponse, transfer: Transferable[] = []) => postMessage(response, { transfer });

/** Let the worker dispatch the messages waiting in its inbox, a cancellation among them. */
const yieldToMessages = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

const requireSession = (): Session => {
  if (!session) {
    throw new Error("no game session was started.");
  }
  return session;
};

const parseMeta = (json: string): ProjectionMeta => JSON.parse(json) as ProjectionMeta;

/** Every buffer of a projection, so that they are moved to the main thread rather than copied. */
const buffersOf = (projection: WorldProjection): Transferable[] => {
  const entities = (
    units: UnitsBuffers,
    settlements: SettlementsBuffers,
    buildings: BuildingsBuffers,
    deposits: DepositsBuffers,
  ) => [
    units.ids.buffer,
    units.tiles.buffer,
    units.owners.buffer,
    units.companies.buffer,
    units.suppressed.buffer,
    units.lost.buffer,
    units.kinds.buffer,
    units.movementLeft.buffer,
    units.turnsUnsupplied.buffer,
    units.states.buffer,
    settlements.ids.buffer,
    settlements.tiles.buffer,
    settlements.owners.buffer,
    settlements.stages.buffer,
    buildings.ids.buffer,
    buildings.tiles.buffer,
    buildings.owners.buffer,
    buildings.kinds.buffer,
    buildings.levels.buffer,
    buildings.states.buffer,
    buildings.turnsLeft.buffer,
    buildings.turnsTotal.buffer,
    deposits.ids.buffer,
    deposits.tiles.buffer,
    deposits.resources.buffer,
    deposits.levels.buffer,
    deposits.quantities.buffer,
    deposits.recharges.buffer,
    deposits.turnsLeft.buffer,
  ];
  if (projection.kind === "full") {
    const { snapshot } = projection;
    return [
      snapshot.terrain.buffer,
      snapshot.vegetation.buffer,
      snapshot.elevations.buffer,
      snapshot.visibility.buffer,
      snapshot.tileOwner.buffer,
      snapshot.tileSphere.buffer,
      snapshot.tileFlags.buffer,
      snapshot.tileRoads.buffer,
      ...entities(snapshot.units, snapshot.settlements, snapshot.buildings, snapshot.deposits),
    ];
  }
  const { delta } = projection;
  return [
    delta.tileIndices.buffer,
    delta.terrain.buffer,
    delta.vegetation.buffer,
    delta.elevations.buffer,
    delta.visibility.buffer,
    delta.tileOwner.buffer,
    delta.tileSphere.buffer,
    delta.tileFlags.buffer,
    delta.tileRoads.buffer,
    delta.unitsRemoved.buffer,
    delta.settlementsRemoved.buffer,
    delta.buildingsRemoved.buffer,
    ...entities(delta.units, delta.settlements, delta.buildings, delta.deposits),
  ];
};

const readSnapshot = (view: {
  meta: string;
  columns: number;
  rows: number;
  terrain: Uint8Array;
  vegetation: Uint8Array;
  elevations: Int16Array;
  visibility: Uint8Array;
  tileOwner: Uint16Array;
  tileSphere: Uint16Array;
  tileFlags: Uint8Array;
  tileRoads: Uint8Array;
  unitIds: Uint32Array;
  unitTiles: Uint32Array;
  unitOwners: Uint16Array;
  unitCompanies: Uint8Array;
  unitSuppressed: Uint8Array;
  unitLost: Uint8Array;
  unitKinds: Uint8Array;
  unitMovementLeft: Uint8Array;
  unitTurnsUnsupplied: Uint8Array;
  unitTiers: Uint8Array;
  unitExperience: Uint32Array;
  unitStates: Uint8Array;
  settlementIds: Uint32Array;
  settlementTiles: Uint32Array;
  settlementOwners: Uint16Array;
  settlementStages: Uint8Array;
  buildingIds: Uint32Array;
  buildingTiles: Uint32Array;
  buildingOwners: Uint16Array;
  buildingKinds: Uint8Array;
  buildingLevels: Uint8Array;
  buildingStates: Uint8Array;
  buildingTurnsLeft: Uint16Array;
  buildingTurnsTotal: Uint16Array;
  depositIds: Uint32Array;
  depositTiles: Uint32Array;
  depositResources: Uint8Array;
  depositLevels: Uint8Array;
  depositQuantities: Uint32Array;
  depositRecharges: Uint32Array;
  depositTurnsLeft: Uint16Array;
}): WorldSnapshotData => ({
  // every getter copies out of the WASM memory: read each one exactly once
  meta: parseMeta(view.meta),
  columns: view.columns,
  rows: view.rows,
  terrain: view.terrain,
  vegetation: view.vegetation,
  elevations: view.elevations,
  visibility: view.visibility,
  tileOwner: view.tileOwner,
  tileSphere: view.tileSphere,
  tileFlags: view.tileFlags,
  tileRoads: view.tileRoads,
  units: readUnits(view),
  settlements: {
    ids: view.settlementIds,
    tiles: view.settlementTiles,
    owners: view.settlementOwners,
    stages: view.settlementStages,
  },
  buildings: readBuildings(view),
  deposits: readDeposits(view),
});

const readUnits = (view: {
  unitIds: Uint32Array;
  unitTiles: Uint32Array;
  unitOwners: Uint16Array;
  unitCompanies: Uint8Array;
  unitSuppressed: Uint8Array;
  unitLost: Uint8Array;
  unitKinds: Uint8Array;
  unitMovementLeft: Uint8Array;
  unitTurnsUnsupplied: Uint8Array;
  unitTiers: Uint8Array;
  unitExperience: Uint32Array;
  unitStates: Uint8Array;
}): UnitsBuffers => ({
  ids: view.unitIds,
  tiles: view.unitTiles,
  owners: view.unitOwners,
  companies: view.unitCompanies,
  suppressed: view.unitSuppressed,
  lost: view.unitLost,
  kinds: view.unitKinds,
  movementLeft: view.unitMovementLeft,
  turnsUnsupplied: view.unitTurnsUnsupplied,
  tiers: view.unitTiers,
  experience: view.unitExperience,
  states: view.unitStates,
});

const readBuildings = (view: {
  buildingIds: Uint32Array;
  buildingTiles: Uint32Array;
  buildingOwners: Uint16Array;
  buildingKinds: Uint8Array;
  buildingLevels: Uint8Array;
  buildingStates: Uint8Array;
  buildingTurnsLeft: Uint16Array;
  buildingTurnsTotal: Uint16Array;
}): BuildingsBuffers => ({
  ids: view.buildingIds,
  tiles: view.buildingTiles,
  owners: view.buildingOwners,
  kinds: view.buildingKinds,
  levels: view.buildingLevels,
  states: view.buildingStates,
  turnsLeft: view.buildingTurnsLeft,
  turnsTotal: view.buildingTurnsTotal,
});

const readDeposits = (view: {
  depositIds: Uint32Array;
  depositTiles: Uint32Array;
  depositResources: Uint8Array;
  depositLevels: Uint8Array;
  depositQuantities: Uint32Array;
  depositRecharges: Uint32Array;
  depositTurnsLeft: Uint16Array;
}): DepositsBuffers => ({
  ids: view.depositIds,
  tiles: view.depositTiles,
  resources: view.depositResources,
  levels: view.depositLevels,
  quantities: view.depositQuantities,
  recharges: view.depositRecharges,
  turnsLeft: view.depositTurnsLeft,
});

const readDelta = (view: {
  meta: string;
  tileIndices: Uint32Array;
  terrain: Uint8Array;
  vegetation: Uint8Array;
  elevations: Int16Array;
  visibility: Uint8Array;
  tileOwner: Uint16Array;
  tileSphere: Uint16Array;
  tileFlags: Uint8Array;
  tileRoads: Uint8Array;
  unitIds: Uint32Array;
  unitTiles: Uint32Array;
  unitOwners: Uint16Array;
  unitCompanies: Uint8Array;
  unitSuppressed: Uint8Array;
  unitLost: Uint8Array;
  unitKinds: Uint8Array;
  unitMovementLeft: Uint8Array;
  unitTurnsUnsupplied: Uint8Array;
  unitTiers: Uint8Array;
  unitExperience: Uint32Array;
  unitStates: Uint8Array;
  unitsRemoved: Uint32Array;
  settlementIds: Uint32Array;
  settlementTiles: Uint32Array;
  settlementOwners: Uint16Array;
  settlementStages: Uint8Array;
  settlementsRemoved: Uint32Array;
  buildingIds: Uint32Array;
  buildingTiles: Uint32Array;
  buildingOwners: Uint16Array;
  buildingKinds: Uint8Array;
  buildingLevels: Uint8Array;
  buildingStates: Uint8Array;
  buildingTurnsLeft: Uint16Array;
  buildingTurnsTotal: Uint16Array;
  buildingsRemoved: Uint32Array;
  depositIds: Uint32Array;
  depositTiles: Uint32Array;
  depositResources: Uint8Array;
  depositLevels: Uint8Array;
  depositQuantities: Uint32Array;
  depositRecharges: Uint32Array;
  depositTurnsLeft: Uint16Array;
}): WorldDeltaData => ({
  meta: parseMeta(view.meta),
  tileIndices: view.tileIndices,
  terrain: view.terrain,
  vegetation: view.vegetation,
  elevations: view.elevations,
  visibility: view.visibility,
  tileOwner: view.tileOwner,
  tileSphere: view.tileSphere,
  tileFlags: view.tileFlags,
  tileRoads: view.tileRoads,
  units: readUnits(view),
  unitsRemoved: view.unitsRemoved,
  settlements: {
    ids: view.settlementIds,
    tiles: view.settlementTiles,
    owners: view.settlementOwners,
    stages: view.settlementStages,
  },
  settlementsRemoved: view.settlementsRemoved,
  buildings: readBuildings(view),
  buildingsRemoved: view.buildingsRemoved,
  deposits: readDeposits(view),
});

/** Hand over everything the simulation buffered, so the UI log never lags behind the turn. */
const flushEvents = (current: Session) => {
  const events = JSON.parse(current.drainEvents()) as GameEvent[];
  if (events.length > 0) {
    respond({ type: "events", events });
  }
};

/**
 * Resolve a turn, one bounded step at a time.
 *
 * This loop *is* the notification channel: the simulation never calls back into JavaScript, it just
 * returns after each slice of work and lets this decide what to do next - post progress, flush
 * events, or stop because a cancellation came in.
 */
const resolveTurn = async (id: number) => {
  const current = requireSession();
  cancelRequested = false;
  const refusal = current.beginTurn();
  if (refusal !== undefined) {
    respond({ type: "turnRefused", id, refusal: JSON.parse(refusal) as TurnRefusal });
    return;
  }

  for (;;) {
    const step = current.step();
    let done: boolean;
    let idle: boolean;
    let phase: TurnPhase;
    let percent: number;
    let turn: number;
    let version: number;
    try {
      ({ done, idle, percent, turn, version } = step);
      phase = step.phase as TurnPhase;
    } finally {
      step.free();
    }

    flushEvents(current);

    if (idle) {
      respond({ type: "error", id, message: "the session stopped resolving mid-turn." });
      return;
    }
    if (done) {
      respond({ type: "turnComplete", id, turn, version });
      return;
    }
    respond({ type: "progress", phase, percent });

    if (cancelRequested) {
      cancelRequested = false;
      // the world is left between two phases, which is a consistent place to be: sending `endTurn`
      // again picks the resolution up where it stopped
      respond({ type: "turnCancelled", id });
      return;
    }
    await yieldToMessages();
  }
};

const handle = async (request: GameSessionRequest) => {
  switch (request.type) {
    case "start": {
      const { GameSession } = await bridge;
      session?.free();
      // gone, even if the next one is refused: a script to correct, and the game is started again
      session = null;
      session = GameSession.newGame(JSON.stringify(request.settings));
      flushEvents(session);
      respond({
        type: "ready",
        id: request.id,
        localPlayer: session.localPlayer,
        turn: session.turn,
        version: session.version,
      });
      return;
    }
    case "submit": {
      const current = requireSession();
      const rejection = current.submit(JSON.stringify(request.command));
      flushEvents(current);
      if (rejection === undefined) {
        respond({ type: "accepted", id: request.id, version: current.version });
      } else {
        respond({ type: "rejected", id: request.id, rejection: JSON.parse(rejection) });
      }
      return;
    }
    case "endTurn":
      await resolveTurn(request.id);
      return;
    case "reachable": {
      const view = requireSession().reachable(request.viewer, request.unit);
      if (!view) {
        respond({ type: "reachable", id: request.id, reach: null });
        return;
      }
      let reach: ReachableData;
      try {
        reach = { tiles: view.tiles, costs: view.costs, parents: view.parents };
      } finally {
        view.free();
      }
      respond({ type: "reachable", id: request.id, reach }, [
        reach.tiles.buffer,
        reach.costs.buffer,
        reach.parents.buffer,
      ]);
      return;
    }
    case "unitOrders": {
      const orders = requireSession().unitOrders(request.viewer, request.unit);
      respond({ type: "unitOrders", id: request.id, orders: orders === undefined ? null : JSON.parse(orders) });
      return;
    }
    case "supplyBrought": {
      const tiles = requireSession().supplyBrought(request.viewer, request.tile, request.range);
      respond({ type: "supplyBrought", id: request.id, tiles }, [tiles.buffer]);
      return;
    }
    case "roadGround": {
      const ground = requireSession().roadGround(request.viewer);
      respond({ type: "roadGround", id: request.id, ground }, [ground.buffer]);
      return;
    }
    case "roadRoute": {
      const route = requireSession().roadRoute(request.viewer, request.stops);
      respond({ type: "roadRoute", id: request.id, route: route === undefined ? null : JSON.parse(route) });
      return;
    }
    case "snapshot": {
      const view = requireSession().snapshot(request.viewer, request.wholeMap);
      let projection: WorldProjection;
      try {
        projection = { kind: "full", snapshot: readSnapshot(view) };
      } finally {
        view.free();
      }
      respond({ type: "projection", id: request.id, projection }, buffersOf(projection));
      return;
    }
    case "project": {
      const view = requireSession().project(request.viewer, request.since, request.wholeMap);
      let projection: WorldProjection;
      try {
        const full = view.takeFull();
        if (full) {
          try {
            projection = { kind: "full", snapshot: readSnapshot(full) };
          } finally {
            full.free();
          }
        } else {
          const delta = view.takeDelta();
          if (!delta) {
            throw new Error("the projection held neither a snapshot nor a delta.");
          }
          try {
            projection = { kind: "delta", delta: readDelta(delta) };
          } finally {
            delta.free();
          }
        }
      } finally {
        view.free();
      }
      respond({ type: "projection", id: request.id, projection }, buffersOf(projection));
      return;
    }
  }
};

onmessage = ({ data: request }: MessageEvent<GameSessionRequest>) => {
  // read out of band: queueing it would put it behind the very turn it is meant to stop
  if (request.type === "cancelTurn") {
    cancelRequested = true;
    return;
  }
  queue = queue.then(() =>
    handle(request).catch((error: unknown) =>
      respond({
        type: "error",
        id: request.id,
        message: error instanceof Error ? error.message : String(error),
      }),
    ),
  );
};
