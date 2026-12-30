<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import type { MapEntity } from "../../../map/entities";
  import type { PrizeView } from "../../state/conquest";
  import { refusalText } from "../attack/attackText";

  type CaptureCardProps = { prize: PrizeView; entities?: readonly MapEntity[] };
  const { prize, entities = [] }: CaptureCardProps = $props();
  const portrait = $derived(
    entities.find(
      ({ tile, sprite }) =>
        tile === prize.tile && sprite.entitySet === (prize.kind === "settlement" ? "settlements" : "buildings"),
    ),
  );
</script>

<!-- What taking a settlement or an outpost would make of it, beside the one pointed at. -->
<div class="forecast ivory" class:blocked={!prize.aftermath}>
  <div class="flag"><Icon name={prize.aftermath ? "territory" : "lock"} /></div>
  {#if portrait}
    <div class="art"><EntityPortrait sprite={portrait.sprite} tint={portrait.tint} width={56} height={65} /></div>
  {/if}
  <section class="rounded-tl-cut-lg rounded-br-cut-lg text-sm chamfer" aria-label="Capture forecast">
    <h2 class="m-0 truncate font-display text-sm font-semibold tracking-wider uppercase">{prize.name}</h2>
    {#if prize.aftermath}
      <p class="m-0">Entering it takes it</p>
      <dl class="m-0 grid grid-cols-[1fr_auto] gap-x-3 [&>dd]:text-right">
        {#if prize.kind === "settlement"}
          {@const { leaving, razed } = prize.aftermath}
          <dt class="text-fg-muted">People</dt>
          <dd class={["fig", leaving > 0 && "text-danger"]}>{leaving > 0 ? `${leaving}% leave` : "All stay"}</dd>
          <dt class="text-fg-muted">Buildings</dt>
          <dd class={["fig", razed && "text-danger"]}>{razed ? "Razed" : "Kept"}</dd>
        {:else}
          <dt class="text-fg-muted">Taken</dt>
          <dd class="fig">As it stands</dd>
        {/if}
      </dl>
    {:else}
      <p class="m-0">{refusalText(prize.refusal)}</p>
    {/if}
  </section>
</div>

<style lang="postcss">
  @reference "../../../../index.css";

  .fig {
    @apply m-0 font-display text-base leading-5 font-semibold tabular-nums;
  }
  .forecast {
    position: relative;
    font: 400 13px var(--font-sans);
    border-radius: 13px 0;
    corner-shape: bevel;
    filter: drop-shadow(0 5px 7px #091c32aa);
  }
  .forecast::before {
    content: "";
    position: absolute;
    left: var(--tip-left, -9px);
    top: clamp(12px, var(--tip-y, calc(100% - 26px)), calc(100% - 12px));
    transform: translateY(-50%) scaleX(var(--tip-direction, 1));
    border: 9px solid transparent;
    border-left: 0;
    border-right-color: var(--color-ivory);
  }
  .flag {
    position: absolute;
    left: 12px;
    top: 13px;
    color: var(--color-amber);
    z-index: 2;
  }
  .art {
    position: absolute;
    right: 2px;
    top: -11px;
    z-index: 1;
    filter: drop-shadow(0 2px 2px #142d4077);
  }
  section {
    width: 214px;
    border: 1px solid #142d40;
    box-shadow: none;
    background: transparent;
    padding: 0;
    overflow: hidden;
  }
  h2 {
    position: relative;
    isolation: isolate;
    color: var(--color-ivory);
    font: 700 16px/41px var(--font-display);
    padding: 0 55px 0 33px;
    letter-spacing: 0.025em;
    border-bottom: 2px solid var(--color-amber);
    background:
      radial-gradient(circle at calc(100% - 30px) 57%, #ffe4a8 0 18px, transparent 19px),
      linear-gradient(112deg, #102d40 33%, #458295 78%, #e0ab77);
  }
  h2::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    background: #142d40ba;
    clip-path: polygon(0 57%, 23% 76%, 44% 34%, 59% 69%, 72% 45%, 93% 70%, 100% 52%, 100% 100%, 0 100%);
  }
  p {
    padding: 3px 10px;
    background: #eee3ca;
    color: #364f5c;
    font: 600 13px/16px var(--font-display);
  }
  dl {
    margin: 0;
    padding: 3px 10px;
    align-items: center;
    row-gap: 0;
    font-size: 13px;
  }
  dd {
    font-size: 16px;
  }
  dd:not(.text-danger) {
    color: var(--color-success);
  }
  .blocked p {
    color: var(--color-danger);
    padding-block: 8px;
  }

  dl:has(dd + dt) > :nth-child(-n + 2) {
    border-bottom: 1px solid #142d401a;
  }
</style>
