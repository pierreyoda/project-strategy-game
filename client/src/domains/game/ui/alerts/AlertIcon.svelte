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
    width: 44px;
    height: 51px;
    color: var(--tone);
    filter: drop-shadow(0 3px 6px rgb(0 0 0 / 0.45));
  }
  /* an outline for what can wait, filled for what cannot */
  .warning {
    --tone: var(--color-warning);
    --fill: color-mix(in oklab, var(--color-warning) 16%, var(--color-surface));
  }
  .notice {
    --tone: var(--color-accent);
    --fill: color-mix(in oklab, var(--color-accent) 14%, var(--color-surface));
  }
  .critical {
    --tone: color-mix(in oklab, var(--color-danger), white 30%);
    --fill: var(--color-danger-fill);
    color: white;
  }

  .hexagon {
    @apply absolute inset-0 size-full overflow-visible;
  }
  .halo {
    fill: none;
    stroke: var(--color-ground);
    stroke-opacity: 0.6;
    stroke-width: 5;
  }
  .edge {
    fill: var(--fill);
    stroke: var(--tone);
    stroke-width: 1.75;
  }
  .alert:hover .edge {
    stroke: white;
    stroke-width: 2.25;
  }
  .alert:focus-visible .edge {
    stroke: var(--color-accent);
    stroke-width: 3;
  }

  .places {
    @apply absolute rounded-tl-cut-sm rounded-br-cut-sm border bg-surface px-1 text-center font-display text-xs font-bold text-fg tabular-nums chamfer;
    right: -3px;
    bottom: 3px;
    min-width: 17px;
    border-color: var(--tone);
    line-height: 15px;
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
