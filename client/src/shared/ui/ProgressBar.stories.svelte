<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import ProgressBar from "./ProgressBar.svelte";

  const { Story } = defineMeta({
    title: "UI/Progress bar",
    component: ProgressBar,
    tags: ["autodocs"],
    args: { value: 46, max: 80, label: "Experience" },
    argTypes: {
      value: { control: { type: "range", min: 0, max: 80 } },
      change: { control: { type: "range", min: -80, max: 80 } },
      tone: { control: "inline-radio", options: ["accent", "amber", "success", "warning", "danger"] },
      height: { control: { type: "range", min: 3, max: 20 } },
    },
  });
  const TONES = ["accent", "amber", "success", "warning", "danger"] as const;
</script>

{#snippet scales()}
  {#each TONES as tone (tone)}
    <span class="capitalize">{tone}</span>
    <ProgressBar value={30} max={80} {tone} />
    <ProgressBar value={30} max={80} change={24} {tone} />
    <ProgressBar value={54} max={80} change={-12} {tone} />
  {/each}
{/snippet}

<Story name="Default" />

<!-- Hatched after what is there: what the next turn adds, for instance. -->
<Story name="More to come" args={{ change: 12 }} />

<!-- Hatched in red at the end of it: what an order would take away. -->
<Story name="Some of it to go" args={{ change: -12 }} />

<Story name="Full" args={{ value: 80 }} />

<Story name="Thick" args={{ height: 14, change: 12 }} />

<Story name="Tones, on both themes" asChild>
  <div class="grid gap-4">
    <div class="grid grid-cols-[80px_repeat(3,160px)] items-center gap-3 p-4 text-sm">{@render scales()}</div>
    <div class="ivory grid grid-cols-[80px_repeat(3,160px)] items-center gap-3 p-4 text-sm">{@render scales()}</div>
  </div>
</Story>
