<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import DebugPanel from "./DebugPanel.svelte";

  const { Story } = defineMeta({
    title: "Game/Debug panel",
    component: DebugPanel,
    tags: ["autodocs"],
  });
</script>

<script lang="ts">
  let wholeMap = $state(false);
</script>

<Story name="Options" asChild>
  <!-- stands in for the map, which the panel's glass lets show through -->
  <div
    class="flex bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] p-8 text-sm"
  >
    <DebugPanel {wholeMap} onWholeMap={() => (wholeMap = !wholeMap)} />
  </div>
</Story>
