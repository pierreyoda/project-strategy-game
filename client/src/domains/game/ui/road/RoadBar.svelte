<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import type { RoadDraft } from "../../state/roads";
  import Amounts from "../building/Amounts.svelte";
  import Shortfalls from "../building/Shortfalls.svelte";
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

  const counted = (count: number, one: string) => `${count} ${one}${count === 1 ? "" : "s"}`;
</script>

{#snippet lay(disabled: boolean)}
  <Button variant="primary" icon="road" {disabled} onclick={onLay}>Lay the road</Button>
{/snippet}

<!--
  The road being planned, in the place of the inspected tile: what it asks, what it is worth, and the order.
  The map has the rest.
-->
<section class="bar" aria-label="New road">
  <div class="part">
    <span class="hex"><Icon name="road" size="xl" /></span>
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
    <dl class="part m-0 flex-wrap gap-x-6!">
      <div class="fact">
        <dt>Length</dt>
        <dd>{counted(tiles, "tile")}</dd>
      </div>
      <div class="fact">
        <dt>Move along it</dt>
        <dd class="text-success">{walk.before} → {walk.after}</dd>
      </div>
      <div class="fact">
        <dt>Cost</dt>
        <dd class={{ "text-danger": lacking.length > 0 }}><Amounts amounts={cost} /></dd>
      </div>
      <div class="fact">
        <dt>Takes</dt>
        <dd>{counted(turns, "turn")}</dd>
      </div>
    </dl>
    <div class="part">
      {#if unavailable !== null}
        <Tooltip content={unavailable}>{@render lay(true)}</Tooltip>
      {:else if lacking.length > 0}
        <Tooltip>
          {#snippet content()}<Shortfalls {lacking} />{/snippet}
          {@render lay(true)}
        </Tooltip>
      {:else}
        {@render lay(false)}
      {/if}
      <Button variant="ghost" icon="close" aria-label="Drop this road" onclick={onDrop} />
    </div>
  {:else}
    <div class="part grow">
      <span class={["text-sm", draft.refused ? "text-danger" : "text-fg-muted"]}>{draft.hint}</span>
      <Button variant="ghost" icon="close" class="ml-auto" aria-label="Put the road tool away" onclick={onDrop} />
    </div>
  {/if}
</section>

<style>
  /* the inspector bar's own, see there */
  .bar {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    max-width: 100%;
    min-height: 76px;
    overflow: hidden;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-cut-lg) 0;
    corner-shape: bevel;
    background: color-mix(in oklab, var(--color-surface) 86%, transparent);
    backdrop-filter: blur(12px);
  }
  .part {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    margin: -1px 0 0 -1px;
    padding: 10px 16px;
    border-top: 1px solid var(--color-line);
    border-left: 1px solid var(--color-line);
  }
  .hex {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 51px;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
    background: color-mix(in oklab, var(--color-accent) 22%, var(--color-surface));
    color: var(--color-accent);
  }
  .fact {
    display: flex;
    flex-direction: column;
    gap: 2px;
    white-space: nowrap;
  }
  .fact dt {
    font: 600 11px/16px var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--color-fg-subtle);
  }
  .fact dd {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    font: 600 16px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
  }
</style>
