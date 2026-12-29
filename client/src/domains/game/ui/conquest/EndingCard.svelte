<script lang="ts">
  import { onMount } from "svelte";

  import Button from "../../../../shared/ui/Button.svelte";
  import { formatQuantity } from "../../resources";
  import type { Ending } from "../../state/ending";

  type EndingCardProps = {
    ending: Ending;
    /** Put it away, for the player to look at the map. */
    onMap: () => void;
    onNewGame: () => void;
  };
  const { ending, onMap, onNewGame }: EndingCardProps = $props();

  const id = $props.id();
  let card: HTMLElement;
  // what is under it is out of reach: the keyboard starts from here
  onMount(() => card.focus());

  const list = new Intl.ListFormat("en-US");
  const figures = $derived(
    ending.won
      ? [
          ["Turn", String(ending.turn)],
          ["Settlements", String(ending.settlements)],
          ["People", formatQuantity(ending.people)],
        ]
      : [["Turn", String(ending.turn)], ...(ending.winner === null ? [] : [["Won by", ending.winner]])],
  );
</script>

<!-- How the game ended, over the map it ended on. -->
<div class="grid size-full place-items-center overflow-auto bg-ground/60 p-4">
  <div
    bind:this={card}
    tabindex="-1"
    role="dialog"
    aria-labelledby="{id}-title"
    class="w-80 max-w-full rounded-tl-cut-lg rounded-br-cut-lg border border-line bg-surface/95 px-6 py-5 text-center shadow-overlay outline-none chamfer"
  >
    <h2
      id="{id}-title"
      class={[
        "m-0 font-display text-4xl leading-10 font-bold tracking-widest uppercase",
        ending.won ? "text-success" : "text-danger",
      ]}
    >
      {ending.won ? "Victory" : "Defeat"}
    </h2>
    <p class="mt-1 mb-4 text-sm text-fg-muted">
      {#if ending.won}
        {list.format(ending.fallen)}
        {ending.fallen.length === 1 ? "has" : "have"} fallen.
      {:else}
        {ending.seat} was your last settlement.
      {/if}
    </p>
    <dl class="m-0 grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 border-t border-line pt-3 text-left text-sm">
      {#each figures as [name, figure] (name)}
        <dt class="text-fg-muted">{name}</dt>
        <dd class="m-0 text-right font-display text-base leading-5 font-semibold tabular-nums">{figure}</dd>
      {/each}
    </dl>
    <div class="mt-5 flex flex-wrap justify-center gap-3">
      <Button onclick={onMap}>See the map</Button>
      <Button variant="primary" onclick={onNewGame}>New game</Button>
    </div>
  </div>
</div>
