<script lang="ts">
  import type { Viewport } from "pixi-viewport";
  import type { Application } from "pixi.js";
  import { type HexLayout, hexCenter, wrapBounds } from "../../../map/hexLayout";
  import type { HexMapData } from "../../../map/hexMap";
  import SettlementTag from "./SettlementTag.svelte";

  const {
    camera,
    app,
    map,
    layout,
    tile,
    name,
    count,
    onclick,
  }: {
    camera: Viewport;
    app: Application;
    map: HexMapData;
    layout: HexLayout;
    tile: number;
    name: string;
    count: number;
    onclick: () => void;
  } = $props();
  let anchor: HTMLDivElement;
  $effect(() => {
    const { x, y } = hexCenter(layout, { col: tile % map.columns, row: Math.floor(tile / map.columns) });
    const { period } = wrapBounds(layout, map);
    let last = "";
    function place() {
      const scale = camera.scale.x;
      // Choose the same copy of the settlement as the one visible across the seam.
      const point = camera.toScreen(x + period * Math.round((camera.center.x - x) / period), y);
      const transform =
        "translate(" + Math.round(point.x) + "px," + Math.round(point.y + layout.size * scale * 0.61) + "px)";
      const style = scale < 1.3 ? "" : transform;
      if (style !== last) {
        anchor.hidden = !style;
        anchor.style.transform = style;
        last = style;
      }
    }
    anchor.hidden = true;
    place();
    app.ticker.add(place);
    return () => app.ticker.remove(place);
  });
</script>

<div class="absolute top-0 left-0" bind:this={anchor}><SettlementTag {name} {count} {onclick} /></div>
