<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities, deposits } from "./landfallMap";
  import IvoryScene from "./IvoryScene.svelte";
  import BottomHud from "./BottomHud.svelte";
  import DebugPanel from "./DebugPanel.svelte";
  import EndingCard from "./conquest/EndingCard.svelte";
  import type { Ending } from "../state/ending";
  const { Story } = defineMeta({ title: "Game/Ending card/On the map", parameters: { layout: "fullscreen" } });
  const outcomes: Ending[] = [
    { won: true, turn: 84, fallen: ["The Tidal League"], settlements: 3, people: 4120 },
    { won: false, turn: 84, seat: "Landfall", winner: "The Tidal League" },
    { won: false, turn: 84, seat: "Landfall", winner: null },
  ];
</script>

<script lang="ts">
  let outcome = $state(0),
    shown = $state(true),
    debug = $state(false),
    whole = $state(false),
    notice = $state("");
  let ending = $derived(outcomes[outcome]);
  function preview(action: string) {
    shown = false;
    notice = action + " · Preview only";
  }
  function reveal() {
    notice = "";
    shown = true;
  }
</script>

<Story name="Landfall" asChild>
  <div inert={shown}>
    <IvoryScene turn={ending.turn}>
      {#snippet terrain()}
        <div class="absolute -top-[704px] -left-[1158px]">
          <MapStoryStage {map} zoom={2.2}>
            {#snippet children(pixi, layout)}
              <DepositRenderer {pixi} {map} {layout} {deposits} />
              <MapEntityRenderer {pixi} {map} {layout} {entities} />
              <MapParticleRenderer {pixi} {map} {layout} {entities} {deposits} />
            {/snippet}
          </MapStoryStage>
        </div>{/snippet}
      {#snippet hud()}
        <div class="sample">
          {#if debug}<DebugPanel wholeMap={whole} onWholeMap={() => (whole = !whole)} />{/if}
          <BottomHud
            events={[{ icon: "territory", text: ending.won ? "The Tidal League has fallen." : "Landfall has fallen." }]}
            turn={ending.turn}
            phase=""
            running={false}
            progress={0}
            over
            bind:debug
            hintIcon="territory"
            onEndTurn={reveal}
            onInterrupt={reveal}
            onResult={reveal}
            onMenu={() => preview("Main menu")}
            onNewGame={() => preview("New game")}
          >
            {#snippet hint()}{notice || (ending.won ? "Victory" : "Defeat")}{/snippet}
          </BottomHud>
        </div>
      {/snippet}
    </IvoryScene>
  </div>
  {#if shown}
    <div class="result">
      <EndingCard {ending} onMap={() => (shown = false)} onNewGame={() => preview("New game")} />
    </div>
  {/if}
  <select aria-label="Outcome" bind:value={outcome} onchange={reveal}>
    <option value={0}>Victory</option><option value={1}>Defeat</option><option value={2}>Eliminated</option>
  </select>
</Story>

<style>
  .sample {
    width: 100%;
    min-width: 0;
  }

  .result {
    position: fixed;
    inset: 0;
  }
  select {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 10px);
    right: 72px;
    cursor: pointer;
    background: #16364a;
    color: #fff4d8;
    font: 700 14px var(--font-display);
    padding: 7px 12px;
    border-radius: 8px 0;
    corner-shape: bevel;
  }
  @media (height<600px) {
    select {
      top: 8px;
      right: 8px;
    }
  }
</style>
