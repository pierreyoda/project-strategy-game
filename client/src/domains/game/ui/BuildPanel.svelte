<script lang="ts">
  import Button from "../../../shared/ui/Button.svelte";
  import Panel from "../../../shared/ui/Panel.svelte";
  import Tooltip from "../../../shared/ui/Tooltip.svelte";
  import { ROAD_HOTKEY } from "../state/roads";

  type BuildPanelProps = {
    /** Whether the road tool is out. */
    road: boolean;
    onRoad: () => void;
  };
  const { road, onRoad }: BuildPanelProps = $props();
</script>

<!-- What is built on the map itself rather than from a tile's panel: roads, so far. -->
<Panel variant="glass" padding="sm" aria-label="Build on the map">
  <div class="flex items-center justify-between gap-3">
    <span class="tool-label pl-1 font-display text-2xs font-semibold tracking-wider text-fg-muted uppercase">
      Build
    </span>
    <Tooltip
      title="Road"
      content="From a settlement, a building, an outpost or a road to anywhere but over mountains. Units and supply go twice as far along it, or more."
      hotkey={ROAD_HOTKEY}
    >
      <Button variant="ghost" icon="road" aria-label="Lay a road" aria-pressed={road} onclick={onRoad} />
    </Tooltip>
  </div>
</Panel>
