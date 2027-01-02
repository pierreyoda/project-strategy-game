<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LandfallInspection from "./LandfallInspection.svelte";
  import { LANDFALL } from "./settlement/settlementSamples";
  import { READY, GROWING, RISING, CITY } from "./settlement/peopleSamples";
  import { THIN_STOCKS } from "./tile/tileSamples";
  import { lackingOf } from "../state/stocks";
  import type { SettlementPage } from "../session/protocol";
  const { Story } = defineMeta({ title: "Game/Settlement Upgrade/On the map", parameters: { layout: "fullscreen" } });
  const next = READY.raise!.next;
  const samples = {
    Ready: READY,
    Growing: GROWING,
    Short: { ...READY, raise: { ...READY.raise!, lacking: lackingOf(next.cost, THIN_STOCKS) } },
    Building: RISING,
    City: CITY,
  };
  const cases = Object.keys(samples) as (keyof typeof samples)[];
</script>

<script lang="ts">
  let page = $state<SettlementPage>("districts"),
    scenario = $state<keyof typeof samples>("Ready"),
    locked = $state(false),
    ordered = $state(false);
  const sample = $derived(
    ordered
      ? {
          ...READY,
          raise: {
            ...READY.raise!,
            works: { turnsLeft: next.turns, turnsTotal: next.turns, endsTurn: 36 + next.turns },
          },
        }
      : samples[scenario],
  );
  function order() {
    if (!locked && scenario === "Ready" && !ordered) ordered = true;
  }
</script>

<Story name="Landfall" asChild>
  <LandfallInspection bind:page {locked} city={{ ...LANDFALL, ...sample, stage: sample.level.stage }} onRaise={order}>
    {#snippet controls()}
      <div class="picker">
        <nav aria-label="Upgrade state">
          {#each cases as key (key)}
            <button
              aria-pressed={scenario === key && !ordered}
              onclick={() => {
                scenario = key;
                ordered = false;
                page = "districts";
              }}
            >
              {key}
            </button>
          {/each}
          <button aria-pressed={locked} onclick={() => (locked = !locked)}>Resolving</button>
        </nav>
      </div>
    {/snippet}
  </LandfallInspection>
</Story>

<style>
  .picker {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 14px);
    right: 16px;
    display: grid;
    justify-items: end;
    gap: 4px;
    max-width: min(390px, calc(100vw - 430px));
  }
  nav {
    display: flex;
    justify-content: end;
    flex-wrap: wrap;
    gap: 2px;
    background: #102d40;
    padding: 3px;
    border-radius: 10px 0;
    corner-shape: bevel;
    box-shadow: 0 3px 12px #102d4044;
  }
  .picker button {
    color: #fff3d6;
    font: 700 15px var(--font-display);
    padding: 5px 12px;
    cursor: pointer;
  }
  .picker nav button {
    font-size: 13px;
    padding: 4px 8px;
  }
  .picker button:hover {
    background: #356174;
  }
  .picker button[aria-pressed="true"] {
    color: #102d40;
    background: var(--color-amber);
  }
  @media (max-width: 700px) {
    .picker {
      max-width: 96vw;
      right: 2vw;
      top: auto;
      bottom: 5px;
    }
  }
</style>
