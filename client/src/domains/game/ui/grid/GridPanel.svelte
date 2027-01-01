<script lang="ts" module>
  import Badge from "../../../../shared/ui/Badge.svelte";
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import GridHeader from "./GridHeader.svelte";
  import { nationColor } from "../../nations";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import { formatChange, formatQuantity } from "../../resources";
  import type { GridMeta, ResourceChanges } from "../../session/protocol";
  import { type GridBuilding, effectOfSwitch } from "../../state/grid";
  import { buildingName } from "../../state/tileDetails";
  import GridBreakdown from "./GridBreakdown.svelte";
  import { counted, effectText } from "./gridText";
</script>

<script lang="ts">
  type GridPanelProps = {
    grid: GridMeta;
    tint?: number;
    /** The buildings that make electricity or draw it, in the order they are served. */
    buildings: readonly GridBuilding[];
    /** What the nation's outposts change of the turn, all together. */
    outposts?: ResourceChanges;
    /** Why nothing can be switched, as the switches' tooltip; `null` lets them be. */
    unavailable?: string | null;
    onSwitch: (buildings: readonly number[], on: boolean) => void;
    /** Show a building on the map, by its tile. */
    onShow: (tile: number) => void;
    onClose: () => void;
  };
  const titleId = $props.id();
  const {
    grid,
    tint = nationColor(0),
    buildings,
    outposts,
    unavailable = null,
    onSwitch,
    onShow,
    onClose,
  }: GridPanelProps = $props();

  const switchText = ({ power, on, housing, cutOff }: GridBuilding) => {
    // cut off, it draws nothing until it is supplied again, whatever its switch says
    const effect = cutOff ? undefined : effectOfSwitch(grid, power, !on);
    const housed = housing > 0 ? `, ${on ? "no longer " : ""}housing ${formatQuantity(housing)} people` : "";
    return `Switch ${on ? "off" : "on"}${effect ? `: ${effectText(effect)}` : ""}${housed}`;
  };

  /** The people housed by what there is not enough electricity for: switched off, it houses none of them. */
  const shortHousing = $derived(buildings.filter(({ short }) => short).reduce((sum, { housing }) => sum + housing, 0));
</script>

<!--
  A nation's electricity, and the switch of everything it runs. What a turn that cannot end opens: what
  would go without, and the one click that settles it.
-->
<section class="grid-desk" aria-labelledby={titleId}>
  <GridHeader {grid} {titleId} {tint} {onClose} />
  <div class="ivory">
    {#if grid.short.length > 0}
      <div class="flex flex-col gap-2 border-b border-line bg-[#f9d6b7] px-3.5 py-[9px] text-[13px]" role="alert">
        <p class="m-0 flex gap-2">
          <Icon name="warning" size="md" class="mt-0.5 shrink-0 text-danger" />
          <span>
            <b class="font-semibold">There is not enough for {counted(grid.short.length, "building")}.</b>
            The turn ends once enough is switched off.
            {#if shortHousing > 0}Off, they no longer house {formatQuantity(shortHousing)} people.{/if}
          </span>
        </p>
        <Button
          variant="primary"
          size="sm"
          class="self-start"
          disabled={unavailable !== null}
          onclick={() => onSwitch(grid.short, false)}
        >
          Balance for me
        </Button>
      </div>
    {/if}

    <div class="border-t border-line">
      <h3
        class="m-0 bg-surface-sunken px-3.5 py-1.5 font-display text-xs font-semibold tracking-wider text-fg-subtle uppercase"
      >
        Buildings, first served first
      </h3>
      {#if buildings.length === 0}
        <p class="m-3 text-xs text-fg-subtle">None makes electricity or draws it yet.</p>
      {/if}
      <ul class="m-0 flex max-h-72 list-none flex-col overflow-y-auto p-0">
        {#each buildings as building (building.id)}
          {@const name = buildingName(building.type)}
          {@const place = `${building.coords.col}, ${building.coords.row}`}
          <li class="flex items-center gap-2 border-t border-line px-3.5 py-0.5 hover:bg-[#fae3b8]">
            <button
              type="button"
              class="flex min-w-0 flex-1 cursor-pointer flex-col items-start rounded-sm py-0.5 text-left outline-none hover:text-accent focus-visible:text-accent"
              aria-label="Show the {name} at {place}"
              onclick={() => onShow(building.tile)}
            >
              <span
                class={[
                  "max-w-full truncate font-display text-base leading-tight font-bold tracking-[.04em] uppercase",
                  !building.on && "text-fg-subtle",
                ]}
              >
                {name}
              </span>
              <span class="text-xs text-fg-subtle tabular-nums">
                Level {building.level} · {place}{building.housing > 0
                  ? ` · houses ${formatQuantity(building.housing)}`
                  : ""}
              </span>
            </button>
            {#if !building.on}
              <Badge size="sm">Off</Badge>
            {:else if building.cutOff}
              <Badge tone="warning" size="sm">Cut off</Badge>
            {:else if building.short}
              <Badge tone="danger" size="sm">No power</Badge>
            {/if}
            <span
              class={[
                "w-8 text-right font-display text-[15px] font-semibold tabular-nums",
                !building.on || building.short || building.cutOff
                  ? "text-fg-subtle"
                  : building.power > 0
                    ? "text-success"
                    : "text-danger",
              ]}
            >
              {formatChange(building.power)}
            </span>
            <Tooltip content={unavailable ?? switchText(building)} placement="left">
              <Button
                size="sm"
                class="aria-pressed:bg-accent aria-pressed:text-ivory"
                icon="switch"
                aria-label="{name} at {place}, switched on"
                aria-pressed={building.on}
                disabled={unavailable !== null}
                onclick={() => onSwitch([building.id], !building.on)}
              />
            </Tooltip>
          </li>
        {/each}
      </ul>
    </div>
  </div>
  <footer>
    <GridBreakdown {grid} {outposts} />
    {#if grid.dark.length > 0}
      <p class="m-0 mt-2 text-xs text-warning">
        There is not enough for {counted(grid.dark.length, "settlement")}: the works there wait, and nobody more comes
        to live there.
      </p>
    {/if}
  </footer>
</section>

<style>
  .grid-desk {
    container: electricity / inline-size;
    width: min(396px, 100%);
    max-height: 100%;
    overflow: auto;
    scrollbar-width: thin;
    border-radius: 14px 0;
    corner-shape: bevel;
    border: 1px solid #142e40;
    box-shadow: 0 6px 20px #06182855;
    background: var(--color-navy);
    font-variant-numeric: tabular-nums;
  }
  footer {
    display: grid;
    grid-template-columns: 1fr 1.15fr;
    column-gap: 24px;
    padding: 10px 14px;
    font-size: 13px;
    background: #142d40;
    color: var(--color-ivory);
    --color-fg: var(--color-ivory);
    --color-success: #8edeb3;
    --color-warning: #ffc677;
    --color-danger: #ff9978;
  }
  footer :global(.row) {
    gap: 4px;
    line-height: 21px;
    grid-column: 1;
  }
  footer :global(.rule) {
    display: none;
  }
  footer :global(.row.total) {
    grid-area: 1/2;
    font-size: 14px;
  }
  footer :global(.row.total + .row) {
    grid-area: 2/2;
  }
  footer :global(.row.warning) {
    font-weight: 600;
  }
  footer p {
    grid-column: 1/-1;
  }
  @container electricity (width<350px) {
    footer {
      column-gap: 10px;
    }
  }
</style>
