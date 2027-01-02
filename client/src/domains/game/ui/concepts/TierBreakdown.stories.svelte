<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import { GAME_CONCEPTS } from "../../concepts";
  import { TIERS } from "../../state/testWorld";
  import ConceptCard from "./ConceptCard.svelte";
  import TierBreakdown from "./TierBreakdown.svelte";

  // no `component`: the story draws the card around it
  const { Story } = defineMeta({
    title: "Game/Concepts/TierBreakdown",
    parameters: { layout: "fullscreen" },
  });
</script>

<!-- The card of experience, with the tiers of the scenario under it. -->
<Story name="Default scenario">
  <div class="bg-ground p-6">
    <ConceptCard concept={GAME_CONCEPTS.experience}><TierBreakdown tiers={TIERS} /></ConceptCard>
  </div>
</Story>
