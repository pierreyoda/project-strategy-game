<script lang="ts">
  import Panel from "../../../shared/ui/Panel.svelte";

  type DebugPanelProps = {
    /** Whether the map shows what the player's nation cannot see. */
    wholeMap: boolean;
    onWholeMap: () => void;
  };
  const { wholeMap, onWholeMap }: DebugPanelProps = $props();
</script>

<!-- What helps to work on the game rather than to play it: only a development build opens it. -->
<Panel variant="glass" title="Debug" class="pointer-events-auto max-w-72">
  <label class="flex cursor-pointer gap-3">
    <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-accent" checked={wholeMap} onchange={onWholeMap} />
    <span>
      Show the entire map
      <span class="block text-xs text-fg-muted">Rivals included. Your nation knows no more than it did.</span>
    </span>
  </label>
</Panel>
