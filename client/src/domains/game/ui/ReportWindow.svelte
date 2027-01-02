<script lang="ts">
  import { type Snippet, onMount } from "svelte";

  import Icon from "../../../shared/ui/Icon.svelte";

  type ReportWindowProps = {
    title: string;
    /** Above the title, in small: where it comes from, and when. */
    about: Snippet;
    /** What is behind the scene, as a CSS background. */
    sky: string;
    /** The color of the line under it. */
    edge: string;
    /** How tall it is, in CSS pixels. */
    height: number;
    /** What it shows: an `svg` fills it. */
    scene: Snippet;
    /** What there is to know, as the `dt` and `dd` of a list. */
    lines: Snippet;
    /** Where to go from there. */
    actions: Snippet;
    /** Whether it is bad news, told in red. */
    bad?: boolean;
    onClose: () => void;
  };
  const { title, about, sky, edge, height, scene, lines, actions, bad = false, onClose }: ReportWindowProps = $props();

  const id = $props.id();
  let card: HTMLElement;
  // what is under it is out of reach: the keyboard starts from here
  onMount(() => card.focus());
</script>

<!-- Something that happened, over the map: a scene of it, what there is to know, and where to go from there. -->
<div class="backdrop">
  <div bind:this={card} tabindex="-1" role="dialog" aria-labelledby="{id}-title" class={["ivory card", { bad }]}>
    <header style:height="{height}px" style:border-color={edge} style:background={sky}>
      {@render scene()}
      <button type="button" aria-label="Close" onclick={onClose}><Icon name="close" size="sm" /></button>
    </header>
    <div class="body">
      <small>{@render about()}</small>
      <h2 id="{id}-title">{title}</h2>
      <dl>{@render lines()}</dl>
    </div>
    <footer>{@render actions()}</footer>
  </div>
</div>

<style>
  .backdrop {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    overflow: auto;
    padding: 16px;
    background: color-mix(in srgb, var(--color-ground) 55%, transparent);
  }
  .card {
    width: 460px;
    max-width: 100%;
    overflow: hidden;
    border: 1px solid #142d40;
    border-radius: 16px 0;
    corner-shape: bevel;
    box-shadow: var(--shadow-overlay);
    outline: none;
  }
  header {
    position: relative;
    border-bottom: 3px solid;
  }
  header > :global(svg) {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  header button {
    position: absolute;
    top: 8px;
    right: 10px;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    background: none;
    color: #fff4db;
    cursor: pointer;
  }
  header button:hover {
    color: var(--color-amber);
  }
  header button:focus-visible {
    outline: 2px solid var(--color-amber);
  }
  .body {
    padding: 12px 20px 4px;
  }
  small {
    color: var(--color-accent);
    font: 700 13px/16px var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  small :global(button) {
    text-transform: inherit;
  }
  h2 {
    margin: 0 0 8px;
    overflow-wrap: anywhere;
    font: 700 28px/32px var(--font-display);
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
    margin: 0;
  }
  dl > :global(dt),
  dl > :global(dd) {
    margin: 0;
    padding: 5px 0;
    border-top: 1px solid #142d401f;
  }
  dl > :global(dt) {
    font: 400 15px/20px var(--font-sans);
    text-wrap: balance;
  }
  dl > :global(dd) {
    font: 700 17px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .bad small,
  .bad dl > :global(dd) {
    color: var(--color-danger);
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 10px 20px 14px;
  }
  footer > :global(span) {
    color: var(--color-fg-muted);
    font: 400 13px/18px var(--font-sans);
  }
</style>
