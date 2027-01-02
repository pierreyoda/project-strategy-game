<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities, deposits } from "./landfallMap";
  import IvoryScene from "./IvoryScene.svelte";
  const { Story } = defineMeta({ title: "Game/Map Controls/On the map", parameters: { layout: "fullscreen" } });
</script>

<Story name="Landfall" asChild>
  <IvoryScene>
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
</Story>
