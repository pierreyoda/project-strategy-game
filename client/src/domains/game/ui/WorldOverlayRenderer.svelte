<script lang="ts" module>
  import { Container, Graphics, GraphicsContext } from "pixi.js";

  import { type PixiContext, tokenColor } from "../../../shared/pixi";
  import { type HexLayout, hexCenter, hexCorners, neighborAcross, pathCenters, wrapBounds } from "../../map/hexLayout";
  import type { OffsetCoords } from "../../map/hexMap";
  import { nationColor, raidersOf } from "../nations";
  import { NO_NATION, type ReachableData, TileVisibility } from "../session/protocol";
  import { type SupplyMark, isSupplied } from "../state/outposts";
  import { type WorldState, shownAs } from "../state/worldState";

  /** The unseen is drawn in the background's own color rather than in black, which would look like a hole. */
  const FOG_COLOR = 0x05070c;
  /** Opacity of the fog over a tile that was explored but is not watched right now. */
  const FOGGED_ALPHA = 0.55;
  /**
   * Who holds what, drawn in the political lens only: the normal map shows the ground. A tint over
   * the tiles a nation owns, a fainter one over its sphere of influence, and a line along each border
   * on the inside of each side's territory, in its own colour - as wide as `border` times a hex's radius.
   */
  const POLITICAL = { owner: 0.35, sphere: 0.15, border: 0.1, borderAlpha: 0.9 };
  /**
   * What the viewer's supply reaches, drawn in the supply lens only: a tint, and a line where it ends. Over it,
   * the hexes of what it comes from, of what is cut off and of the units that go without.
   */
  const SUPPLY = { area: 0.3, border: 0.08, borderAlpha: 0.9, mark: 0.12, cutOff: 0.35 };
  const SUPPLY_MARK_TOKENS: Record<SupplyMark["kind"], string> = {
    source: "--color-success",
    cutOff: "--color-danger",
    unit: "--color-warning",
  };
  /** The tiles a logistics node about to be ordered would add to it. */
  const SUPPLY_PREVIEW = { tint: 0.3, edgeAlpha: 0.75 };
  /** The tiles the selected unit can reach: a tint and a thin edge, both in the viewer's colour. */
  const REACH_TINT_ALPHA = 0.28;
  const REACH_EDGE_ALPHA = 0.6;
  /** Opacity of the outlines of an open settlement's tiles. */
  const OPEN_EDGE_ALPHA = 0.53;
  /** The path preview: a line through the hex centres, a dot on the destination. */
  const PATH_COLOR = 0xffffff;
  const PATH_ALPHA = 0.85;
  /** Drawn over the map, see `GameView`. */
  const OVERLAY_Z_INDEX = 10;

  /** What the rows show besides the fog, as the lens asks: who holds what, or what supply reaches. */
  export type OverlayShown = "territory" | "supply" | null;

  /**
   * The drawn overlay, kept addressable row by row.
   *
   * What the viewer may see changes constantly while the terrain under it does not, so fog and borders
   * are their own layer: a turn repaints the rows its delta touched, and leaves the map alone.
   */
  type DrawnOverlay = {
    layer: Container;
    /** Fog and borders, one context per row, each drawn once per copy of the map. */
    rows: readonly GraphicsContext[];
    /** Units and the selection outline: few enough to redraw whole, rather than tracked one by one. */
    entities: GraphicsContext;
    /** The path preview, apart from them for it to have more copies: it may run past the map's edges. */
    path: GraphicsContext;
    shown: OverlayShown;
  };

  /**
   * The owner of a tile as far as borders go: `null` when the viewer has never explored it, since
   * nothing is known of whether a border runs there.
   */
  const knownOwner = (world: WorldState, col: number, row: number): number | null => {
    const index = row * world.columns + col;
    return shownAs(world, index) === TileVisibility.Unexplored ? null : world.tileOwner[index];
  };

  /** Whether a tile is in the viewer's supply, `null` likewise. */
  const knownSupply = (world: WorldState, col: number, row: number): boolean | null => {
    const index = row * world.columns + col;
    return shownAs(world, index) === TileVisibility.Unexplored ? null : isSupplied(world, index);
  };

  const paintRow = (drawn: DrawnOverlay, world: WorldState, layout: HexLayout, row: number) => {
    const context = drawn.rows[row].clear();
    const corners = hexCorners(layout);
    const political = drawn.shown === "territory";
    const borderWidth = (political ? POLITICAL.border : SUPPLY.border) * layout.size;
    const supplyColor = tokenColor("--color-success");
    // the border's corners, pulled in for the line to lie along the inside of the edge
    const inner = corners.map((corner) => corner * (1 - borderWidth / (Math.sqrt(3) * layout.size)));
    for (let col = 0; col < world.columns; col++) {
      const index = row * world.columns + col;
      const visibility = shownAs(world, index);
      const owner = world.tileOwner[index];
      const sphere = world.tileSphere[index];
      const { x, y } = hexCenter(layout, { col, row });
      const hex = () => context.poly(corners.map((corner, i) => corner + (i % 2 === 0 ? x : y)));
      const explored = visibility !== TileVisibility.Unexplored;
      /** A line along the edges a border runs on, going by the tile across each. */
      const line = (borders: (across: OffsetCoords) => boolean, color: number, alpha: number) => {
        for (let edge = 0; edge < 6; edge++) {
          const across = neighborAcross(world, { col, row }, edge);
          if (!across || !borders(across)) {
            continue;
          }
          const next = (edge + 1) % 6;
          context
            .moveTo(x + inner[2 * edge], y + inner[2 * edge + 1])
            .lineTo(x + inner[2 * next], y + inner[2 * next + 1])
            .stroke({ width: borderWidth, color, alpha, cap: "round" });
        }
      };

      // raiders hold no land, whatever their lairs stand on
      const held = owner !== NO_NATION && raidersOf(world.meta.nations, owner) === null;
      if (political && explored && held) {
        hex().fill({ color: nationColor(owner), alpha: POLITICAL.owner });
      }
      if (!explored) {
        hex().fill(FOG_COLOR);
      } else if (visibility === TileVisibility.Fogged) {
        hex().fill({ color: FOG_COLOR, alpha: FOGGED_ALPHA });
      }
      if (drawn.shown === "supply" && explored && isSupplied(world, index)) {
        hex().fill({ color: supplyColor, alpha: SUPPLY.area });
        line(({ col, row }) => knownSupply(world, col, row) === false, supplyColor, SUPPLY.borderAlpha);
      }
      if (!political) {
        continue;
      }
      // over the fog: the viewer's own sphere reaches into what they have not explored yet, which
      // is the point of showing it
      if (sphere !== NO_NATION) {
        hex().fill({ color: nationColor(sphere), alpha: POLITICAL.sphere });
      }
      // and over the fog too, crisp: each side of a border draws its own line
      if (!explored || !held) {
        continue;
      }
      const isAcross = ({ col, row }: OffsetCoords) => {
        const across = knownOwner(world, col, row);
        return across !== null && across !== owner;
      };
      line(isAcross, nationColor(owner), POLITICAL.borderAlpha);
    }
  };

  /** What the player is doing with a unit: the selection, where it can go, where the pointer would send it. */
  type Orders = {
    selectedTile: number | null;
    /** The tile the inspector describes, outlined as the selection is. */
    inspectedTile: number | null;
    /** The tile in hand in the settlement dock, outlined in the accent: distinct from the selection's white. */
    handTile: number | null;
    /** The tiles of the settlement open in that dock. */
    openTiles: readonly number[];
    reach: ReachableData | null;
    previewPath: readonly number[] | null;
    /** The viewer's nation, whose colour tints the reach. */
    viewer: number | null;
    /** The tiles a node about to be ordered would bring into supply. */
    supplyPreview: Uint32Array | null;
    /** What the supply lens marks, nothing out of it. */
    supplyMarks: readonly SupplyMark[];
  };

  const paintEntities = (drawn: DrawnOverlay, world: WorldState, layout: HexLayout, orders: Orders) => {
    const context = drawn.entities.clear();
    const centerOf = (tile: number) =>
      hexCenter(layout, { col: tile % world.columns, row: Math.floor(tile / world.columns) });
    const hexAt = (tile: number, inset = 0) => {
      const { x, y } = centerOf(tile);
      return context.poly(hexCorners(layout).map((corner, i) => corner * (1 - inset) + (i % 2 === 0 ? x : y)));
    };

    // the reach, as the simulation answered it: a tint, nothing more, since the panel says the cost
    if (orders.reach && orders.viewer !== null) {
      for (const tile of orders.reach.tiles) {
        if (tile !== orders.selectedTile) {
          hexAt(tile)
            .fill({ color: nationColor(orders.viewer), alpha: REACH_TINT_ALPHA })
            .stroke({
              width: Math.max(layout.size * 0.05, 1),
              color: nationColor(orders.viewer),
              alpha: REACH_EDGE_ALPHA,
            });
        }
      }
    }
    for (const { tile, kind } of orders.supplyMarks) {
      const color = tokenColor(SUPPLY_MARK_TOKENS[kind]);
      if (kind === "cutOff") {
        hexAt(tile).fill({ color, alpha: SUPPLY.cutOff });
      }
      hexAt(tile).stroke({ width: Math.max(layout.size * SUPPLY.mark, 2), color, alignment: 1 });
    }
    if (orders.supplyPreview) {
      const accent = tokenColor("--color-accent");
      for (const tile of orders.supplyPreview) {
        hexAt(tile)
          .fill({ color: accent, alpha: SUPPLY_PREVIEW.tint })
          .stroke({ width: Math.max(layout.size * 0.05, 1), color: accent, alpha: SUPPLY_PREVIEW.edgeAlpha });
      }
    }
    if (orders.openTiles.length) {
      const ivory = tokenColor("--color-ivory");
      for (const tile of orders.openTiles) {
        if (tile === orders.handTile) continue;
        hexAt(tile, 0.03)
          .fill({ color: ivory, alpha: 0.03 })
          .stroke({ width: Math.max(layout.size * 0.022, 0.7), color: ivory, alpha: OPEN_EDGE_ALPHA });
      }
    }
    // a unit and the ground it stands on are one outline
    for (const tile of new Set([orders.selectedTile, orders.inspectedTile])) {
      if (tile !== null) {
        hexAt(tile).stroke({ width: Math.max(layout.size * 0.1, 2), color: 0xffffff });
      }
    }
    if (orders.handTile !== null) {
      const amber = tokenColor("--color-amber");
      hexAt(orders.handTile, 0.03)
        .fill({ color: amber, alpha: 0.13 })
        .stroke({ width: Math.max(layout.size * 0.057, 1.5), color: amber });
    }
    // settlements, buildings and units are not drawn here: `MapEntityRenderer` has their sprites,
    // one layer down
  };

  const paintPath = (drawn: DrawnOverlay, world: WorldState, layout: HexLayout, orders: Orders) => {
    const context = drawn.path.clear();
    if (orders.selectedTile === null || !orders.previewPath || orders.previewPath.length === 0) {
      return;
    }
    const [start, ...steps] = pathCenters(layout, world, [orders.selectedTile, ...orders.previewPath]);
    context.moveTo(start.x, start.y);
    for (const { x, y } of steps) {
      context.lineTo(x, y);
    }
    context.stroke({ width: Math.max(layout.size * 0.08, 1.5), color: PATH_COLOR, alpha: PATH_ALPHA });
    const end = steps[steps.length - 1];
    context.circle(end.x, end.y, layout.size * 0.14).fill({ color: PATH_COLOR, alpha: PATH_ALPHA });
  };

  const drawOverlay = (pixi: PixiContext, world: WorldState, layout: HexLayout, shown: OverlayShown): DrawnOverlay => {
    const layer = new Container({ label: "world-overlay", zIndex: OVERLAY_Z_INDEX });
    // drawn twice side by side to wrap around east-west, like the map under it
    const { period } = wrapBounds(layout, world);
    const copiesX = [0, period];

    const rows = Array.from({ length: world.rows }, () => new GraphicsContext());
    const entities = new GraphicsContext();
    const path = new GraphicsContext();
    for (const x of copiesX) {
      const copy = layer.addChild(new Container({ label: "fog-and-borders", x }));
      for (const context of rows) {
        copy.addChild(new Graphics({ context }));
      }
    }
    for (const x of copiesX) {
      layer.addChild(new Graphics({ context: entities, x }));
    }
    // a path over the seam starts in one copy of the map and ends in the next: one more on either side,
    // for the end of it that comes in from beyond the two
    for (const x of [-period, ...copiesX, 2 * period]) {
      layer.addChild(new Graphics({ context: path, x }));
    }

    const drawn: DrawnOverlay = { layer, rows, entities, path, shown };
    for (let row = 0; row < world.rows; row++) {
      paintRow(drawn, world, layout, row);
    }
    pixi.world.addChild(layer);
    return drawn;
  };
</script>

<script lang="ts">
  import { untrack } from "svelte";

  type WorldOverlayRendererProps = {
    pixi: PixiContext;
    world: WorldState;
    layout: HexLayout;
    /**
     * Row-major indices of the tiles a delta changed. `null` repaints the whole overlay, which is
     * also what a new `world` does.
     */
    dirtyTiles?: Uint32Array | null;
    /** Row-major index of the tile to outline, if any. */
    selectedTile?: number | null;
    /** Row-major index of the tile the inspector describes, outlined likewise. */
    inspectedTile?: number | null;
    /** Row-major index of the tile in hand in the settlement dock, outlined in the accent. */
    handTile?: number | null;
    /** The tiles of the settlement open in that dock, faintly outlined. */
    openTiles?: readonly number[];
    /** Where the selected unit can get to, tinted in the viewer's colour. */
    reach?: ReachableData | null;
    /** The steps to the hovered tile, drawn as a line from the selected tile. */
    previewPath?: readonly number[] | null;
    /** The nation being played, for the reach's colour. */
    viewer?: number | null;
    /** The tiles a logistics node about to be ordered would bring into supply, in the accent. */
    supplyPreview?: Uint32Array | null;
    /** What the supply lens marks over the area in supply. */
    supplyMarks?: readonly SupplyMark[];
    /**
     * Draws who holds what - territories, spheres, borders - as the political lens does, or what the
     * viewer's supply reaches as the supply lens does.
     */
    shown?: OverlayShown;
  };
  const {
    pixi,
    world,
    layout,
    dirtyTiles = null,
    selectedTile = null,
    inspectedTile = null,
    handTile = null,
    openTiles = [],
    reach = null,
    previewPath = null,
    viewer = null,
    supplyPreview = null,
    supplyMarks = [],
    shown = null,
  }: WorldOverlayRendererProps = $props();

  let drawn = $state.raw<DrawnOverlay | null>(null);

  // the overlay is drawn whole when a full projection replaces the world
  $effect(() => {
    const currentDrawn = drawOverlay(
      pixi,
      world,
      layout,
      untrack(() => shown),
    );
    drawn = currentDrawn;
    return () => {
      drawn = null;
      currentDrawn.layer.destroy({ children: true });
      for (const context of currentDrawn.rows) {
        context.destroy();
      }
      currentDrawn.entities.destroy();
      currentDrawn.path.destroy();
    };
  });

  // repainted whole when the lens asks for something else
  $effect(() => {
    const nowShown = shown;
    const currentDrawn = drawn;
    if (!currentDrawn || currentDrawn.shown === nowShown) {
      return;
    }
    currentDrawn.shown = nowShown;
    for (let row = 0; row < world.rows; row++) {
      paintRow(currentDrawn, world, layout, row);
    }
  });

  // and row by row when a delta says which tiles moved
  $effect(() => {
    const changed = dirtyTiles;
    const orders: Orders = {
      selectedTile,
      inspectedTile,
      handTile,
      openTiles,
      reach,
      previewPath,
      viewer,
      supplyPreview,
      supplyMarks,
    };
    const currentDrawn = drawn;
    if (!currentDrawn) {
      return;
    }
    if (changed) {
      // a border is drawn by the tiles next to it, so a tile changing hands repaints the rows above and
      // below its own as well, where a lens draws borders
      const spread = currentDrawn.shown === null ? 0 : 1;
      // each row painted once, however many of its tiles changed
      const dirtyRows = new Uint8Array(world.rows);
      for (const index of changed) {
        if (index >= world.rows * world.columns) {
          continue;
        }
        const row = Math.floor(index / world.columns);
        dirtyRows.fill(1, Math.max(row - spread, 0), Math.min(row + spread + 1, world.rows));
      }
      for (let row = 0; row < world.rows; row++) {
        if (dirtyRows[row]) {
          paintRow(currentDrawn, world, layout, row);
        }
      }
    }
    // entities are sparse: redrawing them whole costs less than tracking which ones moved
    paintEntities(currentDrawn, world, layout, orders);
    paintPath(currentDrawn, world, layout, orders);
  });
</script>
