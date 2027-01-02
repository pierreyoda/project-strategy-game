<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities, deposits } from "./landfallMap";
  import IvoryScene from "./IvoryScene.svelte";
  import { LANDFALL } from "./settlement/settlementSamples";
  const { Story } = defineMeta({ title: "Game/Settlement Tags/On the map", parameters: { layout: "fullscreen" } });
</script>

<script lang="ts">
  let open = $state(true),
    long = $state(false);
  const city = $derived(
    long ? { ...LANDFALL, name: "Cape Meridian", people: { ...LANDFALL.people, count: 12840 } } : LANDFALL,
  );
</script>

<Story name="Landfall" asChild>
  <IvoryScene {city} bind:open>
    {#snippet terrain()}
      <div class="absolute -top-[704px] -left-[1158px]">
        <MapStoryStage {map} zoom={2.2}>
          {#snippet children(pixi, layout)}
            <DepositRenderer {pixi} {map} {layout} {deposits} />
            <MapEntityRenderer {pixi} {map} {layout} {entities} />
            <MapParticleRenderer {pixi} {map} {layout} {entities} {deposits} />
          {/snippet}
        </MapStoryStage>
      </div>
    {/snippet}
  </IvoryScene>
  <div class="picker">
    <nav aria-label="Map examples">
      <button aria-pressed={long} onclick={() => (long = !long)}>Long name</button>
      <button aria-pressed={open} onclick={() => (open = !open)}>District dock</button>
    </nav>
  </div>
</Story>

<style>
  .picker {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 16px);
    right: 72px;
    display: grid;
    justify-items: end;
    gap: 4px;
  }
  nav {
    display: flex;
    background: #112e41;
    padding: 3px;
    box-shadow: 0 2px 8px #112e4155;
    corner-shape: bevel;
    border-radius: 9px 0;
    overflow: hidden;
  }
  nav button {
    cursor: pointer;
    font: 700 14px var(--font-display);
    padding: 4px 9px;
    color: #fff4d8;
  }
  nav button:hover {
    background: #34576b;
  }
  nav button[aria-pressed="true"] {
    background: #ffcb78;
    color: #112e41;
  }
  @media (width<820px) {
    .picker {
      right: 52px;
    }
    nav button {
      font-size: 12px;
      padding: 4px;
    }
  }
</style>
