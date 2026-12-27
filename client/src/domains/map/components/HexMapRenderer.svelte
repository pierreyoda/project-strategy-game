<script lang="ts" module>
  import {
    BufferImageSource,
    Container,
    type FederatedPointerEvent,
    Geometry,
    Graphics,
    GraphicsContext,
    Matrix,
    Mesh,
    RenderTexture,
    type Shader,
    Sprite,
    Texture,
    TilingSprite,
  } from "pixi.js";
  import { onDestroy, onMount } from "svelte";

  import type { PixiContext } from "../../../shared/pixi";
  import { GROUND_NOISE_SIZE, createGroundNoiseTexture } from "../groundNoise";
  import { createGroundShader, groundUniforms } from "../groundShader";
  import { type GroundTextures, loadGroundTextures } from "../groundTextures";
  import { type HexLayout, hexAt, hexCenter, hexCorners, mapHeight, wrapBounds, wrapHex } from "../hexLayout";
  import type { HexMapData, OffsetCoords } from "../hexMap";
  import { DEFAULT_MAP_LOOK, type MapLook } from "../mapLook";
  import { createMutedFilter } from "../lensLook";
  import type { GroundPicture, MapGround } from "../mapGround";
  import { TERRAIN_COLORS, isExplored } from "../terrain";
  import { type TerrainTextures, loadTerrainTextures } from "../terrainTextures";
  import { TERRAIN_TILES, pickForestVariant, pickTileIsDecorated, pickTileTint, pickTileVariant } from "../tileset";
  import { isForest } from "../vegetation";

  /** How far the pointer may slip between its press and its release for that to be a click, in CSS pixels. */
  const CLICK_SLACK = 5;

  /** Heights of a hex on screen, in pixels, over which the textured tiles fade in over the flat colors. */
  const TEXTURES_FADE_IN = { from: 16, to: 32 };
  /** Flat color of a wooded tile, darker than the plains, for the far zoomed out views. */
  const FOREST_COLOR = 0x4a7a3c;
  /** The map draws under everything the game puts over it, see `GameView`. */
  const MAP_Z_INDEX = 0;
  /**
   * The outline of the hovered hex, right over the map: a layer of its own, so that a lens muting the
   * map leaves it white.
   */
  const HOVER_Z_INDEX = 1;

  /**
   * The drawn map, kept addressable tile by tile.
   *
   * A session hands the renderer the tiles that changed rather than a new map, and the whole point of
   * carrying them is to repaint those alone: one shared `GraphicsContext` per row for the flat colors,
   * and one sprite per tile for the textures.
   */
  type DrawnMap = {
    layer: Container;
    /** Flat colors, one context per row, each drawn once per copy of the map. */
    rows: GraphicsContext[];
    texturedTiles: Container;
    /** Textured tiles, one sprite per tile indexed row-major, one array per copy of the map. */
    tileSprites: Sprite[][];
    roads: { layer: Container; sprites: Map<number, Sprite> }[];
    /** The ground noise over the textured tiles, generated for this map and destroyed with it. */
    noise: Texture;
    /**
     * The blended ground under the tiles, once its textures are loaded: one mesh over the whole map,
     * reading the terrains straight from the map's own buffer.
     */
    ground: {
      mesh: Mesh<Geometry, Shader>;
      geometry: Geometry;
      shader: Shader;
      source: BufferImageSource;
      /** The map's terrain, its rows padded: what the ground's data texture is uploaded from. */
      terrain: Uint8Array;
      /** Bytes per row of `terrain`. */
      stride: number;
    } | null;
  };

  const paintRow = (drawn: DrawnMap, map: HexMapData, layout: HexLayout, row: number) => {
    const context = drawn.rows[row].clear();
    const corners = hexCorners(layout);
    for (let col = 0; col < map.columns; col++) {
      const terrain = map.terrain[row * map.columns + col];
      // nothing is known of an unexplored tile, so nothing is drawn of it
      if (!isExplored(terrain)) {
        continue;
      }
      const { x, y } = hexCenter(layout, { col, row });
      const wooded = isForest(map.vegetation?.[row * map.columns + col]);
      context
        .poly(corners.map((corner, i) => corner + (i % 2 === 0 ? x : y)))
        .fill(wooded ? FOREST_COLOR : TERRAIN_COLORS[terrain])
        .stroke({ width: 1, color: 0x000000, alpha: 0.15 });
    }
  };

  // Keep the full untrimmed hex as the registration box, even for narrow straight roads.
  const paintRoad = (
    drawn: DrawnMap,
    layout: HexLayout,
    coords: OffsetCoords,
    index: number,
    texture: Texture | undefined,
  ) => {
    for (const { layer, sprites } of drawn.roads) {
      const existing = sprites.get(index);
      if (!texture) {
        existing?.destroy();
        sprites.delete(index);
        continue;
      }
      const sprite = existing ?? layer.addChild(new Sprite({ anchor: 0.5, position: hexCenter(layout, coords) }));
      sprite.texture = texture;
      sprite.setSize(layout.width, 2 * layout.size);
      sprites.set(index, sprite);
    }
  };

  const paintTexturedTile = (
    drawn: DrawnMap,
    map: HexMapData,
    layout: HexLayout,
    textures: TerrainTextures | null,
    look: MapLook,
    index: number,
  ) => {
    const terrain = map.terrain[index];
    const coords = { col: index % map.columns, row: Math.floor(index / map.columns) };
    const explored = textures !== null && isExplored(terrain);
    const mask = map.roadMasks?.[index];
    if (mask || drawn.roads[0].sprites.has(index)) {
      paintRoad(drawn, layout, coords, index, explored && mask ? textures.roads[`road_${mask}.png`] : undefined);
    }
    // trees stand over whatever the terrain's own tile would have shown
    const wooded = explored && isForest(map.vegetation?.[index]) && textures[terrain].forest.length > 0;
    // the ground layer paints the ground: a tile with nothing standing on it has nothing left to draw
    const visible =
      explored && (wooded || TERRAIN_TILES[terrain].feature || pickTileIsDecorated(textures[terrain], coords, look));
    for (const sprites of drawn.tileSprites) {
      const sprite = sprites[index];
      sprite.visible = visible;
      if (!visible) {
        continue;
      }
      sprite.texture = wooded
        ? pickForestVariant(textures[terrain], coords)
        : pickTileVariant(textures[terrain], coords, look);
      // Directional lighting and upright trees require the same orientation on every hex.
      sprite.setSize(layout.width, 2 * layout.size);
      sprite.tint = pickTileTint(coords, look);
    }
  };

  const drawMap = (
    pixi: PixiContext,
    map: HexMapData,
    layout: HexLayout,
    textures: TerrainTextures | null,
    grounds: GroundTextures | null,
    look: MapLook,
  ): DrawnMap => {
    const layer = new Container({ label: "hex-map", zIndex: MAP_Z_INDEX });
    // drawn twice side by side to wrap around east-west, see `wrapBounds`
    const { period } = wrapBounds(layout, map);
    const copiesX = [0, period];

    const rows = Array.from({ length: map.rows }, () => new GraphicsContext());
    for (const x of copiesX) {
      const copy = layer.addChild(new Container({ label: "flat-tiles", x }));
      for (const context of rows) {
        copy.addChild(new Graphics({ context }));
      }
    }

    // over the flat colors, which also fill any gap between the textured tiles
    const texturedTiles = layer.addChild(new Container({ label: "textured-tiles", isRenderGroup: true }));

    // the ground first, under the tiles that still stand on it
    let ground: DrawnMap["ground"] = null;
    if (grounds) {
      // WebGL reads a texture's rows 4 bytes at a time, and PixiJS leaves it at that: a row of one byte
      // per tile is padded to a multiple of 4, or the upload of any map of other widths fails, and the
      // whole ground reads as the terrain numbered 0 - deep water
      const stride = Math.ceil(map.columns / 4) * 4;
      const terrain = new Uint8Array(stride * map.rows);
      for (let row = 0; row < map.rows; row++) {
        terrain.set(map.terrain.subarray(row * map.columns, (row + 1) * map.columns), row * stride);
      }
      const source = new BufferImageSource({
        resource: terrain,
        width: stride,
        height: map.rows,
        format: "r8unorm",
        scaleMode: "nearest",
        alphaMode: "no-premultiply-alpha",
      });
      const shader = createGroundShader(source, grounds, groundUniforms(map, layout, period, look));
      // the odd rows of the second copy stick out past it by half a hex
      const [right, bottom] = [2 * period + layout.width, mapHeight(layout, map)];
      const geometry = new Geometry({
        attributes: { aPosition: new Float32Array([0, 0, right, 0, right, bottom, 0, bottom]) },
        indexBuffer: new Uint32Array([0, 1, 2, 0, 2, 3]),
      });
      const mesh = texturedTiles.addChild(new Mesh({ label: "ground", geometry, shader }));
      ground = { mesh, geometry, shader, source, terrain, stride };
    }

    const tileSprites = copiesX.map((x) => {
      const copy = texturedTiles.addChild(new Container({ x }));
      return Array.from({ length: map.rows * map.columns }, (_, index) =>
        copy.addChild(
          new Sprite({
            texture: Texture.EMPTY,
            anchor: 0.5,
            visible: false,
            position: hexCenter(layout, { col: index % map.columns, row: Math.floor(index / map.columns) }),
          }),
        ),
      );
    });

    // the noise's own period has to divide the map's, or the second copy would not match the first
    const noise = createGroundNoiseTexture(look.noiseDepth);
    const noiseWorldSize = period / Math.max(1, Math.round(period / look.noiseWorldSize));
    texturedTiles.addChild(
      new TilingSprite({
        label: "ground-noise",
        texture: noise,
        // the odd rows of the second copy stick out past it by half a hex
        width: 2 * period + layout.width,
        height: mapHeight(layout, map),
        tileScale: { x: noiseWorldSize / GROUND_NOISE_SIZE, y: noiseWorldSize / GROUND_NOISE_SIZE },
        blendMode: "multiply",
      }),
    );

    const roads = copiesX.map((x) => ({
      layer: texturedTiles.addChild(new Container({ label: "roads", x })),
      sprites: new Map<number, Sprite>(),
    }));
    const drawn: DrawnMap = { layer, rows, texturedTiles, tileSprites, roads, noise, ground };
    for (let row = 0; row < map.rows; row++) {
      paintRow(drawn, map, layout, row);
    }
    for (let index = 0; index < map.rows * map.columns; index++) {
      paintTexturedTile(drawn, map, layout, textures, look, index);
    }
    pixi.world.addChild(layer);
    return drawn;
  };

  /** Draw a piece of the map once more, off the screen: see `MapGround`. */
  const pictureOf = (
    { app }: PixiContext,
    { layer, texturedTiles }: DrawnMap,
    map: HexMapData,
    layout: HexLayout,
    { tile, width, height, hexHeight }: GroundPicture,
  ): HTMLCanvasElement => {
    const scale = hexHeight / (2 * layout.size);
    const center = hexCenter(layout, { col: tile % map.columns, row: Math.floor(tile / map.columns) });
    // from the map's second copy where the first has nothing west of the tile
    const { period, minLeft } = wrapBounds(layout, map);
    const x = center.x - width / (2 * scale) < minLeft ? center.x + period : center.x;
    const texture = RenderTexture.create({ width, height, resolution: app.renderer.resolution });
    // what a lens and the zoom do to the map on the screen is not the ground's own look
    const { filters } = layer;
    const { alpha, visible } = texturedTiles;
    layer.filters = [];
    texturedTiles.alpha = 1;
    texturedTiles.visible = true;
    app.renderer.render({
      container: layer,
      target: texture,
      transform: new Matrix(scale, 0, 0, scale, width / 2 - x * scale, height / 2 - center.y * scale),
      clearColor: [0, 0, 0, 0],
    });
    layer.filters = [...(filters ?? [])];
    texturedTiles.alpha = alpha;
    texturedTiles.visible = visible;
    const picture = app.renderer.texture.generateCanvas(texture) as HTMLCanvasElement;
    texture.destroy(true);
    return picture;
  };
</script>

<script lang="ts">
  type HexMapRendererProps = {
    pixi: PixiContext;
    map: HexMapData;
    layout: HexLayout;
    /**
     * Row-major indices of the tiles whose terrain changed since the last paint, as a projection's
     * delta reports them. `null` repaints the whole map, which is also what a new `map` does.
     */
    dirtyTiles?: Uint32Array | null;
    /** Draws the flat colors of the terrains only, without the textures of their tiles. */
    flatColors?: boolean;
    /** Steps the map back to grey, for a lens to bring something forward over it. */
    muted?: boolean;
    /** The knobs of the textured tiles' variety. A new one redraws the map whole. */
    look?: MapLook;
    /** Called when the pointer moves to another tile, with `null` once it leaves the map. */
    onTileHover?: (tile: OffsetCoords | null) => void;
    /** Called when a tile is clicked, `shift` being held or not. */
    onTileClick?: (tile: OffsetCoords, shift: boolean) => void;
    /** Called when a tile is clicked twice in a row, as fast as the system has it, after both of its clicks. */
    onTileDoubleClick?: (tile: OffsetCoords) => void;
    /** Called when a tile is right-clicked: an order to whatever is selected. */
    onTileOrder?: (tile: OffsetCoords) => void;
    /** Called with the ground once it is drawn whole, and with `null` when it goes. */
    onGround?: (ground: MapGround | null) => void;
  };
  const {
    pixi,
    map,
    layout,
    dirtyTiles = null,
    flatColors = false,
    muted = false,
    look = DEFAULT_MAP_LOOK,
    onTileHover,
    onTileClick,
    onTileDoubleClick,
    onTileOrder,
    onGround,
  }: HexMapRendererProps = $props();

  let textures = $state.raw<TerrainTextures | null>(null);
  let grounds = $state.raw<GroundTextures | null>(null);
  onMount(() => {
    loadTerrainTextures().then(
      (loadedTextures) => (textures = loadedTextures),
      (error) => console.error("Failed to load the terrain textures:", error),
    );
    loadGroundTextures().then(
      (loadedGrounds) => (grounds = loadedGrounds),
      (error) => console.error("Failed to load the ground textures:", error),
    );
  });

  let drawn = $state.raw<DrawnMap | null>(null);

  // the map is drawn whole when it is replaced, and when the textures finally load
  $effect(() => {
    const currentMap = map;
    const currentTextures = textures;
    const currentDrawn = drawMap(pixi, currentMap, layout, currentTextures, grounds, look);
    drawn = currentDrawn;

    const hoverOutline = new GraphicsContext().poly(hexCorners(layout)).stroke({ width: 3, color: 0xffffff });
    const hoverMarker = pixi.world.addChild(
      new Graphics({ label: "hex-hover", context: hoverOutline, visible: false, zIndex: HOVER_Z_INDEX }),
    );

    // the textured tiles fade in once hexes are large enough on screen for their details
    const updateTexturesOpacity = () => {
      const hexHeight = 2 * layout.size * pixi.world.scale.y;
      const fadeIn = (hexHeight - TEXTURES_FADE_IN.from) / (TEXTURES_FADE_IN.to - TEXTURES_FADE_IN.from);
      currentDrawn.texturedTiles.alpha = flatColors ? 0 : Math.min(Math.max(fadeIn, 0), 1);
      currentDrawn.texturedTiles.visible = currentDrawn.texturedTiles.alpha > 0;
    };
    pixi.app.ticker.add(updateTexturesOpacity);

    let hoveredTile: OffsetCoords | null = null;
    const hover = (tile: OffsetCoords | null) => {
      if (tile?.col !== hoveredTile?.col || tile?.row !== hoveredTile?.row) {
        hoveredTile = tile;
        onTileHover?.(tile);
      }
    };
    const onPointerMove = (event: FederatedPointerEvent) => {
      // unwrapped, to outline the hex actually under the pointer, in either copy of the map
      const hex = hexAt(layout, event.getLocalPosition(currentDrawn.layer));
      const tile = wrapHex(currentMap, hex);
      hoverMarker.visible = tile !== null;
      hoverMarker.position = hexCenter(layout, hex);
      hover(tile);
    };
    const onPointerLeave = () => {
      hoverMarker.visible = false;
      hover(null);
    };
    const tileUnder = (event: FederatedPointerEvent) =>
      wrapHex(currentMap, hexAt(layout, event.getLocalPosition(currentDrawn.layer)));
    let pressedAt = { x: 0, y: 0 };
    const onPointerDown = ({ global }: FederatedPointerEvent) => {
      pressedAt = { x: global.x, y: global.y };
    };
    /** The tiles of the last two clicks, the latest first, `null` for one that was none. */
    let clicked: [OffsetCoords | null, OffsetCoords | null] = [null, null];
    const onPointerTap = (event: FederatedPointerEvent) => {
      // a right click taps as well: it is an order, and only that
      if (event.button !== 0) {
        return;
      }
      // and so does letting go of the map after dragging it, wherever that is
      if (Math.hypot(event.global.x - pressedAt.x, event.global.y - pressedAt.y) > CLICK_SLACK) {
        clicked = [null, null];
        return;
      }
      const tile = tileUnder(event);
      clicked = [tile, clicked[0]];
      if (tile) {
        onTileClick?.(tile, event.shiftKey);
      }
    };
    // the page's own event rather than a count of taps: how fast is a setting of the system's
    const onDoubleClick = () => {
      const [last, first] = clicked;
      clicked = [null, null];
      if (last && last.col === first?.col && last.row === first.row) {
        onTileDoubleClick?.(last);
      }
    };
    const onRightClick = (event: FederatedPointerEvent) => {
      const tile = tileUnder(event);
      if (tile) {
        onTileOrder?.(tile);
      }
    };
    pixi.world
      .on("pointermove", onPointerMove)
      .on("pointerleave", onPointerLeave)
      .on("pointerdown", onPointerDown)
      .on("pointertap", onPointerTap)
      .on("rightclick", onRightClick);
    const { canvas } = pixi.app;
    canvas.addEventListener("dblclick", onDoubleClick);

    return () => {
      pixi.app.ticker.remove(updateTexturesOpacity);
      pixi.world
        .off("pointermove", onPointerMove)
        .off("pointerleave", onPointerLeave)
        .off("pointerdown", onPointerDown)
        .off("pointertap", onPointerTap)
        .off("rightclick", onRightClick);
      canvas.removeEventListener("dblclick", onDoubleClick);
      drawn = null;
      hoverMarker.destroy();
      // the textures are shared, cached by PixiJS's `Assets`; the noise is this map's own
      currentDrawn.layer.destroy({ children: true });
      currentDrawn.noise.destroy(true);
      if (currentDrawn.ground) {
        // the mesh went with the layer; what it drew with is this map's own
        currentDrawn.ground.shader.destroy();
        currentDrawn.ground.geometry.destroy();
        currentDrawn.ground.source.destroy();
      }
      for (const context of currentDrawn.rows) {
        context.destroy();
      }
      hoverOutline.destroy();
    };
  });

  // without its textures yet, the map is no picture of anything
  $effect(() => {
    if (!drawn || !textures || !grounds) {
      return;
    }
    const currentDrawn = drawn;
    onGround?.({ picture: (wanted) => pictureOf(pixi, currentDrawn, map, layout, wanted) });
    return () => onGround?.(null);
  });

  // a lens greys the whole map, textured and flat alike; the filter outlives the maps it is set on
  const mutedFilter = createMutedFilter();
  $effect(() => {
    if (drawn) {
      drawn.layer.filters = muted ? [mutedFilter] : [];
    }
  });
  onDestroy(() => mutedFilter.destroy());

  // and tile by tile when a delta says which ones moved: a unit stepping into the fog repaints two
  // rows, not the map
  $effect(() => {
    const changed = dirtyTiles;
    const currentDrawn = drawn;
    if (!currentDrawn || !changed) {
      return;
    }
    // the indices come up in ascending order, so a row is painted once; out of order, the worst
    // that happens is painting one twice
    let paintedRow = -1;
    const ground = currentDrawn.ground;
    for (const index of changed) {
      if (index >= map.rows * map.columns) {
        continue;
      }
      paintTexturedTile(currentDrawn, map, layout, textures, look, index);
      const row = Math.floor(index / map.columns);
      if (ground) {
        ground.terrain[row * ground.stride + (index % map.columns)] = map.terrain[index];
      }
      if (row !== paintedRow) {
        paintRow(currentDrawn, map, layout, row);
        paintedRow = row;
      }
    }
    // one upload for the whole delta
    ground?.source.update();
  });
</script>
