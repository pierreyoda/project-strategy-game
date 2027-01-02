<script lang="ts">
  import { formatQuantity } from "../../resources";
  import type { NationPeople } from "../../state/people";
  import { needsText } from "../settlement/settlementText";
  import FigureBreakdown from "./FigureBreakdown.svelte";

  type PeopleBreakdownProps = { people: NationPeople };
  const { people }: PeopleBreakdownProps = $props();
</script>

<!-- The figures of the population's card: where the nation's people live, and what keeps more from coming. -->
<div class="my-[5px] h-px bg-line"></div>
<FigureBreakdown
  rows={people.settlements.map(({ name, count, change }) => ({ label: `${name}, ${formatQuantity(count)}`, change }))}
  total={{ label: "Next turn", change: people.change }}
  note={people.wants.length === 0
    ? { label: "Housing", figure: formatQuantity(people.housing), warning: false }
    : { label: "Held back by", figure: needsText(people.wants), warning: true }}
/>
