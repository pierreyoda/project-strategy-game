<script lang="ts" module>
  import { type ComponentProps, type Snippet, onDestroy, onMount, tick } from "svelte";

  import Button from "../../../shared/ui/Button.svelte";
  import { SETTLEMENT_STAGE_NAMES } from "../../map/entities";
  import type { OffsetCoords } from "../../map/hexMap";
  import { TERRAIN_NAMES, type TerrainKind, isExplored } from "../../map/terrain";
  import { formatQuantity } from "../resources";
  import {
    type GameEvent,
    NO_NATION,
    type SettlementPage,
    TURN_PHASE_NAMES,
    TileVisibility,
  } from "../session/protocol";
  import { type GameLogEntry, createActiveGame } from "../state/activeGame.svelte";
  import type { AlertPlaceView, OpenPlaces } from "../state/alerts";
  import { lensForKey } from "../state/lens";
  import { isRoadKey, roadHint } from "../state/roads";
  import { type TileView, settlementGroundOf, tileDetailsOf } from "../state/tileDetails";
  import AlertRow from "./alerts/AlertRow.svelte";
  import BuildPanel from "./BuildPanel.svelte";
  import { createConceptChain } from "./concepts/chain.svelte";
  import ConceptChain from "./concepts/ConceptChain.svelte";
  import PeopleBreakdown from "./concepts/PeopleBreakdown.svelte";
  import ResourceBreakdown from "./concepts/ResourceBreakdown.svelte";
  import GameView from "./GameView.svelte";
  import GridPanel from "./grid/GridPanel.svelte";
  import { heldText } from "./grid/gridText";
  import LensPanel from "./LensPanel.svelte";
  import { nationColor } from "../nations";
  import InspectorBar from "./inspector/InspectorBar.svelte";
  import RoadBar from "./road/RoadBar.svelte";
  import { ringSizeOf } from "./settlement/ringSize";
  import SettlementDock from "./settlement/SettlementDock.svelte";
  import { depositSummary } from "./tile/depositSummary";
  import GameToolbar from "./toolbar/GameToolbar.svelte";
  import UnitPanel from "./UnitPanel.svelte";

  /** How many lines of the turn log are shown at once. */
  const LOG_SHOWN = 8;
  /** Why a panel's orders wait: the turn is being resolved, and orders are the next turn's. */
  const WHILE_RESOLVING = "Wait for the turn to resolve";

  const VISIBILITY_NAMES: Record<number, string> = {
    [TileVisibility.Unexplored]: "Unexplored",
    [TileVisibility.Fogged]: "Out of sight",
    [TileVisibility.Visible]: "In sight",
  };

  /** Whether a key press is typing into a field, which no hotkey should take from it. */
  const isTyping = (target: EventTarget | null): boolean =>
    target instanceof HTMLElement &&
    (target.isContentEditable ||
      target.tagName === "INPUT" ||
      target.tagName === "TEXTAREA" ||
      target.tagName === "SELECT");

  /**
   * What an event reads like in the turn log, or `null` for the ones not worth a line - or not the
   * viewer's to read.
   */
  const describeEvent = (event: GameEvent, viewer: number): string | null => {
    switch (event.type) {
      case "turnStarted":
        return `— Turn ${event.turn} —`;
      case "log":
        return event.message;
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

  /** Every word the player reads of the turn log is decided here, not in `activeGame`. */
  const describe = (entry: GameLogEntry, viewer: number): string | null => {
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
</script>

<script lang="ts">
  type GameSessionViewProps = {
    /** What leads out of the game, in the corner across from the turn's controls. */
    menu?: Snippet;
  };
  const { menu }: GameSessionViewProps = $props();

  const game = createActiveGame();
  /** The concept cards of the whole view: one chain, whatever opened it. */
  const concepts = createConceptChain();

  let hoveredTile = $state<OffsetCoords | null>(null);

  /** Where a panel last sent the camera: a new object each time, for it to go there again. */
  let framing = $state.raw<ComponentProps<typeof GameView>["framing"]>(null);
  let dockWidth = $state(0);

  const startNewGame = () => {
    // a place in the last game: the map of the new one would open there rather than on its capital
    framing = null;
    void game.startNewGame();
  };

  const settlement = $derived(game.settlement);
  // primitives, so that neither the outlines nor the picture are made anew for a settlement that did not move
  const seat = $derived(settlement?.tile ?? null);
  const openTiles = $derived(settlement?.ring.map(({ details }) => details.index) ?? []);
  const rings = $derived(settlement?.rings ?? 1);
  const wanted = $derived(seat === null ? null : { tile: seat, ...ringSizeOf(rings) });
  let picture = $state.raw<HTMLCanvasElement | null>(null);

  const switchBuilding = (tile: TileView | null, on: boolean) => {
    if (tile?.details.building) {
      void game.orderSwitch([tile.details.building.id], on);
    }
  };

  /** Open a settlement in the dock, the map making way for it when the dock would hide it. */
  const openSettlement = async (id: number, tile?: number, page?: SettlementPage) => {
    game.openSettlement(id, tile, page);
    // the dock's width is known once it is there
    await tick();
    if (game.settlement) {
      framing = { tile: game.settlement.tile, insetLeft: dockWidth, unlessShown: true };
    }
  };

  /** Open the viewer's settlement standing on a tile, if any: what a double click does. */
  const openSettlementAt = ({ col, row }: OffsetCoords) => {
    // with the road tool out, both clicks were for the road
    if (!game.world || game.roadTool?.on) {
      return;
    }
    const tile = row * game.world.columns + col;
    const ground = settlementGroundOf(game.world, tile);
    if (ground?.as !== "seat") {
      return;
    }
    if (game.selected?.tile === tile) {
      // the unit there, which the first of the two clicks selected: they were for the settlement
      game.deselectUnit();
    }
    if (ground.settlement !== settlement?.id) {
      void openSettlement(ground.settlement);
    }
  };

  /** What is open of what alerts lead to: a click on one goes to the next. */
  const openPlaces = $derived<OpenPlaces>({
    panels: game.gridOpen ? ["electricity"] : [],
    settlement: settlement?.id ?? null,
    page: game.settlementPage,
  });

  /** Go where an alert leads. A panel already open closes, as with its figure in the toolbar. */
  const follow = (place: AlertPlaceView) => {
    if (place.type === "panel") {
      game.toggleGrid();
    } else {
      void openSettlement(place.settlement, undefined, place.page);
    }
  };

  /**
   * Escape closes the last thing opened: a concept card first, which the chain does on its own - read here
   * before it does, in the capture phase - then what `escape` says. The lenses have a key each, and so has the
   * road tool.
   */
  const onKeydown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && concepts.levels.length === 0) {
      game.escape();
      return;
    }
    if (event.repeat || isTyping(event.target) || !game.world) {
      return;
    }
    const lens = lensForKey(event);
    if (lens) {
      event.preventDefault();
      game.toggleLens(lens);
    } else if (isRoadKey(event)) {
      event.preventDefault();
      game.toggleRoadTool();
    }
  };

  const hovered = $derived.by(() => {
    const world = game.world;
    if (!world || !hoveredTile) {
      return null;
    }
    const index = hoveredTile.row * world.columns + hoveredTile.col;
    const terrain = world.terrain[index];
    // in the resource lens, the deposit the lens shows on the tile, if any
    const lens = game.lens;
    const deposit = lens.kind === "resources" ? tileDetailsOf(world, index).deposit : undefined;
    return {
      coords: hoveredTile,
      visibility: VISIBILITY_NAMES[world.visibility[index]] ?? "",
      // the terrain of a tile the viewer has never explored never left the simulation
      terrain: isExplored(terrain) ? TERRAIN_NAMES[terrain as TerrainKind] : "Unknown",
      elevation: world.elevations[index],
      owner: world.tileOwner[index],
      sphere: world.tileSphere[index],
      opens: [...world.settlements.values()].some(
        ({ id, tile, owner }) => tile === index && owner === game.viewer && id !== settlement?.id,
      ),
      deposit:
        deposit && lens.kind === "resources" && (lens.filter === "all" || lens.filter === deposit.resource)
          ? depositSummary(deposit)
          : null,
    };
  });

  const lines = $derived(
    game.log
      .map((entry) => describe(entry, game.viewer))
      // filtered before it is cut, so that the lines nobody reads do not crowd out the others
      .filter((line) => line !== null)
      .slice(-LOG_SHOWN),
  );

  onMount(() => void game.open());
  onDestroy(() => game.dispose());
</script>

<svelte:window onkeydowncapture={onKeydown} />

<div class="flex h-screen flex-col">
  {#if game.world}
    <GameToolbar
      turn={game.turn}
      resources={game.stocks}
      grid={game.grid}
      people={game.people}
      {concepts}
      onGrid={() => game.toggleGrid()}
    />
  {/if}

  <div class="relative min-h-0 flex-1">
    {#if game.map && game.world}
      <GameView
        map={game.map}
        world={game.world}
        dirtyTiles={game.dirtyTiles}
        entities={game.entities}
        constructions={game.constructions}
        roadWorks={game.roadWorks}
        roadSketch={game.roadSketch}
        deposits={game.deposits}
        focusTile={game.focusTile}
        cameraPlace={game.camera}
        onCamera={(place) => game.placeCamera(place)}
        selectedTile={game.selected?.tile ?? null}
        reach={game.reach}
        previewPath={game.previewPath}
        supplyPreview={game.supplyPreview}
        supplyMarks={game.supplyMarks}
        viewer={game.viewer}
        lens={game.lens}
        onTileHover={(tile) => {
          hoveredTile = tile;
          game.hoverTile(tile);
        }}
        onTileClick={(tile, shift) => void game.selectOrInspect(tile, shift)}
        onTileDoubleClick={openSettlementAt}
        onTileOrder={(tile) => void game.orderMove(tile)}
        {framing}
        inspectedTile={game.inspected?.details.index ?? null}
        handTile={game.inHand?.details.index ?? null}
        {openTiles}
        picture={wanted}
        onPicture={(painted) => (picture = painted)}
      />
    {:else}
      <p class="grid size-full place-items-center text-fg-muted">
        {game.starting ? "Generating the planet…" : "No game."}
      </p>
    {/if}

    {#if settlement && game.inHand}
      {@const { index } = game.inHand.details}
      <div class="dock" bind:clientWidth={dockWidth}>
        <SettlementDock
          seed={game.seed}
          {settlement}
          inHand={game.inHand}
          bind:section={() => game.settlementPage, (page) => game.showSettlementPage(page)}
          {picture}
          viewer={game.viewer}
          tint={nationColor(game.viewer)}
          chain={concepts}
          unavailable={game.slowTurn ? WHILE_RESOLVING : null}
          onPick={(tile) => game.showTile(tile)}
          onBuild={(template) => void game.orderBuild(index, template)}
          onDistrict={() => void game.orderDistrict(index)}
          onUpgrade={() => void game.orderUpgrade(index)}
          onSwitch={(on) => switchBuilding(game.inHand, on)}
          onDemolish={() => void game.orderDemolish(index)}
          onRaise={() => void game.orderRaise(settlement.id)}
          onDivision={(template) => void game.orderDivision(settlement.id, template)}
          onPreview={(range) => void game.previewSupply(index, range)}
          onLocate={() => (framing = { tile: settlement.tile, insetLeft: dockWidth })}
          onClose={() => game.closeSettlement()}
        />
      </div>
    {/if}

    {#if game.world}
      <!-- along the top of what the dock leaves: the alerts in the middle of the room the grid panel leaves in turn -->
      <div class="top" style:left={settlement ? `${dockWidth}px` : undefined}>
        <div class="flow">
          {#if game.alerts.length > 0}
            <div class="alerts">
              <AlertRow
                alerts={game.alerts}
                open={openPlaces}
                onFollow={follow}
                onPutAway={(alert) => game.putAway(alert)}
              />
            </div>
          {/if}
          {#if game.gridOpen}
            <div class="grid-panel">
              <GridPanel
                grid={game.grid}
                buildings={game.gridBuildings}
                outposts={game.outpostChanges}
                unavailable={game.slowTurn ? WHILE_RESOLVING : null}
                onSwitch={(buildings, on) => void game.orderSwitch(buildings, on)}
                onShow={(tile) => {
                  game.showTile(tile);
                  framing = { tile, insetLeft: settlement ? dockWidth : 0 };
                }}
                onClose={() => game.closeGrid()}
              />
            </div>
          {/if}
        </div>
      </div>
    {/if}

    <!-- one stack along the bottom: whatever opens under the rest lifts it, rather than covering it -->
    <div
      class="bottom"
      class:docked={settlement !== null}
      style:left={settlement ? `calc(${dockWidth}px + 0.75rem)` : undefined}
    >
      <div class="aside">
        {#if lines.length > 0}
          <ul class="log" aria-label="Turn log">
            {#each lines as line, index (`${index}-${line}`)}
              <li>{line}</li>
            {/each}
          </ul>
        {/if}
        <!-- the lenses in the corner, what is built on the map beside them, then the unit's panel -->
        <div class="corner">
          {#if game.selected}
            <UnitPanel
              selected={game.selected}
              viewer={game.viewer}
              hasNext={game.hasNextUnit}
              chain={concepts}
              unavailable={game.slowTurn ? WHILE_RESOLVING : null}
              onSkip={() => game.skipUnit()}
              onNext={() => game.nextUnit()}
              onDisband={() => void game.orderDisband()}
            />
          {/if}
          <div class="tools" class:crowded={game.selected !== null}>
            {#if game.roadTool}
              <BuildPanel road={game.roadTool.on} onRoad={() => game.toggleRoadTool()} />
            {/if}
            {#if game.world}
              <LensPanel
                lens={game.lens}
                nations={game.knownNations}
                viewer={game.viewer}
                onToggle={(kind) => game.toggleLens(kind)}
                onFilter={(filter) => game.filterResources(filter)}
              />
            {/if}
          </div>
        </div>
      </div>

      <div class="edge" class:inspecting={game.inspected !== null || game.roadDraft !== null}>
        <div class="line">
          {@render menu?.()}
          <div class="hint">
            {#if game.error}
              <span class="text-danger">{game.error}</span>
            {:else if game.slowTurn}
              <span class="text-fg-muted tabular-nums">
                {game.phase ? TURN_PHASE_NAMES[game.phase] : "Resolving"} · {game.percent}%
              </span>
            {:else if game.roadTool?.on}
              <span class="text-fg-muted">{roadHint(game.roadTool)}</span>
            {:else if game.selected}
              <span class="text-fg-muted">
                Right-click a highlighted tile to move the unit · Click it again for its tile{settlement ||
                game.inspected
                  ? ""
                  : " · Esc to deselect"}
              </span>
            {:else if hovered}
              <span class="text-fg-muted tabular-nums">
                ({hovered.coords.col}, {hovered.coords.row}) · {hovered.terrain} · {hovered.elevation} m ·
                {hovered.visibility}
                {#if hovered.owner !== NO_NATION}
                  · Nation {hovered.owner + 1}
                {:else if hovered.sphere !== NO_NATION}
                  · sphere of Nation {hovered.sphere + 1}
                {/if}
                {#if hovered.opens}
                  · Double-click to open it
                {/if}
                {#if hovered.deposit}
                  · <span class="text-fg">{hovered.deposit}</span>
                {/if}
              </span>
            {/if}
          </div>
        </div>

        {#if game.inspected}
          {@const { details, slot, figures } = game.inspected}
          <div class="inspector">
            <InspectorBar
              {details}
              {slot}
              {figures}
              viewer={game.viewer}
              tint={nationColor(game.viewer)}
              chain={concepts}
              unavailable={game.slowTurn ? WHILE_RESOLVING : null}
              onBuild={(template) => void game.orderBuild(details.index, template)}
              onDistrict={() => void game.orderDistrict(details.index)}
              onUpgrade={() => void game.orderUpgrade(details.index)}
              onSwitch={(on) => switchBuilding(game.inspected, on)}
              onDemolish={() => void game.orderDemolish(details.index)}
              onPreview={(range) => void game.previewSupply(details.index, range)}
              onOpen={(id) => void openSettlement(id, details.index)}
              onClose={() => game.closeInspection()}
            />
          </div>
        {/if}

        {#if game.roadDraft}
          <div class="inspector">
            <RoadBar
              draft={game.roadDraft}
              chain={concepts}
              unavailable={game.slowTurn ? WHILE_RESOLVING : null}
              onLay={() => void game.orderRoad()}
              onDrop={() => (game.roadTool?.start === null ? game.toggleRoadTool() : game.dropRoad())}
            />
          </div>
        {/if}

        <div class="controls">
          <!-- one in the place of the other, for the corner to keep its width: the inspector stands against it -->
          <div class="turn">
            <Button
              variant="primary"
              size="sm"
              icon="turn"
              class={{ invisible: game.slowTurn }}
              disabled={!game.world}
              onclick={() => void game.endTurn()}
            >
              End turn
            </Button>
            <Button size="sm" class={{ invisible: !game.slowTurn }} onclick={() => game.cancelTurn()}>Interrupt</Button>
          </div>
          <Button size="sm" disabled={game.starting || game.slowTurn} onclick={startNewGame}>New game</Button>
        </div>
      </div>
    </div>
  </div>
</div>

<!-- The viewer's own figures, which the concepts cannot know: a resource's card shows its stock as of this turn, the population's how many they are. -->
<ConceptChain
  chain={concepts}
  meta={(concept) =>
    concept.id === "population"
      ? formatQuantity(game.people.count)
      : concept.resource && heldText(concept.resource, game.stocks, game.grid)}
>
  {#snippet extra(concept)}
    {#if concept.id === "population"}
      <PeopleBreakdown people={game.people} />
    {:else if concept.resource}
      <ResourceBreakdown
        resource={concept.resource}
        stocks={game.stocks}
        grid={game.grid}
        outposts={game.outpostChanges}
        divisions={game.divisionUpkeep}
      />
    {/if}
  {/snippet}
</ConceptChain>

<style lang="postcss">
  @reference "../../../index.css";

  /* over the map, which stays the pointer's everywhere but on what the stack holds */
  .bottom {
    @apply pointer-events-none absolute inset-x-3 bottom-3 flex flex-col gap-3 text-sm;
    container-type: inline-size;
  }
  .corner > :global(:not(.tools)),
  .tools > :global(*),
  .log,
  .inspector,
  .line > :global(button),
  .controls {
    @apply pointer-events-auto;
  }

  .aside {
    @apply flex flex-wrap items-end gap-3;
  }
  .log {
    @apply flex max-w-96 min-w-0 flex-col gap-0.5 text-fg-muted;
    li {
      @apply bg-surface/70 px-2 py-0.5 backdrop-blur-sm;
    }
  }
  /* beside the dock, or on a short window with a tile inspected, the older lines make room for the map */
  .bottom.docked .log li:nth-last-child(n + 4) {
    @apply hidden;
  }
  @media (height < 48rem) {
    .bottom:has(.inspecting) .log li:nth-last-child(n + 4) {
      @apply hidden;
    }
  }
  .corner {
    @apply ml-auto flex flex-wrap items-end justify-end gap-3;
  }
  .tools {
    @apply flex flex-wrap items-end justify-end gap-3;
  }
  /* one over the other beside a unit's panel, which they would otherwise push over the middle of the map */
  @container (60rem <= width < 84rem) {
    .tools.crowded {
      @apply flex-col;
    }
  }

  /* the line of hints and the turn's controls, and between them the inspected tile or the road being planned when there
     is one: in the middle of the edge when there is room, else under them for the whole width */
  .edge {
    @apply grid items-end gap-x-3 gap-y-2;
    grid-template: "line controls" auto / minmax(0, 1fr) auto;
  }
  .edge.inspecting {
    grid-template:
      "line line line" auto
      ". inspector controls" auto / minmax(0, 1fr) auto minmax(max-content, 1fr);
  }
  .line {
    @apply flex items-center gap-3 self-center;
    grid-area: line;
  }
  .hint {
    @apply ml-auto bg-surface/70 px-2 py-0.5 text-right backdrop-blur-sm empty:hidden;
  }
  /* over the three columns, it must not widen any: that room is the inspected tile's */
  .edge.inspecting .line {
    @apply w-0 min-w-full;
  }
  .inspector {
    @apply min-w-0;
    grid-area: inspector;
  }
  .controls {
    @apply flex items-center justify-end gap-3;
    grid-area: controls;
  }
  .turn {
    @apply grid *:[grid-area:1/1];
  }
  @container (width < 68rem) {
    .edge.inspecting {
      grid-template:
        "line controls" auto
        "inspector inspector" auto / minmax(0, 1fr) auto;
    }
  }
  /* one over the other, off the middle of the map: that is where the unit just clicked often is */
  @container (width < 60rem) {
    .corner {
      @apply flex-col;
    }
  }
  /* what the dock leaves of a small window: everything one under the other, and only the last line of the log */
  @container (width < 36rem) {
    .edge,
    .edge.inspecting {
      grid-template: "line" auto "controls" auto "inspector" auto / minmax(0, 1fr);
    }
    .bottom.docked .log li:nth-last-child(n + 2) {
      @apply hidden;
    }
  }

  .dock {
    @apply absolute inset-y-0 left-0 z-5 max-w-full;
  }

  .top {
    @apply pointer-events-none absolute inset-0 z-10;
    container-type: inline-size;
  }
  .flow {
    @apply flex h-full flex-wrap content-start justify-end gap-x-3 px-3;
  }
  .alerts {
    @apply min-w-0 pt-2;
    flex: 1 1 10rem;
  }
  /* over the corner's panels when it is tall: what it asks comes first */
  .grid-panel {
    @apply pointer-events-auto mt-3 flex max-h-[calc(100%-4.5rem)];
  }
  /* no room for both side by side: the panel goes under the alerts, and is as much shorter */
  @container (width < 33.25rem) {
    .alerts + .grid-panel {
      @apply max-h-[calc(100%-8.25rem)];
    }
  }
</style>
