<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { fn } from "storybook/test";

  import { CROWDED, SHAFT } from "./eventSamples";
  import TurnButton from "./TurnButton.svelte";

  const { Story } = defineMeta({
    title: "Game/Turn button",
    component: TurnButton,
    tags: ["autodocs"],
    args: { events: [], onEndTurn: fn(), onEvents: fn() },
  });
</script>

<Story name="Nothing waits" />
<Story name="An event waits" args={{ events: [CROWDED] }} />
<Story name="Several wait" args={{ events: [SHAFT, CROWDED] }} />
