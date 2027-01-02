<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import { DEPOSIT_RESOURCES, type DepositLevel, type MapDeposit } from "../deposits";
  import { type MapEntity, buildingDrawing } from "../entities";
  import type { HexMapData } from "../hexMap";
  import { TerrainKind } from "../terrain";
  import DepositRenderer from "./DepositRenderer.svelte";
  import MapEntityRenderer from "./MapEntityRenderer.svelte";
  import MapParticleRenderer from "./MapParticleRenderer.svelte";
  import MapStoryStage from "./MapStoryStage.svelte";

  // no `component`: every story draws its own stage, which svelte-csf would otherwise nest in the renderer
  const { Story } = defineMeta({
    title: "Map/MapParticleRenderer",
    parameters: { layout: "centered" },
    argTypes: { zoom: { control: { type: "range", min: 0.5, max: 4, step: 0.1 } } },
  });

  const LEVELS = [1, 2, 3];
  const TINT = 0x4f9ddb;

  /** A patch of land, flat unless told otherwise, with a margin around `columns` × `rows` tiles to build on. */
  const patch = (columns: number, rows: number, terrain: TerrainKind = TerrainKind.Flat): HexMapData => {
    const [width, height] = [columns + 2, rows + 2];
    return {
      columns: width,
      rows: height,
      terrain: new Uint8Array(width * height).fill(terrain),
      elevations: new Int16Array(width * height),
    };
  };

  const building = (map: HexMapData, type: string, level: number, column: number, row: number): MapEntity => {
    const tile = (row + 1) * map.columns + column + 1;
    return { id: tile, tile, ...buildingDrawing(`${type}_${level}`, level)!, tint: TINT, emits: true };
  };

  const TYPES = [
    "mine",
    "oil_well",
    "oil_plant",
    "uranium_mine",
    "fission_reactor",
    "workshop",
    "research_lab",
    "recycling_plant",
    "small_arms_factory",
    "vehicle_factory",
    "oil_silo",
  ];
  // and a row for the one outpost with chimneys, which has a single level
  const all = patch(LEVELS.length, TYPES.length + 1);
  const buildings = [
    ...TYPES.flatMap((type, row) => LEVELS.map((level, column) => building(all, type, level, column, row))),
    building(all, "extraction_node", 1, 0, TYPES.length),
  ];

  const inGround = patch(LEVELS.length, DEPOSIT_RESOURCES.length);
  const deposits = DEPOSIT_RESOURCES.flatMap((resource, row) =>
    LEVELS.map((level, column): MapDeposit => ({
      tile: (row + 1) * inGround.columns + column + 1,
      resource,
      level: level as DepositLevel,
      depleting: false,
      exhausted: false,
      covered: false,
    })),
  );
  const grounds = [TerrainKind.Flat, TerrainKind.Hills, TerrainKind.Mountains, TerrainKind.Ice].map((terrain) => ({
    terrain,
    map: patch(LEVELS.length, DEPOSIT_RESOURCES.length, terrain),
  }));

  const campus = patch(3, 1);
  const labs = LEVELS.map((level, column) => building(campus, "research_lab", level, column, 0));
  const single = patch(1, 1);
  const zooms = [0.6, 0.8, 1, 2];
</script>

<!-- What each building gives off, level by level: one drawn without a chimney gives off nothing. -->
<Story name="Buildings" args={{ zoom: 2.5 }}>
  {#snippet template(args)}
    {#key args.zoom}
      <MapStoryStage map={all} zoom={args.zoom ?? 2.5}>
        {#snippet children(pixi, layout)}
          <MapEntityRenderer {pixi} map={all} {layout} entities={buildings} />
          <MapParticleRenderer {pixi} map={all} {layout} entities={buildings} />
        {/snippet}
      </MapStoryStage>
    {/key}
  {/snippet}
</Story>

<Story name="Research labs" args={{ zoom: 2.2 }}>
  {#snippet template(args)}
    {#key args.zoom}
      <MapStoryStage map={campus} zoom={args.zoom ?? 2.2}>
        {#snippet children(pixi, layout)}
          <MapEntityRenderer {pixi} map={campus} {layout} entities={labs} />
          <MapParticleRenderer {pixi} map={campus} {layout} entities={labs} />
        {/snippet}
      </MapStoryStage>
    {/key}
  {/snippet}
</Story>

<!-- What each resource does on the ground, level by level: ripples, seeps, glints or glows. -->
<Story name="Deposits" args={{ zoom: 3 }}>
  {#snippet template(args)}
    {#key args.zoom}
      <MapStoryStage map={inGround} zoom={args.zoom ?? 3}>
        {#snippet children(pixi, layout)}
          <DepositRenderer {pixi} map={inGround} {layout} {deposits} />
          <MapParticleRenderer {pixi} map={inGround} {layout} {deposits} />
        {/snippet}
      </MapStoryStage>
    {/key}
  {/snippet}
</Story>

<!-- The same on every ground a deposit lies in, light and dark, at the zoom a new game opens at. -->
<Story name="Deposits by terrain" args={{ zoom: 1 }}>
  {#snippet template(args)}
    {#key args.zoom}
      <div class="flex flex-wrap gap-8">
        {#each grounds as { terrain, map } (terrain)}
          <MapStoryStage {map} zoom={args.zoom ?? 1}>
            {#snippet children(pixi, layout)}
              <DepositRenderer {pixi} {map} {layout} {deposits} />
              <MapParticleRenderer {pixi} {map} {layout} {deposits} />
            {/snippet}
          </MapStoryStage>
        {/each}
      </div>
    {/key}
  {/snippet}
</Story>

<!-- The same mine at four zooms: nothing under hexes 40 px tall, all of it from 64, where a new game opens. -->
<Story name="Zoom levels">
  <div class="flex flex-wrap items-end gap-8">
    {#each zooms as zoom (zoom)}
      {@const entities = [building(single, "mine", 3, 0, 0)]}
      <figure class="m-0 flex flex-col items-center gap-2">
        <MapStoryStage map={single} {zoom}>
          {#snippet children(pixi, layout)}
            <MapEntityRenderer {pixi} map={single} {layout} {entities} />
            <MapParticleRenderer {pixi} map={single} {layout} {entities} />
          {/snippet}
        </MapStoryStage>
        <figcaption class="font-display text-xs font-semibold tracking-widest text-fg-subtle uppercase">
          ×{zoom} · hex {Math.round(64 * zoom)} px
        </figcaption>
      </figure>
    {/each}
  </div>
</Story>
