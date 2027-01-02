<script lang="ts" module>
  import type { Attachment } from "svelte/attachments";

  import Icon from "../../../../shared/ui/Icon.svelte";
  import DepositPortrait from "../../../map/components/DepositPortrait.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { constructionProgress } from "../../../map/constructions";
  import { type DepositLevel, isDepositResource } from "../../../map/deposits";
  import { DISTRICT_SPRITE, type EntitySprite, SETTLEMENT_SPRITES, buildingDrawing } from "../../../map/entities";
  import { TERRAIN_COLORS } from "../../../map/terrain";
  import { isDisabled } from "../../state/buildings";
  import type { RingTile } from "../../state/settlement";
  import { buildingStatus } from "../building/buildingStatus";
  import { formatChange, RESOURCE_NAMES, RESOURCES } from "../../resources";
  import Amounts from "../building/Amounts.svelte";
  import Pips from "../building/Pips.svelte";
  import { cssColor } from "../tile/tileText";
  import { ringSizeOf } from "./ringSize";
  import { tileLabel } from "./settlementText";

  /** A hexagon in a 100 × 115.5 box, clockwise from its top: what its button outlines. */
  const HEX = "50,0.6 99.4,29.2 99.4,86.3 50,114.9 0.6,86.3 0.6,29.2";
  const CORNERS = [
    [0, -0.5],
    [0.5, -0.25],
    [0.5, 0.25],
    [0, 0.5],
    [-0.5, 0.25],
    [-0.5, -0.25],
  ];

  /** What stands on a tile, as the map draws it. */
  const spriteOf = ({ details }: RingTile): EntitySprite | null => {
    if (details.settlement) {
      return SETTLEMENT_SPRITES[details.settlement.stage];
    }
    if (details.building) {
      return buildingDrawing(details.building.sprite, details.building.level)?.sprite ?? null;
    }
    return details.district && !details.district.works ? DISTRICT_SPRITE : null;
  };

  function production({ output, power }: RingTile["figures"]) {
    const amounts = { ...output, electricity: power && power > 0 ? power : undefined };
    const label = RESOURCES.flatMap((resource) => {
      const value = amounts[resource];
      return value && value > 0 ? [formatChange(value) + " " + RESOURCE_NAMES[resource]] : [];
    }).join(" · ");
    return { amounts, label };
  }

  /** The works a tile waits for before it is of any use. */
  const worksOf = ({ slot }: RingTile) => (slot.state === "laying" || slot.state === "construction" ? slot : null);
</script>

<script lang="ts">
  type SettlementRingProps = {
    ring: readonly RingTile[];
    /** How many rings around the settlement these are. */
    rings: number;
    /** The map's ground under these tiles, `null` until it is pictured. */
    picture: HTMLCanvasElement | null;
    /** Row-major index of the tile in hand. */
    inHand: number | null;
    /** The colour of the viewer's nation, for the marks of its buildings. */
    tint: number;
    onPick: (tile: number) => void;
  };
  const { ring, rings, picture, inHand, tint, onPick }: SettlementRingProps = $props();

  const size = $derived(ringSizeOf(rings));
  const hexHeight = $derived(size.hexHeight);
  const hexWidth = $derived((hexHeight * Math.sqrt(3)) / 2);

  /** The middle of a tile, in the picture's own pixels. */
  const middleOf = ({ at }: RingTile) => ({
    x: size.width / 2 + at.x * hexWidth,
    y: size.height / 2 + at.y * hexHeight,
  });

  /** The outline of the tiles there are, for the ground around them to be cut off. */
  const cut = $derived(
    ring
      .map(middleOf)
      .map(({ x, y }) => {
        const corners = CORNERS.map(([dx, dy]) => `${x + dx * hexWidth} ${y + dy * hexHeight}`);
        return `M${corners.join("L")}Z`;
      })
      .join(""),
  );

  // from the north down, for what overhangs its tile to be overlapped by its southern neighbours
  const drawn = $derived([...ring].sort((first, second) => middleOf(first).y - middleOf(second).y));

  /** The map's picture as it is, rather than a copy of it. */
  const showing =
    (shown: HTMLCanvasElement): Attachment<HTMLElement> =>
    (node) => {
      shown.style.cssText = "display:block;width:100%;height:100%";
      node.replaceChildren(shown);
    };
</script>

<!--
  A settlement and the tiles around it, cut from the map as they stand: a click takes one in hand. Drawn once
  a turn, it is a still: nothing smokes here.
-->
<div class={["relative shrink-0", rings > 1 && "small"]} style:width="{size.width}px" style:height="{size.height}px">
  <div class="absolute inset-0 opacity-80" style:clip-path="path('{cut}')" aria-hidden="true">
    {#if picture}
      <div class="size-full" {@attach showing(picture)}></div>
    {/if}
  </div>

  {#each drawn as tile (tile.details.index)}
    {@const { x, y } = middleOf(tile)}
    {@const { details } = tile}
    {@const sprite = spriteOf(tile)}
    <div
      class="pointer-events-none absolute"
      style:left="{x - hexWidth / 2}px"
      style:top="{y - hexHeight / 2}px"
      aria-hidden="true"
    >
      {#if !picture || details.terrain === null}
        <svg
          class="absolute opacity-75"
          width={hexWidth}
          height={hexHeight}
          viewBox="0 0 100 115.5"
          preserveAspectRatio="none"
        >
          <polygon
            points={HEX}
            fill={details.terrain === null ? "var(--color-surface-sunken)" : cssColor(TERRAIN_COLORS[details.terrain])}
          />
        </svg>
      {/if}
      {#if sprite}
        <EntityPortrait
          {sprite}
          tint={details.owner?.color ?? tint}
          width={hexWidth}
          height={hexHeight}
          ghost={tile.slot.state === "construction"}
          disabled={details.building !== null && isDisabled(details.building)}
          class="absolute"
        />
      {:else if details.deposit && (details.deposit.level ?? 0) > 0 && isDepositResource(details.deposit.resource)}
        <DepositPortrait
          deposit={{ resource: details.deposit.resource, level: details.deposit.level as DepositLevel }}
          width={hexWidth}
          height={hexHeight}
          class="absolute"
        />
      {/if}
    </div>
  {/each}

  <!-- in the ring's own order: the settlement, then ring by ring, clockwise from the north-east -->
  {#each ring as tile (tile.details.index)}
    {@const { x, y } = middleOf(tile)}
    {@const { details, slot } = tile}
    {@const works = worksOf(tile)}
    <button
      type="button"
      class={["hex", slot.state === "land" && "land", works && "works", details.terrain === null && "unknown"]}
      style:left="{x - hexWidth / 2}px"
      style:top="{y - hexHeight / 2}px"
      style:width="{hexWidth}px"
      style:height="{hexHeight}px"
      aria-label={tileLabel(tile)}
      aria-pressed={details.index === inHand}
      onclick={() => onPick(details.index)}
    >
      <svg viewBox="0 0 100 115.5" preserveAspectRatio="none" aria-hidden="true">
        <polygon class="shade" points={HEX} />
        <polygon class="edge" points={HEX} />
        {#if works}
          <polygon
            class="progress"
            points={HEX}
            pathLength="100"
            stroke-dasharray="{100 * constructionProgress(works)} 100"
          />
        {/if}
      </svg>
      {#if works}
        <span class="middle">
          <b class="count">{works.turnsLeft}</b>
          <span class="font-display text-2xs font-semibold tracking-wider uppercase">
            {works.turnsLeft === 1 ? "turn" : "turns"}
          </span>
        </span>
      {:else if slot.state === "land"}
        <span class="middle"><Icon name="plus" size="lg" /></span>
      {:else if slot.state === "free"}
        <span class="plate free">
          <Icon name="plus" size="xs" />{#if rings === 1}Build{/if}
        </span>
      {:else if slot.state === "built"}
        {@const status = buildingStatus(slot.building, tile.figures)}
        {#if !status.idle && !status.full}
          {@const { amounts, label } = production(tile.figures)}
          {#if label}
            <span class="yield" title={label}>
              {#if rings > 1 || label.length > 14}
                <Amounts {amounts} sign={1} plain />
              {:else}{label}{/if}
            </span>
          {/if}
        {/if}
        <span class="plate">
          <Pips
            count={slot.building.level}
            of={slot.building.levels}
            label="Level {slot.building.level} of {slot.building.levels}"
          />
          {#if status.note?.alarming}
            <Icon name="warning" size="xs" class="text-danger" />
          {:else if status.off}
            <Icon name="switch" size="xs" class="text-fg-muted" />
          {:else if status.upgrading}
            <span class="inline-flex items-center text-accent tabular-nums">
              <Icon name="upgrade" size="xs" />{slot.building.turnsLeft}
            </span>
          {/if}
        </span>
      {/if}
    </button>
  {/each}
</div>

<style>
  /* its corners are the neighbours' to click */
  .hex {
    position: absolute;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--color-fg);
    cursor: pointer;
    pointer-events: none;
  }
  .hex svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .shade {
    fill: transparent;
    pointer-events: all;
  }
  .hex[aria-pressed="false"]:not(:hover) .shade {
    fill: #09253833;
  }
  .hex[aria-pressed="true"] .shade {
    fill: #ffce731a;
  }
  .land:hover .shade,
  .works:hover .shade {
    fill: rgb(9 34 48 / 0.25);
  }
  .edge {
    fill: none;
    stroke: #163848;
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
  .land .edge,
  .unknown .edge {
    stroke: #615a44;
    stroke-dasharray: 7 5;
  }
  .hex:hover .edge {
    stroke: #fff4d8;
    stroke-width: 3;
  }
  .progress {
    fill: none;
    stroke: #68f1dc;
    stroke-width: 4;
    vector-effect: non-scaling-stroke;
  }
  .hex[aria-pressed="true"] {
    z-index: 1;
  }
  .hex[aria-pressed="true"] .edge {
    stroke: #ffcc71;
    stroke-dasharray: none;
    stroke-width: 5;
    filter: drop-shadow(0 0 4px #ffae46);
  }
  .hex:focus-visible {
    outline: none;
  }
  .hex:focus-visible .edge {
    stroke: #fff;
    stroke-width: 5;
  }

  .middle {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--color-ivory);
    text-shadow: 0 1px 4px #000;
  }
  .count {
    font: 700 23px/1 var(--font-display);
    font-variant-numeric: tabular-nums;
  }
  .plate {
    position: absolute;
    bottom: 9%;
    left: 50%;
    display: flex;
    align-items: center;
    gap: 5px;
    height: 20px;
    padding: 0 6px;
    border: 1px solid #774f2e;
    box-shadow: 0 2px 3px #0e2b4055;
    --color-line-strong: #cebd98;
    --color-accent: #19394d;
    border-radius: var(--radius-cut-md) 0;
    corner-shape: bevel;
    background: #fff5da;
    font: 600 12px/1 var(--font-display);
    white-space: nowrap;
    transform: translateX(-50%);
  }

  .small .plate {
    bottom: 11%;
    gap: 3px;
    height: 15px;
    padding: 0 4px;
    font-size: 11px;
  }
  .works .middle {
    inset: 26% 24%;
    background: #102e41e8;
    color: #ffdb92;
    text-shadow: none;
    border: 1px solid #ffca76;
    border-radius: 10px 0;
    corner-shape: bevel;
  }

  .land .middle {
    inset: 33% 30%;
    border-radius: 50%;
    background: #15374bd9;
    color: #ffda90;
    border: 1px dashed #ffda90;
  }
  .yield {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 2px;
    max-width: 100%;
    position: absolute;
    top: 11%;
    left: 50%;
    transform: translateX(-50%);
    white-space: nowrap;
    background: #102e41;
    color: #a6efdb;
    border-radius: 6px 0;
    corner-shape: bevel;
    padding: 3px 6px;
    font: 700 13px/15px var(--font-display);
    box-shadow: 0 1px 3px #102e4188;
  }
  .hex[aria-pressed="true"] .yield {
    color: #102e41;
    background: #ffcd76;
  }

  .hex[aria-pressed="true"] .plate {
    background: #ffcb75;
  }
  .plate.free {
    background: #ffca76;
    color: #16374b;
    text-transform: uppercase;
    font: 700 11px var(--font-display);
  }
  .small .yield {
    padding: 1px 3px;
    font-size: 12px;
  }
  .small .works .middle {
    inset: 23% 19%;
  }
  .small .count {
    font-size: 17px;
  }
</style>
