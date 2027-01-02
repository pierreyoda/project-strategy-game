<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import type { MapEntity } from "../../../map/entities";
  import { cssColor } from "../../nations";
  import { formatQuantity } from "../../resources";
  import type { LairView } from "../../state/raiders";
  import { refusalText } from "../attack/attackText";
  import Pips from "../building/Pips.svelte";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import { guardsText, levelText, lostText, rewardText, riseText, stolenText, truceText } from "./lairText";

  type LairCardProps = {
    lair: LairView;
    /** What is drawn on the map, for its picture. */
    entities?: readonly MapEntity[];
    /** Why the selected unit cannot clear it, `null` when it can or when none is selected. */
    refusal?: string | null;
    chain?: ConceptChain;
    /** Given, the card stays until it is put away. */
    onClose?: () => void;
  };
  const { lair, entities = [], refusal = null, chain, onClose }: LairCardProps = $props();

  const portrait = $derived(
    entities.find(({ tile, sprite }) => tile === lair.tile && sprite.entitySet === "buildings"),
  );
  const [reward, stolen, lost] = $derived([rewardText(lair.finds), stolenText(lair.finds), lostText(lair.finds)]);
  const rise = $derived(riseText(lair));
  const full = $derived(lair.seen && Math.min(lair.seen.strength / Math.max(lair.seen.keeps, 1), 1));
</script>

<!-- What is known of a raiders' lair, beside it on the map: how strong it is, and what clearing it gives. -->
<div class="forecast ivory" class:closes={onClose} style:--side={cssColor(lair.color)}>
  <div class="sign"><Icon name="lair" /></div>
  {#if onClose}
    <button type="button" aria-label="Close" onclick={onClose}><Icon name="close" size="sm" /></button>
  {/if}
  {#if portrait}
    <div class="art"><EntityPortrait sprite={portrait.sprite} tint={portrait.tint} width={56} height={65} /></div>
  {/if}
  <section class="rounded-tl-cut-lg rounded-br-cut-lg text-sm chamfer" aria-label="{lair.name} {levelText(lair.level)}">
    <h2 class="m-0 truncate font-display uppercase">{lair.name} {levelText(lair.level)}</h2>
    <div class="level">
      <Pips count={lair.level} of={lair.levels} label="Level {lair.level} of {lair.levels}" />
      {#if rise}<span>{rise}</span>{/if}
    </div>
    {#if lair.seen}
      <div class="strength">
        <span>Strength</span>
        <b>{formatQuantity(lair.seen.strength)} <small>of {formatQuantity(lair.seen.keeps)}</small></b>
        <i class="gauge" aria-hidden="true"><i style:width="{100 * (full ?? 0)}%"></i></i>
      </div>
    {/if}
    <dl class="m-0">
      <dt>Sends up to</dt>
      <dd>{lair.sends} <ConceptTerm id="raiders" text={lair.sends === 1 ? "raider" : "raiders"} {chain} /></dd>
      {#if lair.seen}
        <dt>Guarded by</dt>
        <dd>{guardsText(lair.name, lair.seen)}</dd>
      {/if}
    </dl>
    {#if !lair.seen}
      <p class="unseen">Out of sight: its strength and its guards are unknown.</p>
    {/if}
    <div class="clear" class:refused={refusal !== null}>
      <b>{refusal === null ? "Enter it to clear it" : refusalText(refusal)}</b>
      {#if reward}<span>{reward}</span>{/if}
      {#if stolen}<span>and {stolen} its raiders stole</span>{/if}
      {#if lair.truce !== null}<span class="lost">{truceText(lair.truce)}</span>{/if}
      {#if lost}<span class="lost">No room for {lost} of it</span>{/if}
    </div>
  </section>
</div>

<style lang="postcss">
  @reference "../../../../index.css";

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
  .sign {
    position: absolute;
    left: 11px;
    top: 12px;
    color: var(--color-ivory);
    z-index: 2;
  }
  .art {
    position: absolute;
    right: 4px;
    top: -13px;
    z-index: 1;
    filter: drop-shadow(0 2px 2px #142d4077);
  }
  /* the card leaves the map to the pointer, but for this */
  button {
    position: absolute;
    right: 5px;
    top: 9px;
    z-index: 2;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 0;
    background: none;
    color: var(--color-ivory);
    cursor: pointer;
    pointer-events: auto;
  }
  button:hover {
    color: var(--color-amber);
  }
  button:focus-visible {
    outline: 2px solid var(--color-amber);
  }
  .closes .art {
    right: 30px;
  }
  .closes h2 {
    padding-right: 88px;
  }
  section {
    width: 244px;
    border: 1px solid #142d40;
    box-shadow: none;
    background: transparent;
    padding: 0;
    overflow: hidden;
  }
  h2 {
    color: var(--color-ivory);
    font: 700 16px/40px var(--font-display);
    padding: 0 62px 0 36px;
    letter-spacing: 0.025em;
    border-bottom: 2px solid var(--color-amber);
    background: linear-gradient(112deg, #102d40 20%, color-mix(in srgb, var(--side) 78%, #102d40) 92%);
  }
  .level {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 4px 10px;
    background: #eee3ca;
    color: #364f5c;
    font: 600 13px/16px var(--font-display);
  }
  .level :global(.pip.on) {
    background: var(--side);
  }
  .strength {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
    gap: 2px 8px;
    padding: 6px 10px 0;
    color: var(--color-fg-muted);
  }
  .strength b,
  dd {
    color: var(--color-fg);
    font: 600 15px/19px var(--font-display);
    font-variant-numeric: tabular-nums;
  }
  .strength small {
    color: var(--color-fg-muted);
    font: inherit;
    font-weight: 500;
  }
  .gauge {
    grid-column: 1 / -1;
    height: 6px;
    overflow: hidden;
    border-radius: 3px 0;
    corner-shape: bevel;
    background: #d9cfb8;
  }
  .gauge i {
    display: block;
    height: 100%;
    background: var(--side);
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: baseline;
    gap: 1px 12px;
    padding: 5px 10px 6px;
  }
  dt {
    color: var(--color-fg-muted);
  }
  dd {
    margin: 0;
    text-align: right;
  }
  .unseen {
    margin: 0;
    padding: 0 10px 6px;
    color: var(--color-fg-muted);
    font: 400 13px/17px var(--font-sans);
  }
  .clear {
    display: flex;
    flex-direction: column;
    margin: 0 8px 8px;
    padding: 6px 10px 7px;
    border: 1px solid #dfc586;
    border-radius: 9px 0;
    corner-shape: bevel;
    background: #f5e1b9;
    font: 500 13px/17px var(--font-sans);
  }
  .clear b {
    font: 700 15px/19px var(--font-display);
  }
  .refused b,
  .lost {
    color: var(--color-danger);
  }
</style>
