<script lang="ts" module>
  import type { Resource } from "../../resources";
  import type { ResourceChanges } from "../../session/protocol";
  import Amounts from "./Amounts.svelte";

  const kept = (changes: ResourceChanges, wanted: (change: number) => boolean): ResourceChanges =>
    Object.fromEntries((Object.entries(changes) as [Resource, number][]).filter(([, change]) => wanted(change)));
</script>

<script lang="ts">
  type ChangesProps = {
    changes: ResourceChanges;
  };
  const { changes }: ChangesProps = $props();
</script>

<!-- What a turn changes of each resource, for the line it stands in to space: gains first, then losses. -->
<span class="contents text-success"><Amounts amounts={kept(changes, (change) => change > 0)} sign={1} /></span>
<span class="contents text-danger"><Amounts amounts={kept(changes, (change) => change < 0)} sign={1} /></span>
