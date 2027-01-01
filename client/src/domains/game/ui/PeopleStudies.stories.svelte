<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LandfallInspection from "./LandfallInspection.svelte";
  import { LANDFALL } from "./settlement/settlementSamples";
  import { GROWING, STARVING, DARK, READY, RISING, FULL, HELD_BACK } from "./settlement/peopleSamples";
  import type { SettlementPage } from "../session/protocol";
  const { Story } = defineMeta({ title: "Game/Settlement people/On the map", parameters: { layout: "fullscreen" } });
  const samples = {
    Growing: GROWING,
    Full: { ...FULL, raise: { ...GROWING.raise!, missing: 500 } },
    Limited: HELD_BACK,
    Hunger: STARVING,
    Blackout: DARK,
    Ready: READY,
    Building: RISING,
  };
</script>

<script lang="ts">
  let scenario = $state<keyof typeof samples>("Growing"),
    locked = $state(false),
    page = $state<SettlementPage>("people");
  const city = $derived({ ...LANDFALL, ...samples[scenario], dark: scenario === "Blackout" });
  function select(s: keyof typeof samples) {
    scenario = s;
    page = "people";
  }
</script>

<Story name="Landfall" asChild>
  <div class="comparison">
    <LandfallInspection {city} bind:page bind:locked onRaise={() => select("Building")}>
      {#snippet controls()}
        <div class="picker">
          <nav aria-label="Population scenarios">
            {#each Object.keys(samples) as s (s)}<button
                aria-pressed={scenario === s}
                onclick={() => select(s as keyof typeof samples)}
              >
                {s}
              </button>{/each}
            <button aria-pressed={locked} onclick={() => (locked = !locked)}>Resolving</button>
          </nav>
        </div>
      {/snippet}
    </LandfallInspection>
  </div>
</Story>

<style>
  .picker {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 14px);
    right: 16px;
    display: grid;
    justify-items: end;
    gap: 4px;
    max-width: min(95vw, 100vw - 395px);
  }
  nav {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    background: #102d40;
    padding: 3px;
    border-radius: 10px 0;
    corner-shape: bevel;
    box-shadow: 0 3px 12px #102d4044;
  }
  button {
    color: #fff3d6;
    font: 700 15px var(--font-display);
    padding: 5px 12px;
    cursor: pointer;
  }
  nav button {
    font-size: 13px;
    padding: 4px 7px;
  }
  button:hover {
    background: #356174;
  }
  button[aria-pressed="true"] {
    color: #102d40;
    background: var(--color-amber);
  }
  .comparison :global(.study .studying .tools) {
    top: calc(var(--spacing-toolbar) + 96px);
  }
  @media (max-width: 850px) {
    .picker {
      max-width: 48vw;
    }
    nav button {
      padding: 3px 5px;
      font-size: 12px;
    }
  }
  @media (max-width: 600px) {
    .picker {
      max-width: 96vw;
    }
  }
</style>
