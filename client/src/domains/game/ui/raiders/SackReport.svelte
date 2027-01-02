<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import type { MapEntity } from "../../../map/entities";
  import { cssColor } from "../../nations";
  import type { SackReport } from "../../state/raiders";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import ReportWindow from "../ReportWindow.svelte";
  import { sackLines } from "./sackText";

  type SackReportProps = {
    report: SackReport;
    turn: number;
    /** What is drawn on the map, for the settlement's picture. */
    entities?: readonly MapEntity[];
    chain?: ConceptChain;
    /** Show the lair they came from on the map. */
    onLair: (tile: number) => void;
    /** Open the settlement. */
    onSettlement: (settlement: number) => void;
    onClose: () => void;
  };
  const { report, turn, entities = [], chain, onLair, onSettlement, onClose }: SackReportProps = $props();

  const portrait = $derived(
    entities.find(({ tile, sprite }) => tile === report.tile && sprite.entitySet === "settlements"),
  );
  const losses = $derived(sackLines(report));
  const side = $derived(cssColor(report.color));
</script>

<!-- What raiders made of a settlement, as the turn starts: what is gone, and where to go from there. -->
<ReportWindow
  title="{report.name} was sacked"
  sky="linear-gradient(#3a1d1d, color-mix(in srgb, {side} 88%, #2a1414) 62%, #f0a45a)"
  edge={side}
  height={150}
  bad
  {onClose}
>
  {#snippet scene()}
    <svg viewBox="0 0 460 150" preserveAspectRatio="xMidYMax slice" aria-hidden="true">
      <circle cx="336" cy="86" r="52" fill="#ffd79a" opacity="0.85" />
      <circle cx="336" cy="86" r="84" fill="#ffb867" opacity="0.28" />
      <path
        d="M0 96 60 70 118 92 176 58 244 88 300 66 372 94 420 76 460 90V150H0Z"
        style:fill="color-mix(in srgb, {side} 48%, #2a1414)"
      />
      <path d="M0 122 48 108 96 118 150 102 214 120 276 108 350 122 404 110 460 120V150H0Z" fill="#2c1a1c" />
    </svg>
    {#if portrait}
      <div class="art">
        <EntityPortrait sprite={portrait.sprite} tint={portrait.tint} width={118} height={136} />
      </div>
    {/if}
  {/snippet}
  {#snippet about()}
    by <ConceptTerm id="raiders" text={report.by.toLowerCase()} {chain} /> · Turn {turn}
  {/snippet}
  {#snippet lines()}
    {#each losses as { name, figure } (name)}
      <dt>{name}</dt>
      <dd>{figure}</dd>
    {/each}
  {/snippet}
  {#snippet actions()}
    {#if report.lair}
      {@const { tile, name } = report.lair}
      <Button size="sm" variant="ghost" icon="map" onclick={() => onLair(tile)}>See the {name.toLowerCase()}</Button>
    {:else}
      <span>Nobody knows where they came from.</span>
    {/if}
    <Button size="sm" variant="primary" onclick={() => onSettlement(report.settlement)}>Go to {report.name}</Button>
  {/snippet}
</ReportWindow>

<style>
  .art {
    position: absolute;
    bottom: 2px;
    left: 50%;
    translate: -50% 0;
    filter: brightness(0.82) sepia(0.35) drop-shadow(0 3px 4px #1a0d0daa);
  }
</style>
