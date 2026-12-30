<script lang="ts">
  import type { Viewport } from "pixi-viewport";
  import type { Application } from "pixi.js";
  import type { Snippet } from "svelte";

  import { type HexLayout, hexCenter, wrapBounds } from "../../map/hexLayout";
  import type { HexMapData } from "../../map/hexMap";
  import { besideHex } from "./framing";

  type BesideTileProps = {
    app: Application;
    camera: Viewport;
    map: HexMapData;
    layout: HexLayout;
    /** Row-major index of the tile it stands beside. */
    tile: number;
    /** Another it stays clear of, on the other side from it. */
    clearOf: number;
    attackCard?: boolean;
    children: Snippet;
  };
  const { app, camera, map, layout, tile, clearOf, attackCard = false, children }: BesideTileProps = $props();

  let card: HTMLDivElement;

  const centerOf = (index: number) =>
    hexCenter(layout, { col: index % map.columns, row: Math.floor(index / map.columns) });

  // where the camera is, frame after frame: the player may be moving it
  $effect(() => {
    const target = centerOf(tile);
    const { period } = wrapBounds(layout, map);
    /** As far as there is to go from one to another, the map repeating east-west. */
    const nearest = (by: number) => by - period * Math.round(by / period);
    const side = nearest(centerOf(clearOf).x - target.x) > 0 ? "west" : "east";
    const place = () => {
      // of the copies of the map, the one in the middle of the view
      const { x, y } = camera.toScreen(camera.center.x + nearest(target.x - camera.center.x), target.y);
      const width = card.offsetWidth,
        height = card.offsetHeight;
      // The forecast points to the hex 26px above its bottom edge. Keep capture cards centred.
      const offset = attackCard ? height / 2 - 26 : 0;
      const at = besideHex(
        { x, y: y - offset, reach: (layout.width / 2) * camera.scale.x + (attackCard ? 4 : 0) },
        { width, height },
        { width: camera.screenWidth, height: camera.screenHeight },
        side,
      );
      if (attackCard) {
        const west = at.x + width / 2 < x;
        card.style.setProperty("--tip-left", west ? "100%" : "-9px");
        card.style.setProperty("--tip-direction", west ? "-1" : "1");
        card.style.setProperty("--tip-y", Math.round(y - at.y) + "px");
      }
      card.style.transform = `translate(${Math.round(at.x)}px, ${Math.round(at.y)}px)`;
    };
    place();
    app.ticker.add(place);
    return () => app.ticker.remove(place);
  });
</script>

<!-- What there is to say of a tile, next to it on the map, which stays the pointer's. -->
<div bind:this={card} class="pointer-events-none absolute top-0 left-0">{@render children()}</div>
