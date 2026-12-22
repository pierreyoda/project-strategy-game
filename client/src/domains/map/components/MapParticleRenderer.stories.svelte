<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import { type MapEntity, buildingDrawing } from "../entities";
  import type { HexMapData } from "../hexMap";
  import { TerrainKind } from "../terrain";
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

  /** A patch of flat land with a margin around `columns` × `rows` tiles to build on. */
  const patch = (columns: number, rows: number): HexMapData => {
    const [width, height] = [columns + 2, rows + 2];
    return {
      columns: width,
      rows: height,
      terrain: new Uint8Array(width * height).fill(TerrainKind.Flat),
      elevations: new Int16Array(width * height),
    };
  };

  const building = (map: HexMapData, type: string, level: number, column: number, row: number): MapEntity => {
    const tile = (row + 1) * map.columns + column + 1;
    return { id: tile, tile, ...buildingDrawing(`${type}_${level}`, level)!, tint: TINT, emits: true };
  };

  const TYPES = ["mine", "oil_well", "oil_plant", "uranium_mine", "fission_reactor", "workshop", "recycling_plant"];
  const all = patch(LEVELS.length, TYPES.length);
  const buildings = TYPES.flatMap((type, row) =>
    LEVELS.map((level, column) => building(all, type, level, column, row)),
  );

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
