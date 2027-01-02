<script lang="ts" module>
  import { Container, Graphics, GraphicsContext } from "pixi.js";
  import { onMount } from "svelte";

  import { type PixiContext, tokenColor } from "../../../shared/pixi";
  import { type HexLayout, wrapBounds } from "../hexLayout";
  import type { HexMapData } from "../hexMap";
  import { TAG_FONT, TAG_HEIGHT, createMapTag } from "../mapTag";
  import { type RaidRoute, routeLine } from "../raidRoutes";

  /** Over the fog and the borders, under what the selected unit can do. See `GameView`. */
  const ROUTES_Z_INDEX = 10.5;
  /** As shares of a hex's radius. Lined in the dark, to be told from any ground. */
  const ARROW = { width: 0.13, dash: 0.34, gap: 0.42, head: 0.42, outline: 0.07 };
  /** The height of a hex on screen, in pixels, under which a route goes without its label. */
  const LABELS_FROM = 18;
</script>

<script lang="ts">
  type RaidRoutesRendererProps = {
    pixi: PixiContext;
    map: HexMapData;
    layout: HexLayout;
    /** The raids on the player. A new list draws them again. */
    routes: readonly RaidRoute[];
  };
  const { pixi, map, layout, routes }: RaidRoutesRendererProps = $props();

  let fontsReady = $state(false);
  onMount(() => {
    // see `TileConstructionTurnsOverlay`
    document.fonts.load(TAG_FONT).then(
      () => (fontsReady = true),
      (error) => console.error("Failed to load the raids' font:", error),
    );
  });

  const drawArrow = (route: RaidRoute): GraphicsContext => {
    const { size } = layout;
    const { start, end } = routeLine(layout, map, route);
    const length = Math.hypot(end.x - start.x, end.y - start.y);
    const [ux, uy] = [(end.x - start.x) / length, (end.y - start.y) / length];
    const at = (along: number, aside = 0) =>
      [start.x + ux * along - uy * aside, start.y + uy * along + ux * aside] as const;
    const head = ARROW.head * size;
    const last = Math.max(length - head, 0);
    const arrow = new GraphicsContext();
    const line = (width: number, color: number, alpha: number) => {
      // laid out from the head, for the dashes always to end against it
      for (let to = last; to > 0; to -= (ARROW.dash + ARROW.gap) * size) {
        arrow.moveTo(...at(Math.max(to - ARROW.dash * size, 0))).lineTo(...at(to));
      }
      arrow.stroke({ width, color, alpha, cap: "round" });
    };
    const dark = tokenColor("--color-ground");
    const outline = ARROW.outline * size;
    const tip = [...at(last, -0.62 * head), ...at(length), ...at(last, 0.62 * head)];
    line(ARROW.width * size + 2 * outline, dark, 0.8);
    arrow.poly(tip).stroke({ width: 2 * outline, color: dark, alpha: 0.8, join: "round" });
    line(ARROW.width * size, route.color, 1);
    return arrow.poly(tip).fill(route.color);
  };

  $effect(() => {
    if (routes.length === 0) {
      return;
    }
    const layer = pixi.world.addChild(new Container({ label: "raid-routes", zIndex: ROUTES_Z_INDEX }));
    const { period } = wrapBounds(layout, map);
    const arrows = routes.map(drawArrow);
    const labels: { tag: Container; destroy: () => void; middle: number }[] = [];
    // in both copies of the map, side by side to wrap around east-west, and an arrow over the seam past them
    for (const x of [-period, 0, period, 2 * period]) {
      const copy = layer.addChild(new Container({ x }));
      for (const context of arrows) {
        copy.addChild(new Graphics({ context }));
      }
      for (const route of fontsReady ? routes : []) {
        const made = createMapTag([{ icon: "turns" }, route.label], route.tone, pixi.app.renderer.resolution);
        const { label } = routeLine(layout, map, route);
        copy.addChild(made.tag).x = label.x;
        labels.push({ ...made, middle: label.y });
      }
    }
    // written for the screen rather than for the world: as large whatever the zoom
    const fit = () => {
      const zoom = pixi.world.scale.x;
      for (const { tag, middle } of labels) {
        tag.scale = 1 / zoom;
        tag.y = middle + TAG_HEIGHT / 2 / zoom;
        tag.visible = 2 * layout.size * zoom >= LABELS_FROM;
      }
    };
    fit();
    pixi.app.ticker.add(fit);

    return () => {
      pixi.app.ticker.remove(fit);
      labels.forEach(({ destroy }) => destroy());
      layer.destroy({ children: true });
      arrows.forEach((context) => context.destroy());
    };
  });
</script>
