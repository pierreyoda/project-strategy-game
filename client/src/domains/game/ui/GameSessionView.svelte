<script lang="ts" module>
  import { type ComponentProps, type Snippet, onDestroy, onMount, tick } from "svelte";

  import Button from "../../../shared/ui/Button.svelte";
  import type { OffsetCoords } from "../../map/hexMap";
  import { TERRAIN_NAMES, type TerrainKind, isExplored } from "../../map/terrain";
  import { formatQuantity } from "../resources";
  import { NO_NATION, type SettlementPage, TURN_PHASE_NAMES, TileVisibility } from "../session/protocol";
  import { createActiveGame } from "../state/activeGame.svelte";
  import type { AlertPlaceView, OpenPlaces } from "../state/alerts";
  import { lensForKey } from "../state/lens";
  import { isMarketKey } from "../state/market";
  import { isIdle, isResearchKey } from "../state/research";
  import { isRoadKey, roadHint } from "../state/roads";
  import { type TileView, settlementGroundOf, tileDetailsOf } from "../state/tileDetails";
  import AlertRow from "./alerts/AlertRow.svelte";
  import AttackCard from "./attack/AttackCard.svelte";
  import AttackSheet from "./attack/AttackSheet.svelte";
  import MapTools from "./MapTools.svelte";
  import CaptureCard from "./conquest/CaptureCard.svelte";
  import DebugPanel from "./DebugPanel.svelte";
  import EndingCard from "./conquest/EndingCard.svelte";
  import { createConceptChain } from "./concepts/chain.svelte";
  import ConceptChain from "./concepts/ConceptChain.svelte";
  import PeopleBreakdown from "./concepts/PeopleBreakdown.svelte";
  import ResourceBreakdown from "./concepts/ResourceBreakdown.svelte";
  import EventWindow from "./events/EventWindow.svelte";
  import TurnButton from "./events/TurnButton.svelte";
  import GameView from "./GameView.svelte";
  import GridPanel from "./grid/GridPanel.svelte";
  import { heldText } from "./grid/gridText";
  import LensPanel from "./LensPanel.svelte";
  import { giveMarketAccess } from "./market/access";
  import { giveResearchAccess } from "./research/access";
  import DiscoveryReport from "./research/DiscoveryReport.svelte";
  import MarketDesk from "./market/MarketDesk.svelte";
  import { nationColor, nationName } from "../nations";
  import InspectorBar from "./inspector/InspectorBar.svelte";
  import LairCard from "./raiders/LairCard.svelte";
  import SackReport from "./raiders/SackReport.svelte";
  import RoadBar from "./road/RoadBar.svelte";
  import { ringSizeOf } from "./settlement/ringSize";
  import SettlementDock from "./settlement/SettlementDock.svelte";
  import { depositSummary } from "./tile/depositSummary";
  import GameToolbar from "./toolbar/GameToolbar.svelte";
  import { logLineOf } from "./turnLog";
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
  giveMarketAccess({
    get market() {
      return game.market;
    },
    get stocks() {
      return game.stocks;
    },
    trade: (deal) => game.orderTrade(deal),
  });
  giveResearchAccess({
    get research() {
      return game.research;
    },
    order: (queue) => game.orderResearch(queue),
    show: (technology) => game.seekTechnology(technology),
  });

  /** Whether the map and its panels are out of reach, something being open over them. */
  const covered = $derived(
    game.marketOpen ||
      game.researchOpen ||
      game.eventShown ||
      game.sackReport !== null ||
      game.discoveryReport !== null,
  );

  let hoveredTile = $state<OffsetCoords | null>(null);

  /** Where a panel last sent the camera: a new object each time, for it to go there again. */
  let framing = $state.raw<ComponentProps<typeof GameView>["framing"]>(null);
  let lastSettlement = $state<number | null>(null);
  let dockWidth = $state(0);
  let debugOpen = $state(false);

  const startNewGame = () => {
    // a place in the last game: the map of the new one would open there rather than on its capital
    framing = null;
    lastSettlement = null;
    dismissed = null;
    void game.startNewGame();
  };

  const settlement = $derived(game.settlement);
  // The ring owns its selection. Mirror it in the bar without creating a second map selection.
  let dismissed = $state<number | null>(null);
  const dockedTile = $derived(
    game.settlementPage === "districts" &&
      !game.selected &&
      !game.roadTool?.on &&
      game.inHand?.details.index !== dismissed
      ? game.inHand
      : null,
  );
  /** What the bar describes: never a lair, which has a card of its own on the map. */
  const inspection = $derived(game.inspectedLair ? null : (game.inspected ?? dockedTile));
  const pickDistrict = (tile: number) => {
    dismissed = null;
    game.showTile(tile);
  };
  // Keep the picture stable when the settlement itself has not moved.
  const seat = $derived(settlement?.tile ?? null);
  const openTiles = $derived(settlement?.ring.map(({ details }) => details.index) ?? []);
  const tagged = $derived(game.people.settlements.find((s) => s.id === (settlement?.id ?? lastSettlement)));
  const taggedTile = $derived(tagged && game.world?.settlements.get(tagged.id)?.tile);
  const locate = () => {
    if (settlement) framing = { tile: settlement.tile, insetLeft: dockWidth, settlementRings: settlement.rings };
    else if (tagged) void openSettlement(tagged.id);
    else if (game.focusTile !== null) framing = { tile: game.focusTile, insetLeft: 0 };
  };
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
    dismissed = null;
    game.openSettlement(id, tile, page);
    // the dock's width is known once it is there
    await tick();
    if (game.settlement) {
      lastSettlement = game.settlement.id;
      locate();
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
    panels: [...(game.gridOpen ? ["electricity" as const] : []), ...(game.researchOpen ? ["research" as const] : [])],
    settlement: settlement?.id ?? null,
    page: game.settlementPage,
    unit: game.selected?.id ?? null,
    tile: framing?.tile ?? null,
  });

  /** Go where an alert leads. A panel already open closes, as with its figure in the toolbar. */
  const follow = (place: AlertPlaceView) => {
    switch (place.type) {
      case "panel":
        if (place.panel === "research") {
          game.toggleResearch();
        } else {
          game.toggleGrid();
        }
        break;
      case "settlement":
        void openSettlement(place.settlement, undefined, place.page);
        break;
      case "unit":
        void game.selectUnit(place.unit);
        framing = { tile: place.tile, insetLeft: settlement ? dockWidth : 0 };
        break;
      case "tile":
        framing = { tile: place.tile, insetLeft: settlement ? dockWidth : 0 };
        break;
    }
  };

  /**
   * Escape closes the last thing opened: a concept card first, which the chain does on its own - read here
   * before it does, in the capture phase - then what `escape` says. The lenses have a key each, and so have the
   * road tool, the trading desk and the research screen, behind which the others have nothing to show.
   */
  const onKeydown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && event.target instanceof Element && event.target.closest("[data-takes-escape]")) {
      // it has something of its own to close first
      return;
    }
    if (event.key === "Escape" && concepts.levels.length === 0) {
      game.escape();
      return;
    }
    if (event.repeat || isTyping(event.target) || !game.world || game.endingShown) {
      return;
    }
    if (isMarketKey(event)) {
      event.preventDefault();
      game.toggleMarket();
      return;
    }
    if (isResearchKey(event)) {
      event.preventDefault();
      game.toggleResearch();
      return;
    }
    const lens = covered ? null : lensForKey(event);
    if (lens) {
      event.preventDefault();
      game.toggleLens(lens);
    } else if (isRoadKey(event) && !covered) {
      event.preventDefault();
      game.toggleRoadTool();
    }
  };

  /** The attack the map draws an arrow for: the one pointed at first, else the one open in the sheet. */
  const attackShown = $derived(game.pointedAttack ?? game.attack);

  /** Where the card of what is pointed at goes, or else the one of the lair looked at: see `besideTile`. */
  const cardPlace = $derived.by(() => {
    const { pointedAttack, pointedPrize, selected, inspectedLair } = game;
    if (pointedAttack) {
      return { tile: pointedAttack.target.tile, clearOf: pointedAttack.attacker.tile };
    }
    if (pointedPrize && selected) {
      return { tile: pointedPrize.tile, clearOf: selected.tile };
    }
    return inspectedLair && { tile: inspectedLair.tile, clearOf: inspectedLair.tile };
  });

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

  const nations = $derived(game.world?.meta.nations ?? []);

  const lines = $derived(
    game.log
      .map((entry) => logLineOf(entry, game.viewer, nations, game.world?.meta.technologies))
      // filtered before it is cut, so that the lines nobody reads do not crowd out the others
      .filter((line) => line !== null)
      .slice(-LOG_SHOWN),
  );

  onMount(() => void game.open());
  onDestroy(() => game.dispose());
</script>

<svelte:window onkeydowncapture={onKeydown} />

{#snippet besideTile()}
  {#if game.pointedAttack}
    <AttackCard attack={game.pointedAttack} />
  {:else if game.pointedLair}
    <LairCard lair={game.pointedLair} entities={game.entities} chain={concepts} refusal={game.pointedPrize?.refusal} />
  {:else if game.pointedPrize}
    <CaptureCard prize={game.pointedPrize} entities={game.entities} />
  {:else if game.inspectedLair}
    <LairCard
      lair={game.inspectedLair}
      entities={game.entities}
      chain={concepts}
      onClose={() => game.closeInspection()}
    />
  {/if}
{/snippet}

<div class="relative flex h-screen flex-col">
  {#if game.world}
    <GameToolbar
      turn={game.turn}
      resources={game.stocks}
      grid={game.grid}
      people={game.people}
      {concepts}
      onGrid={() => game.toggleGrid()}
      market={game.market ? { open: game.marketOpen, onToggle: () => game.toggleMarket() } : undefined}
      research={game.research
        ? { research: game.research, open: game.researchOpen, onToggle: () => game.toggleResearch() }
        : undefined}
    />
  {/if}

  <!-- out of reach, keyboard included, while the trading desk, the research screen or the end of the game is over it -->
  <div class="relative min-h-0 flex-1" inert={covered || game.endingShown}>
    {#if game.map && game.world}
      <div class="absolute inset-x-0 -top-toolbar bottom-0">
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
          targets={game.targets}
          pointedAttack={attackShown && { from: attackShown.attacker.tile, to: attackShown.target.tile }}
          prizes={game.prizes}
          pointedPrize={game.pointedPrize && game.selected && { from: game.selected.tile, to: game.pointedPrize.tile }}
          card={cardPlace && { ...cardPlace, content: besideTile }}
          raidRoutes={game.raidRoutes}
          notes={game.notes}
          supplyPreview={game.supplyPreview}
          supplyMarks={game.supplyMarks}
          viewer={game.viewer}
          lens={game.lens}
          onTileHover={(tile) => {
            // the map follows the pointer over whatever is on it, what covers it included
            hoveredTile = covered ? null : tile;
            game.hoverTile(hoveredTile);
          }}
          onTileClick={(tile, shift) => {
            dismissed = null;
            void game.selectOrInspect(tile, shift);
          }}
          onTileDoubleClick={openSettlementAt}
          onTileOrder={(tile) => void game.orderTo(tile)}
          {framing}
          center={!game.gridOpen && !debugOpen && (tagged || game.focusTile !== null)
            ? {
                insetLeft: settlement ? dockWidth : 0,
                label: tagged ? "Center " + tagged.name : "Center map",
                onclick: locate,
              }
            : null}
          tag={tagged && taggedTile !== undefined && !game.roadTool?.on && !game.selected && game.lens.kind === "none"
            ? {
                tile: taggedTile,
                name: tagged.name,
                count: tagged.count,
                onclick: () => void openSettlement(tagged.id),
              }
            : null}
          inspectedTile={game.inspected?.details.index ?? null}
          handTile={game.inHand?.details.index ?? null}
          {openTiles}
          picture={wanted}
          onPicture={(painted) => (picture = painted)}
        />
      </div>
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
          inspecting={inspection === game.inHand}
          onPick={pickDistrict}
          onBuild={(template) => void game.orderBuild(index, template)}
          onDistrict={() => void game.orderDistrict(index)}
          onUpgrade={() => void game.orderUpgrade(index)}
          onSwitch={(on) => switchBuilding(game.inHand, on)}
          onDemolish={() => void game.orderDemolish(index)}
          onRaise={() => void game.orderRaise(settlement.id)}
          onDivision={(template) => void game.orderDivision(settlement.id, template)}
          onPreview={(range) => void game.previewSupply(index, range)}
          onLocate={locate}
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
                tint={nationColor(game.viewer)}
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
        {#if debugOpen}
          <DebugPanel wholeMap={game.wholeMap} onWholeMap={() => void game.toggleWholeMap()} />
        {/if}
        {#if lines.length > 0}
          <ul class="log" aria-label="Turn log">
            {#each lines as line, index (`${index}-${line}`)}
              <li>{line}</li>
            {/each}
          </ul>
        {/if}
        <!-- the lenses in the corner, what is built on the map beside them, then the unit's panel -->
        <div class="corner">
          {#if game.attack}
            <!-- in the place of the unit's panel: it shows the unit too -->
            <AttackSheet
              attack={game.attack}
              {nations}
              chain={concepts}
              unavailable={game.slowTurn ? WHILE_RESOLVING : null}
              onAttack={() => void game.orderAttack()}
              onClose={() => game.closeAttack()}
            />
          {:else if game.selected}
            <UnitPanel
              selected={game.selected}
              viewer={game.viewer}
              hasNext={game.hasNextUnit}
              chain={concepts}
              unavailable={game.slowTurn ? WHILE_RESOLVING : null}
              onSkip={() => game.skipUnit()}
              onNext={() => game.nextUnit()}
              onReplace={() => void game.orderReplacement()}
              onDisband={() => void game.orderDisband()}
            />
          {/if}
          <MapTools
            crowded={game.selected !== null}
            rail={!game.selected && !game.gridOpen && !debugOpen}
            road={game.roadTool?.on}
            onRoad={() => game.toggleRoadTool()}
          >
            {#if game.world}
              <LensPanel
                lens={game.lens}
                nations={game.knownNations}
                viewer={game.viewer}
                onToggle={(kind) => game.toggleLens(kind)}
                onFilter={(filter) => game.filterResources(filter)}
              />
            {/if}
          </MapTools>
        </div>
      </div>

      <div class="edge" class:inspecting={inspection !== null || game.roadDraft !== null}>
        <div class="line">
          {@render menu?.()}
          {#if import.meta.env.DEV}
            <!-- left out of a release build -->
            <Button size="sm" variant="ghost" aria-pressed={debugOpen} onclick={() => (debugOpen = !debugOpen)}>
              Debug
            </Button>
          {/if}
          <div class="hint">
            {#if game.error}
              <span class="text-danger">{game.error}</span>
            {:else if game.slowTurn}
              <span class="text-fg-muted tabular-nums">
                {game.phase ? TURN_PHASE_NAMES[game.phase] : "Resolving"} · {game.percent}%
              </span>
            {:else if game.roadTool?.on}
              <span class="text-fg-muted">{roadHint(game.roadTool)}</span>
            {:else if game.selected && !game.over}
              <span class="text-fg-muted">
                Right-click a highlighted tile to move the unit{game.targets.length > 0
                  ? ", an enemy to attack it"
                  : ""}{game.prizes.length > 0 ? ", a flag to take what is there" : ""}
                · Click it again for its tile{settlement || game.inspected ? "" : " · Esc to deselect"}
              </span>
            {:else if hovered}
              <span class="text-fg-muted tabular-nums">
                ({hovered.coords.col}, {hovered.coords.row}) · {hovered.terrain} · {hovered.elevation} m ·
                {hovered.visibility}
                {#if hovered.owner !== NO_NATION}
                  · {nationName(nations, hovered.owner)}
                {:else if hovered.sphere !== NO_NATION}
                  · sphere of {nationName(nations, hovered.sphere)}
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

        {#if inspection}
          {@const { details, slot, figures } = inspection}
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
              onSwitch={(on) => switchBuilding(inspection, on)}
              onDemolish={() => void game.orderDemolish(details.index)}
              onPreview={(range) => void game.previewSupply(details.index, range)}
              onOpen={game.inspected ? (id) => void openSettlement(id, details.index) : undefined}
              onClose={() => {
                if (game.inspected) game.closeInspection();
                else dismissed = details.index;
              }}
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
          {#if game.over}
            <Button size="sm" onclick={() => game.showEnding(true)}>Result</Button>
          {:else}
            <div class="turn">
              <TurnButton
                events={game.events}
                researchIdle={game.research !== null && isIdle(game.research)}
                hidden={game.slowTurn}
                disabled={!game.world}
                onEndTurn={() => void game.endTurn()}
                onEvents={() => game.showEvent(true)}
                onResearch={() => game.toggleResearch()}
              />
              <Button size="sm" class={{ invisible: !game.slowTurn }} onclick={() => game.cancelTurn()}>
                Interrupt
              </Button>
            </div>
          {/if}
          <Button size="sm" disabled={game.starting || game.slowTurn} onclick={startNewGame}>New game</Button>
        </div>
      </div>
    </div>
  </div>

  {#if game.market && game.marketOpen}
    <div class="over">
      <MarketDesk
        nation={nationName(nations, game.viewer)}
        turn={game.turn}
        tint={nationColor(game.viewer)}
        market={game.market}
        stocks={game.stocks}
        deal={game.deal}
        chain={concepts}
        unavailable={game.slowTurn ? WHILE_RESOLVING : null}
        onLots={(resource, lots) => game.putInDeal(resource, lots)}
        onDeal={() => void game.makeDeal()}
        onClose={() => game.closeMarket()}
      />
    </div>
  {/if}

  {#if game.research && game.researchOpen && game.world}
    {@const { research } = game}
    <div class="over">
      <!-- the tree and what lays it out come with the screen, the first time it opens -->
      {#await import("./research/ResearchScreen.svelte") then { default: ResearchScreen }}
        <ResearchScreen
          {research}
          templates={game.world.meta}
          turn={game.turn}
          fromPeople={game.people.changes.research ?? 0}
          tint={nationColor(game.viewer)}
          sought={game.soughtTechnology}
          unavailable={game.slowTurn ? WHILE_RESOLVING : null}
          onResearch={(queue) => void game.orderResearch(queue)}
          onClose={() => game.closeResearch()}
        />
      {/await}
    </div>
  {/if}

  {#if game.sackReport}
    {@const report = game.sackReport}
    <div class="over">
      <!-- one window for each: the next takes the keyboard in turn -->
      {#key report}
        <SackReport
          {report}
          turn={game.turn}
          entities={game.entities}
          chain={concepts}
          onLair={(tile) => {
            game.closeSackReport();
            game.showTile(tile);
            framing = { tile, insetLeft: settlement ? dockWidth : 0 };
          }}
          onSettlement={(id) => {
            game.closeSackReport();
            void openSettlement(id);
          }}
          onClose={() => game.closeSackReport()}
        />
      {/key}
    </div>
  {/if}

  {#if game.research && game.discoveryReport && game.world}
    {@const report = game.discoveryReport}
    <div class="over">
      <!-- one window for each here too -->
      {#key report}
        <DiscoveryReport
          {report}
          research={game.research}
          templates={game.world.meta}
          turn={game.turn}
          tint={nationColor(game.viewer)}
          onTree={(technology) => game.seekTechnology(technology)}
          onPick={() => game.toggleResearch()}
          onClose={() => game.closeDiscoveryReport()}
        />
      {/key}
    </div>
  {/if}

  {#if game.eventShown}
    <div class="over">
      <EventWindow
        events={game.events}
        outcome={game.eventOutcome}
        turn={game.turn}
        chain={concepts}
        unavailable={game.slowTurn ? WHILE_RESOLVING : null}
        onAnswer={(option) => void game.answerEvent(option)}
        onAside={(tile) => {
          game.showEvent(false);
          if (tile !== null) framing = { tile, insetLeft: settlement ? dockWidth : 0 };
        }}
        onSeen={() => game.showEvent(true)}
      />
    </div>
  {/if}

  {#if game.ending && game.endingShown}
    <div class="over">
      <EndingCard ending={game.ending} onMap={() => game.showEnding(false)} onNewGame={startNewGame} />
    </div>
  {/if}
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
  .edge {
    @apply grid items-end gap-x-3 gap-y-2;
    grid-template: "line controls" auto / minmax(0, 1fr) auto;
  }
  .edge.inspecting {
    grid-template:
      "inspector inspector" auto
      "line controls" auto / minmax(0, 1fr) auto;
  }
  .line {
    @apply flex items-center gap-3 self-center;
    grid-area: line;
  }
  /* over whatever the map shows there */
  .line > :global(button:not(:hover, [aria-pressed="true"])) {
    @apply bg-surface/70 backdrop-blur-sm;
  }
  .hint {
    @apply ml-auto bg-surface/70 px-2 py-0.5 text-right backdrop-blur-sm empty:hidden;
  }
  .inspector {
    @apply flex min-w-0 items-start justify-center;
    grid-area: inspector;
    max-height: 44vh;
    overflow: auto;
  }
  .controls {
    @apply flex flex-wrap items-center justify-end gap-3;
    grid-area: controls;
  }
  .turn {
    @apply grid *:[grid-area:1/1];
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
      grid-template: "inspector" auto "line" auto "controls" auto / minmax(0, 1fr);
    }
    .bottom.docked .log li:nth-last-child(n + 2) {
      @apply hidden;
    }
  }

  .dock {
    @apply absolute inset-y-4 left-0 z-5 max-w-full pl-4;
  }

  /* over everything but the toolbar, which is as tall as this leaves */
  .over {
    @apply absolute inset-x-0 top-toolbar bottom-0 z-20;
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
    @apply pointer-events-auto mt-4 mr-1 flex max-h-[calc(100%-4.5rem)] w-[396px] max-w-full;
  }
  /* no room for both side by side: the panel goes under the alerts, and is as much shorter */
  @container (width < 37.25rem) {
    .alerts + .grid-panel {
      @apply max-h-[calc(100%-8.25rem)];
    }
  }
</style>
