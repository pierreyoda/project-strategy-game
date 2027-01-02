<script lang="ts">
  import { autoUpdate, computePosition, flip, offset, shift } from "@floating-ui/dom";

  import Icon from "../../../../shared/ui/Icon.svelte";
  import ProgressBar from "../../../../shared/ui/ProgressBar.svelte";
  import { type ResearchView, type TechnologyStatus, routeTo, statusOf, turnsTo } from "../../state/research";
  import GainArt from "./GainArt.svelte";
  import TechnologyDetails from "./TechnologyDetails.svelte";
  import { type Templates, costText, gainsOf, pointsText, turnsText } from "./technologyText";
  import { type CardSize, type TreeNode, layoutTree } from "./treeLayout";

  type TechnologyTreeProps = {
    research: ResearchView;
    templates: Templates;
    tint: number;
    /** What there is room for, in pixels: its cards are smaller where it would not fit at their full size. */
    room?: { width: number; height: number };
    /** The technology the tree was opened for, its path lit until a card is pointed at. */
    sought?: string | null;
    /** Those a search finds, all lit, and the one of them it is on. */
    found?: readonly string[];
    at?: string | null;
    unavailable?: string | null;
    /** Research a technology and all it needs: at once, or `later`, once what is queued is known. */
    onPick: (technology: string, later: boolean) => void;
    /** Take one out of the queue, with what waits for it. */
    onDrop: (technology: string) => void;
  };
  const {
    research,
    templates,
    tint,
    room = { width: 0, height: 0 },
    sought = null,
    found = [],
    at = null,
    unavailable = null,
    onPick,
    onDrop,
  }: TechnologyTreeProps = $props();

  const WIDE: CardSize = { width: 232, height: 64, across: 47, down: 12 };
  const COMPACT: CardSize = { width: 186, height: 58, across: 30, down: 10 };
  /** Room for the names of the columns, over the cards. */
  const HEADS = 26;

  const id = $props.id();
  // laid out again when the tree itself changes, and not with every point put into it
  const shape = $derived(JSON.stringify(research.technologies.map(({ id, tier, needs }) => ({ id, tier, needs }))));
  const nodes = $derived(JSON.parse(shape) as TreeNode[]);
  const full = $derived(layoutTree(nodes, WIDE));
  const compact = $derived(full.width > room.width || full.height + HEADS > room.height);
  const size = $derived(compact ? COMPACT : WIDE);
  const layout = $derived(compact ? layoutTree(nodes, COMPACT) : full);
  const cards = $derived(
    layout.cards.flatMap((place) => {
      const technology = research.technologies.find(({ id }) => id === place.id);
      return technology ? [{ ...place, technology, status: statusOf(research, technology) }] : [];
    }),
  );

  /** The card under the pointer, or with the keyboard's focus. */
  let pointed = $state.raw<{ id: string; card: HTMLElement } | null>(null);
  const shown = $derived(cards.find(({ id }) => id === pointed?.id) ?? null);
  /** Whether the pointer or the keyboard has been on a card, since the tree was opened for one. */
  let explored = $state(false);
  const lit = $derived(shown?.id ?? (explored || found.length > 0 ? null : sought));
  /** It and all that leads to it, known or not. */
  const path = $derived(
    lit === null
      ? null
      : new Set(routeTo({ ...research, own: { ...research.own, known: [] } }, lit).map((technology) => technology.id)),
  );
  const links = $derived(
    layout.links
      .map((link) => ({ ...link, lit: path !== null && path.has(link.from) && path.has(link.to) }))
      // those of the path over the others
      .sort((one, other) => Number(one.lit) - Number(other.lit)),
  );

  const STATUS_TEXTS: Record<TechnologyStatus, string> = {
    known: "Known",
    current: "Being researched",
    queued: "Queued",
    open: "",
    closed: "Needs others first",
  };
  const statusText = (technology: string, status: TechnologyStatus): string =>
    status === "known" ? STATUS_TEXTS.known : `${STATUS_TEXTS[status]} ${turnsText(turnsTo(research, technology))}`;
  /** Whether a card shows how far it is: the one points go to, and those left with some. */
  const isUnderway = (status: TechnologyStatus, done: number): boolean =>
    status === "current" || (status !== "known" && done > 0);

  const point = (technology: string) => (event: Event) => {
    if (event.currentTarget instanceof HTMLElement) {
      pointed = { id: technology, card: event.currentTarget };
      explored = true;
    }
  };
  const leave = (technology: string) => () => {
    if (pointed?.id === technology) {
      pointed = null;
    }
  };

  // Beside its card, over what it leads to, or else under or over it: never over the path it is reached by. In the top
  // layer, as `Tooltip` is, for the board not to cut it.
  const beside = (card: HTMLElement) => (popover: HTMLElement) => {
    popover.showPopover();
    return autoUpdate(card, popover, async () => {
      const { x, y } = await computePosition(card, popover, {
        placement: "right-start",
        strategy: "fixed",
        middleware: [
          offset(14),
          flip({ crossAxis: false, fallbackPlacements: ["bottom-start", "top-start"], padding: 8 }),
          shift({ padding: 8 }),
        ],
      });
      popover.style.left = `${x}px`;
      popover.style.top = `${y}px`;
    });
  };
</script>

<div
  class={["tree", { compact, pointing: path !== null || found.length > 0 }]}
  style:width="{layout.width}px"
  style:height="{layout.height + HEADS}px"
>
  {#each layout.columns as { tier, x } (tier)}
    <div class="band" style:left="{x - size.across / 2}px" style:width="{size.width + size.across}px"></div>
    <div class="head" style:left="{x}px" style:width="{size.width}px">
      {costText(research.technologies.filter((technology) => technology.tier === tier))}
    </div>
  {/each}
  <svg width={layout.width} height={layout.height} style:top="{HEADS}px" aria-hidden="true">
    {#each links as { from, to, path, lit } (`${from} ${to}`)}
      <path d={path} class={{ known: research.own.known.includes(from), lit }} />
    {/each}
  </svg>
  {#each cards as { id: technologyId, x, y, technology, status } (technologyId)}
    {@const gains = gainsOf(templates, technology)}
    {@const place = research.own.queue.indexOf(technologyId)}
    {@const done = research.own.progress[technologyId] ?? 0}
    {@const underway = isUnderway(status, done)}
    <!-- the card's own controls are what is acted on: this only knows whether the pointer is over any of them -->
    <div
      role="presentation"
      class={[
        "card",
        status,
        { lit: path?.has(technologyId) || found.includes(technologyId), at: technologyId === at },
      ]}
      style:left="{x}px"
      style:top="{y + HEADS}px"
      style:width="{size.width}px"
      style:height="{size.height}px"
      data-technology={technologyId}
      onpointerenter={point(technologyId)}
      onpointerleave={leave(technologyId)}
      onfocusin={(event) =>
        event.target instanceof HTMLElement && event.target.matches(":focus-visible") && point(technologyId)(event)}
      onfocusout={leave(technologyId)}
    >
      <button
        type="button"
        class={["pick", { ivory: status !== "known" && status !== "closed" }]}
        aria-describedby={pointed?.id === technologyId ? `${id}-details` : undefined}
        aria-disabled={status === "known" || status === "current" || unavailable !== null}
        onclick={({ shiftKey }) => {
          if (status !== "known" && status !== "current" && unavailable === null) {
            onPick(technologyId, shiftKey);
          }
        }}
      >
        {#if gains.length > 0}<GainArt gain={gains[0]} {tint} size={compact ? 38 : 52} />{/if}
        <span class={["text", { underway }]}>
          <b>{technology.name}</b>
          <small>{gains.map(({ short }) => short).join(", ")}</small>
          <span class="sr-only">{statusText(technologyId, status)}</span>
          {#if underway}
            <span class="progress">
              <ProgressBar value={done} max={technology.cost} change={status === "current" ? research.own.points : 0} />
              <span>{pointsText(done, technology.cost)}<span class="sr-only"> points</span></span>
            </span>
          {/if}
        </span>
        {#if status === "known"}<Icon name="check" size="md" />{/if}
      </button>
      {#if place >= 0}
        <span class="place" aria-hidden="true">
          <i>{place + 1}</i><span>{turnsText(turnsTo(research, technologyId))}</span>
        </span>
        {#if unavailable === null}
          <button
            type="button"
            class="drop"
            aria-label="Take {technology.name} out of the queue"
            onclick={() => onDrop(technologyId)}
          >
            <Icon name="close" size="xs" />
          </button>
        {/if}
      {/if}
    </div>
  {/each}
</div>

{#if shown && pointed}
  <div {@attach beside(pointed.card)} id="{id}-details" popover="manual" role="tooltip">
    <TechnologyDetails technology={shown.technology} {research} {templates} {tint} {unavailable} />
  </div>
{/if}

<style>
  .tree {
    position: relative;
    flex: none;
  }
  .band {
    position: absolute;
    top: 0;
    bottom: -14px;
  }
  .band:nth-of-type(4n + 1) {
    background: #ffffff07;
  }
  .head {
    position: absolute;
    top: 0;
    text-align: center;
    font: 600 13px/18px var(--font-display);
    letter-spacing: 0.06em;
    color: var(--color-fg-subtle);
  }

  svg {
    position: absolute;
    left: 0;
    overflow: visible;
    pointer-events: none;
  }
  path {
    fill: none;
    stroke: #57818e;
    stroke-width: 1.5;
    transition: stroke 0.12s;
  }
  path.known {
    stroke: var(--color-signal);
  }
  .pointing path {
    stroke: #57818e66;
  }
  .pointing path.lit {
    stroke: var(--color-amber);
    stroke-width: 3;
  }

  /* what can be researched is paper, what is known is teal, the rest is still to come */
  .card {
    position: absolute;
  }
  .open,
  .current,
  .queued {
    --card: var(--color-ivory);
    --card-text: var(--color-ink);
    --card-note: #475c65;
    --card-line: #cfc4aa;
  }
  .current {
    --card: #ffe3ae;
    --card-line: var(--color-amber);
  }
  .known {
    --card: #1d5a66;
    --card-text: var(--color-ivory);
    --card-note: #cdeef2;
    --card-line: var(--color-signal);
  }
  .closed {
    --card: #193b50;
    --card-text: #dbe6e8;
    --card-note: #aac4ce;
    --card-line: #48707f;
  }
  /* off the path, each fades into the board, its words still easy to read */
  .pointing .card:not(.lit) {
    --card-line: transparent;
    &:is(.open, .current, .queued) {
      --card: #8f9793;
      --card-note: var(--card-text);
    }
    &.known {
      --card: #163f4b;
      --card-text: #bfd0d3;
      --card-note: #9dbcc2;
    }
    &.closed {
      --card: #132f40;
      --card-text: #a9bcc4;
      --card-note: #8fa9b4;
    }
    .pick > :global(:first-child) {
      opacity: 0.45;
    }
    .place,
    .progress > :global(:first-child) {
      opacity: 0.7;
    }
    .pick {
      box-shadow: none;
    }
  }
  .lit {
    --card-line: var(--color-amber);
  }
  /* the one points go to stands out of the paper around it */
  .current .pick {
    box-shadow:
      0 0 0 2px var(--card-line),
      0 0 18px #ffbf6980;
  }

  .pick {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 9px 0 5px;
    text-align: left;
    background: var(--card);
    color: var(--card-text);
    border: 1px solid var(--card-line);
    border-radius: 9px 0;
    corner-shape: bevel;
    outline: none;
    transition: background 0.12s;
  }
  .pick:not([aria-disabled="true"]) {
    cursor: pointer;
  }
  .at .pick,
  .pick:focus-visible {
    outline: 3px solid var(--color-amber);
    outline-offset: 1px;
  }
  .pick > :global(svg) {
    flex: none;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  b {
    font: 700 16px/1.1 var(--font-display);
  }
  small {
    font-size: 12.5px;
    line-height: 1.2;
    color: var(--card-note);
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .compact .pick {
    gap: 7px;
    padding-right: 6px;
  }
  /* over the picture's corner: beside the name, it would put longer ones on two lines */
  .compact .pick > :global(svg) {
    position: absolute;
    left: 29px;
    bottom: 6px;
    padding: 1px;
    border-radius: 50%;
    background: var(--card);
  }
  .compact b {
    font-size: 14.5px;
  }
  .compact small {
    font-size: 11.5px;
    line-height: 1.15;
  }

  /* one line of what it brings leaves room for how far it is */
  .underway small {
    -webkit-line-clamp: 1;
    line-clamp: 1;
  }
  .progress {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 7px;
    margin-top: 2px;
    font: 700 14px/1 var(--font-display);
    font-variant-numeric: tabular-nums;
  }
  .compact .progress {
    gap: 6px;
    font-size: 13px;
  }

  /* its place in the queue, and in how long it is known: over the card's edge */
  .place {
    position: absolute;
    left: -15px;
    top: -13px;
    display: flex;
    font: 700 13px/1 var(--font-display);
    white-space: nowrap;
    pointer-events: none;
  }
  .place i {
    z-index: 1;
    width: 24px;
    height: 25px;
    display: grid;
    place-items: center;
    font-size: 15px;
    font-style: normal;
    background: var(--color-amber);
    color: var(--color-ink);
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
  }
  /* clear of the card's name, in the smaller cards too */
  .place span {
    align-self: start;
    margin: 2px 0 0 -12px;
    padding: 1px 8px 1px 16px;
    background: var(--color-navy);
    color: var(--color-ivory);
    border: 1px solid var(--color-amber);
    border-radius: 0 0 6px;
    corner-shape: bevel;
  }
  .drop {
    position: absolute;
    top: -9px;
    right: -9px;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    cursor: pointer;
    background: var(--color-navy);
    color: var(--color-ivory);
    border: 1px solid var(--color-amber);
    border-radius: 6px 0;
    corner-shape: bevel;
    opacity: 0;
  }
  .card:hover .drop,
  .card:focus-within .drop {
    opacity: 1;
  }
  .drop:hover {
    background: var(--color-danger-fill);
  }
  .drop:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }

  [popover] {
    position: fixed;
    top: 0;
    left: 0;
    width: 300px;
    margin: 0;
    padding: 0;
    overflow: visible;
    background: none;
    pointer-events: none;
    filter: drop-shadow(0 8px 14px #071723aa);
  }
  @media (prefers-reduced-motion: reduce) {
    path,
    .card {
      transition: none;
    }
  }
</style>
