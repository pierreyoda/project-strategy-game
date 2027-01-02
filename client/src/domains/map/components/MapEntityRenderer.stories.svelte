<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import {
    type EntityStrength,
    GARRISONED_SETTLEMENT,
    type MapEntity,
    SETTLEMENT_SPRITES,
    SETTLEMENT_TOKENS,
    SettlementStage,
    UNIT_TYPES,
    buildingDrawing,
    garrisonPlacement,
    unitDrawing,
  } from "../entities";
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

  /** From green, without any, to elite. */
  const seasoned = [0, 1, 2, 3].flatMap((chevrons, row) =>
    UNIT_TYPES.slice(0, 6).map((type, column): MapEntity => {
      const tile = (row + 1) * columns + column + 1;
      const strength = STRENGTHS[row % STRENGTHS.length];
      return { id: tile, tile, ...unitDrawing(type)!, tint: TINTS[column % 2], strength, chevrons };
    }),
  );

  const STAGES = Object.values(SettlementStage);
  const garrisonsMap: HexMapData = {
    columns,
    rows: STAGES.length + 2,
    terrain: new Uint8Array(columns * (STAGES.length + 2)).fill(TerrainKind.Flat),
    elevations: new Int16Array(columns * (STAGES.length + 2)),
  };
  const garrisons = STAGES.flatMap((stage, row) =>
    UNIT_TYPES.flatMap((type, column): MapEntity[] => {
      const tile = (row + 1) * columns + column + 1;
      const tint = TINTS[column % 2];
      const [sprite, token] = [SETTLEMENT_SPRITES[stage], SETTLEMENT_TOKENS[stage]];
      const strength = STRENGTHS[column % STRENGTHS.length];
      return [
        { id: tile, tile, sprite, token, tint, placement: GARRISONED_SETTLEMENT },
        {
          id: -tile,
          tile,
          ...unitDrawing(type)!,
          tint,
          strength,
          placement: garrisonPlacement(type),
          chevrons: column % 4,
        },
      ];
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

<!-- How seasoned a division is, from the tier it starts in to the last. -->
<Story name="Units by experience" args={{ zoom: 2 }}>
  {#snippet template(args)}
    {#key args.zoom}
      <MapStoryStage map={garrisonsMap} zoom={args.zoom ?? 2}>
        {#snippet children(pixi, layout)}
          <MapEntityRenderer {pixi} map={garrisonsMap} {layout} entities={seasoned} />
        {/snippet}
      </MapStoryStage>
    {/key}
  {/snippet}
</Story>

<!-- Every division in a settlement of every stage: both can be told, and whose they are. -->
<Story name="Divisions in settlements" args={{ zoom: 2 }}>
  {#snippet template(args)}
    {#key args.zoom}
      <MapStoryStage map={garrisonsMap} zoom={args.zoom ?? 2}>
        {#snippet children(pixi, layout)}
          <MapEntityRenderer {pixi} map={garrisonsMap} {layout} entities={garrisons} />
        {/snippet}
      </MapStoryStage>
    {/key}
  {/snippet}
</Story>
