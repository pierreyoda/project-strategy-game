<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { HexMapData } from "../hexMap";
  import { TerrainKind } from "../terrain";
  import preview from "../../../../art/roads/network.json";
  import MapStoryStage from "./MapStoryStage.svelte";
  const { Story } = defineMeta({ title: "Map/Roads", parameters: { layout: "centered" } });
  const patch = (columns: number, roads: number[]): HexMapData => ({
    columns,
    rows: roads.length / columns,
    roadMasks: Uint8Array.from(roads),
    terrain: new Uint8Array(roads.length).fill(TerrainKind.Flat),
    elevations: new Int16Array(roads.length),
  });
  const network = patch(preview.columns, preview.masks);
  const atlas = patch(
    8,
    Array.from({ length: 64 }, (_, i) => i),
  );
</script>

<Story name="Network"><MapStoryStage map={network} zoom={2} /></Story>
<Story name="Gameplay scale"><MapStoryStage map={network} /></Story>
<Story name="All edge masks"><MapStoryStage map={atlas} zoom={1.6} /></Story>
