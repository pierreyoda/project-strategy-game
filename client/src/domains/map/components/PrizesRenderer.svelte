<script lang="ts" module>
  import { Container, Graphics, GraphicsContext } from "pixi.js";

  import type { PixiContext } from "../../../shared/pixi";
  import { entityCoords } from "../entities";
  import { type HexLayout, hexCenter, hexCorners, wrapBounds } from "../hexLayout";
  import type { HexMapData } from "../hexMap";
  import { createMapTag } from "../mapTag";

  /** With the enemies within reach. See `AttackTargetsRenderer`. */
  const PRIZES_Z_INDEX = 11;
  /**
   * How much of the color fills the hexes, and how thick their edge is, as a share of their radius. Bolder than the
   * tiles in reach, which are of the same color.
   */
  const HEX = { fill: 0.22, edge: 0.07, pointedFill: 0.38, pointedEdge: 0.1 };
  /** Where the bottom of the flag is, from the middle of the hex: under what stands there. */
  const FLAG_Y = 0.95;
  /** The height of a hex on screen, in pixels, under which the flags are left out. */
  const FLAGS_FROM = 44;
</script>

<script lang="ts">
  type PrizesRendererProps = {
    pixi: PixiContext;
    map: HexMapData;
    layout: HexLayout;
    /** The tiles of what the selected unit can take. A new list draws them again. */
    prizes: readonly number[];
    pointed: number | null;
    /** The color of whoever would take them. */
    color: number;
  };
  const { pixi, map, layout, prizes, pointed, color }: PrizesRendererProps = $props();

  $effect(() => {
    if (prizes.length === 0) {
      return;
    }
    const layer = pixi.world.addChild(new Container({ label: "prizes", zIndex: PRIZES_Z_INDEX }));
    const { size } = layout;
    const { period } = wrapBounds(layout, map);
    const shapes = new GraphicsContext();
    const centers = prizes.map((tile) => hexCenter(layout, entityCoords(map.columns, tile)));
    prizes.forEach((tile, index) => {
      const { x, y } = centers[index];
      const isPointed = tile === pointed;
      shapes
        .poly(hexCorners(layout).map((corner, i) => 0.95 * corner + (i % 2 === 0 ? x : y)))
        .fill({ color, alpha: isPointed ? HEX.pointedFill : HEX.fill })
        .stroke({ width: size * (isPointed ? HEX.pointedEdge : HEX.edge), color });
    });

    const flags: { tag: Container; destroy: () => void }[] = [];
    // in both copies of the map, side by side to wrap around east-west
    for (const x of [0, period]) {
      const copy = layer.addChild(new Container({ x }));
      copy.addChild(new Graphics({ context: shapes }));
      for (const center of centers) {
        const made = createMapTag([{ icon: "flag" }], color, pixi.app.renderer.resolution);
        copy.addChild(made.tag).position.set(center.x, center.y + FLAG_Y * size);
        flags.push(made);
      }
    }
    // for the screen rather than for the world: as large whatever the zoom
    const fit = () => {
      const zoom = pixi.world.scale.x;
      for (const { tag } of flags) {
        tag.scale = 1 / zoom;
        tag.visible = 2 * size * zoom >= FLAGS_FROM;
      }
    };
    fit();
    pixi.app.ticker.add(fit);

    return () => {
      pixi.app.ticker.remove(fit);
      flags.forEach(({ destroy }) => destroy());
      layer.destroy({ children: true });
      shapes.destroy();
    };
  });
</script>
