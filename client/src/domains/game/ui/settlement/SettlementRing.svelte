<script lang="ts" module>
  import type { Attachment } from "svelte/attachments";

  import Icon from "../../../../shared/ui/Icon.svelte";
  import DepositPortrait from "../../../map/components/DepositPortrait.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { constructionProgress } from "../../../map/constructions";
  import { type DepositLevel, isDepositResource } from "../../../map/deposits";
  import { DISTRICT_SPRITE, type EntitySprite, SETTLEMENT_SPRITES, buildingDrawing } from "../../../map/entities";
  import { TERRAIN_COLORS } from "../../../map/terrain";
  import type { RingTile } from "../../state/settlement";
  import { buildingStatus } from "../building/buildingStatus";
  import Pips from "../building/Pips.svelte";
  import { cssColor } from "../tile/tileText";
  import { RING_SIZE } from "./ringSize";
  import { tileLabel } from "./settlementText";

  const HEX_HEIGHT = RING_SIZE.hexHeight;
  const HEX_WIDTH = (HEX_HEIGHT * Math.sqrt(3)) / 2;
  /** Where each tile's middle is from the settlement's own, in hexes, by the edge it lies across. */
  const OFFSETS = [
    [0.5, -0.75],
    [1, 0],
    [0.5, 0.75],
    [-0.5, 0.75],
    [-1, 0],
    [-0.5, -0.75],
  ];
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

  /** The middle of a tile, in the ring's own pixels. */
  const middleOf = ({ edge }: RingTile) => {
    const [x, y] = edge === null ? [0, 0] : OFFSETS[edge];
    return { x: RING_SIZE.width / 2 + x * HEX_WIDTH, y: RING_SIZE.height / 2 + y * HEX_HEIGHT };
  };

  /** The outline of the tiles there are, for the ground around them to be cut off. */
  const cutOf = (ring: readonly RingTile[]): string =>
    ring
      .map(middleOf)
      .map(({ x, y }) => {
        const corners = CORNERS.map(([dx, dy]) => `${x + dx * HEX_WIDTH} ${y + dy * HEX_HEIGHT}`);
        return `M${corners.join("L")}Z`;
      })
      .join("");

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

  /** The works a tile waits for before it is of any use. */
  const worksOf = ({ slot }: RingTile) => (slot.state === "laying" || slot.state === "construction" ? slot : null);
</script>

<script lang="ts">
  type SettlementRingProps = {
    ring: readonly RingTile[];
    /** The map's ground under these tiles, `null` until it is pictured. */
    picture: HTMLCanvasElement | null;
    /** Row-major index of the tile in hand. */
    inHand: number | null;
    /** The colour of the viewer's nation, for the marks of its buildings. */
    tint: number;
    onPick: (tile: number) => void;
  };
  const { ring, picture, inHand, tint, onPick }: SettlementRingProps = $props();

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
<div class="relative shrink-0" style:width="{RING_SIZE.width}px" style:height="{RING_SIZE.height}px">
  <div class="absolute inset-0" style:clip-path="path('{cutOf(ring)}')" aria-hidden="true">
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
      style:left="{x - HEX_WIDTH / 2}px"
      style:top="{y - HEX_HEIGHT / 2}px"
      aria-hidden="true"
    >
      {#if !picture || details.terrain === null}
        <svg class="absolute" width={HEX_WIDTH} height={HEX_HEIGHT} viewBox="0 0 100 115.5" preserveAspectRatio="none">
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
          width={HEX_WIDTH}
          height={HEX_HEIGHT}
          ghost={tile.slot.state === "construction"}
          class="absolute"
        />
      {:else if details.deposit && (details.deposit.level ?? 0) > 0 && isDepositResource(details.deposit.resource)}
        <DepositPortrait
          deposit={{ resource: details.deposit.resource, level: details.deposit.level as DepositLevel }}
          width={HEX_WIDTH}
          height={HEX_HEIGHT}
          class="absolute"
        />
      {/if}
    </div>
  {/each}

  <!-- in the ring's own order: the settlement, then clockwise from the north-east -->
  {#each ring as tile (tile.details.index)}
    {@const { x, y } = middleOf(tile)}
    {@const { details, slot } = tile}
    {@const works = worksOf(tile)}
    <button
      type="button"
      class={["hex", slot.state === "land" && "land", works && "works", details.terrain === null && "unknown"]}
      style:left="{x - HEX_WIDTH / 2}px"
      style:top="{y - HEX_HEIGHT / 2}px"
      style:width="{HEX_WIDTH}px"
      style:height="{HEX_HEIGHT}px"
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
          <b class="font-display text-[30px] leading-[30px] font-bold tabular-nums">{works.turnsLeft}</b>
          <span class="font-display text-2xs font-semibold tracking-wider uppercase">
            {works.turnsLeft === 1 ? "turn" : "turns"}
          </span>
        </span>
      {:else if slot.state === "land"}
        <span class="middle"><Icon name="plus" size="lg" /></span>
      {:else if slot.state === "free"}
        <span class="plate text-accent"><Icon name="plus" size="xs" /></span>
      {:else if slot.state === "built"}
        {@const status = buildingStatus(slot.building, tile.figures.short === true)}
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
  .land .shade,
  .works .shade {
    fill: rgb(9 14 20 / 0.46);
  }
  .edge {
    fill: none;
    stroke: rgb(226 233 241 / 0.34);
    stroke-width: 1.25;
    vector-effect: non-scaling-stroke;
  }
  .land .edge,
  .unknown .edge {
    stroke: rgb(226 233 241 / 0.6);
    stroke-dasharray: 7 5;
  }
  .hex:hover .edge {
    stroke: var(--color-fg);
  }
  .progress {
    fill: none;
    stroke: var(--color-accent);
    stroke-width: 3;
    vector-effect: non-scaling-stroke;
  }
  .hex[aria-pressed="true"] {
    z-index: 1;
  }
  .hex[aria-pressed="true"] .edge {
    stroke: var(--color-accent);
    stroke-width: 3;
    stroke-dasharray: none;
    filter: drop-shadow(0 0 5px var(--color-accent));
  }
  .hex:focus-visible {
    outline: none;
  }
  .hex:focus-visible .edge {
    stroke: #fff;
    stroke-width: 3;
  }

  .middle {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-shadow: 0 1px 4px #000;
  }
  .plate {
    position: absolute;
    bottom: 8%;
    left: 50%;
    display: flex;
    align-items: center;
    gap: 5px;
    height: 18px;
    padding: 0 6px;
    border: 1px solid var(--color-line-strong);
    border-radius: var(--radius-cut-md) 0;
    corner-shape: bevel;
    background: color-mix(in oklab, var(--color-surface) 92%, transparent);
    font: 600 12px/1 var(--font-display);
    white-space: nowrap;
    transform: translateX(-50%);
  }
</style>
