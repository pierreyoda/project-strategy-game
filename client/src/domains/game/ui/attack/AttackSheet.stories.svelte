<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { expect, fn } from "storybook/test";

  import AttackSheet from "./AttackSheet.svelte";
  import { CORNERED, DONE, IN_FOREST, ON_FORT, SEASONED } from "./attackSamples";

  const { Story } = defineMeta({
    title: "Game/Attack sheet",
    component: AttackSheet,
    tags: ["autodocs"],
    args: { onAttack: fn(), onClose: fn() },
    parameters: { layout: "fullscreen" },
  });
</script>

{#snippet onMap(args: ComponentProps<typeof AttackSheet>)}
  <!-- stands in for the map, which the sheet's glass lets show through -->
  <div class="flex bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] p-8">
    <AttackSheet {...args} />
  </div>
{/snippet}

<Story
  name="In a forest"
  args={{ attack: IN_FOREST }}
  template={onMap}
  play={async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Attack" }));
    await expect(args.onAttack).toHaveBeenCalledOnce();
  }}
/>
<Story name="Dug in on a fort" args={{ attack: ON_FORT }} template={onMap} />
<Story name="Cornered" args={{ attack: CORNERED }} template={onMap} />
<Story name="Veterans against hardened infantry" args={{ attack: SEASONED }} template={onMap} />
<Story name="Attacked already" args={{ attack: DONE }} template={onMap} />
