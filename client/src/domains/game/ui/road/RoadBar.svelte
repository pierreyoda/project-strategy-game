<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import type { RoadDraft } from "../../state/roads";
  import Amounts from "../building/Amounts.svelte";
  import OrderTooltip from "../building/OrderTooltip.svelte";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";

  type RoadBarProps = {
    draft: RoadDraft;
    chain?: ConceptChain;
    /** Why no order can be given, as the button's tooltip; `null` lets it be. */
    unavailable?: string | null;
    onLay: () => void;
    /** Forget the road, or put the tool away when there is none. */
    onDrop: () => void;
  };
  const { draft, chain, unavailable = null, onLay, onDrop }: RoadBarProps = $props();

  const sky = $props.id();
  const counted = (count: number, one: string) => `${count} ${one}${count === 1 ? "" : "s"}`;
</script>

<!--
  The road being planned, in the place of the inspected tile: what it asks, what it is worth, and the order.
  The map has the rest.
-->
<div class="draft ivory" class:empty={!draft.road}>
  <div class="art" aria-hidden="true">
    <svg viewBox="0 0 68 48" preserveAspectRatio="xMidYMid slice">
      <defs>
        <linearGradient id={sky} x2="0" y2="1">
          <stop stop-color="#47899a" /><stop offset="1" stop-color="#ffe2a6" />
        </linearGradient>
      </defs>
      <path fill="url(#{sky})" d="M0 0H68V48H0Z" />
      <circle cx="44" cy="15" r="10" fill="#ffe5ab" />
      <path fill="#47717b" d="M0 11L13 18 23 10 39 22 59 12 68 17V48H0Z" />
      <path fill="#193b50" d="M0 15L31 26 54 22 68 17V48H0Z" />
      <path fill="#608b74" d="M0 31L36 24 68 29V48H0Z" />
      <path fill="#eac88e" d="M35 23H41Q59 26 40 33Q31 36 58 48H5Q11 36 31 31Q51 26 35 23" />
      <path fill="#233e52" d="M36 23H40Q57 26 37 33Q26 37 52 48H11Q15 37 33 31Q50 26 36 23" />
      <path fill="none" stroke="#ffd088" stroke-width="2" d="M26 48L27 43M28 40L30 37M32 35L35 33M38 31L41 30" />
      <path fill="#102d40" d="M0 48V32L7 29 11 34 6 36 0 48M61 38V20H63V38M55 22V15H67V22Z" />
      <path fill="#ffbf62" d="M56 16H66V20H56Z" />
    </svg>
  </div>
  <section class="bar" aria-label="New road">
    <div class="part">
      <div class="flex min-w-0 flex-col gap-px">
        <h2
          class="m-0 font-display text-xl leading-[22px] font-bold tracking-wide whitespace-nowrap uppercase [&>button]:uppercase"
        >
          New <ConceptTerm id="road" text="road" {chain} />
        </h2>
        <div class="text-xs text-fg-muted">{draft.title}</div>
      </div>
    </div>

    {#if draft.road}
      {@const { tiles, turns, cost, walk, lacking } = draft.road}
      <dl class="part m-0">
        <div class="fact">
          <dt>Length</dt>
          <dd>{counted(tiles, "tile")}</dd>
        </div>
        <div class="fact">
          <dt>Move along it</dt>
          <dd class="text-success">{walk.before} → {walk.after}</dd>
        </div>
        <div class="fact cost">
          <dt>Cost</dt>
          <dd class={{ "text-danger": lacking.length > 0 }}><Amounts amounts={cost} /></dd>
        </div>
        <div class="fact">
          <dt>Takes</dt>
          <dd>{counted(turns, "turn")}</dd>
        </div>
      </dl>
      <div class="part">
        <OrderTooltip {unavailable} {lacking} {cost}>
          {#snippet children(greyed)}
            <Button variant="primary" icon="road" disabled={greyed} onclick={onLay}>Lay the road</Button>
          {/snippet}
        </OrderTooltip>
        <Button variant="ghost" icon="close" aria-label="Drop this road" onclick={onDrop} />
      </div>
    {:else}
      <div class="part grow">
        <span class={["text-sm", draft.refused ? "text-danger" : "text-fg-muted"]}>{draft.hint}</span>
        <Button variant="ghost" icon="close" class="ml-auto" aria-label="Put the road tool away" onclick={onDrop} />
      </div>
    {/if}
  </section>
</div>

<style>
  .draft {
    position: relative;
    width: min(828px, 100%);
    container-type: inline-size;
    box-shadow: 0 6px 18px #102d4066;
    border-radius: 14px 0;
    corner-shape: bevel;
  }
  .bar {
    display: grid;
    grid-template-columns: 207px 1fr auto;
    border: 1px solid #142d40;
    backdrop-filter: none;
    overflow: hidden;
    border-radius: var(--radius-cut-lg) 0;
    corner-shape: bevel;
    min-height: 62px;
  }
  .part {
    padding: 10px 14px;
    display: flex;
    align-items: center;
    min-width: 0;
    margin: 0;
    border: 0;
  }
  .part:first-child {
    background: linear-gradient(112deg, #244d60, #102d40 74%);
    padding-left: 73px;
    color: var(--color-ivory);
    --color-accent: var(--color-signal);
    --color-fg-muted: #bde1ed;
    border-right: 3px solid var(--color-amber);
  }

  .art {
    position: absolute;
    z-index: 1;
    pointer-events: none;
    left: 1px;
    top: 1px;
    height: calc(100% - 2px);
    width: 65px;
    overflow: hidden;
    border-radius: 13px 0 0 0;
    corner-shape: bevel;
    clip-path: polygon(0 0, 100% 0, 85% 100%, 0 100%);
  }
  .art svg {
    width: 100%;
    height: 100%;
  }
  dl.part {
    display: grid;
    grid-template-columns: auto auto auto auto;
    gap: 0;
    padding: 0;
    align-items: center;
  }
  .fact {
    padding: 0 10px;
    display: flex;
    flex-direction: column;
    white-space: nowrap;
    gap: 2px;
  }
  .fact + .fact {
    border-left: 1px solid var(--color-line);
  }
  .fact dd {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    font: 700 17px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
  }
  .fact dt {
    font: 600 11px/16px var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--color-fg-subtle);
  }
  .part:last-child {
    gap: 5px;
    padding: 6px;
  }
  .part:last-child > :global(span) :global(button) {
    padding-inline: 12px;
    background: var(--color-amber);
    color: #102d40;
    border: 1px solid #c88738;
  }
  .part:last-child > :global(span) :global(button:hover:enabled) {
    filter: brightness(1.09);
  }
  .empty .bar {
    grid-template-columns: 207px 1fr;
  }
  .empty .part:last-child {
    padding-left: 17px;
    justify-content: space-between;
  }

  h2 {
    font-size: 17px;
  }
  .fact.cost {
    background: #f5e1b9;
    padding-block: 5px;
    border-radius: 8px 0;
    corner-shape: bevel;
  }
  .fact.cost,
  .cost + .fact {
    border: 0;
  }
  @container (max-width: 815px) {
    .bar {
      grid-template-columns: 207px 1fr;
    }
    .part:first-child {
      grid-row: 1/3;
    }
    .part:last-child {
      justify-content: end;
    }
    dl.part {
      padding-top: 6px;
    }
  }
  @container (max-width: 645px) {
    .bar {
      display: flex;
      flex-direction: column;
    }
    .part:first-child {
      position: relative;
      border-right: 0;
      border-bottom: 2px solid var(--color-amber);
    }
    .art {
      height: 60px;
    }
    dl.part {
      grid-template-columns: 1fr 1fr;
      row-gap: 5px;
      padding: 8px;
    }
    .fact.cost + .fact {
      border-left: 1px solid var(--color-line);
    }
  }
</style>
