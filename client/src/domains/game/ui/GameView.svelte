<script lang="ts">
  import { Viewport } from "pixi-viewport";
  import { Application } from "pixi.js";
  import { type Snippet, onMount, untrack } from "svelte";

  import AttackTargetsRenderer from "../../map/components/AttackTargetsRenderer.svelte";
  import DepositLensRenderer from "../../map/components/DepositLensRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import HexMapRenderer from "../../map/components/HexMapRenderer.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapNotesRenderer from "../../map/components/MapNotesRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import NationsOverlayRenderer from "../../map/components/NationsOverlayRenderer.svelte";
  import PrizesRenderer from "../../map/components/PrizesRenderer.svelte";
  import RaidRoutesRenderer from "../../map/components/RaidRoutesRenderer.svelte";
  import RoadPlanRenderer from "../../map/components/RoadPlanRenderer.svelte";
  import TileConstructionTurnsOverlay from "../../map/components/TileConstructionTurnsOverlay.svelte";
  import TilePictureRenderer from "../../map/components/TilePictureRenderer.svelte";
  import type { MapConstruction } from "../../map/constructions";
  import type { MapDeposit } from "../../map/deposits";
  import type { MapEntity } from "../../map/entities";
  import { createHexLayout, hexCenter, mapHeight, wrapBounds } from "../../map/hexLayout";
  import type { HexMapData, OffsetCoords } from "../../map/hexMap";
  import type { GroundPicture, MapGround } from "../../map/mapGround";
  import type { MapLook } from "../../map/mapLook";
  import type { MapNote } from "../../map/mapNotes";
  import type { PlanetNations } from "../../map/procgen/planetGenerator";
  import type { RaidRoute } from "../../map/raidRoutes";
  import type { RoadSketch } from "../../map/roadSketch";
  import type { PixiContext } from "../../../shared/pixi";
  import { nationColor } from "../nations";
  import type { ReachableData } from "../session/protocol";
  import type { CameraPlace } from "../state/activeGame.svelte";
  import type { MapTarget } from "../state/combat";
  import { type Lens, NO_LENS, filteredDeposits } from "../state/lens";
  import type { SupplyMark } from "../state/outposts";
  import type { WorldState } from "../state/worldState";
  import BesideTile from "./BesideTile.svelte";
  import MapControls from "./MapControls.svelte";
  import MapSettlementTag from "./settlement/MapSettlementTag.svelte";
  import { type Framing, cameraMove, settlementZoom } from "./framing";
  import WorldOverlayRenderer from "./WorldOverlayRenderer.svelte";

  /** One list for every lens but the supply one's, for the overlay not to be drawn again for a new empty one. */
  const NO_MARKS: readonly SupplyMark[] = [];
  /** Likewise, for the roads being laid. */
  const NO_WORKS: readonly (readonly number[])[] = [];
  /** And for the enemies within reach, and what is written on the map. */
  const NO_TARGETS: readonly MapTarget[] = [];
  const NO_NOTES: readonly MapNote[] = [];
  const NO_PRIZES: readonly number[] = [];
  const NO_ROUTES: readonly RaidRoute[] = [];

  type GameViewProps = {
    map: HexMapData;
    /**
     * The session's world, drawn over the map: fog, borders, units and settlements. Left out when
     * there is no session to show, as in the planet generator's test bench.
     */
    world?: WorldState | null;
    /**
     * Generated nations drawn over the map as they came out of the generator - spheres, turn-1
     * borders, capitals - for the planet generator's test bench, which has no session.
     */
    nations?: PlanetNations | null;
    /**
     * Row-major indices of the tiles a projection's delta changed, repainted on their own. A new
     * `map` or `world` repaints everything instead.
     */
    dirtyTiles?: Uint32Array | null;
    /**
     * Settlements and the like, drawn on the tiles with their colors already resolved. The world's
     * own are not derived here: which stage a settlement is at is the simulation's to say.
     */
    entities?: readonly MapEntity[];
    /** Deposits drawn on the ground of their tiles, under everything standing on them. */
    deposits?: readonly MapDeposit[];
    /** Buildings going up, each tile showing the turns it has left. Nothing in a game has any yet. */
    constructions?: readonly MapConstruction[];
    /** What is left of each road being laid, from the tile it has reached. */
    roadWorks?: readonly (readonly number[])[];
    /** The road the player is drawing, `null` while the road tool is put away. */
    roadSketch?: RoadSketch | null;
    /** Draws the flat colors of the terrains only, without the textures of their tiles. */
    flatColors?: boolean;
    /** The knobs of the textured tiles' variety, for the test bench to turn; the game keeps the default. */
    look?: MapLook;
    /** Called when the pointer moves to another tile, with `null` once it leaves the map. */
    onTileHover?: (tile: OffsetCoords | null) => void;
    /** Called when a tile is clicked, `shift` being held or not. */
    onTileClick?: (tile: OffsetCoords, shift: boolean) => void;
    /** Called when a tile is clicked twice in a row, after both of its clicks. */
    onTileDoubleClick?: (tile: OffsetCoords) => void;
    /** Called when a tile is right-clicked: an order to whatever is selected. */
    onTileOrder?: (tile: OffsetCoords) => void;
    tag?: { tile: number; name: string; count: number; onclick: () => void } | null;
    center?: { label: string; insetLeft: number; onclick: () => void } | null;
    /** A fresh request moves the camera once. Only settlement requests change the zoom. */
    framing?: (Framing & { tile: number }) | null;
    /** Row-major index of the tile whose unit is selected, outlined over the map. */
    selectedTile?: number | null;
    /** Row-major index of the tile the inspector describes, outlined as the selection is. */
    inspectedTile?: number | null;
    /** Row-major index of the tile in hand in the settlement dock, outlined in the accent. */
    handTile?: number | null;
    /** The tiles of the settlement open in that dock, faintly outlined: a click on them stays in it. */
    openTiles?: readonly number[];
    /** Where the selected unit can get to, as the simulation answered; tinted over the map. */
    reach?: ReachableData | null;
    /** The steps to the hovered tile, previewed from the selected tile. */
    previewPath?: readonly number[] | null;
    /** The enemies the selected unit can attack, marked with the odds of it. */
    targets?: readonly MapTarget[];
    /** The attack the pointer is on, or open in the sheet, from a tile to another: an arrow between them. */
    pointedAttack?: { from: number; to: number } | null;
    /** The tiles of what the selected unit can take, flagged. */
    prizes?: readonly number[];
    /** The one the pointer is on, and the tile the unit would come from. */
    pointedPrize?: { from: number; to: number } | null;
    /** What there is to say of what is pointed at, an enemy or something to take, beside it on the map. */
    pointedCard?: Snippet | null;
    /** The raids on the viewer, and where each comes from. */
    raidRoutes?: readonly RaidRoute[];
    /** What is written on the map for a moment. */
    notes?: readonly MapNote[];
    /** The nation being played, whose colour the reach takes. */
    viewer?: number | null;
    /** The tiles a logistics node about to be ordered would bring into supply, as the simulation answered. */
    supplyPreview?: Uint32Array | null;
    /** What the supply lens marks: what supply comes from, and what goes without. */
    supplyMarks?: readonly SupplyMark[];
    /**
     * Row-major index of a tile to frame the camera on, whenever it changes. A new game starts with
     * almost nothing explored, so the whole map is not a useful first view.
     */
    focusTile?: number | null;
    /** Where the camera starts, rather than on `focusTile`: where it was left. Only read as the view opens. */
    cameraPlace?: CameraPlace | null;
    /** Called wherever the camera goes. */
    onCamera?: (place: CameraPlace) => void;
    /**
     * How the map is looked at. Any lens greys the ground; the resource lens also dims what stands on
     * it, stills its smoke and draws the deposits as chips, the political lens draws who holds what, the
     * supply lens how far the viewer's supply reaches.
     */
    lens?: Lens;
    /** A piece of the ground to picture for a panel, painted again whenever the world changes. */
    picture?: GroundPicture | null;
    /** Called with each picture, `null` while there is none. */
    onPicture?: (picture: HTMLCanvasElement | null) => void;
  };
  const {
    map,
    world = null,
    nations = null,
    dirtyTiles = null,
    entities = [],
    deposits = [],
    constructions = [],
    roadWorks = NO_WORKS,
    roadSketch = null,
    flatColors = false,
    look,
    onTileHover,
    onTileClick,
    onTileDoubleClick,
    onTileOrder,
    framing = null,
    tag = null,
    center = null,
    selectedTile = null,
    inspectedTile = null,
    handTile = null,
    openTiles = [],
    reach = null,
    previewPath = null,
    targets = NO_TARGETS,
    pointedAttack = null,
    prizes = NO_PRIZES,
    pointedPrize = null,
    pointedCard = null,
    raidRoutes = NO_ROUTES,
    notes = NO_NOTES,
    viewer = null,
    supplyPreview = null,
    supplyMarks = [],
    focusTile = null,
    cameraPlace = null,
    onCamera,
    lens = NO_LENS,
    picture = null,
    onPicture,
  }: GameViewProps = $props();

  /** The attack may be the one open in the sheet, away from the pointer. */
  const pointed = $derived(pointedPrize ?? pointedAttack);
  const muted = $derived(lens.kind !== "none");
  const resourceLens = $derived(lens.kind === "resources");
  const overlayShown = $derived(lens.kind === "political" ? "territory" : lens.kind === "supply" ? "supply" : null);

  /** A hex is 64 world units tall. */
  const layout = createHexLayout(32);
  /** Hexes are displayed at most 256 pixels tall. */
  const MAX_ZOOM = 4;

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let camera = $state.raw<Viewport | null>(null);
  let pixi = $state.raw<PixiContext | null>(null);
  let screenWidth = $state(0);
  let currentZoom = $state(1);
  let screenHeight = $state(0);
  const minZoom = $derived(
    Math.max(screenWidth / wrapBounds(layout, map).maxWidth, screenHeight / mapHeight(layout, map)),
  );
  function stepZoom(direction: 1 | -1) {
    if (!camera) return;
    const inset = center?.insetLeft ?? 0;
    const before = camera.scale.x;
    camera.setZoom(before * 1.2 ** direction, true);
    // Keep the map point in the middle of the unobstructed area under the same pixel.
    camera.left += (inset / 2) * (1 / before - 1 / camera.scale.x);
    keepWrapped(camera);
  }
  let ground = $state.raw<MapGround | null>(null);

  onMount(() => {
    let isMounted = true;
    const app = new Application();
    const initialized = app
      .init({
        canvas,
        // the ground shader of `HexMapRenderer` is written in GLSL only, so far
        preference: "webgl",
        resizeTo: host,
        antialias: true,
        autoDensity: true,
        resolution: window.devicePixelRatio,
        background: getComputedStyle(host).getPropertyValue("--color-ground").trim(),
      })
      .then(() => {
        if (!isMounted) {
          return;
        }
        const viewport = new Viewport({
          screenWidth: app.screen.width,
          screenHeight: app.screen.height,
          events: app.renderer.events,
        });
        // the left button pans, the right one gives orders
        viewport.drag({ mouseButtons: "left" }).pinch().wheel().decelerate();
        app.stage.addChild(viewport);
        screenWidth = app.screen.width;
        screenHeight = app.screen.height;
        app.renderer.on("resize", (width, height) => {
          viewport.resize(width, height);
          screenWidth = width;
          screenHeight = height;
        });
        // the layers draw in `zIndex` order rather than in the order they were added: a renderer
        // that rebuilds its layer - as the map does once its textures load - would otherwise land
        // back on top of everything drawn over it
        viewport.sortableChildren = true;
        camera = viewport;
        pixi = { app, world: viewport };
      });

    return () => {
      isMounted = false;
      camera = null;
      pixi = null;
      // an application cannot be destroyed before its initialization completes
      void initialized.then(() => app.destroy(false, { children: true }));
    };
  });

  /**
   * Bring the camera back over the first copy of the map, see `wrapBounds`: a view starting further
   * west or east would show the void beyond the map's two copies. Called wherever the camera goes.
   */
  const keepWrapped = (viewport: Viewport) => {
    // the effects that call this are not about the map: another one is no reason to move the camera again
    const { period, minLeft } = wrapBounds(
      layout,
      untrack(() => map),
    );
    if (viewport.left < minLeft) {
      viewport.left += period;
    } else if (viewport.left >= minLeft + period) {
      viewport.left -= period;
    }
    const { x, y } = viewport.center;
    currentZoom = viewport.scale.x;
    onCamera?.({ x, y, zoom: viewport.scale.x });
  };

  const inGame = $derived(world !== null);
  // the camera starts zoomed out at the center of the map, and wraps around it east-west
  $effect(() => {
    if (!camera) {
      return;
    }
    const viewport = camera;
    // each planet of the test bench is another one to look at, while a game's map is the same one sent anew
    const framed = inGame ? untrack(() => map) : map;
    const { period, minLeft, maxWidth } = wrapBounds(layout, framed);
    const height = mapHeight(layout, framed);
    viewport.worldWidth = 2 * period;
    viewport.worldHeight = height;
    viewport
      .clamp({ direction: "y", underflow: "center" })
      .setZoom(Math.max(viewport.screenWidth / maxWidth, viewport.screenHeight / height))
      .moveCenter(minLeft + period / 2, height / 2);

    const wrap = () => keepWrapped(viewport);
    viewport.on("moved", wrap).on("zoomed", wrap);
    return () => {
      viewport.off("moved", wrap).off("zoomed", wrap);
    };
  });

  // declared after the effect framing the whole map, so that it has the last word on a new game
  $effect(() => {
    const tile = focusTile;
    if (!camera || tile === null) {
      return;
    }
    const { columns } = untrack(() => map);
    const { x, y } = hexCenter(layout, { col: tile % columns, row: Math.floor(tile / columns) });
    // hexes at their texture's own scale, close enough to tell what is on them
    camera.setZoom(1).moveCenter(x, y);
    // moved by hand rather than by the player, so the wrapping around east-west is not triggered:
    // a tile near the map's western edge would otherwise open on the void west of it
    keepWrapped(camera);
  });

  /** Read before the effects above move the camera, and tell of it. */
  const opensAt = untrack(() => cameraPlace);
  // declared after them, for the same reason as the one before: a view opened again on the same game
  $effect(() => {
    if (camera && opensAt) {
      camera.setZoom(opensAt.zoom).moveCenter(opensAt.x, opensAt.y);
      keepWrapped(camera);
    }
  });

  /** How long the camera takes to get somewhere, in milliseconds: enough to see where the map went. */
  const SLIDE_DURATION = 260;

  /** Move the camera by this much of the world, over a moment. Returns what stops it. */
  const slide = ({ app }: PixiContext, viewport: Viewport, by: { x: number; y: number }): (() => void) => {
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const start = performance.now();
    let done = 0;
    const step = () => {
      const elapsed = still ? 1 : Math.min((performance.now() - start) / SLIDE_DURATION, 1);
      const eased = 1 - (1 - elapsed) ** 3;
      // by steps rather than to a place: the player may be dragging the map meanwhile, and wrapping it around
      // moves the camera by a whole map
      viewport.left += by.x * (eased - done);
      viewport.top += by.y * (eased - done);
      done = eased;
      keepWrapped(viewport);
      if (elapsed === 1) {
        app.ticker.remove(step);
      }
    };
    app.ticker.add(step);
    return () => app.ticker.remove(step);
  };

  // where a panel sends the player: opening a tile by a click never moves the camera
  $effect(() => {
    const frame = framing;
    if (!camera || !pixi || !frame) {
      return;
    }
    const viewport = camera;
    // only when sent there: not again with each new map
    const currentMap = untrack(() => map);
    const { columns } = currentMap;
    if (frame.settlementRings) {
      viewport.setZoom(
        settlementZoom(
          viewport.screenWidth - frame.insetLeft,
          viewport.screenHeight,
          layout.width,
          layout.size * 2,
          frame.settlementRings,
        ),
        true,
      );
      keepWrapped(viewport);
    }
    const by = cameraMove(
      hexCenter(layout, { col: frame.tile % columns, row: Math.floor(frame.tile / columns) }),
      {
        left: viewport.left,
        top: viewport.top,
        width: viewport.screenWidth,
        height: viewport.screenHeight,
        scale: viewport.scale.x,
      },
      frame,
      { period: wrapBounds(layout, currentMap).period, around: 1.5 * layout.width },
    );
    if (!by) {
      return;
    }
    return slide(pixi, viewport, by);
  });

  // zoomed out, the camera shows the whole height of the map at most
  $effect(() => {
    if (!camera) {
      return;
    }
    // pixi-viewport ignores the scale limits along with the size ones: the zoom limit is a minimum width
    camera.clampZoom({
      minWidth: screenWidth / MAX_ZOOM,
      maxWidth: wrapBounds(layout, map).maxWidth,
      maxHeight: mapHeight(layout, map),
    });
  });
</script>

<div bind:this={host} class="relative size-full overflow-hidden">
  <!-- the right button gives orders on the map: its menu would cover them -->
  <canvas bind:this={canvas} class="block" oncontextmenu={(event) => event.preventDefault()}></canvas>
  {#if pixi}
    {#if camera && tag}<MapSettlementTag {camera} app={pixi.app} {map} {layout} {...tag} />{/if}
    {#if center}<div class="absolute top-[calc(var(--spacing-toolbar)+16px)] right-4">
        <MapControls
          centerLabel={center.label}
          onCenter={center.onclick}
          onZoom={stepZoom}
          atMin={currentZoom <= minZoom + 0.001}
          atMax={currentZoom >= MAX_ZOOM - 0.001}
        />
      </div>{/if}
    <HexMapRenderer
      {pixi}
      {map}
      {layout}
      {dirtyTiles}
      {flatColors}
      {muted}
      {look}
      {onTileHover}
      {onTileClick}
      {onTileDoubleClick}
      {onTileOrder}
      onGround={(drawn) => (ground = drawn)}
    />
    <RoadPlanRenderer {pixi} {map} {layout} works={roadWorks} sketch={roadSketch} {muted} />
    <DepositRenderer {pixi} {map} {layout} {deposits} {muted} hidden={resourceLens} />
    <MapEntityRenderer {pixi} {map} {layout} {entities} dimmed={resourceLens} />
    <MapParticleRenderer {pixi} {map} {layout} {entities} {deposits} {muted} hidden={resourceLens} />
    <TileConstructionTurnsOverlay {pixi} {map} {layout} {constructions} dimmed={resourceLens} />
    {#if world}
      <WorldOverlayRenderer
        {pixi}
        {world}
        {layout}
        {dirtyTiles}
        {selectedTile}
        {inspectedTile}
        {handTile}
        {openTiles}
        {reach}
        {previewPath}
        {viewer}
        {supplyPreview}
        supplyMarks={lens.kind === "supply" ? supplyMarks : NO_MARKS}
        shown={overlayShown}
      />
    {/if}
    <RaidRoutesRenderer {pixi} {map} {layout} routes={raidRoutes} />
    <AttackTargetsRenderer {pixi} {map} {layout} {targets} pointed={pointedAttack} />
    {#if viewer !== null}
      <PrizesRenderer {pixi} {map} {layout} {prizes} pointed={pointedPrize?.to ?? null} color={nationColor(viewer)} />
    {/if}
    <MapNotesRenderer {pixi} {map} {layout} {notes} />
    {#if lens.kind === "resources"}
      <DepositLensRenderer {pixi} {map} {layout} deposits={filteredDeposits(deposits, lens.filter)} />
    {/if}
    {#if picture && onPicture}
      <TilePictureRenderer {pixi} {ground} wanted={picture} {dirtyTiles} {onPicture} />
    {/if}
    {#if nations}
      <NationsOverlayRenderer {pixi} {map} {nations} {layout} />
    {/if}
    {#if camera && pointedCard && pointed}
      <BesideTile app={pixi.app} {camera} {map} {layout} tile={pointed.to} clearOf={pointed.from}>
        {@render pointedCard()}
      </BesideTile>
    {/if}
  {/if}
</div>
