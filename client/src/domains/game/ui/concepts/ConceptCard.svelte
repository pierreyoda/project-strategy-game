<script lang="ts">
  import { autoUpdate, computePosition, flip, offset, shift, type Placement } from "@floating-ui/dom";
  import type { Snippet } from "svelte";

  import Badge from "../../../../shared/ui/Badge.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { Concept } from "../../concepts";
  import { type ConceptChain, MAX_CONCEPT_DEPTH } from "./chain.svelte";
  import ConceptLink from "./ConceptLink.svelte";

  type ConceptCardProps = {
    concept: Concept;
    /** Place in the chain, from 0. */
    depth?: number;
    /** Share of the dwell time elapsed, shown by the bar on the right; 1 once `open`. */
    dwell?: number;
    /** Whether the pointer may come in and the links respond. */
    open?: boolean;
    /** Opened by keyboard: the hints speak of keys. */
    byKeyboard?: boolean;
    /** A figure beside the title - "1,240 stored" - in place of the concept's kind. */
    meta?: string;
    /** The chain the card belongs to. Without one, the card stands still, as in a story. */
    chain?: ConceptChain;
    /**
     * What the card hangs from. With an anchor, the card renders in the top layer beside it; without
     * one, it is laid out where it is written.
     */
    anchor?: HTMLElement | null;
    placement?: Placement;
    /** More of the card, under the summary: a breakdown of figures, as the tooltips show. */
    children?: Snippet;
    class?: string;
  };
  const {
    concept,
    depth = 0,
    dwell = 1,
    open = true,
    byKeyboard = false,
    meta,
    chain,
    anchor = null,
    placement = "right-start",
    children,
    class: className,
  }: ConceptCardProps = $props();

  const id = $props.id();
  /** The last card of a chain: its words lead nowhere. */
  const last = $derived(depth >= MAX_CONCEPT_DEPTH - 1);

  let card: HTMLDivElement;

  // a popover renders in the top layer, out of reach of any parent's overflow clipping and stacking context
  $effect(() => {
    const from = anchor;
    if (!from) {
      return;
    }
    card.showPopover();
    // a card opened from a link hangs beside the card holding the link, on the link's line: beside the
    // link itself it would cover its parent, dwell bar and all, which is the way back
    const parent = depth > 0 ? from.closest<HTMLElement>("[popover]") : null;
    const reference = parent
      ? {
          getBoundingClientRect: () => {
            const { left, right } = parent.getBoundingClientRect();
            const { top, bottom, height } = from.getBoundingClientRect();
            return { x: left, y: top, left, right, top, bottom, width: right - left, height };
          },
        }
      : from;
    const stopUpdates = autoUpdate(from, card, async () => {
      const { x, y } = await computePosition(reference, card, {
        placement,
        strategy: "fixed",
        // 24 px from what opened it; flipped to the other side rather than pushed off the edge
        middleware: [offset(24), flip(), shift({ padding: 8 })],
      });
      card.style.left = `${x}px`;
      card.style.top = `${y}px`;
    });
    return () => {
      stopUpdates();
      card.hidePopover();
    };
  });

  // a card opened from the keyboard takes the focus, so that Tab reaches its links
  $effect(() => {
    if (byKeyboard && open) {
      card.focus();
    }
  });
</script>

<div
  bind:this={card}
  {id}
  popover={anchor ? "manual" : undefined}
  role="tooltip"
  tabindex="-1"
  aria-label={concept.title}
  class={[
    "concept-card relative m-0 chamfer",
    "transition-[border-color,box-shadow] duration-200 outline-none",
    anchor && "fixed top-0 left-0 starting:open:opacity-0",
    depth > 0 && "nested",
    className,
  ]}
  onpointerenter={() => chain?.enterCard(depth)}
  onpointerleave={() => chain?.leaveCard(depth)}
  onfocusin={() => chain?.enterCard(depth)}
  onfocusout={(event) => {
    // focus moving within the card is not leaving it
    if (!(event.relatedTarget instanceof Node && card.contains(event.relatedTarget))) {
      chain?.leaveCard(depth);
    }
  }}
>
  <div class="heading flex items-center justify-between">
    <span class="title flex items-center gap-2 font-display tracking-wider text-fg uppercase">
      {#if concept.icon}
        <Icon name={concept.icon} size="sm" />
      {/if}
      {concept.title}
    </span>
    {#if meta}
      <span class="font-display text-[13px] font-semibold tracking-wide text-fg tabular-nums">{meta}</span>
    {:else if concept.kind}
      <Badge tone="accent" variant="outline" size="sm">{concept.kind}</Badge>
    {/if}
  </div>

  <p>
    {#each concept.summary as segment, index (index)}
      {#if "concept" in segment}
        <ConceptLink id={segment.concept} text={segment.text} {depth} {chain} plain={last || !open} />
      {:else}
        {segment.text}
      {/if}
    {/each}
  </p>

  {@render children?.()}

  <!--
    Always laid out, shown once open: the card must not grow under the pointer at the moment it may be
    entered, and the row keeps the depth marker clear of the last line of figures.
  -->
  <div class={["hint flex flex-wrap items-center gap-1.5", !open && "invisible"]} aria-hidden={!open}>
    {#if byKeyboard}
      <kbd class="kbd">Tab</kbd> next concept · <kbd class="kbd">Enter</kbd> open · <kbd class="kbd">Esc</kbd> close
    {:else if last}
      The chain ends here
    {:else}
      <Icon name="chevron-right" size="xs" />
      Move in to explore a concept
    {/if}
  </div>

  <!-- the dwell bar: the time the pointer has rested on the card's owner, before the card can be entered -->
  <div class="dwell pointer-events-none absolute rounded-sm" aria-hidden="true">
    <div
      class={["absolute inset-x-0 top-0 rounded-sm", open && "animate-dwell-ready"]}
      style:height="{Math.round(dwell * 100)}%"
    ></div>
  </div>

  <div class="depth absolute font-display tracking-widest tabular-nums" aria-hidden="true">
    {depth + 1} / {MAX_CONCEPT_DEPTH}{last ? " · last" : ""}
  </div>
</div>

<style>
  .concept-card {
    --color-fg: #153347;
    --color-fg-muted: #314b59;
    --color-fg-subtle: #536674;
    --color-line: #d8ceb6;
    --color-accent: #086367;
    --color-success: #106553;
    --color-danger: #a33529;
    --color-warning: #974712;
    --color-line-strong: #bdaf8e;
    --color-surface-raised: #fff7df;
    background: linear-gradient(112deg, #fff9ea, #f3e7cc);
    border: 1px solid #123044;
    border-radius: 12px 0;
    padding: 0 15px 0 11px;
    color: var(--color-fg-muted);
    font: 500 12.75px/1.36 var(--font-sans);
    box-shadow: 0 5px 14px #06182855;
    max-width: calc(100vw - 16px);
    width: 298px;
  }
  .heading {
    margin: 0 -15px 6px -11px;
    padding: 5px 11px;
    min-height: 36px;
    gap: 6px;
    background: linear-gradient(110deg, #102b40, #285467);
    border-bottom: 2px solid #ffc779;
    --color-fg: #fff4dd;
    --color-accent: #8ce4d9;
  }
  .nested .heading {
    border-color: #86d8cc;
  }
  .title {
    font-size: 16px;
    line-height: 1.1;
    font-weight: 700;
  }
  .title :global(svg) {
    color: #ffcb78;
    width: 19px;
    height: 19px;
    flex-shrink: 0;
  }
  .heading > :global(span:nth-child(2)) {
    font: 700 13px/1.2 var(--font-display);
    padding: 3px 7px;
    background: #ffce81;
    color: #102e41;
    border: 0;
    border-radius: 5px 0;
    corner-shape: bevel;
    text-align: center;
    flex-shrink: 0;
    max-width: 51%;
    overflow-wrap: anywhere;
  }
  p {
    margin: 0;
    font: inherit;
  }
  .depth {
    right: 16px;
    bottom: 4px;
    font-size: 12px;
    font-weight: 700;
    color: #354e5c;
  }
  .dwell {
    top: 42px;
    bottom: 32px;
    right: 6px;
    width: 3px;
    background: #142e411f;
  }
  .dwell > div {
    background: linear-gradient(#eaa337, #15746e);
    box-shadow: none;
  }
  .hint {
    padding: 4px 54px 4px 11px;
    margin: 6px -15px 0 -11px;
    background: #e6d9bb;
    border: none;
    color: #354e5c;
    min-height: 26px;
    font-size: 11.5px;
  }

  .kbd {
    padding: 0 6px;
    border: 1px solid var(--color-line-strong);
    border-radius: 4px;
    corner-shape: bevel;
    background: var(--color-surface-raised);
    font: 600 11px/16px var(--font-display);
    color: var(--color-fg-muted);
  }
</style>
