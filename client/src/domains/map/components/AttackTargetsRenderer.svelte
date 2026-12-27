<script lang="ts" module>
  import { Container, Graphics, GraphicsContext } from "pixi.js";
  import { onMount } from "svelte";

  import { type PixiContext, tokenColor } from "../../../shared/pixi";
  import { oddsText, oddsTone } from "../attackLook";
  import { entityCoords } from "../entities";
  import { type HexLayout, hexCenter, hexCorners, pathCenters, wrapBounds } from "../hexLayout";
  import type { HexMapData } from "../hexMap";
  import { TAG_FONT, createMapTag } from "../mapTag";

  /** Over what the overlay draws of the selected unit, under what the road tool writes. See `GameView`. */
  const TARGETS_Z_INDEX = 11;
  /** The hexes of the enemies within reach, and of the one pointed at, as shares of their radius. */
  const HEX = { fill: 0.1, edge: 0.03, pointedFill: 0.26, pointedEdge: 0.06 };
  /** From the attacker to the enemy pointed at: half its length and half its width, as shares of a hex's radius. */
  const ARROW = { length: 0.23, width: 0.21, shaft: 0.1 };
  /** Where the bottom of the odds is, from the middle of the hex: over the top of the counter. */
  const ODDS_Y = -0.42;
  /** The height of a hex on screen, in pixels, under which the odds are left out: they would cover the counters. */
  const ODDS_FROM = 44;
</script>

<script lang="ts">
  type AttackTargetsRendererProps = {
    pixi: PixiContext;
    map: HexMapData;
    layout: HexLayout;
    /** The tiles of the enemies the selected unit can attack, and the odds of it. A new list draws them again. */
    targets: readonly { tile: number; odds: number }[];
    /** The attack pointed at, or open in the sheet: an arrow from one tile to the other. */
    pointed: { from: number; to: number } | null;
  };
  const { pixi, map, layout, targets, pointed }: AttackTargetsRendererProps = $props();

  let fontsReady = $state(false);
  onMount(() => {
    // see `TileConstructionTurnsOverlay`
    document.fonts.load(TAG_FONT).then(
      () => (fontsReady = true),
      (error) => console.error("Failed to load the odds' font:", error),
    );
  });

  // primitives, for a new object naming the same tiles not to draw it all again
  const from = $derived(pointed?.from ?? null);
  const to = $derived(pointed?.to ?? null);

  $effect(() => {
    if (targets.length === 0) {
      return;
    }
    const layer = pixi.world.addChild(new Container({ label: "attack-targets", zIndex: TARGETS_Z_INDEX }));
    const danger = tokenColor("--color-danger");
    const { size } = layout;
    const { period } = wrapBounds(layout, map);
    const shapes = new GraphicsContext();
    const centerOf = (tile: number) => hexCenter(layout, entityCoords(map.columns, tile));
    for (const { tile } of targets) {
      const { x, y } = centerOf(tile);
      const isPointed = tile === to;
      shapes
        .poly(hexCorners(layout).map((corner, i) => 0.95 * corner + (i % 2 === 0 ? x : y)))
        .fill({ color: danger, alpha: isPointed ? HEX.pointedFill : HEX.fill })
        .stroke({ width: size * (isPointed ? HEX.pointedEdge : HEX.edge), color: danger });
    }
    const arrow = new GraphicsContext();
    let arrowAt: { x: number; y: number; rotation: number } | null = null;
    if (from !== null && to !== null) {
      const [start, end] = pathCenters(layout, map, [from, to]);
      const [length, width, shaft] = [ARROW.length, ARROW.width, ARROW.shaft].map((share) => share * size);
      arrow
        .poly([-length, -shaft, 0, -shaft, 0, -width, length, 0, 0, width, 0, shaft, -length, shaft])
        .fill(danger)
        .stroke({ width: 0.025 * size, color: tokenColor("--color-ground") });
      arrowAt = {
        x: (start.x + end.x) / 2,
        y: (start.y + end.y) / 2,
        rotation: Math.atan2(end.y - start.y, end.x - start.x),
      };
    }

    const odds: { tag: Container; destroy: () => void }[] = [];
    // in both copies of the map, side by side to wrap around east-west, and an arrow over the seam past them
    for (const x of [-period, 0, period, 2 * period]) {
      const copy = layer.addChild(new Container({ x }));
      copy.addChild(new Graphics({ context: shapes }));
      if (arrowAt) {
        copy.addChild(new Graphics({ context: arrow, ...arrowAt }));
      }
      for (const target of fontsReady ? targets : []) {
        const made = createMapTag(
          [{ toned: oddsText(target.odds) }],
          oddsTone(target.odds),
          pixi.app.renderer.resolution,
        );
        const at = centerOf(target.tile);
        copy.addChild(made.tag).position.set(at.x, at.y + ODDS_Y * size);
        odds.push(made);
      }
    }
    // written for the screen rather than for the world: as large whatever the zoom
    const fit = () => {
      const zoom = pixi.world.scale.x;
      for (const { tag } of odds) {
        tag.scale = 1 / zoom;
        tag.visible = 2 * size * zoom >= ODDS_FROM;
      }
    };
    fit();
    pixi.app.ticker.add(fit);

    return () => {
      pixi.app.ticker.remove(fit);
      odds.forEach(({ destroy }) => destroy());
      layer.destroy({ children: true });
      shapes.destroy();
      arrow.destroy();
    };
  });
</script>
