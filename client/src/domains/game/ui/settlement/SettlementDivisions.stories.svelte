<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { expect, fn } from "storybook/test";

  import { SettlementStage } from "../../../map/entities";
  import { YOU } from "../tile/tileSamples";
  import { ABLE, FEW, NONE_YET, RAISING, SHORT_OF_ALL, UNARMED } from "./divisionSamples";
  import SettlementDivisions from "./SettlementDivisions.svelte";

  const { Story } = defineMeta({
    title: "Game/Settlement divisions",
    component: SettlementDivisions,
    tags: ["autodocs"],
    args: { divisions: ABLE, stage: SettlementStage.Colony, dark: false, tint: YOU.color, onRaise: fn() },
  });
</script>

<!-- the width the dock leaves beside its rail -->
{#snippet docked(args: ComponentProps<typeof SettlementDivisions>)}
  <div class="w-[368px] bg-surface px-4 py-3.5">
    <SettlementDivisions {...args} />
  </div>
{/snippet}

<Story
  name="Able to raise any"
  template={docked}
  play={async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getAllByRole("button", { name: "Raise" })[3]);
    await expect(args.onRaise).toHaveBeenCalledWith("mountaineer_division");
  }}
/>

<!-- The people it has left are too few for the largest. -->
<Story name="Too few people for some" args={{ divisions: FEW }} template={docked} />

<!-- As a nation starts: small arms for one infantry or mountaineer division, and a factory to build for the others. -->
<Story name="Without vehicles" args={{ divisions: UNARMED }} template={docked} />

<Story name="Short of people and equipment" args={{ divisions: SHORT_OF_ALL }} template={docked} />

<!-- One at a time: the others wait for it. -->
<Story name="Raising one" args={{ divisions: RAISING }} template={docked} />

<Story name="Raising one, without electricity" args={{ divisions: RAISING, dark: true }} template={docked} />

<!-- What it would raise once a colony. -->
<Story name="A foothold" args={{ divisions: NONE_YET, stage: SettlementStage.Foothold }} template={docked} />

<Story name="While the turn resolves" args={{ unavailable: "Wait for the turn to resolve" }} template={docked} />
