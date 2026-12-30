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
    .rail :global(section[aria-label="Map lenses"]) {
      padding: 3px;
      background: #142d40;
      border: 0;
      backdrop-filter: none;
      border-radius: 11px 0;
      corner-shape: bevel;
      box-shadow: 0 4px 12px #102d4055;
    }
    .rail :global(section > div) {
      padding: 0;
    }
    .rail :global(.tool-label) {
      display: none;
    }
    .rail :global(.lens-buttons) {
      flex-direction: column;
      gap: 0;
    }
    .rail :global(.lens-buttons button) {
      width: 44px;
      height: 45px;
      color: var(--color-ivory);
    }
    .rail :global(.lens-buttons button:is(:hover, [aria-pressed="true"])) {
      color: var(--color-amber);
      background: #30526b;
    }
  }
  @container (60rem <= width < 84rem) {
    .tools.crowded {
      flex-direction: column;
    }
  }
</style>
