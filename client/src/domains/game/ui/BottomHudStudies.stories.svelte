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
  import { TURN_PHASE_NAMES } from "../session/protocol";
  import { CROWDED, SHAFT } from "./events/eventSamples";
  const { Story } = defineMeta({ title: "Game/Bottom HUD/On the map", parameters: { layout: "fullscreen" } });

  const hints = {
    Tile: "(14, 8) · Hills · 620 m · Visible · Landfall · Metals",
    Unit: "Right-click a highlighted tile to move the unit, an enemy to attack it, a flag to take what is there · Click it again for its tile · Esc to deselect",
    Road: "Choose the next tile to extend the road · Esc to cancel",
    Error: "Cannot build here. The tile is outside your territory.",
    Resolving: "",
    Event: "",
    Research: "",
    Victory: "The Tidal League has fallen.",
  };
  type Mode = keyof typeof hints;
  const modes = Object.keys(hints) as Mode[];
  const events = [
    { icon: "settlement", text: "Workshop completed in Landfall." },
    { icon: "division", text: "Infantry division recruited." },
    { icon: "population", text: "Landfall gained 120 people." },
  ] as const;
</script>

<script lang="ts">
  let mode = $state<Mode>("Tile"),
    turn = $state(37),
    progress = $state(0),
    debug = $state(false),
    whole = $state(false),
    result = $state(false),
    notice = $state("");
  let open = $state(true);
  let running = $derived(mode === "Resolving");
  let phase = $derived(Object.values(TURN_PHASE_NAMES)[Math.floor(progress / 13)]);
  function choose(m: Mode) {
    mode = m;
    notice = "";
    result = false;
    progress = m === "Resolving" ? 18 : 0;
  }
  $effect(() => {
    if (!running) return;
    const timer = setInterval(() => {
      progress += 1;
      if (progress >= 100) {
        turn++;
        choose("Tile");
        notice = "Turn " + turn + " · Orders resolved.";
      }
    }, 110);
    return () => clearInterval(timer);
  });
  function advance() {
    if (running) {
      choose("Tile");
      notice = "Turn interrupted. Your orders are unchanged.";
    } else if (mode === "Victory") result = true;
    else {
      choose("Resolving");
      progress = 0;
    }
  }
  function preview(label: string) {
    notice = label + " · Preview only";
  }
</script>

<Story name="Landfall" asChild>
  <IvoryScene {turn} bind:open inspection={{ unavailable: running ? "Resolving turn" : null }}>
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
        {#if debug}<div class="debug"><DebugPanel wholeMap={whole} onWholeMap={() => (whole = !whole)} /></div>{/if}

        <BottomHud
          {events}
          waiting={mode === "Event" ? [SHAFT, CROWDED] : []}
          researchIdle={mode === "Research"}
          {turn}
          {progress}
          {phase}
          {running}
          bind:debug
          over={mode === "Victory"}
          error={mode === "Error" ? hints.Error : null}
          hintIcon={mode === "Road" ? "road" : mode === "Unit" ? "movement" : "locate"}
          onMenu={() => preview("Main menu")}
          onNewGame={() => preview("New game")}
          onEndTurn={advance}
          onEvents={() => preview("Answer events")}
          onResearch={() => preview("Pick research")}
          onInterrupt={advance}
          onResult={advance}
        >
          {#snippet hint()}{notice || hints[mode]}{/snippet}
        </BottomHud>
      </div>
    {/snippet}
  </IvoryScene>
  <div class="picker">
    <select aria-label="HUD scenario" value={mode} onchange={(e) => choose(e.currentTarget.value as Mode)}>
      {#each modes as m (m)}<option value={m}>{m}</option>{/each}
    </select>
  </div>
  {#if result}<div class="result">
      <EndingCard
        ending={{ won: true, turn, fallen: ["The Tidal League"], settlements: 3, people: 4120 }}
        onMap={() => (result = false)}
        onNewGame={() => {
          result = false;
          preview("New game");
        }}
      />
    </div>{/if}
</Story>

<style>
  .sample {
    width: 100%;
    min-width: 0;
    pointer-events: none;
  }
  .debug {
    pointer-events: auto;
    margin-bottom: 6px;
    width: fit-content;
  }
  .picker {
    background: linear-gradient(115deg, #203f53, #10293b);
    color: #fff3d8;
    box-shadow: 0 3px 12px #051b2c59;
    border: 1px solid #0b2536;
    border-radius: 12px 0;
    corner-shape: bevel;
  }
  .picker {
    position: fixed;
    right: 72px;
    top: calc(var(--spacing-toolbar) + 16px);
    padding: 4px;
    gap: 3px;
    font: 700 14px var(--font-display);
    max-width: 94vw;
    flex-wrap: wrap;
  }
  select {
    padding: 5px 9px;
    border-radius: 5px 0;
  }
  select {
    background: #365668;
    color: white;
  }
  .result {
    position: fixed;
    inset: 0;
  }
</style>
