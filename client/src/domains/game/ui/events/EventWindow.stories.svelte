<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { expect, fn, userEvent, within } from "storybook/test";

  import { CROWDED, CROWDED_AND_POOR, LEFT, RANSOM, SHAFT } from "./eventSamples";
  import EventWindow from "./EventWindow.svelte";

  const { Story } = defineMeta({
    title: "Game/Event window",
    component: EventWindow,
    tags: ["autodocs"],
    parameters: { layout: "fullscreen" },
    args: { events: [CROWDED], outcome: null, turn: 42, onAnswer: fn(), onAside: fn(), onSeen: fn() },
  });
</script>

{#snippet onScreen(args: ComponentProps<typeof EventWindow>)}
  <!-- stands in for the map -->
  <div class="h-170 bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)]">
    <EventWindow {...args} />
  </div>
{/snippet}

<Story
  name="About a settlement"
  template={onScreen}
  play={async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole("button", { name: /^They will manage/ }));
    await expect(args.onAnswer).toHaveBeenCalledWith("wait");
    await userEvent.click(canvas.getByRole("button", { name: "Look at the map first" }));
    await expect(args.onAside).toHaveBeenCalledWith(CROWDED.tile);
  }}
/>

<Story
  name="Short of credits"
  args={{ events: [CROWDED_AND_POOR] }}
  template={onScreen}
  play={async ({ canvasElement, args }) => {
    await userEvent.click(within(canvasElement).getByRole("button", { name: /^Put up shelters/ }));
    await expect(args.onAnswer).not.toHaveBeenCalled();
  }}
/>

<!-- An option nobody knows the end of, one that is closed, and another event behind it. -->
<Story name="About the nation" args={{ events: [SHAFT, CROWDED] }} template={onScreen} />

<Story name="From raiders" args={{ events: [RANSOM] }} template={onScreen} />

<Story
  name="What came of a chance"
  args={{ events: [], outcome: LEFT }}
  template={onScreen}
  play={async ({ canvasElement, args }) => {
    await userEvent.click(within(canvasElement).getByRole("button", { name: "Continue" }));
    await expect(args.onSeen).toHaveBeenCalled();
  }}
/>
