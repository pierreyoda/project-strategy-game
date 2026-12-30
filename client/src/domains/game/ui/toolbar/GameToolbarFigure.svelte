<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { Resource } from "../../resources";
  import type { GameConceptId } from "../../concepts";
  import { type ConceptChain, conceptOwner } from "../concepts/chain.svelte";

  type GameToolbarFigureProps = {
    /** What it is of: the card it opens, and its icon, which shares the concept's name. */
    of: GameConceptId & (Resource | "population");
    name: string;
    loss: boolean;
    /** The icon's colour, that of the text by default. */
    color?: string;
    /** The chain the figure opens its concept's card in. Without one, the figure only shows. */
    concepts?: ConceptChain;
    /** What a click on the figure opens, for one that has more to show than its card. */
    onclick?: () => void;
    children: Snippet;
  };
  const { of, name, loss, color, concepts, onclick, children }: GameToolbarFigureProps = $props();

  // lit while its card is the chain's first, the pointer being in the card rather than on the figure
  const active = $derived(concepts?.levels[0]?.concept.id === of);
</script>

<!-- A button for keyboard focus to reach it: focusing a figure opens its card at once. -->
<button
  type="button"
  class:active
  class:loss
  class:opens={onclick !== undefined}
  {onclick}
  {@attach concepts && conceptOwner(concepts, of)}
>
  <span class="glyph" style:color><Icon glyph name={of} class="size-full" /></span>
  <span class="sr-only">{name}</span>
  <span class="stock">{@render children()}</span>
</button>

<style>
  button {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    width: 100%;
    gap: 6px;
    padding: 0 5px;
    cursor: default;
    font: 700 18px/1 var(--font-display);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    transition: background 0.15s;
  }
  .opens {
    cursor: pointer;
  }
  button:hover,
  button:focus-visible,
  .active {
    background: #a9deff19;
    box-shadow: inset 0 -2px var(--color-accent);
    outline: none;
  }
  .loss:after {
    content: "";
    position: absolute;
    bottom: 0;
    left: 15%;
    right: 15%;
    height: 3px;
    background: #f39471;
  }
  .glyph {
    width: 34px;
    height: 34px;
    flex: none;
  }
  .stock {
    display: flex;
    align-items: baseline;
    gap: 5px;
  }
  .stock :global(> span:last-child) {
    font-weight: 600;
  }
  @media (width<1480px) {
    button {
      padding: 0 3px;
      gap: 4px;
      font-size: 17px;
    }
    .glyph {
      width: 30px;
      height: 30px;
    }
  }
  @media (width<1200px) {
    button {
      font-size: 16px;
      gap: 3px;
    }
    .glyph {
      width: 28px;
      height: 28px;
    }
    .stock {
      display: grid;
      gap: 2px;
      text-align: left;
    }
    .stock :global(> span:last-child) {
      font-size: 14px;
    }
  }
  @media (width<1000px) {
    button {
      padding: 0 2px;
    }
    .glyph {
      width: 23px;
      height: 23px;
    }
  }
  @media (700px<=width<1000px) {
    .stock {
      display: flex;
      gap: 5px;
    }
  }
</style>
