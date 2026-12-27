<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { RESOURCES, RESOURCE_NAMES, formatChange, formatQuantity } from "../../resources";
  import type { ResourceAmounts } from "../../session/protocol";

  type AmountsProps = {
    amounts: ResourceAmounts | undefined;
    /** `1` and `-1` sign the figures as gains or losses per turn, `0` leaves them plain quantities. */
    sign?: 1 | -1 | 0;
    /** The icons in the colour of the text around them, as on a filled button. */
    plain?: boolean;
  };
  const { amounts, sign = 0, plain = false }: AmountsProps = $props();

  /** The resources the figures name, in the toolbar's order. */
  const named = $derived(
    RESOURCES.flatMap((resource) => {
      const amount = amounts?.[resource] ?? 0;
      return amount === 0 ? [] : [{ resource, amount }];
    }),
  );
</script>

<!-- Figures by resource, for the line they stand in to colour and space. -->
{#each named as { resource, amount } (resource)}
  <span class="inline-flex items-center gap-0.5 whitespace-nowrap tabular-nums">
    {sign === 0 ? formatQuantity(amount) : formatChange(sign * amount)}<Icon
      name={resource}
      size="xs"
      label={RESOURCE_NAMES[resource].toLowerCase()}
      style={plain ? undefined : `color: var(--color-resource-${resource})`}
    />
  </span>
{/each}
