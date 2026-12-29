<script lang="ts">
  import type { PrizeView } from "../../state/conquest";
  import { refusalText } from "../attack/attackText";

  type CaptureCardProps = { prize: PrizeView };
  const { prize }: CaptureCardProps = $props();
</script>

<!-- What taking a settlement or an outpost would make of it, beside the one pointed at. -->
<section
  class="w-50 rounded-tl-cut-lg rounded-br-cut-lg border border-line bg-surface/95 px-3 pt-1.5 pb-2 text-sm shadow-overlay chamfer"
  aria-label="Capture forecast"
>
  <h2 class="m-0 truncate font-display text-sm font-semibold tracking-wider uppercase">{prize.name}</h2>
  {#if prize.aftermath}
    <p class="m-0 text-xs text-fg-muted">Entering it takes it</p>
    <dl class="m-0 mt-1.5 grid grid-cols-[1fr_auto] gap-x-3 gap-y-0.5 [&>dd]:text-right">
      {#if prize.kind === "settlement"}
        {@const { leaving, razed } = prize.aftermath}
        <dt class="text-fg-muted">People</dt>
        <dd class={["fig", leaving > 0 && "text-danger"]}>{leaving > 0 ? `${leaving}% leave` : "All stay"}</dd>
        <dt class="text-fg-muted">Buildings</dt>
        <dd class={["fig", razed && "text-danger"]}>{razed ? "Razed" : "Kept"}</dd>
      {:else}
        <dt class="text-fg-muted">Taken</dt>
        <dd class="fig">As it stands</dd>
      {/if}
    </dl>
  {:else}
    <p class="m-0 text-xs text-fg-muted">{refusalText(prize.refusal)}</p>
  {/if}
</section>

<style lang="postcss">
  @reference "../../../../index.css";

  .fig {
    @apply m-0 font-display text-base leading-5 font-semibold tabular-nums;
  }
</style>
