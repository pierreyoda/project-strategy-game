<script lang="ts" module>
  import Icon from "../../../../shared/ui/Icon.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import { type AlertPlaceView, type AlertView, type OpenPlaces, canPutAway, placesAhead } from "../../state/alerts";
  import AlertCard from "./AlertCard.svelte";
  import { iconOf } from "./alertText";

  const HEXAGON = "22,1 43,13.2 43,37.8 22,50 1,37.8 1,13.2";
</script>

<script lang="ts">
  type AlertIconProps = {
    alert: AlertView;
    /** What is open of what alerts lead to. */
    open: OpenPlaces;
    onFollow: (place: AlertPlaceView) => void;
    onPutAway: () => void;
  };
  const { alert, open, onFollow, onPutAway }: AlertIconProps = $props();

  const ahead = $derived(placesAhead(alert.places, open));
  let explained = $state(false);

  const follow = () => {
    // what it opens is the answer to what the card tells
    explained = false;
    if (ahead.length > 0) {
      onFollow(ahead[0]);
    }
  };

  const dismiss = (event: MouseEvent) => {
    event.preventDefault();
    if (canPutAway(alert)) {
      onPutAway();
    }
  };
</script>

<!-- An alert, as a hexagon to click: its card under the pointer, and with several places to go, their number. -->
<Tooltip placement="bottom" delay={150} bind:open={explained}>
  {#snippet content()}
    <AlertCard {alert} {ahead} {open} />
  {/snippet}
  <button
    type="button"
    class={["alert", alert.level]}
    aria-label={alert.figure ? `${alert.title}: ${alert.figure}` : alert.title}
    onclick={follow}
    oncontextmenu={dismiss}
  >
    <svg class="hexagon" viewBox="0 0 44 51" aria-hidden="true">
      <polygon class="halo" points={HEXAGON} />
      <polygon class="edge" points={HEXAGON} />
    </svg>
    <Icon name={iconOf(alert.icon)} size="lg" class="relative" />
    {#if alert.places.length > 1}
      <span class="places" aria-hidden="true">{alert.places.length}</span>
    {/if}
  </button>
</Tooltip>

<style lang="postcss">
  @reference "../../../../index.css";

  .alert {
    @apply relative grid cursor-pointer place-items-center border-0 bg-transparent p-0 outline-none;
    width: var(--alert-width, 34px);
    height: var(--alert-height, 40px);
    color: var(--ink);
    filter: drop-shadow(0 2px 2px #09283a66);
  }
  .alert > :global(svg.relative) {
    width: var(--alert-icon, 18px);
    height: var(--alert-icon, 18px);
    stroke-width: 2.35;
  }
  .hexagon {
    @apply absolute inset-0 size-full overflow-visible;
  }
  .warning {
    --ink: #543510;
    --tone: #edaa43;
    --fill: #ffe0a0;
  }
  .critical {
    --ink: #fff5da;
    --tone: #ffb497;
    --fill: #a5372d;
  }
  .notice {
    --ink: #10585f;
    --tone: #68c4bb;
    --fill: #daf4e5;
  }
  .halo {
    stroke: #102c40;
    stroke-width: 5;
    fill: none;
  }
  .edge {
    fill: var(--fill);
    stroke: var(--tone);
    stroke-width: 2;
  }
  .alert:is(:hover, :focus-visible) {
    z-index: 2;
    filter: drop-shadow(0 1px 3px #102e46);
  }
  .alert:is(:hover, :focus-visible) .edge {
    stroke: #fff8dc;
    stroke-width: 3;
  }
  .alert:is(:hover, :focus-visible) .halo {
    stroke: #163448;
    stroke-width: 8;
  }
  .alert:active {
    translate: 0 1px;
  }
  .places {
    @apply absolute text-center tabular-nums;
    background: var(--stripe);
    color: #122e41;
    border: 1px solid #102c40;
    border-radius: 50%;
    font: 700 12px/14px var(--font-display);
    min-width: 16px;
    padding: 0 3px;
    bottom: -1px;
    right: -4px;
    box-shadow: 0 1px 2px #12283b55;
  }
  /* seen as it appears, then left alone */
  @media (prefers-reduced-motion: no-preference) {
    .critical {
      animation: glow 1.8s ease-in-out 3;
    }
  }
  @keyframes glow {
    50% {
      filter: drop-shadow(0 0 9px var(--color-danger));
    }
  }
</style>
