<script lang="ts">
  import { type Snippet, onMount } from "svelte";

  import Icon from "../../../../shared/ui/Icon.svelte";
  import { iconOf } from "../alerts/alertText";

  type EventCardProps = {
    /** An icon, by the name its script gives it. */
    icon: string;
    title: string;
    /** What it is about, `null` for the nation as a whole. */
    about: string | null;
    turn: number;
    children: Snippet;
    /** What there is at the foot of the card. */
    foot: Snippet;
  };
  const { icon, title, about, turn, children, foot }: EventCardProps = $props();

  const id = $props.id();
  let card: HTMLElement;
  // what is under it is out of reach: the keyboard starts from here
  onMount(() => card.focus());
</script>

<!-- An event over the map: what it is and where, under it what there is to read and to choose. -->
<div class="backdrop">
  <div bind:this={card} tabindex="-1" role="dialog" aria-labelledby="{id}-title" class="ivory card">
    <header>
      <span class="sign">
        <svg viewBox="0 0 44 50" aria-hidden="true"><polygon points="22,1 43,13 43,37 22,49 1,37 1,13" /></svg>
        <Icon name={iconOf(icon)} size="xl" />
      </span>
      <div class="min-w-0">
        <small>{about ?? "The whole nation"} · Turn {turn}</small>
        <h2 id="{id}-title">{title}</h2>
      </div>
    </header>
    <div class="body">{@render children()}</div>
    <footer>{@render foot()}</footer>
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
    width: 640px;
    max-width: 100%;
    overflow: hidden;
    border: 1px solid #142d40;
    border-radius: 16px 0;
    corner-shape: bevel;
    box-shadow: var(--shadow-overlay);
    outline: none;
  }
  header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 20px;
    border-bottom: 3px solid #ffc877;
    background: linear-gradient(120deg, #102d40, #1f4a5e);
    color: #fff4db;
  }
  .sign {
    position: relative;
    display: grid;
    flex: none;
    place-items: center;
    width: 48px;
    height: 54px;
    color: #ffca76;
  }
  .sign svg {
    position: absolute;
    inset: 0;
    fill: #193b50;
    stroke: #ffca76;
    stroke-width: 1.75;
  }
  .sign :global(.lucide) {
    position: relative;
  }
  header small {
    color: #ffcb7c;
    font: 700 13px/16px var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  h2 {
    margin: 0;
    overflow-wrap: anywhere;
    font: 700 28px/30px var(--font-display);
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 12px 16px 4px;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 8px 16px 12px;
    color: var(--color-fg-muted);
    font: 400 13px/18px var(--font-sans);
  }
</style>
