<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { expect, fn, userEvent, within } from "storybook/test";

  import { SETTLEMENT_SPRITES, SettlementStage } from "../../../map/entities";
  import { nationColor } from "../../nations";
  import type { SackReport as Report } from "../../state/raiders";
  import SackReport from "./SackReport.svelte";

  const NORTHGATE: Report = {
    settlement: 1,
    tile: 4,
    name: "Northgate",
    by: "Bandits",
    color: 0x8a4b1f,
    left: 600,
    stolen: { credits: 164, metals: 147 },
    razed: ["Workshop"],
    lair: { tile: 9, name: "Bandit camp" },
  };
  const { Story } = defineMeta({
    title: "Game/Raiders/Sack report",
    component: SackReport,
    tags: ["autodocs"],
    parameters: { layout: "fullscreen" },
    args: {
      report: NORTHGATE,
      turn: 42,
      entities: [
        { id: 0, tile: 4, sprite: SETTLEMENT_SPRITES[SettlementStage.City], token: null, tint: nationColor(0) },
      ],
      onLair: fn(),
      onSettlement: fn(),
      onClose: fn(),
    },
  });
</script>

{#snippet onScreen(args: ComponentProps<typeof SackReport>)}
  <!-- stands in for the map -->
  <div class="h-170 bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)]">
    <SackReport {...args} />
  </div>
{/snippet}

<Story
  name="By bandits"
  template={onScreen}
  play={async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole("button", { name: "See the bandit camp" }));
    await expect(args.onLair).toHaveBeenCalledWith(9);
    await userEvent.click(canvas.getByRole("button", { name: "Go to Northgate" }));
    await expect(args.onSettlement).toHaveBeenCalledWith(1);
  }}
/>
<!-- Nobody ever saw where they came from. -->
<Story
  name="By aliens, from who knows where"
  args={{ report: { ...NORTHGATE, by: "Aliens", color: 0x6f38c9, razed: ["Farm", "Farm"], lair: null } }}
  template={onScreen}
/>
