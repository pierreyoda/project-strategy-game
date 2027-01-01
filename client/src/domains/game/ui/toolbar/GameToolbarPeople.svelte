<script lang="ts">
  import { formatChange, formatQuantity } from "../../resources";
  import type { NationPeople } from "../../state/people";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import GameToolbarFigure from "./GameToolbarFigure.svelte";

  type GameToolbarPeopleProps = {
    people: NationPeople;
    concepts?: ConceptChain;
  };
  const { people, concepts }: GameToolbarPeopleProps = $props();
</script>

<!-- The people of the nation's settlements, and what the next turn does to their number. -->
<GameToolbarFigure loss={people.change < 0} of="population" name="People" {concepts}>
  {formatQuantity(people.count)}
  <span
    class={[
      "text-[15px] leading-none",
      people.change > 0 ? "text-success" : people.change < 0 ? "text-danger" : "text-fg-subtle",
    ]}
  >
    {formatChange(people.change)}<span class="sr-only"> next turn</span>
  </span>
</GameToolbarFigure>
