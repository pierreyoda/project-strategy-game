<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LandfallInspection from "./LandfallInspection.svelte";
  import { ABLE, FEW, UNARMED, SHORT_OF_ALL, RAISING, NONE_YET } from "./settlement/divisionSamples";
  import { LANDFALL } from "./settlement/settlementSamples";
  import { SettlementStage } from "../../map/entities";
  import type { SettlementPage } from "../session/protocol";
  import type { SettlementDivisions } from "../state/divisions";
  const { Story } = defineMeta({ title: "Game/Settlement divisions/On the map", parameters: { layout: "fullscreen" } });
  // Match the turn shown by IvoryScene.
  const endsOn = (turnsLeft: number) => 37 + turnsLeft - 1;
  const cases = [ABLE, FEW, UNARMED, SHORT_OF_ALL, RAISING, RAISING, NONE_YET, ABLE];
</script>

<script lang="ts">
  let page = $state<SettlementPage>("divisions"),
    scenario = $state(0),
    order = $state<SettlementDivisions | null>(null);
  const divisions = $derived.by(() => {
    const sample = order ?? cases[scenario];
    const { raising } = sample;
    return raising ? { ...sample, raising: { ...raising, endsTurn: endsOn(raising.turnsLeft) } } : sample;
  });
  function raise(template: string) {
    const c = divisions.choices.find((c) => c.template === template);
    if (!c || !divisions.recruits) return;
    const count = divisions.recruits.count - c.people;
    order = {
      ...divisions,
      recruits: { ...divisions.recruits, count },
      choices: divisions.choices.map((u) => ({ ...u, missing: Math.max(0, u.people - count) })),
      raising: { type: c.type, turnsTotal: c.turns, turnsLeft: c.turns, endsTurn: endsOn(c.turns) },
    };
  }

  const stage = $derived(scenario === 6 ? SettlementStage.Foothold : LANDFALL.level.stage);
  const city = $derived({ ...LANDFALL, stage, level: { ...LANDFALL.level, stage }, divisions, dark: scenario === 5 });
</script>

<Story name="Landfall" asChild>
  <LandfallInspection bind:page {city} onDivision={raise} locked={scenario === 7}>
    {#snippet controls()}
      <div class="picker">
        <nav aria-label="Scenario">
          {#each ["Ready", "Few recruits", "No vehicles", "Shortages", "Raising", "Blackout", "Foothold", "Resolving"] as name, i (name)}<button
              aria-pressed={i === scenario && !order}
              onclick={() => {
                scenario = i;
                order = null;
                page = "divisions";
              }}
            >
              {name}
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
