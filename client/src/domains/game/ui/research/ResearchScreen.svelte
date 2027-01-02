<script lang="ts">
  import { onMount, tick } from "svelte";

  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { formatQuantity } from "../../resources";
  import {
    type ResearchView,
    queueOf,
    researchedLater,
    researchedNow,
    researchedWithout,
    statusOf,
    turnsTo,
  } from "../../state/research";
  import CurrentResearch from "./CurrentResearch.svelte";
  import { findTechnologies } from "./technologySearch";
  import TechnologySearch from "./TechnologySearch.svelte";
  import TechnologyTree from "./TechnologyTree.svelte";
  import { type Templates, gainsOf, turnsText } from "./technologyText";

  type ResearchScreenProps = {
    research: ResearchView;
    templates: Templates;
    turn: number;
    /** The points the nation's people make of those of a turn, the others being its buildings'. */
    fromPeople: number;
    /** The viewer's colour, for what is drawn of its buildings and divisions. */
    tint?: number;
    /** The technology to open on, `null` for what is being researched. */
    sought?: string | null;
    /** Why nothing can be picked for now; `null` lets it be. */
    unavailable?: string | null;
    /** Research these, one after the other, and nothing else. */
    onResearch: (queue: string[]) => void;
    onClose: () => void;
  };
  const {
    research,
    templates,
    turn,
    fromPeople,
    tint = 0x488ba9,
    sought = null,
    unavailable = null,
    onResearch,
    onClose,
  }: ResearchScreenProps = $props();

  /** How much each project of the queue takes in the header, and all the rest. */
  const [HEADER_REST, QUEUED_WIDTH] = [900, 175];
  /** How much more the search takes there than its button. */
  const SEARCH_WIDTH = 275;

  const id = $props.id();
  let screen: HTMLElement;
  let board: HTMLElement;
  let width = $state(0);
  /** What the board leaves the tree, its padding aside. */
  let room = $state.raw<DOMRectReadOnly>();

  /** What is searched in the tree, `null` while nothing is, and how many of those it finds were gone past. */
  let query = $state<string | null>(null);
  let steps = $state(0);
  const found = $derived(findTechnologies(templates, research.technologies, query ?? ""));
  const at = $derived(found.length > 0 ? ((steps % found.length) + found.length) % found.length : 0);

  const queue = $derived(queueOf(research));
  const waiting = $derived(queue.slice(1));
  const free = $derived(width - HEADER_REST - (query === null ? 0 : SEARCH_WIDTH));
  const named = $derived(waiting.slice(0, Math.min(2, Math.max(0, Math.floor(free / QUEUED_WIDTH)))));
  const art = $derived(queue.length > 0 ? gainsOf(templates, queue[0]).find(({ sprite }) => sprite) : undefined);
  const fromBuildings = $derived(Math.max(0, Math.round((research.own.points - fromPeople) * 100) / 100));

  /** How far to scroll to have what starts there in the middle: not at all if the whole of it shows already. */
  const awayFrom = (start: number, size: number, room: number): number =>
    start >= 0 && start + size <= room ? 0 : start + (size - room) / 2;

  /** Bring a technology into view: a small window shows part of the tree. */
  const show = (technology: string | undefined) => {
    const card = technology === undefined ? null : board.querySelector(`[data-technology="${CSS.escape(technology)}"]`);
    if (card) {
      const [seen, view] = [card.getBoundingClientRect(), board.getBoundingClientRect()];
      board.scrollBy(
        awayFrom(seen.left - view.left, seen.width, view.width),
        awayFrom(seen.top - view.top, seen.height, view.height),
      );
    }
  };

  /** What was asked for, what is researched or what could be. */
  const showWork = () => {
    const open = research.technologies.find((technology) => statusOf(research, technology) === "open");
    show(sought ?? queue[0]?.id ?? open?.id);
  };

  const search = (text: string) => {
    query = text;
    steps = 0;
    show(found[at]);
  };
  const step = (way: 1 | -1) => {
    steps += way;
    show(found[at]);
  };
  const closeSearch = () => {
    query = null;
    // its field had the focus, and is gone
    screen.focus();
  };

  const onKeydown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && query !== null) {
      closeSearch();
    } else if (
      event.key.toLowerCase() === "f" &&
      (event.metaKey || event.ctrlKey) &&
      !event.altKey &&
      !event.shiftKey
    ) {
      event.preventDefault();
      if (query === null) {
        search("");
      } else {
        screen.querySelector<HTMLInputElement>("[role=search] input")?.select();
      }
    }
  };

  /** Have the wheel go along a tree that is only too wide, as a mouse has no other way to. */
  const scrollAlong = (event: WheelEvent) => {
    const isSideways = event.deltaX !== 0 || event.shiftKey || event.ctrlKey;
    if (!isSideways && board.scrollHeight <= board.clientHeight && board.scrollWidth > board.clientWidth) {
      event.preventDefault();
      board.scrollBy(event.deltaY, 0);
    }
  };

  // what opened it has the focus again once it closes
  onMount(() => {
    const opener = document.activeElement;
    screen.focus();
    // once its width is known, and the cards the size it has room for
    void tick().then(showWork);
    return () => opener instanceof HTMLElement && opener.focus();
  });
</script>

<!-- `data-takes-escape`: the game leaves the key to the search while there is one, and closes the screen after that -->
<div
  class="screen"
  data-takes-escape={query === null ? undefined : ""}
  bind:this={screen}
  bind:clientWidth={width}
  role="dialog"
  aria-labelledby="{id}-title"
  tabindex="-1"
  onkeydown={onKeydown}
>
  <div class={["header", { searching: query !== null }]}>
    <div class="sky"></div>
    {#if art?.sprite}
      <div class="art"><EntityPortrait sprite={art.sprite} {tint} width={132} height={152} /></div>
    {/if}
    <div class="title">
      <small>Turn {turn}</small>
      <h2 id="{id}-title">Research</h2>
    </div>
    <CurrentResearch {research} {templates} {tint} />
    {#if waiting.length > 0}
      <ol aria-label="Next in the queue">
        {#each named as { id, name } (id)}
          <li>
            <button
              type="button"
              disabled={unavailable !== null}
              onclick={() => onResearch(researchedWithout(research, id))}
            >
              <b>{name}</b><small>{turnsText(turnsTo(research, id))}</small><Icon
                name="close"
                size="xs"
                label="Take out of the queue"
              />
            </button>
          </li>
        {/each}
        {#if waiting.length > named.length}
          <li class="more">+{waiting.length - named.length}{named.length === 0 ? " queued" : ""}</li>
        {/if}
      </ol>
    {/if}
    <div class="points">
      <b><Icon name="research" size="lg" />{formatQuantity(research.own.points)}</b>
      <span>
        <strong>points a turn</strong>
        <small>{formatQuantity(fromPeople)} from people, {formatQuantity(fromBuildings)} from buildings</small>
      </span>
    </div>
    <div class="tools">
      <TechnologySearch {query} found={found.length} {at} onQuery={search} onStep={step} onClose={closeSearch} />
      <Button variant="close" icon="close" aria-label="Close" onclick={onClose} />
    </div>
  </div>
  <div class="board" bind:this={board} bind:contentRect={room} onwheel={scrollAlong}>
    <TechnologyTree
      {research}
      {templates}
      {tint}
      {sought}
      {unavailable}
      {room}
      {found}
      at={found[at] ?? null}
      onPick={(technology, later) =>
        onResearch(later ? researchedLater(research, technology) : researchedNow(research, technology))}
      onDrop={(technology) => onResearch(researchedWithout(research, technology))}
    />
  </div>
</div>

<style>
  .screen {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    outline: none;
    background: linear-gradient(160deg, #15374b, #0d2232 60%);
    container: research / inline-size;
  }
  .header {
    flex: none;
    height: 92px;
    position: relative;
    overflow: hidden;
    display: flex;
    align-items: center;
    gap: 26px;
    padding: 0 18px 0 24px;
    background: linear-gradient(112deg, #102d40 45%, #458295 82%, #8bc2bc);
    border-bottom: 3px solid var(--color-amber);
    color: var(--color-ivory);
  }
  .header > :global(*) {
    position: relative;
  }
  .header > .sky {
    position: absolute;
    inset: 0 0 0 76%;
    background: radial-gradient(circle at 48% 80%, #ffdfa3 0 46px, transparent 47px);
  }
  .sky::after {
    content: "";
    position: absolute;
    inset: 0;
    background: #18374a99;
    clip-path: polygon(0 100%, 24% 58%, 33% 76%, 54% 32%, 74% 77%, 90% 44%, 100% 80%, 100% 100%);
  }
  .header > .art {
    position: absolute;
    left: 87%;
    bottom: -34px;
  }
  .title small,
  h2 {
    display: block;
    font: 700 13px/1.1 var(--font-display);
    letter-spacing: 0.07em;
    color: var(--color-signal);
    text-transform: uppercase;
  }
  h2 {
    font-size: 30px;
    color: inherit;
  }

  ol {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  ol button {
    display: grid;
    grid-template-columns: auto auto;
    column-gap: 6px;
    align-items: center;
    padding: 7px 10px;
    text-align: left;
    white-space: nowrap;
    background: #193b50;
    border: 1px solid #57818e;
    border-radius: 8px 0;
    corner-shape: bevel;
  }
  ol button:enabled {
    cursor: pointer;
  }
  ol button:enabled:hover {
    border-color: var(--color-amber);
  }
  ol button:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 2px;
  }
  ol b {
    font: 700 15px/1.1 var(--font-display);
  }
  ol small {
    grid-row: 2;
    font-size: 13px;
    line-height: 1.2;
    color: var(--color-fg-muted);
  }
  ol :global(svg) {
    opacity: 0.7;
  }
  .more {
    font: 700 16px/1 var(--font-display);
    white-space: nowrap;
  }

  .points {
    display: flex;
    align-items: center;
    gap: 10px;
    white-space: nowrap;
  }
  .points b {
    display: flex;
    align-items: center;
    gap: 6px;
    font: 700 34px/1 var(--font-display);
  }
  .points b :global(svg) {
    color: var(--color-signal);
  }
  .points span {
    display: grid;
  }
  strong {
    font: 700 15px/1.2 var(--font-display);
  }
  .points small {
    font-size: 13px;
    color: var(--color-fg-muted);
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-left: auto;
  }
  /* the field gives way before what is being researched does */
  .searching > .tools {
    flex-shrink: 50;
    min-width: 260px;
  }

  /* the padding is what the scrolling keeps clear around the tree, the order badges and the popover's edge included */
  .board {
    flex: 1;
    min-height: 0;
    display: grid;
    place-items: safe center;
    padding: 20px 24px 28px;
    overflow: auto;
  }

  /* the sky makes room for the figures */
  @container research (width < 1440px) {
    .header > .sky {
      left: 92%;
      background: none;
    }
    .header > .art {
      display: none;
    }
  }
  /* and the queue with what the nation makes, for a search */
  @container research (width < 1280px) {
    .searching > :is(ol, .points) {
      display: none;
    }
  }
  @container research (width < 1240px) {
    .header {
      gap: 18px;
    }
  }
</style>
