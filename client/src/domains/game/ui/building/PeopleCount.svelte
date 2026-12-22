<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { formatQuantity } from "../../resources";

  type PeopleCountProps = {
    count: number | undefined;
    /** What comes before the figure: "houses". */
    prefix?: string;
  };
  const { count = 0, prefix }: PeopleCountProps = $props();
</script>

<!-- How many people something houses, for the line it stands in to colour and space. Nothing when it houses none. -->
{#if count > 0}
  <span class="inline-flex items-center gap-1 whitespace-nowrap tabular-nums">
    {prefix}
    {formatQuantity(count)}<Icon name="population" size="xs" label="people" />
  </span>
{/if}
