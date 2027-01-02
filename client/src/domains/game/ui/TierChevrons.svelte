<script lang="ts">
  import { rankShield } from "../../rankShield";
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
  const metal = $props.id();
</script>

{#if count > 0}
  {@const shield = rankShield(count)}
  <svg class={className} width="40" height="40" viewBox="0 0 48 48" {...spoken}>
    <defs>
      <linearGradient id={metal} gradientUnits="userSpaceOnUse" x2="45.6" y2="16.8">
        {#each shield.stops as [offset, color] (offset)}
          <stop {offset} stop-color={color} />
        {/each}
      </linearGradient>
    </defs>
    {#each shield.layers as { path, fill } (path)}
      <path d={path} fill={fill === "metal" ? `url(#${metal})` : fill} />
    {/each}
  </svg>
{/if}
