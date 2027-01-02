<script lang="ts">
  import type { Inhabited } from "../../state/people";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { SETTLEMENT_SPRITES, SETTLEMENT_STAGE_NAMES } from "../../../map/entities";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import SettlementUpgrade from "./SettlementUpgrade.svelte";

  const {
    settlement,
    tint,
    unavailable,
    onRaise,
  }: {
    settlement: Inhabited;
    tint: number;
    unavailable: string | null;
    onRaise: () => void;
  } = $props();
  const raise = $derived(settlement.raise);
  let expanded = $state(false);
</script>

<div class="upgrade" class:expanded>
  {#if raise}
    <button class="compare" aria-expanded={expanded} onclick={() => (expanded = !expanded)}>
      <span class="portrait">
        <EntityPortrait sprite={SETTLEMENT_SPRITES[raise.next.stage]} {tint} width={49} height={49 * 1.155} />
      </span>
      <strong>
        {SETTLEMENT_STAGE_NAMES[settlement.level.stage]} <span>→</span>
        {SETTLEMENT_STAGE_NAMES[raise.next.stage]}
      </strong>
      <small class:waiting={raise.missing || raise.lacking.length || unavailable}>
        {raise.works
          ? "Building"
          : raise.missing
            ? raise.missing + " needed"
            : raise.lacking.length
              ? "Shortage"
              : unavailable
                ? "Resolving"
                : "Ready"}
      </small>
      <span class="more">{expanded ? "Hide" : "Compare"}<Icon name="chevron-down" size="sm" /></span>
    </button>
    <SettlementUpgrade compact {settlement} compare={expanded} {unavailable} {onRaise} />
  {:else}<div class="max">{SETTLEMENT_STAGE_NAMES[settlement.level.stage]} · Highest level reached</div>{/if}
</div>

<style>
  .upgrade {
    margin: 0;
    padding: 0 10px 6px;
    background: linear-gradient(115deg, #fff8e6 34%, #f3d599);
    color: #14354a;
  }
  .compare,
  .more {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .compare {
    color: #14354a;
    cursor: pointer;
    width: 100%;
    text-align: left;
    font: 700 14px var(--font-display);
    position: relative;
    overflow: hidden;
    height: 36px;
    margin-bottom: 3px;
  }
  strong {
    font-size: 17px;
    white-space: nowrap;
  }
  strong span {
    color: #a76b21;
  }
  small,
  .max {
    font: 700 11px/17px var(--font-display);
    letter-spacing: 0.07em;
    text-transform: uppercase;
  }
  small {
    padding: 0 6px;
    background: #226462;
    color: #fffbe8;
    border-radius: 5px 0;
    corner-shape: bevel;
  }
  small.waiting {
    background: #894929;
  }
  .more {
    margin-left: auto;
    font-size: 13px;
    gap: 3px;
  }
  .compare:hover .more {
    text-decoration: underline;
  }
  .expanded .more :global(svg) {
    transform: rotate(180deg);
  }
  .portrait {
    display: grid;
    place-content: center;
    width: 45px;
    height: 36px;
  }
  .upgrade :global(button.cost-order > span > span.tabular-nums) {
    background: #1b3c50;
    color: #ffe1a1;
    padding: 2px 5px;
    border-radius: 5px 0;
    corner-shape: bevel;
  }
  .upgrade :global(button.cost-order) {
    height: 34px;
    font: 700 15px var(--font-display);
    letter-spacing: 0.035em;
    padding: 4px 10px;
    background: linear-gradient(#ffda85, #f3ae49);
    color: #142f40;
    border: 1px solid #ad7125;
    box-shadow:
      inset 0 1px #ffefc0,
      0 2px #91571d;
  }
  .upgrade :global(button.cost-order:enabled:hover) {
    filter: brightness(1.09);
  }
  .upgrade :global(.compact > div > span) {
    color: #45535a;
    font-size: 12px;
    line-height: 14px;
  }
  .upgrade :global(.compact > div:has(.cost-order)) {
    gap: 4px;
  }
  .upgrade :global(.compact > div:has(p)) {
    order: 1;
  }
  .upgrade :global(.compact > div:has(p) .bg-line) {
    display: none;
  }
</style>
