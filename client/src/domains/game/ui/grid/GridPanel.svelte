<script lang="ts" module>
  import Badge from "../../../../shared/ui/Badge.svelte";
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import Panel from "../../../../shared/ui/Panel.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import { formatChange } from "../../resources";
  import type { GridMeta } from "../../session/protocol";
  import { type GridBuilding, effectOfSwitch } from "../../state/grid";
  import { buildingName } from "../../state/tileDetails";
  import GridBreakdown from "./GridBreakdown.svelte";
  import { counted, effectText } from "./gridText";
</script>

<script lang="ts">
  type GridPanelProps = {
    grid: GridMeta;
    /** The buildings that make electricity or draw it, in the order they are served. */
    buildings: readonly GridBuilding[];
    /** Why nothing can be switched, as the switches' tooltip; `null` lets them be. */
    unavailable?: string | null;
    onSwitch: (buildings: readonly number[], on: boolean) => void;
    /** Show a building on the map, by its tile. */
    onShow: (tile: number) => void;
    onClose: () => void;
  };
  const { grid, buildings, unavailable = null, onSwitch, onShow, onClose }: GridPanelProps = $props();

  const switchText = ({ power, on }: GridBuilding) => {
    const effect = effectOfSwitch(grid, power, !on);
    return `Switch ${on ? "off" : "on"}${effect ? `: ${effectText(effect)}` : ""}`;
  };
</script>

<!--
  A nation's electricity, and the switch of everything it runs. What a turn that cannot end opens: what
  would go without, and the one click that settles it.
-->
<Panel title="Electricity" variant="glass" padding="none" class="max-h-full w-84">
  {#snippet actions()}
    <Button variant="ghost" size="sm" icon="close" aria-label="Close" onclick={onClose} />
  {/snippet}

  {#if grid.short.length > 0}
    <div class="flex flex-col gap-2 border-b border-line bg-danger/10 p-3 text-sm" role="alert">
      <p class="m-0 flex gap-2">
        <Icon name="warning" size="md" class="mt-0.5 shrink-0 text-danger" />
        <span>
          <b class="font-semibold">There is not enough for {counted(grid.short.length, "building")}.</b>
          The turn ends once enough is switched off.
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

  <div class="p-3 text-sm">
    <GridBreakdown {grid} />
    {#if grid.dark.length > 0}
      <p class="m-0 mt-2 text-xs text-warning">
        There is not enough for {counted(grid.dark.length, "settlement")}: works on the districts there wait.
      </p>
    {/if}
  </div>

  <div class="border-t border-line p-3">
    <h3 class="m-0 font-display text-2xs font-semibold tracking-wider text-fg-subtle uppercase">
      Buildings, first served first
    </h3>
    {#if buildings.length === 0}
      <p class="m-0 mt-1.5 text-xs text-fg-subtle">None makes electricity or draws it yet.</p>
    {/if}
    <ul class="m-0 mt-1.5 flex max-h-72 list-none flex-col gap-0.5 overflow-y-auto p-0">
      {#each buildings as building (building.id)}
        {@const name = buildingName(building.type)}
        {@const place = `${building.coords.col}, ${building.coords.row}`}
        <li class="flex items-center gap-2">
          <button
            type="button"
            class="flex min-w-0 flex-1 cursor-pointer flex-col items-start rounded-sm py-0.5 text-left outline-none hover:text-accent focus-visible:text-accent"
            aria-label="Show the {name} at {place}"
            onclick={() => onShow(building.tile)}
          >
            <span class={["max-w-full truncate text-sm", !building.on && "text-fg-subtle"]}>{name}</span>
            <span class="text-xs text-fg-subtle tabular-nums">Level {building.level} · {place}</span>
          </button>
          {#if !building.on}
            <Badge size="sm">Off</Badge>
          {:else if building.short}
            <Badge tone="danger" size="sm">No power</Badge>
          {/if}
          <span
            class={[
              "w-8 text-right font-display text-[15px] font-semibold tabular-nums",
              !building.on || building.short ? "text-fg-subtle" : building.power > 0 ? "text-success" : "text-danger",
            ]}
          >
            {formatChange(building.power)}
          </span>
          <Tooltip content={unavailable ?? switchText(building)} placement="left">
            <Button
              size="sm"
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
</Panel>
