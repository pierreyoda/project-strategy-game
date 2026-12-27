<script lang="ts">
  type ChanceBarProps = {
    label: string;
    /** Every outcome there is, in the order they are drawn: their chances, in percent, come to 100 or so. */
    chances: readonly { name: string; percent: number; color: string }[];
  };
  const { label, chances }: ChanceBarProps = $props();
</script>

<!-- The chances of each outcome of something: written out, and as wide as they are likely. -->
<div>
  <div class="flex items-baseline justify-between gap-3">
    <span class="text-fg-muted">{label}</span>
    <ul class="m-0 flex list-none flex-wrap justify-end gap-x-2.5 p-0 font-display font-semibold tabular-nums">
      {#each chances as { name, percent } (name)}
        <li>{name} <span class="text-xs text-fg-subtle">{percent}%</span></li>
      {/each}
    </ul>
  </div>
  <div class="mt-0.5 flex h-[7px] gap-px bg-surface-overlay" aria-hidden="true">
    {#each chances as { name, percent, color } (name)}
      <i style:flex="{percent} 0 0" style:background={color}></i>
    {/each}
  </div>
</div>
