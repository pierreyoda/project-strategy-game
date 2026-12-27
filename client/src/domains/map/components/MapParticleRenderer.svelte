<script lang="ts" module>
  /**
   * Those of the deposits lie on the ground with them, under whoever stands on the tile; those of the buildings
   * are over the entities they rise from, under the plates of the works and the fog. See `GameView`.
   */
  const GROUND_Z_INDEX = 3;
  const AIR_Z_INDEX = 6;
</script>

<script lang="ts">
  import { prefersReducedMotion } from "svelte/motion";
  import { enabled, mapParticlesKey } from "../../../shared/motion";

  import type { PixiContext } from "../../../shared/pixi";
  import type { MapDeposit } from "../deposits";
  import type { MapEntity } from "../entities";
  import { type HexLayout, wrapBounds } from "../hexLayout";
  import type { HexMapData } from "../hexMap";
  import { depositEmittersOf, emittersOf } from "../particles/emissions";
  import { type ParticleField, createParticleField, particlesOpacity } from "../particles/particleField";
  import { createParticleShapes, destroyParticleShapes } from "../particles/particleShapes";

  type MapParticleRendererProps = {
    pixi: PixiContext;
    map: HexMapData;
    layout: HexLayout;
    /** What stands on the tiles: those at work give off what their art has a place for, see `EMISSIONS`. */
    entities?: readonly MapEntity[];
    /** What lies in the ground, each resource with its own effects: see `DEPOSIT_EMISSIONS`. */
    deposits?: readonly MapDeposit[];
    /** Draws none on the ground, for a lens that greys it. */
    muted?: boolean;
    /** Draws none at all, for a lens to bring something else forward. */
    hidden?: boolean;
  };
  const {
    pixi,
    map,
    layout,
    entities = [],
    deposits = [],
    muted = false,
    hidden = false,
  }: MapParticleRendererProps = $props();

  const particlesEnabled = enabled(mapParticlesKey);
  const still = $derived(!particlesEnabled || hidden || prefersReducedMotion.current);

  let fields = $state.raw<{ ground: ParticleField; air: ParticleField } | null>(null);
  // unlike the entities' layer, kept from one world to the next: only the emitters are replaced
  $effect(() => {
    const shapes = createParticleShapes();
    const [ground, air] = [createParticleField(shapes), createParticleField(shapes)];
    ground.view.zIndex = GROUND_Z_INDEX;
    air.view.zIndex = AIR_Z_INDEX;
    pixi.world.addChild(ground.view, air.view);
    fields = { ground, air };
    return () => {
      fields = null;
      ground.view.destroy({ children: true });
      air.view.destroy({ children: true });
      // The particle shader holds the last sheet until GameView disposes
      // its renderer in a promise callback. Release the sheet after that.
      setTimeout(() => destroyParticleShapes(shapes), 0);
    };
  });

  const period = $derived(wrapBounds(layout, map).period);
  $effect(() => fields?.ground.setEmitters(depositEmittersOf(map, layout, deposits), period));
  $effect(() => fields?.air.setEmitters(emittersOf(map, layout, entities), period));

  $effect(() => {
    if (!fields) {
      return;
    }
    const { ground, air } = fields;
    const drawn = [...(still || muted ? [] : [ground]), ...(still ? [] : [air])];
    for (const { view } of [ground, air]) {
      view.visible = false;
    }
    if (drawn.length === 0) {
      return;
    }
    const { app, world } = pixi;
    const update = () => {
      const { x: scaleX, y: scaleY } = world.scale;
      const [left, top] = [-world.x / scaleX, -world.y / scaleY];
      const viewport = { left, top, right: left + app.screen.width / scaleX, bottom: top + app.screen.height / scaleY };
      const [time, opacity] = [performance.now() / 1000, particlesOpacity(2 * layout.size * scaleY)];
      for (const { draw } of drawn) {
        draw(time, viewport, opacity);
      }
    };
    app.ticker.add(update);
    return () => app.ticker.remove(update);
  });
</script>
