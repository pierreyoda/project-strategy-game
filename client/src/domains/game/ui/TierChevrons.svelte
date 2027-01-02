<script lang="ts">
  type TierChevronsProps = {
    count: number;
    /** What they stand for, for a screen reader: left out where the name of the tier is written beside them. */
    label?: string;
    class?: string;
  };
  const { count, label, class: className }: TierChevronsProps = $props();

  const spoken = $derived(
    label ? ({ role: "img", "aria-label": label } as const) : ({ "aria-hidden": "true" } as const),
  );
  const height = $derived(6 + 5 * count);
</script>

<!-- The chevrons of a tier, as on the map: placeholders until they have art of their own. None for the first tier. -->
{#if count > 0}
  <svg class={className} width="14" {height} viewBox="0 0 14 {height}" {...spoken}>
    {#each { length: count }, index (index)}
      <path
        d="M2 {7 + 5 * index} L7 {3 + 5 * index} L12 {7 + 5 * index}"
        fill="none"
        stroke="currentColor"
        stroke-width="2.6"
      />
    {/each}
  </svg>
{/if}
