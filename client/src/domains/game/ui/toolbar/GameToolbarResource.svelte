<script lang="ts">
  import {
    RESOURCE_NAMES,
    type ResourceStock,
    type StoredResource,
    formatChange,
    formatQuantity,
    netIncome,
  } from "../../resources";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import GameToolbarFigure from "./GameToolbarFigure.svelte";

  type GameToolbarResourceProps = {
    resource: StoredResource;
    stock: ResourceStock;
    concepts?: ConceptChain;
  };
  const { resource, stock, concepts }: GameToolbarResourceProps = $props();

  const net = $derived(netIncome(stock));
</script>

<!-- What is held, and what the next turn does to it. -->
<GameToolbarFigure
  loss={net < 0}
  of={resource}
  name={RESOURCE_NAMES[resource]}
  color="var(--color-resource-{resource})"
  {concepts}
>
  {formatQuantity(stock.quantity)}
  <span class="net" class:surplus={net > 0} class:deficit={net < 0}>
    {formatChange(net)}<span class="sr-only"> per turn</span>
  </span>
</GameToolbarFigure>

<style lang="postcss">
  @reference "../../../../index.css";

  .net {
    @apply text-[15px] leading-none text-fg-subtle;
  }

  .surplus {
    @apply text-success;
  }
  .deficit {
    @apply text-danger;
  }
</style>
