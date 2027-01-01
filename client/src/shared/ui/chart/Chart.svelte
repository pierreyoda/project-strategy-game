<script lang="ts">
  import { scaleLinear } from "d3-scale";
  import type { Snippet } from "svelte";

  import { type ChartPad, setChartFrame } from "./frame";

  type ChartProps = {
    /** What the chart says, for who cannot see it: its reading, rather than its name. */
    label: string;
    /** Omit the navy surface for plots embedded in another chart. */
    bare?: boolean;
    heading?: Snippet;
    /** From where to where each axis goes, in its own units. */
    x: readonly [number, number];
    y: readonly [number, number];
    /** In pixels; it is as wide as its container. */
    height: number;
    pad?: Partial<ChartPad>;
    /** Its lines and its axes, from back to front: SVG. */
    children: Snippet;
    /** What goes over it, a `ChartReadout`: HTML. */
    over?: Snippet;
    class?: string;
  };
  const { bare = false, heading, label, x, y, height, pad, children, over, class: className }: ChartProps = $props();

  let width = $state(0);
  let at = $state<number | null>(null);
  const room = $derived({ top: 0, right: 0, bottom: 0, left: 0, ...pad });
  const scaleX = $derived(scaleLinear(x, [room.left, width - room.right]));
  const scaleY = $derived(scaleLinear(y, [height - room.bottom, room.top]));

  setChartFrame({
    get x() {
      return scaleX;
    },
    get y() {
      return scaleY;
    },
    get width() {
      return width;
    },
    get height() {
      return height;
    },
    get pad() {
      return room;
    },
    get at() {
      return at;
    },
  });

  const follow = (event: PointerEvent & { currentTarget: HTMLElement }) => {
    at = scaleX.invert(event.clientX - event.currentTarget.getBoundingClientRect().left);
  };
</script>

<!--
  The parts of a chart are put together by whoever draws it: `ChartLine`, `ChartReference`, `ChartAxisX`, `ChartAxisY`.
  D3 only does the maths, scales and shapes: what is drawn is Svelte's.
-->
{#snippet plot()}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={["relative w-full", className]}
    style:height="{height}px"
    bind:clientWidth={width}
    onpointermove={over && follow}
    onpointerleave={over && (() => (at = null))}
  >
    {#if width > 0}
      <svg {width} {height} role="img" aria-label={label} class="block overflow-visible">{@render children()}</svg>
      {@render over?.()}
    {/if}
  </div>
{/snippet}
{#if bare}
  {@render heading?.()}
  {@render plot()}
{:else}
  <div class="chart-surface">
    {@render heading?.()}
    {@render plot()}
  </div>
{/if}

<style>
  .chart-surface {
    --tooltip-border: var(--color-signal);
    --color-warning: var(--color-amber);
    --color-line: #36566a;
    --color-fg: #fff4db;
    --color-fg-muted: #b7d1dc;
    --color-fg-subtle: #a8cad7;
    --color-surface: #0b2132;
    --color-surface-raised: #214458;
    --color-surface-overlay: #1c4056;
    --color-accent: var(--color-signal);
    color: var(--color-ivory);
    background:
      repeating-linear-gradient(90deg, transparent 0 26px, #8ff3ef0c 26px 27px), linear-gradient(#153346, #0b2132);
    padding: 3px 13px 5px;
  }
  .chart-surface :global(path[stroke]) {
    filter: drop-shadow(0 1px 3px #ffc87a3d);
  }
  .chart-surface :global(strong) {
    color: #ffdc99;
  }
</style>
