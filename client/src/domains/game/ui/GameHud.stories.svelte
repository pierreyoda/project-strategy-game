<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { expect, fn, userEvent, within } from "storybook/test";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import type { SettlementPage } from "../session/protocol";
  import IvoryScene from "./IvoryScene.svelte";
  import InspectorBar from "./inspector/InspectorBar.svelte";
  import SettlementDock from "./settlement/SettlementDock.svelte";
  import { LANDFALL, RING } from "./settlement/settlementSamples";
  import { YOU } from "./tile/tileSamples";
  import GameToolbar from "./toolbar/GameToolbar.svelte";
  import { midGame, midGameGrid, midGamePeople } from "./toolbar/toolbarSamples";
  import { map, entities, deposits } from "./landfallMap";
  const { Story } = defineMeta({ title: "Game/Interface", parameters: { layout: "fullscreen" } });
  const orders = {
    viewer: YOU.nation,
    tint: YOU.color,
    onBuild: fn(),
    onDistrict: fn(),
    onUpgrade: fn(),
    onSwitch: fn(),
    onDemolish: fn(),
  };
</script>

<script lang="ts">
  let inHand = $state.raw(RING[1]);
  let open = $state(true);
  let dismissed = $state(false);
  let section = $state<SettlementPage>("districts");
  const inspecting = $derived(open && !dismissed && section === "districts");
  function pick(index: number) {
    inHand = RING.find((t) => t.details.index === index)!;
    dismissed = false;
  }
</script>

<Story
  name="Landfall"
  asChild
  play={async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const mine = canvas.getByRole("button", { name: /^Mine, level 2, tile/i });
    await userEvent.click(canvas.getByRole("button", { name: /^Solar power plant, level 1, tile/i }));
    await expect(canvas.getByRole("heading", { name: /Solar power plant I/i })).toBeVisible();
    await userEvent.click(mine);
    await expect(canvas.getByRole("heading", { name: /Mine II/i })).toBeVisible();
  }}
>
  <div class="relative h-screen overflow-hidden">
    <div class="absolute top-[44%] left-1/2" style:margin-left={open ? "171px" : "0"}>
      {@render terrain()}
      {#if !open}<button class="relative bg-surface px-3 py-1" onclick={() => (open = true)}>Landfall</button>{/if}
    </div>
    {#if open}
      <div class="absolute top-toolbar bottom-0 left-0 p-3">
        <SettlementDock
          {...orders}
          settlement={LANDFALL}
          picture={null}
          {inHand}
          bind:section
          {inspecting}
          onPick={pick}
          onClose={() => (open = false)}
          onLocate={fn()}
          onRaise={fn()}
          onDivision={fn()}
        />
      </div>
    {/if}
    {#if inspecting}
      <div class="absolute right-3 bottom-16 left-[378px] flex max-h-[44vh] items-start justify-center overflow-auto">
        <InspectorBar
          {...orders}
          details={inHand.details}
          slot={inHand.slot}
          figures={inHand.figures}
          onClose={() => (dismissed = true)}
        />
      </div>
    {/if}
    <div class="relative">
      <GameToolbar
        turn={37}
        resources={midGame}
        people={midGamePeople}
        grid={midGameGrid}
        market={{ open: false, onToggle: fn() }}
      />
    </div>
  </div>
</Story>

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

<Story
  name="Ivory Landfall"
  asChild
  play={async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole("button", { name: /^Map · Solar power plant/i }));
    await expect(canvas.getByRole("button", { name: /^Solar power plant, level 1, tile/i })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await expect(canvas.getByRole("heading", { name: /Solar power plant I/i })).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: /^Map · Mine/i }));
    await expect(canvas.getByRole("heading", { name: /Mine II/i })).toBeVisible();
  }}
>
  <IvoryScene {terrain} />
</Story>

<Story name="Ivory toolbar" asChild>
  <IvoryScene {terrain} />
</Story>
