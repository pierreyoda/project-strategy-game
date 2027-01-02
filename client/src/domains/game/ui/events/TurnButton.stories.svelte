<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { expect, fn } from "storybook/test";

  import { CROWDED, SHAFT } from "./eventSamples";
  import TurnButton from "./TurnButton.svelte";

  const { Story } = defineMeta({
    title: "Game/Turn button",
    component: TurnButton,
    tags: ["autodocs"],
    args: { events: [], onEndTurn: fn(), onEvents: fn(), onResearch: fn() },
  });
</script>

<Story name="Nothing waits" />
<Story
  name="Nothing is researched"
  args={{ researchIdle: true }}
  play={async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Pick research" }));
    await expect(args.onResearch).toHaveBeenCalledOnce();
    await expect(args.onEndTurn).not.toHaveBeenCalled();
  }}
/>
<Story name="An event waits" args={{ events: [CROWDED] }} />
<Story name="Several wait" args={{ events: [SHAFT, CROWDED] }} />
<!-- one thing at a time, the events first -->
<Story name="An event waits, and nothing is researched" args={{ events: [CROWDED], researchIdle: true }} />
