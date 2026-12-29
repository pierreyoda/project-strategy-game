<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import type { GameConceptId } from "../../concepts";
  import { type ConceptChain, conceptOwner } from "../concepts/chain.svelte";

  type GameToolbarFigureProps = {
    /** What it is of: the card it opens, and its icon, which shares the concept's name. */
    of: GameConceptId & IconName;
    name: string;
    /** The icon's colour, that of the text by default. */
    color?: string;
    /** The chain the figure opens its concept's card in. Without one, the figure only shows. */
    concepts?: ConceptChain;
    /** What a click on the figure opens, for one that has more to show than its card. */
    onclick?: () => void;
    children: Snippet;
  };
  const { of, name, color, concepts, onclick, children }: GameToolbarFigureProps = $props();

  // lit while its card is the chain's first, the pointer being in the card rather than on the figure
  const active = $derived(concepts?.levels[0]?.concept.id === of);
</script>

<!-- A button for keyboard focus to reach it: focusing a figure opens its card at once. -->
<button
  type="button"
  class:active
  class:opens={onclick !== undefined}
  {onclick}
  {@attach concepts && conceptOwner(concepts, of)}
>
  <Icon name={of} size="xl" label={name} style={color && `color: ${color}`} />
  <span class="flex flex-col items-start gap-[3px]">{@render children()}</span>
</button>

<style lang="postcss">
  @reference "../../../../index.css";

  @media (width < 1100px) {
    button :global(svg) {
      width: 19px;
    }
  }
  button {
    @apply flex h-full w-full cursor-default items-center justify-center gap-[7px] px-2 font-display text-[21px] leading-none font-bold whitespace-nowrap tabular-nums;
    /* ten of them have to fit in a small window */
    @apply transition-colors duration-150 outline-none max-xl:gap-1 max-xl:px-1.5 max-lg:text-lg;
    &.opens {
      @apply cursor-pointer;
    }
    &:hover,
    &:focus-visible,
    &.active {
      @apply bg-surface-raised shadow-[inset_0_-2px_0_var(--color-accent)];
    }
  }
</style>
