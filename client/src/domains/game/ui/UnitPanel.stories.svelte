<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { fn } from "storybook/test";

  import type { SelectedUnit } from "../state/activeGame.svelte";
  import type { UnitSupply } from "../state/outposts";
  import UnitPanel from "./UnitPanel.svelte";

  const { Story } = defineMeta({
    title: "Game/Unit panel",
    component: UnitPanel,
    tags: ["autodocs"],
    args: { viewer: 0, hasNext: true, onSkip: fn(), onNext: fn() },
    parameters: { layout: "fullscreen" },
  });

  const unit = (supply: UnitSupply, movementLeft: number, suppressed = 0): SelectedUnit => ({
    id: 0,
    tile: 12,
    skipped: false,
    supply,
    unit: {
      id: 0,
      tile: 12,
      owner: 0,
      strength: { companies: 4, suppressed, lost: 0 },
      type: "infantry_division",
      movement: 4,
      movementLeft,
      sight: 2,
      turnsUnsupplied: supply.turns,
    },
  });
</script>

{#snippet onMap(args: ComponentProps<typeof UnitPanel>)}
  <!-- stands in for the map, which the panel's glass lets show through -->
  <div class="flex bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] p-8">
    <UnitPanel {...args} />
  </div>
{/snippet}

<Story name="In supply" args={{ selected: unit({ turns: 0, supplied: true }, 4) }} template={onMap} />

<!-- It just left it: nothing lost yet, and what ending the turn there would cost. -->
<Story name="Beyond supply" args={{ selected: unit({ turns: 0, supplied: false }, 1) }} template={onMap} />

<Story name="Out for a turn" args={{ selected: unit({ turns: 1, supplied: false }, 4, 1) }} template={onMap} />

<Story name="Out for longer" args={{ selected: unit({ turns: 3, supplied: false }, 2, 2) }} template={onMap} />

<Story name="Back in supply" args={{ selected: unit({ turns: 3, supplied: true }, 0, 2) }} template={onMap} />
