<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";

  import { buildingDrawing, SETTLEMENT_SPRITES, SettlementStage } from "../../../map/entities";
  import { nationColor } from "../../nations";
  import CaptureCard from "./CaptureCard.svelte";

  const { Story } = defineMeta({
    title: "Game/Capture card",
    component: CaptureCard,
    tags: ["autodocs"],
    parameters: { layout: "fullscreen" },
  });

  const NORTHGATE = { tile: 0, name: "Northgate", kind: "settlement" } as const;
</script>

{#snippet onMap(args: ComponentProps<typeof CaptureCard>)}
  {@const drawing =
    args.prize.kind === "settlement"
      ? { sprite: SETTLEMENT_SPRITES[SettlementStage.City], token: null }
      : buildingDrawing("logistics_node_3", 3)!}
  <!-- stands in for the map -->
  <div class="flex bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] p-8">
    <CaptureCard entities={[{ id: 0, tile: args.prize.tile, tint: nationColor(1), ...drawing }]} {...args} />
  </div>
{/snippet}

<Story
  name="A settlement"
  args={{ prize: { ...NORTHGATE, aftermath: { leaving: 30, razed: false }, refusal: null } }}
  template={onMap}
/>
<Story
  name="Razed"
  args={{ prize: { ...NORTHGATE, aftermath: { leaving: 100, razed: true }, refusal: null } }}
  template={onMap}
/>
<Story
  name="An outpost"
  args={{
    prize: {
      tile: 0,
      name: "Logistics node",
      kind: "outpost",
      aftermath: { leaving: 0, razed: false },
      refusal: null,
    },
  }}
  template={onMap}
/>
<Story
  name="Out of reach of a worn division"
  args={{
    prize: { ...NORTHGATE, aftermath: null, refusal: "it takes a division with 3 active companies" },
  }}
  template={onMap}
/>
