<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { fn } from "storybook/test";

  import EndingCard from "./EndingCard.svelte";

  const { Story } = defineMeta({
    title: "Game/Ending card",
    component: EndingCard,
    tags: ["autodocs"],
    parameters: { layout: "fullscreen" },
    args: { onMap: fn(), onNewGame: fn() },
  });
</script>

{#snippet onScreen(args: ComponentProps<typeof EndingCard>)}
  <!-- stands in for the map -->
  <div class="relative h-120 bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)]">
    <EndingCard {...args} />
  </div>
{/snippet}

<Story
  name="Won"
  args={{ ending: { won: true, turn: 84, fallen: ["The Tidal League"], settlements: 3, people: 4120 } }}
  template={onScreen}
/>
<Story
  name="Lost"
  args={{ ending: { won: false, turn: 84, seat: "Landfall", winner: "The Tidal League" } }}
  template={onScreen}
/>
<Story
  name="Out, while others play on"
  args={{ ending: { won: false, turn: 84, seat: "Landfall", winner: null } }}
  template={onScreen}
/>
