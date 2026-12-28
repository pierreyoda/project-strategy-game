<script lang="ts" module>
  import { Container, Graphics, Text } from "pixi.js";
  import { onMount } from "svelte";

  import { type PixiContext, tokenColor } from "../../../shared/pixi";
  import { entityCoords } from "../entities";
  import { type HexLayout, hexCenter, hexCorners, pathCenters, wrapBounds } from "../hexLayout";
  import type { HexMapData } from "../hexMap";
  import { type MapNote, type NoteLine, type NoteTone, isOver, noteAlpha } from "../mapNotes";

  /** Over everything else on the map: it is there for a moment. See `GameView`. */
  const NOTES_Z_INDEX = 13;
  /** What lights up is the ground: under what stands on it, over its deposits. */
  const GLOW_Z_INDEX = 4;
  const GLOW_ALPHA = 0.45;
  const TONE_TOKENS: Record<NoteTone, string> = {
    danger: "--color-danger",
    warning: "--color-warning",
    neutral: "--color-fg",
  };
  /** In CSS pixels: as large on screen whatever the zoom. */
  const FONT: Record<NoteLine["size"], number> = { large: 26, small: 16 };
  const OUTLINE = 4;
  /** How far the words rise, in CSS pixels, and for how long, in milliseconds. */
  const RISE = { by: 12, during: 500 };
  /** Where the bottom of the words is, from the middle of the hex and as a share of its radius. */
  const WORDS_Y = -0.45;
  /** The way something went: from a little off the middle of a tile to a little short of the next, dashed. */
  const TRAIL = { width: 0.07, dash: 0.14, gap: 0.09, from: 0.15, short: 0.55, head: 0.17 };
</script>

<script lang="ts">
  type MapNotesRendererProps = {
    pixi: PixiContext;
    map: HexMapData;
    layout: HexLayout;
    /** What is written on the map until it fades. A new list draws them again, each as far gone as it was. */
    notes: readonly MapNote[];
  };
  const { pixi, map, layout, notes }: MapNotesRendererProps = $props();

  let fontsReady = $state(false);
  onMount(() => {
    // see `TileConstructionTurnsOverlay`
    document.fonts.load("700 16px Rajdhani").then(
      () => (fontsReady = true),
      (error) => console.error("Failed to load the notes' font:", error),
    );
  });

  /** Lines one over the other, the last one's bottom at (0, 0). */
  const write = (lines: readonly NoteLine[]): Container => {
    const words = new Container();
    let y = 0;
    for (const { text, tone, size } of lines.toReversed()) {
      const line = words.addChild(
        new Text({
          text,
          anchor: { x: 0.5, y: 1 },
          y,
          resolution: pixi.app.renderer.resolution,
          style: {
            fontFamily: "Rajdhani",
            fontWeight: "700",
            fontSize: FONT[size],
            fill: tokenColor(TONE_TOKENS[tone]),
            stroke: { color: tokenColor("--color-ground"), width: OUTLINE, join: "round" },
          },
        }),
      );
      y -= 0.72 * line.height;
    }
    return words;
  };

  const drawTrail = ({ from, to }: NonNullable<MapNote["trail"]>): Graphics => {
    const { size } = layout;
    const color = tokenColor(TONE_TOKENS.warning);
    const [start, end] = pathCenters(layout, map, [from, to]);
    const length = Math.hypot(end.x - start.x, end.y - start.y);
    const [ux, uy] = [(end.x - start.x) / length, (end.y - start.y) / length];
    const at = (along: number, aside = 0) =>
      [start.x + ux * along - uy * aside, start.y + uy * along + ux * aside] as const;
    const trail = new Graphics();
    const last = length - TRAIL.short * size;
    for (let along = TRAIL.from * size; along < last; along += (TRAIL.dash + TRAIL.gap) * size) {
      trail.moveTo(...at(along)).lineTo(...at(Math.min(along + TRAIL.dash * size, last)));
    }
    trail.stroke({ width: TRAIL.width * size, color });
    const head = TRAIL.head * size;
    return trail.poly([...at(last, -0.7 * head), ...at(last + head), ...at(last, 0.7 * head)]).fill(color);
  };

  const drawGlow = ({ tiles, color }: NonNullable<MapNote["glow"]>): Graphics => {
    const lit = new Graphics();
    for (const tile of tiles) {
      const { x, y } = hexCenter(layout, entityCoords(map.columns, tile));
      lit.poly(hexCorners(layout).map((corner, i) => corner + (i % 2 === 0 ? x : y)));
    }
    return lit.fill(color);
  };

  $effect(() => {
    const now = performance.now();
    const current = notes.filter((note) => !isOver(note, now));
    if (!fontsReady || current.length === 0) {
      return;
    }
    const layer = pixi.world.addChild(new Container({ label: "notes", zIndex: NOTES_Z_INDEX }));
    const ground = pixi.world.addChild(new Container({ label: "notes-glow", zIndex: GLOW_Z_INDEX }));
    const { period } = wrapBounds(layout, map);
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const drawn = current.map((note) => {
      const container = layer.addChild(new Container());
      const written: { words: Container; bottom: number }[] = [];
      // in both copies of the map, side by side to wrap around east-west, and a trail over the seam past them
      for (const x of [-period, 0, period, 2 * period]) {
        const copy = container.addChild(new Container({ x }));
        if (note.trail) {
          copy.addChild(drawTrail(note.trail));
        }
        for (const { tile, lines } of note.words) {
          const center = hexCenter(layout, entityCoords(map.columns, tile));
          const words = copy.addChild(write(lines));
          words.x = center.x;
          written.push({ words, bottom: center.y + WORDS_Y * layout.size });
        }
      }
      const glow = ground.addChild(new Container());
      if (note.glow) {
        for (const x of [0, period]) {
          glow.addChild(new Container({ x })).addChild(drawGlow(note.glow));
        }
      }
      return { note, container, glow, written };
    });

    const update = () => {
      const time = performance.now();
      const scale = 1 / pixi.world.scale.x;
      for (const { note, container, glow, written } of drawn) {
        const alpha = noteAlpha(note, time);
        container.alpha = alpha;
        container.visible = alpha > 0;
        glow.alpha = GLOW_ALPHA * alpha;
        glow.visible = alpha > 0;
        const risen = still ? 1 : 1 - (1 - Math.min((time - note.since) / RISE.during, 1)) ** 3;
        for (const { words, bottom } of written) {
          words.scale = scale;
          words.y = bottom + (1 - risen) * RISE.by * scale;
        }
      }
    };
    update();
    pixi.app.ticker.add(update);

    return () => {
      pixi.app.ticker.remove(update);
      layer.destroy({ children: true });
      ground.destroy({ children: true });
    };
  });
</script>
