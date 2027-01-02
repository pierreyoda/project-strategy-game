<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";

  import AttackCard from "./AttackCard.svelte";
  import { CORNERED, DONE, IN_FOREST, ON_FORT } from "./attackSamples";

  const { Story } = defineMeta({
    title: "Game/Attack card",
    component: AttackCard,
    tags: ["autodocs"],
    parameters: { layout: "fullscreen" },
  });
</script>

{#snippet onMap(args: ComponentProps<typeof AttackCard>)}
  <!-- stands in for the map -->
  <div class="flex bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] p-8">
    <AttackCard {...args} />
  </div>
{/snippet}

<Story name="In a forest" args={{ attack: IN_FOREST }} template={onMap} />
<Story name="Dug in on a fort" args={{ attack: ON_FORT }} template={onMap} />
<Story name="Cornered" args={{ attack: CORNERED }} template={onMap} />
<Story name="Attacked already" args={{ attack: DONE }} template={onMap} />
<Story name="On raiders we paid" args={{ attack: { ...IN_FOREST, truce: "Bandits" } }} template={onMap} />
