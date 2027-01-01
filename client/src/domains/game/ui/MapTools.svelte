<script lang="ts">
  import type { Snippet } from "svelte";
  import BuildPanel from "./BuildPanel.svelte";
  const {
    road,
    onRoad,
    rail,
    crowded = false,
    children,
  }: { road: boolean | undefined; onRoad: () => void; rail: boolean; crowded?: boolean; children: Snippet } = $props();
</script>

<div class="tools" class:rail class:crowded>
  {#if road !== undefined}<BuildPanel {road} {onRoad} />{/if}
  {@render children()}
</div>

<style>
  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: flex-end;
    gap: 12px;
    pointer-events: none;
  }
  .tools > :global(*) {
    pointer-events: auto;
  }
  @media (min-height: 640px) and (min-width: 900px) {
    .tools.rail {
      position: fixed;
      right: 16px;
      top: calc(var(--spacing-toolbar) + 154px);
      flex-direction: column;
      gap: 7px;
    }
    .rail {
      --lens-direction: column;
      --lens-pointer: block;
    }
    .rail :global(.legend) {
      position: absolute;
      right: calc(100% + 8px);
      top: calc(var(--step) * 45px);
      --legend-room: calc(100dvh - var(--spacing-toolbar) - 276px - var(--step) * 45px);
    }
  }
  @container (60rem <= width < 84rem) {
    .tools.crowded {
      flex-direction: column;
    }
  }
</style>
