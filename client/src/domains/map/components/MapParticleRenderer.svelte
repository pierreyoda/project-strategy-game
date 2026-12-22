<script lang="ts" module>
  /** Over the entities the particles rise from, under the plates of the works and the fog. See `GameView`. */
  const PARTICLES_Z_INDEX = 6;
</script>

<script lang="ts">
  import { prefersReducedMotion } from "svelte/motion";

  import type { PixiContext } from "../../../shared/pixi";
  import type { MapEntity } from "../entities";
  import { type HexLayout, wrapBounds } from "../hexLayout";
  import type { HexMapData } from "../hexMap";
  import { emittersOf } from "../particles/emissions";
  import { type ParticleField, createParticleField, particlesOpacity } from "../particles/particleField";
  import { createParticleShapes, destroyParticleShapes } from "../particles/particleShapes";

  type MapParticleRendererProps = {
    pixi: PixiContext;
    map: HexMapData;
    layout: HexLayout;
    /** What stands on the tiles: those at work give off what their art has a place for, see `EMISSIONS`. */
    entities: readonly MapEntity[];
    /** Draws none, for a lens to bring something else forward. */
    hidden?: boolean;
  };
  const { pixi, map, layout, entities, hidden = false }: MapParticleRendererProps = $props();

  const still = $derived(hidden || prefersReducedMotion.current);

  let field = $state.raw<ParticleField | null>(null);
  // unlike the entities' layer, kept from one world to the next: only the emitters are replaced
  $effect(() => {
    const shapes = createParticleShapes();
    const created = createParticleField(shapes);
    created.view.zIndex = PARTICLES_Z_INDEX;
    pixi.world.addChild(created.view);
    field = created;
    return () => {
      field = null;
      created.view.destroy();
      destroyParticleShapes(shapes);
    };
  });

  $effect(() => field?.setEmitters(emittersOf(map, layout, entities), wrapBounds(layout, map).period));

  $effect(() => {
    if (!field) {
      return;
    }
    const { view, draw } = field;
    if (still) {
      view.visible = false;
      return;
    }
    const { app, world } = pixi;
    const update = () => {
      const { x: scaleX, y: scaleY } = world.scale;
      const [left, top] = [-world.x / scaleX, -world.y / scaleY];
      const viewport = { left, top, right: left + app.screen.width / scaleX, bottom: top + app.screen.height / scaleY };
      draw(performance.now() / 1000, viewport, particlesOpacity(2 * layout.size * scaleY));
    };
    app.ticker.add(update);
    return () => app.ticker.remove(update);
  });
</script>
