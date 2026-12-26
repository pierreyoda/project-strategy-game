<script lang="ts" module>
  import { BlurFilter, ColorMatrixFilter, Container, type Filter, Graphics, GraphicsContext, Sprite } from "pixi.js";
  import { onDestroy, onMount } from "svelte";

  import { type PixiContext, tokenColor } from "../../../shared/pixi";
  import { entityCoords } from "../entities";
  import { type HexLayout, hexCenter, hexCorners, wrapBounds } from "../hexLayout";
  import type { HexMapData } from "../hexMap";
  import { createMutedFilter } from "../lensLook";
  import { TAG_FONT, type TagPart, type TagTone, createMapTag } from "../mapTag";
  import { type RoadSketch, hatchStripes, roadPieces } from "../roadSketch";
  import { type TerrainTextures, loadTerrainTextures } from "../terrainTextures";

  /** On the ground, right over the map's own roads, and under the deposits and all that stands on it. See `GameView`. */
  const GROUND_Z_INDEX = 1.5;
  /** The outlines and what is written over them, over everything: they are what the tool is for. */
  const MARKS_Z_INDEX = 12;

  /** What is left to lay of a road: pale, as a building going up is. */
  const LEFT = { alpha: 0.45, saturation: -0.6, brightness: 1.35 };
  /** The road being drawn, paler than one that is there, over its own light in the accent. */
  const PLANNED = { alpha: 0.85, saturation: -0.45, brightness: 1.25 };
  /** That light: how far it spreads, in pixels on screen, and how many times it is laid over itself. */
  const GLOW = { blur: 4, layers: 2 };
  /** The ground no road can take. */
  const BARRED = { ground: 0.2, stripes: 0.5, edge: 0.55 };
  /** What the hexes outlined are drawn with, as shares of their radius. */
  const OUTLINE = { start: 0.05, end: 0.06, glow: 0.24 };
  const START_ALPHA = 0.8;
  const REFUSED_FILL = 0.38;
  /** Between the top of a hex and what is written over it, in pixels on screen. */
  const TAG_GAP = 5;

  const NO_TILES: readonly number[] = [];

  const lookFilter = ({ saturation, brightness }: { saturation: number; brightness: number }): ColorMatrixFilter => {
    // at the resolution of the screen, like a lens's
    const filter = new ColorMatrixFilter({ resolution: "inherit" });
    filter.saturate(saturation);
    filter.brightness(brightness, true);
    return filter;
  };

  /** Everything drawn in one color, whatever its own. */
  const flatFilter = (color: number): ColorMatrixFilter => {
    const [red, green, blue] = [16, 8, 0].map((shift) => ((color >> shift) & 0xff) / 0xff);
    const filter = new ColorMatrixFilter({ resolution: "inherit" });
    filter.matrix = [0, 0, 0, 0, red, 0, 0, 0, 0, green, 0, 0, 0, 0, blue, 0, 0, 0, 1, 0];
    return filter;
  };
</script>

<script lang="ts">
  type RoadPlanRendererProps = {
    pixi: PixiContext;
    map: HexMapData;
    layout: HexLayout;
    /** What is left of each road being laid, from the tile it has reached. A new list draws them again. */
    works: readonly (readonly number[])[];
    /** The road being drawn, `null` while none is. */
    sketch: RoadSketch | null;
    /** Steps the roads being laid back to grey with the ground, for a lens. */
    muted?: boolean;
  };
  const { pixi, map, layout, works, sketch, muted = false }: RoadPlanRendererProps = $props();

  let roads = $state.raw<TerrainTextures["roads"] | null>(null);
  let fontsReady = $state(false);
  onMount(() => {
    loadTerrainTextures().then(
      (textures) => (roads = textures.roads),
      (error) => console.error("Failed to load the roads' textures:", error),
    );
    // see `TileConstructionTurnsOverlay`
    document.fonts.load(TAG_FONT).then(
      () => (fontsReady = true),
      (error) => console.error("Failed to load the roads' font:", error),
    );
  });

  const left = lookFilter(LEFT);
  const planned = lookFilter(PLANNED);
  const accentLight = flatFilter(tokenColor("--color-accent"));
  const blur = new BlurFilter({ strength: GLOW.blur, quality: 3, resolution: "inherit" });
  const mutedFilter = createMutedFilter();
  onDestroy(() => [left, planned, accentLight, blur, mutedFilter].forEach((filter) => filter.destroy()));

  const centerOf = (tile: number) => hexCenter(layout, entityCoords(map.columns, tile));

  /** Draw something in both copies of the map, side by side to wrap around east-west. */
  const inBothCopies = (layer: Container, draw: (copy: Container) => void) => {
    for (const x of [0, wrapBounds(layout, map).period]) {
      draw(layer.addChild(new Container({ x })));
    }
  };

  /** The tiles of a path as they will be once it is laid. */
  const drawRoad = (layer: Container, textures: TerrainTextures["roads"], path: readonly number[]) => {
    const pieces = roadPieces(map, path);
    inBothCopies(layer, (copy) => {
      for (const { tile, mask } of pieces) {
        const sprite = copy.addChild(
          new Sprite({ texture: textures[`road_${mask}.png`], anchor: 0.5, position: centerOf(tile) }),
        );
        sprite.setSize(layout.width, 2 * layout.size);
      }
    });
  };

  const addLayer = (label: string, zIndex: number, options: { alpha?: number; filters?: Filter[] } = {}) =>
    pixi.world.addChild(new Container({ label, zIndex, ...options }));

  $effect(() => {
    if (!roads || works.length === 0) {
      return;
    }
    const layer = addLayer("roads-under-way", GROUND_Z_INDEX, {
      alpha: LEFT.alpha,
      filters: muted ? [left, mutedFilter] : [left],
    });
    for (const path of works) {
      drawRoad(layer, roads, path);
    }
    return () => layer.destroy({ children: true });
  });

  // each on its own, and by what it draws: the pointer moves the end of a road all the time, and the mountains never
  const barred = $derived(sketch?.barred ?? NO_TILES);
  $effect(() => {
    if (barred.length === 0) {
      return;
    }
    const danger = tokenColor("--color-danger");
    const hatch = new GraphicsContext().poly(hexCorners(layout)).fill({ color: danger, alpha: BARRED.ground });
    for (const stripe of hatchStripes(layout)) {
      hatch.poly(stripe).fill({ color: danger, alpha: BARRED.stripes });
    }
    hatch.poly(hexCorners(layout)).stroke({ width: 1, color: danger, alpha: BARRED.edge });
    const layer = addLayer("no-road", GROUND_Z_INDEX);
    inBothCopies(layer, (copy) => {
      for (const tile of barred) {
        copy.addChild(new Graphics({ context: hatch, position: centerOf(tile) }));
      }
    });
    return () => {
      layer.destroy({ children: true });
      hatch.destroy();
    };
  });

  const path = $derived(sketch?.path ?? NO_TILES);
  $effect(() => {
    if (!roads || path.length === 0) {
      return;
    }
    const layer = addLayer("road-plan", GROUND_Z_INDEX);
    for (let i = 0; i < GLOW.layers; i++) {
      drawRoad(layer.addChild(new Container({ filters: [accentLight, blur] })), roads, path);
    }
    drawRoad(layer.addChild(new Container({ alpha: PLANNED.alpha, filters: [planned] })), roads, path);
    return () => layer.destroy({ children: true });
  });

  const start = $derived(sketch?.start ?? null);
  const refused = $derived(sketch?.refused ?? null);
  const tag = $derived(sketch?.tag ?? null);
  $effect(() => {
    const layer = addLayer("road-marks", MARKS_Z_INDEX);
    const marks = new GraphicsContext();
    const outline = (tile: number) => {
      const { x, y } = centerOf(tile);
      return marks.poly(hexCorners(layout).map((corner, i) => corner + (i % 2 === 0 ? x : y)));
    };
    if (start !== null) {
      outline(start).stroke({ width: OUTLINE.start * layout.size, color: 0xffffff, alpha: START_ALPHA });
    }
    const end = path.at(-1);
    if (end !== undefined) {
      const accent = tokenColor("--color-accent");
      outline(end).stroke({ width: OUTLINE.glow * layout.size, color: accent, alpha: 0.25, join: "round" });
      outline(end).stroke({ width: OUTLINE.end * layout.size, color: accent, join: "round" });
    }
    if (refused) {
      const danger = tokenColor("--color-danger");
      outline(refused.tile)
        .fill({ color: danger, alpha: REFUSED_FILL })
        .stroke({ width: OUTLINE.end * layout.size, color: danger, join: "round" });
    }
    inBothCopies(layer, (copy) => copy.addChild(new Graphics({ context: marks })));

    // written for the screen rather than for the world: as large whatever the zoom
    const written: { container: Container; top: number; destroy: () => void }[] = [];
    const write = (tile: number, parts: readonly TagPart[], tone: TagTone) => {
      const { x, y } = centerOf(tile);
      inBothCopies(layer, (copy) => {
        const { tag, destroy } = createMapTag(parts, tone, pixi.app.renderer.resolution);
        copy.addChild(tag).x = x;
        written.push({ container: tag, top: y - layout.size, destroy });
      });
    };
    if (fontsReady) {
      if (refused) {
        write(refused.tile, refused.icon ? [{ icon: refused.icon }, refused.text] : [refused.text], "danger");
      }
      if (tag && end !== undefined && end !== refused?.tile) {
        write(end, [`${tag.tiles} ${tag.tiles === 1 ? "tile" : "tiles"}`, { icon: "turns" }, `${tag.turns}`], "accent");
      }
    }
    const fit = () => {
      const scale = 1 / pixi.world.scale.x;
      for (const { container, top } of written) {
        container.scale = scale;
        container.y = top - TAG_GAP * scale;
      }
    };
    fit();
    pixi.app.ticker.add(fit);

    return () => {
      pixi.app.ticker.remove(fit);
      written.forEach(({ destroy }) => destroy());
      layer.destroy({ children: true });
      marks.destroy();
    };
  });
</script>
