<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import { buildingDrawing } from "../entities";
  import type { HexMapData } from "../hexMap";
  import type { RaidRoute } from "../raidRoutes";
  import { TerrainKind } from "../terrain";
  import MapEntityRenderer from "./MapEntityRenderer.svelte";
  import MapStoryStage from "./MapStoryStage.svelte";
  import RaidRoutesRenderer from "./RaidRoutesRenderer.svelte";

  // no `component`: every story draws its own stage, see `TileConstructionTurnsOverlay`'s
  const { Story } = defineMeta({ title: "Map/Raid routes", parameters: { layout: "centered" } });

  const COLUMNS = 14;
  const ROWS = 6;
  const at = (col: number, row: number) => row * COLUMNS + col;
  const map: HexMapData = {
    columns: COLUMNS,
    rows: ROWS,
    terrain: new Uint8Array(COLUMNS * ROWS).fill(TerrainKind.Flat),
    elevations: new Int16Array(COLUMNS * ROWS),
    roadMasks: new Uint8Array(COLUMNS * ROWS),
  };
  const [RUST, VIOLET] = [0x8a4b1f, 0x6f38c9];
  const TOWN = at(2, 3);
  const CAMP = at(8, 1);
  const camp = { id: 1, tile: CAMP, tint: RUST, ...buildingDrawing("bandit_camp_2", 2)! };

  const BANDITS: RaidRoute = {
    target: TOWN,
    from: CAMP,
    side: { x: 1, y: 0 },
    color: RUST,
    label: "Sets out in 3 turns",
    tone: "warning",
  };
  const ALIENS: RaidRoute = {
    target: TOWN,
    from: null,
    side: { x: Math.SQRT1_2, y: Math.SQRT1_2 },
    color: VIOLET,
    label: "On its way",
    tone: "danger",
  };
</script>

{#snippet stage(routes: readonly RaidRoute[], zoom = 1.5)}
  <MapStoryStage {map} {zoom}>
    {#snippet children(pixi, layout)}
      <MapEntityRenderer {pixi} {map} {layout} entities={[camp]} />
      <RaidRoutesRenderer {pixi} {map} {layout} {routes} />
    {/snippet}
  </MapStoryStage>
{/snippet}

<Story name="From a lair">{@render stage([BANDITS])}</Story>
<!-- Nobody knows where the lair is: only the side they come from is told. -->
<Story name="From a side">{@render stage([ALIENS])}</Story>
<Story name="Both">{@render stage([BANDITS, ALIENS])}</Story>
<!-- What is written stays as large, whatever the zoom. -->
<Story name="From afar">{@render stage([BANDITS, ALIENS], 0.75)}</Story>
