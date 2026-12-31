<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { fn } from "storybook/test";

  import { CITY, DARK, FULL, GROWING, HELD_BACK, READY, RISING, STARVING } from "./peopleSamples";
  import { YOU } from "../tile/tileSamples";
  import SettlementPeople from "./SettlementPeople.svelte";

  const { Story } = defineMeta({
    title: "Game/Settlement people",
    component: SettlementPeople,
    tags: ["autodocs"],
    args: { tint: YOU.color, settlement: { ...GROWING, dark: false }, onRaise: fn() },
  });
</script>

<!-- the width the dock leaves beside its rail -->
{#snippet docked(args: ComponentProps<typeof SettlementPeople>)}
  <div class="ivory w-[344px] text-sm">
    <SettlementPeople {...args} />
  </div>
{/snippet}

<!-- Growing as fast as they can, and too few yet for the next level. -->
<Story name="Growing" template={docked} />

<Story name="Ready for the next level" args={{ settlement: { ...READY, dark: false } }} template={docked} />

<Story name="Being raised" args={{ settlement: { ...RISING, dark: false } }} template={docked} />

<!-- They eat all that comes in: what is stored brings nobody. -->
<Story name="No food to spare" args={{ settlement: { ...HELD_BACK, dark: false } }} template={docked} />

<Story name="No housing left" args={{ settlement: { ...FULL, dark: false } }} template={docked} />

<Story name="Famine" args={{ settlement: { ...STARVING, dark: false } }} template={docked} />

<Story name="Without electricity" args={{ settlement: { ...DARK, dark: true } }} template={docked} />

<Story name="The last level" args={{ settlement: { ...CITY, dark: false } }} template={docked} />

<Story
  name="While the turn resolves"
  args={{ settlement: { ...READY, dark: false }, unavailable: "Wait for the turn to resolve" }}
  template={docked}
/>
