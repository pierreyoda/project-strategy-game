<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { buildingDrawing } from "../../../map/entities";
  import type { GridMeta } from "../../session/protocol";
  import { balanceOf } from "../../state/grid";
  import { formatChange, formatQuantity } from "../../resources";

  const { grid, tint, titleId, onClose }: { grid: GridMeta; tint: number; titleId: string; onClose: () => void } =
    $props();
  const balance = $derived(balanceOf(grid));
  const load = $derived(
    grid.demand === 0 ? 0 : grid.supply === 0 ? 100 : Math.min(100, (100 * grid.demand) / grid.supply),
  );
</script>

<header class="hero" class:low={balance < 0}>
  <div class="land"></div>
  <div class="art">
    <EntityPortrait sprite={buildingDrawing("solar_plant_2", 2)!.sprite} {tint} width={148} height={171} />
  </div>
  <div class="meter">
    <svg width="100%" height="100%" viewBox="0 0 100 100" aria-hidden="true">
      <circle cx="50" cy="50" r="44" stroke="#34586c" fill="#102d40" stroke-width="7" />
      <circle
        cx="50"
        cy="50"
        r="44"
        stroke-linecap="round"
        stroke="currentColor"
        fill="none"
        stroke-width="7"
        pathLength="100"
        stroke-dasharray="{load} 100"
        transform="rotate(-90 50 50)"
      />
    </svg>
    <strong class:large={Math.abs(balance) >= 100} class:huge={Math.abs(balance) >= 1000}>
      <Icon glyph name="electricity" size="lg" />{formatChange(balance)}
    </strong>
    <small>{balance < 0 ? "Deficit" : balance === 0 ? "Balanced" : "Spare"}</small>
  </div>
  <div class="flow">
    <h2 id={titleId}>Electricity</h2>
    <b class:large={grid.demand >= 1000 || grid.supply >= 1000}>
      {formatQuantity(grid.demand)} / {formatQuantity(grid.supply)}
    </b><small>Demand / supply</small>
  </div>
  <Button
    variant="close"
    size="sm"
    icon="close"
    class="absolute top-2.5 right-2.5"
    aria-label="Close"
    onclick={onClose}
  />
</header>

<style>
  .hero {
    display: flex;
    align-items: center;
    gap: 14px;
    position: relative;
    overflow: hidden;
    padding: 10px 14px;
    background: linear-gradient(112deg, #102d40 32%, #438195 80%, #93c4b8);
    border-bottom: 3px solid var(--color-amber);
    color: var(--color-signal);
  }
  .land {
    position: absolute;
    inset: 0;
    background: radial-gradient(circle at 79% 59%, #ffe4a8 0 37px, transparent 38px);
  }
  .land:after {
    content: "";
    position: absolute;
    inset: 0;
    background: #23485dcc;
    clip-path: polygon(0 100%, 49% 84%, 66% 56%, 75% 72%, 92% 39%, 100% 57%, 100% 100%);
  }
  .art {
    position: absolute;
    right: 12px;
    bottom: -36px;
  }
  .meter,
  .flow {
    position: relative;
    display: grid;
    justify-items: center;
  }
  strong {
    display: flex;
    align-items: center;
    font: 700 34px/1 var(--font-display);
  }
  small,
  b {
    font: 700 13px var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  b {
    font-size: 20px;
    color: var(--color-ivory);
  }
  .low .meter {
    color: #ff9978;
  }
  .meter {
    width: 80px;
    height: 80px;
    flex: none;
    align-content: center;
  }
  .meter svg {
    position: absolute;
    inset: 0;
  }
  .meter :is(strong, small) {
    position: relative;
  }
  .meter strong {
    font-size: 27px;
  }
  .meter small {
    font-size: 10px;
  }
  .flow {
    margin-top: 30px;
    justify-items: start;
  }
  .flow b {
    font-size: 22px;
    line-height: 1;
  }
  .flow small {
    font-size: 11px;
  }

  h2 {
    position: absolute;
    bottom: 100%;
    margin-bottom: 5px;
    font: 700 23px/1.2 var(--font-display);
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--color-ivory);
  }
  .flow {
    white-space: nowrap;
  }
  .meter strong.large,
  .flow b.large {
    font-size: 18px;
  }
  .meter strong.huge {
    font-size: 14px;
  }
  .huge :global(svg) {
    display: none;
  }
  @container electricity (width < 370px) {
    .art {
      opacity: 0.42;
      right: -20px;
    }
  }
  @media (prefers-reduced-motion: no-preference) {
    circle {
      transition:
        stroke-dasharray 0.35s ease,
        stroke 0.2s ease;
    }
  }
</style>
