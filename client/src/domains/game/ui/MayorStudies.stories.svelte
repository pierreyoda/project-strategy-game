<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LandfallInspection from "./LandfallInspection.svelte";
  import { LANDFALL, MAYOR, TASKMASTER } from "./settlement/settlementSamples";
  import type { SettlementPage } from "../session/protocol";
  const { Story } = defineMeta({ title: "Game/Settlement Mayor/On the map", parameters: { layout: "fullscreen" } });
</script>

<script lang="ts">
  let page = $state<SettlementPage>("mayor"),
    mayor = $state.raw(MAYOR);
</script>

<Story name="Landfall" asChild>
  <LandfallInspection bind:page city={{ ...LANDFALL, mayor }}>
    {#snippet controls()}
      <div class="picker">
        <nav aria-label="Mayor">
          {#each [MAYOR, TASKMASTER] as leader (leader.number)}<button
              aria-pressed={mayor === leader}
              onclick={() => {
                mayor = leader;
                page = "mayor";
              }}
            >
              {leader.name}
            </button>{/each}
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
  button {
    color: #fff3d6;
    font: 700 16px var(--font-display);
    padding: 5px 12px;
    cursor: pointer;
  }
  nav button {
    font-size: 13px;
    padding: 4px 8px;
  }
  button:hover {
    background: #356174;
  }
  button[aria-pressed="true"] {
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
