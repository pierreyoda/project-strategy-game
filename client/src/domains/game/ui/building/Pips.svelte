<script lang="ts">
  type PipsProps = {
    count: number;
    of: number;
    /** What they count, for assistive technologies: "Level 2 of 3". */
    label: string;
  };
  const { count, of, label }: PipsProps = $props();
</script>

<!-- One pip per level there is: a building's, as many as its script gives it, or a deposit's richness. -->
<span class="inline-flex gap-[3px]" role="img" aria-label={label}>
  {#each Array.from({ length: of }, (_, index) => index) as step (step)}
    <i class={["pip", step < count && "on"]}></i>
  {/each}
</span>

<style>
  .pip {
    width: 9px;
    height: 9px;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
    background: var(--color-line-strong);
  }
  .pip.on {
    background: var(--color-accent);
  }
</style>
