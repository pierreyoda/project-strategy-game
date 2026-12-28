<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import { type EntityStrength, type MapEntity, UNIT_TYPES, buildingDrawing, unitDrawing } from "../entities";
  import type { HexMapData } from "../hexMap";
  import { TerrainKind } from "../terrain";
  import MapEntityRenderer from "./MapEntityRenderer.svelte";
  import MapStoryStage from "./MapStoryStage.svelte";

  // no `component`: every story draws its own stage, which svelte-csf would otherwise nest in the renderer
  const { Story } = defineMeta({
    title: "Map/MapEntityRenderer",
    parameters: { layout: "centered" },
    argTypes: { zoom: { control: { type: "range", min: 0.5, max: 4, step: 0.1 } } },
  });

  const TYPES = ["mine", "solar_plant", "workshop", "farm", "oil_plant", "vehicle_factory"];
  /** At work, then standing without working, then still going up. */
  const STATES: Partial<MapEntity>[] = [{}, { disabled: true }, { ghost: true }];
  const TINTS = [0x4f9ddb, 0xd4604f];

  // a margin around them, for what overhangs its tile
  const [columns, rows] = [TYPES.length + 2, STATES.length + 2];
  const map: HexMapData = {
    columns,
    rows,
    terrain: new Uint8Array(columns * rows).fill(TerrainKind.Flat),
    elevations: new Int16Array(columns * rows),
  };
  const entities = STATES.flatMap((state, row) =>
    TYPES.map((type, column): MapEntity => {
      const tile = (row + 1) * columns + column + 1;
      return { id: tile, tile, ...buildingDrawing(`${type}_2`, 2)!, tint: TINTS[column % 2], ...state };
    }),
  );

  /** At full strength, then worn down, up to the most companies a division has. */
  const STRENGTHS: EntityStrength[] = [
    { companies: 5, suppressed: 0, lost: 0 },
    { companies: 7, suppressed: 2, lost: 0 },
    { companies: 8, suppressed: 1, lost: 2 },
  ];
  const units = STRENGTHS.flatMap((strength, row) =>
    UNIT_TYPES.map((type, column): MapEntity => {
      const tile = (row + 1) * columns + column + 1;
      return { id: tile, tile, ...unitDrawing(type)!, tint: TINTS[column % 2], strength };
    }),
  );
</script>

<!-- Buildings at work on the first row, switched off or stopped on the second, still going up on the third. -->
<Story name="Buildings by state" args={{ zoom: 2 }}>
  {#snippet template(args)}
    {#key args.zoom}
      <MapStoryStage {map} zoom={args.zoom ?? 2}>
        {#snippet children(pixi, layout)}
          <MapEntityRenderer {pixi} {map} {layout} {entities} />
        {/snippet}
      </MapStoryStage>
    {/key}
  {/snippet}
</Story>

<!-- Every division, side by side: the companies of one stay on its own tile. -->
<Story name="Units by strength" args={{ zoom: 2 }}>
  {#snippet template(args)}
    {#key args.zoom}
      <MapStoryStage {map} zoom={args.zoom ?? 2}>
        {#snippet children(pixi, layout)}
          <MapEntityRenderer {pixi} {map} {layout} entities={units} />
        {/snippet}
      </MapStoryStage>
    {/key}
  {/snippet}
</Story>
