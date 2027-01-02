<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../shared/ui/icons";
  import type { EventView } from "../state/events";
  import { iconOf } from "./alerts/alertText";
  import { answerText } from "./events/eventText";
  let {
    events,
    waiting = [],
    researchIdle = false,
    turn,
    running,
    over,
    phase,
    progress,
    error,
    hintIcon,
    hint,
    debug = $bindable(false),
    onMenu,
    onNewGame,
    onEndTurn,
    onEvents,
    onResearch,
    onInterrupt,
    onResult,
    starting = false,
    ready = true,
  }: {
    /** The lines of the turn log. */
    events: readonly { text: string; icon: IconName }[];
    /** The events that wait for an answer: the turn ends once there is none. */
    waiting?: readonly Pick<EventView, "icon" | "title" | "about">[];
    /** Whether nothing is being researched while something could be: the turn ends once something is. */
    researchIdle?: boolean;
    turn: number;
    running: boolean;
    over: boolean;
    phase: string;
    progress: number;
    error?: string | null;
    hintIcon?: IconName;
    hint: Snippet;
    debug?: boolean;
    onMenu?: () => void;
    onNewGame: () => void;
    onEndTurn: () => void;
    /** Bring the events that wait back. */
    onEvents?: () => void;
    /** Open the research screen. */
    onResearch?: () => void;
    onInterrupt: () => void;
    onResult: () => void;
    starting?: boolean;
    ready?: boolean;
  } = $props();
  let expanded = $state(true);
  /** What the button says in the place of "End turn" while events keep the turn from ending. */
  const answer = $derived(!over && !running && waiting.length > 0 ? answerText(waiting) : null);
  /** Likewise for research to pick, once no event waits: one thing at a time. */
  const pick = $derived(!over && !running && !answer && researchIdle);
</script>

<div class="hud">
  <div class="board" class:folded={!expanded || !events.length}>
    {#if events.length}<section class="journal">
        <button
          class="toggle"
          title={expanded ? "Collapse turn log" : "Expand turn log"}
          aria-expanded={expanded}
          onclick={() => (expanded = !expanded)}
        >
          <Icon name="territory" size="sm" /> <span class="label">Turn log</span> <b>{events.length}</b><span
            class="arrow"
          >
            <Icon name="chevron-down" size="xs" />
          </span>
        </button>
        {#if expanded}
          <ul
            aria-label="Turn log"
            {@attach (node) => {
              if (events.length) node.scrollTop = node.scrollHeight;
            }}
          >
            {#each events as event, i (i)}
              <li data-icon={event.icon}><Icon name={event.icon} size="sm" /><span>{event.text}</span></li>
            {/each}
          </ul>
        {/if}
      </section>{/if}
    {#if error || running || hintIcon}
      <div class="hint" class:error={!!error} role="status">
        <Icon name={error ? "warning" : running ? "turn" : (hintIcon ?? "locate")} />
        <div>
          {#if error}{error}{:else if running}<strong>{phase} · {progress}%</strong>
            <progress max="100" value={progress} aria-label="Turn progress"></progress>
          {:else}{@render hint()}{/if}
        </div>
      </div>
    {/if}
    <nav aria-label="Session">
      {#if onMenu}<button onclick={onMenu}><Icon name="map" size="sm" />Main menu</button>{/if}
      <button disabled={running || starting} onclick={onNewGame}><Icon name="plus" size="sm" />New game</button>
      {#if import.meta.env.DEV}<button
          aria-label="Debug"
          title="Debug"
          aria-pressed={debug}
          onclick={() => (debug = !debug)}
        >
          <Icon name="settings" size="sm" />
        </button>{/if}
    </nav>
    <button
      class="end"
      class:running={!over && running}
      disabled={!ready && !over && !running}
      onclick={over ? onResult : running ? onInterrupt : answer ? onEvents : pick ? onResearch : onEndTurn}
    >
      <div class="seal">
        <Icon
          name={over ? "territory" : running ? "close" : answer ? iconOf(waiting[0].icon) : pick ? "research" : "turn"}
        />
      </div>
      {#if answer}
        <div class="answer"><small title={answer.name}>{answer.name}</small>{answer.action}</div>
      {:else}
        <div>
          <small>Turn {turn}</small>{over ? "Result" : running ? "Interrupt" : pick ? "Pick research" : "End turn"}
        </div>
      {/if}
      <Icon name="chevron-right" size="sm" />
    </button>
  </div>
</div>

<style>
  .journal,
  .hint,
  nav,
  li,
  button,
  .seal {
    display: flex;
    align-items: center;
  }
  button {
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .board {
    background: linear-gradient(115deg, #203f53, #10293b);
    color: #fff3d8;
    box-shadow: 0 3px 12px #051b2c59;
    border: 1px solid #0b2536;
    border-radius: 12px 0;
    corner-shape: bevel;
  }
  nav button:hover,
  nav button[aria-pressed="true"] {
    background: #ffffff18;
  }
  .hud {
    width: 100%;
    min-width: 0;
    container-type: inline-size;
    pointer-events: none;
  }
  .board {
    pointer-events: auto;
    position: relative;
    display: grid;
    grid-template-columns: minmax(257px, 34%) minmax(0, 1fr) auto;
    grid-template-areas: "log hint end" "log nav end";
    padding: 5px;
    gap: 2px 7px;
    font: 600 14px/1.2 var(--font-display);
    border-top: 2px solid #edbb72;
  }
  @container (width >= 675px) {
    .board:not(.folded):not(:has(.hint)) nav {
      grid-row: 1 / -1;
    }
  }
  .journal {
    grid-area: log;
    align-self: stretch;
    align-items: stretch;
    border-radius: 8px 0;
    corner-shape: bevel;
    overflow: hidden;
    background: linear-gradient(115deg, #fff9e9, #efe1c0);
  }
  .toggle {
    background: #294b5e;
    flex-direction: column;
    justify-content: center;
    gap: 3px;
    letter-spacing: 1.2px;
    text-transform: uppercase;
    font-weight: 700;
    color: #ffce85;
    padding: 3px 8px;
  }
  .toggle b {
    background: #ffcf80;
    color: #142f40;
    padding: 0 6px;
    border-radius: 4px 0;
    font-size: 12px;
  }
  .arrow {
    display: flex;
  }
  [aria-expanded="false"] .arrow {
    transform: rotate(180deg);
  }
  ul {
    padding: 3px 8px;
    align-self: center;
    flex: 1;
  }
  li {
    gap: 7px;
    font: 500 12.5px/1.4 var(--font-sans);
    color: #183649;
  }
  li :global(svg) {
    color: #0e6b64;
    flex: none;
  }
  .hint {
    grid-area: hint;
    align-self: stretch;
    gap: 9px;
    padding: 4px 8px;
    background: #0b223590;
    color: #fff4dc;
    font: 600 13px/1.25 var(--font-sans);
    border-radius: 7px 0;
    corner-shape: bevel;
  }
  .hint :global(svg) {
    flex: none;
    color: #8ee0ce;
  }
  .hint > div {
    min-width: 0;
    flex: 1;
  }
  .hint.error {
    background: #ffe0cc;
    color: #892f21;
  }
  .error :global(svg) {
    color: inherit;
  }
  progress {
    display: block;
    width: 100%;
    height: 7px;
    accent-color: #ffce78;
    margin-top: 3px;
  }
  nav {
    grid-area: nav;
    gap: 3px;
  }
  nav button {
    gap: 6px;
    padding: 4px 8px;
    white-space: nowrap;
    border-radius: 5px 0;
  }
  nav button :global(svg) {
    color: #ffd289;
  }
  .end {
    grid-area: end;
    gap: 8px;
    text-align: left;
    justify-content: center;
    align-self: stretch;
    background: linear-gradient(#ffe4a0, #f6b55c);
    border: 1px solid #fff0be;
    box-shadow: inset 0 -3px #c57935;
    color: #142f40;
    border-radius: 10px 0;
    corner-shape: bevel;
    padding: 5px 10px;
    font: 700 19px/1 var(--font-display);
    text-transform: uppercase;
    white-space: nowrap;
  }
  .end:hover {
    filter: brightness(1.09);
  }
  .end:active {
    translate: 0 1px;
  }
  .end.running {
    background: #ffb49a;
    border-color: #ffd4bd;
    box-shadow: inset 0 -3px #b85b42;
  }
  small {
    display: block;
    font: 700 12px/1.3 var(--font-display);
    letter-spacing: 1.6px;
  }
  .answer {
    min-width: 0;
    max-width: 13rem;
  }
  .answer small {
    overflow: hidden;
    text-overflow: ellipsis;
    letter-spacing: 0.4px;
    text-transform: none;
  }
  .seal {
    flex: none;
    justify-content: center;
    background: #163748;
    color: #ffd483;
    width: 34px;
    height: 38px;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
  }
  .toggle:hover {
    background: #386476;
  }
  .label {
    position: absolute;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
    overflow: hidden;
  }
  li + li {
    border-top: 1px solid #16364b18;
  }
  li :global(svg) {
    width: 14px;
    height: 14px;
  }
  .board.folded {
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    grid-template-areas: "log hint nav end";
    gap: 5px;
  }
  .folded .toggle {
    grid-area: log;
    flex-direction: row;
    gap: 6px;
    font-size: 12px;
    border-radius: 6px 0;
    corner-shape: bevel;
    align-self: stretch;
  }
  .folded .label {
    position: static;
    clip-path: none;
    width: auto;
    height: auto;
  }
  .folded .end {
    font-size: 17px;
  }
  .folded .seal {
    width: 24px;
    height: 28px;
  }
  .folded .hint {
    font-size: 12.5px;
  }
  @container (width<780px) {
    .board.folded {
      grid-template-columns: auto 1fr auto;
      grid-template-areas: "log hint end" "log nav end";
    }
  }
  @container (width<675px) {
    .board,
    .board.folded {
      grid-template-columns: minmax(0, 1fr) auto;
      grid-template-areas: "log end" "hint nav";
    }
    .end {
      font-size: 16px;
      gap: 5px;
    }
    nav button {
      padding-inline: 5px;
    }
  }
  @container (width<505px) {
    .board,
    .board.folded {
      grid-template-columns: 1fr;
      grid-template-areas: "log" "hint" "nav" "end";
    }
  }
  .folded .toggle {
    flex: 1;
    justify-content: center;
  }
  .folded .journal {
    background: none;
    border: none;
  }

  progress {
    appearance: none;
    border: 0;
    border-radius: 4px;
    overflow: hidden;
  }
  progress::-webkit-progress-bar {
    background: #436075;
  }
  progress::-webkit-progress-value {
    background: linear-gradient(90deg, #78daca, #ffd182);
  }

  li[data-icon="settlement"] :global(svg) {
    color: #906021;
  }
  li:is([data-icon="division"], [data-icon="attack"], [data-icon="raid"], [data-icon="warning"]) :global(svg) {
    color: #a4412d;
  }
  ul {
    max-height: calc(3 * 1.4 * 12.5px + 9px);
    overflow: auto;
    scrollbar-width: thin;
    min-width: 0;
    overscroll-behavior: contain;
  }
  li,
  .hint {
    overflow-wrap: anywhere;
  }
</style>
