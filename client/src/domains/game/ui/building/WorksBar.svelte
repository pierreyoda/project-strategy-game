<script lang="ts">
  import { constructionProgress } from "../../../map/constructions";

  type WorksBarProps = {
    turnsLeft: number;
    turnsTotal: number;
    /** The turn at the end of which they complete. */
    endsTurn?: number;
  };
  const { turnsLeft, turnsTotal, endsTurn }: WorksBarProps = $props();
</script>

<!-- Works under way: how long they still take, how much is done, and the turn they end with. -->
<div class="flex flex-col gap-1.5">
  <div class="flex items-baseline justify-between gap-3">
    <b class="font-display text-base leading-5 font-semibold tracking-wider text-fg uppercase">
      {turnsLeft}
      {turnsLeft === 1 ? "turn" : "turns"} left
    </b>
    <span class="text-xs text-fg-subtle tabular-nums">
      {turnsTotal - turnsLeft} of {turnsTotal} done{endsTurn ? ` · ends turn ${endsTurn}` : ""}
    </span>
  </div>
  <div class="h-1.5 bg-line">
    <i class="block h-full bg-accent" style:width="{100 * constructionProgress({ turnsLeft, turnsTotal })}%"></i>
  </div>
</div>
