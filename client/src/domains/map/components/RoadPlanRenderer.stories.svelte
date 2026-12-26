<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import type { MapConstruction } from "../constructions";
  import type { HexMapData } from "../hexMap";
  import type { RoadSketch } from "../roadSketch";
  import { TerrainKind } from "../terrain";
  import MapStoryStage from "./MapStoryStage.svelte";
  import RoadPlanRenderer from "./RoadPlanRenderer.svelte";
  import TileConstructionTurnsOverlay from "./TileConstructionTurnsOverlay.svelte";

  // no `component`: every story draws its own stage, see `TileConstructionTurnsOverlay`'s
  const { Story } = defineMeta({ title: "Map/Road plan", parameters: { layout: "centered" } });

  const COLUMNS = 8;
  const ROWS = 5;
  const at = (col: number, row: number) => row * COLUMNS + col;

  /** Plains with a ridge across them, and a road along the south. */
  const RIDGE = [at(4, 0), at(4, 1), at(4, 2)];
  const [EAST, WEST] = [1 << 1, 1 << 4];
  const map: HexMapData = {
    columns: COLUMNS,
    rows: ROWS,
    terrain: new Uint8Array(COLUMNS * ROWS).fill(TerrainKind.Flat),
    elevations: new Int16Array(COLUMNS * ROWS),
    roadMasks: new Uint8Array(COLUMNS * ROWS),
  };
  for (const tile of RIDGE) {
    map.terrain[tile] = TerrainKind.Mountains;
  }
  map.terrain[at(2, 2)] = TerrainKind.Hills;
  map.roadMasks?.set([EAST, EAST | WEST, WEST], at(1, 4));

  const TOOL: RoadSketch = { barred: RIDGE, start: null, path: [], tag: null, refused: null };
  const PATH = [at(1, 1), at(2, 1), at(3, 2), at(3, 3), at(4, 3), at(5, 3), at(6, 2), at(6, 1)];
  const PLANNED: RoadSketch = { ...TOOL, start: PATH[0], path: PATH, tag: { tiles: 7, turns: 7 } };
  const REFUSED: RoadSketch = {
    ...TOOL,
    start: PATH[0],
    refused: { tile: at(4, 1), text: "No road over mountains", icon: "mountain" },
  };
  /** From the end of the road that is there, on to the east. */
  const GOING_ON: RoadSketch = {
    ...TOOL,
    start: at(3, 4),
    path: [at(3, 4), at(4, 4), at(5, 4), at(6, 4)],
    tag: { tiles: 3, turns: 3 },
  };

  const LAYING: MapConstruction[] = [{ id: 0, tile: at(2, 1), turnsLeft: 7, turnsTotal: 7 }];
  const NO_WORKS: readonly number[][] = [];
</script>

{#snippet stage(sketch: RoadSketch | null, works: readonly number[][] = NO_WORKS, zoom = 1.5)}
  <MapStoryStage {map} {zoom}>
    {#snippet children(pixi, layout)}
      <RoadPlanRenderer {pixi} {map} {layout} {works} {sketch} />
      {#if works.length > 0}
        <TileConstructionTurnsOverlay {pixi} {map} {layout} constructions={LAYING} />
      {/if}
    {/snippet}
  </MapStoryStage>
{/snippet}

<!-- The tool just taken out: the mountains struck out, nothing picked yet. -->
<Story name="Tool out">{@render stage(TOOL)}</Story>
<Story name="Planned">{@render stage(PLANNED)}</Story>
<!-- The end of the road that is there is drawn again as it will be, joined to the new one. -->
<Story name="From a road">{@render stage(GOING_ON)}</Story>
<Story name="Refused">{@render stage(REFUSED)}</Story>
<Story name="Being laid">{@render stage(null, [PATH])}</Story>
<!-- What is written stays as large, whatever the zoom. -->
<Story name="From afar">{@render stage(PLANNED, NO_WORKS, 0.75)}</Story>
