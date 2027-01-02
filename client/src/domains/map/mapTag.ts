import { Container, Graphics, GraphicsContext, Text } from "pixi.js";

import { tokenColor } from "../../shared/pixi";

/** A run of a tag: words, words in the tag's own color, or an icon before a figure. */
export type TagPart = string | { toned: string } | { icon: TagIcon };
export type TagIcon = "turns" | "mountain" | "flag";

/** Lucide's drawings, the interface's own (see `shared/ui/icons.ts`), on their 24 × 24 grid. */
const ICON_PATHS: Record<TagIcon, readonly string[]> = {
  turns: [
    "M5 22h14",
    "M5 2h14",
    "M17 22v-4.172a2 2 0 0 0-.586-1.414L12 12l-4.414 4.414A2 2 0 0 0 7 17.828V22",
    "M7 2v4.172a2 2 0 0 0 .586 1.414L12 12l4.414-4.414A2 2 0 0 0 17 6.172V2",
  ],
  mountain: ["m8 3 4 8 5-5 5 15H2L8 3z"],
  flag: [
    "M4 22V4a1 1 0 0 1 .4-.8A6 6 0 0 1 8 2c3 0 5 2 7.333 2q2 0 3.067-.8A1 1 0 0 1 20 4v10a1 1 0 0 1-.4.8A6 6 0 0 1 16 16c-3 0-5-2-8-2a6 6 0 0 0-4 1.528",
  ],
};

/** In CSS pixels: a tag is as large on screen whatever the zoom. */
const TAG = { height: 26, padding: 10, gap: 6, cut: 6, font: 14, icon: 14 };

/** How tall a tag is, for one to be put elsewhere than over a point. */
export const TAG_HEIGHT = TAG.height;

/** The faces the tags are written in, to be loaded before any is drawn: a canvas does not load them itself. */
export const TAG_FONT = `600 ${TAG.font}px Rajdhani`;

export type TagTone = "accent" | "success" | "warning" | "danger";
/** Each tone's own color, its plate's edge and icons in it. */
const TONE_TOKENS: Record<TagTone, string> = {
  accent: "--color-accent",
  success: "--color-success",
  warning: "--color-warning",
  danger: "--color-danger",
};

/**
 * A few words over a tile, as a panel would write them: a plate with two corners cut, its bottom in the middle
 * of (0, 0). `tone` is a color of its own for a nation's. `resolution` is the screen's.
 */
export const createMapTag = (
  parts: readonly TagPart[],
  tone: TagTone | number,
  resolution: number,
): { tag: Container; destroy: () => void } => {
  const words = tokenColor("--color-fg");
  const color = typeof tone === "number" ? tone : tokenColor(TONE_TOKENS[tone]);
  const contexts: GraphicsContext[] = [];
  const context = (made: GraphicsContext) => {
    contexts.push(made);
    return made;
  };

  let width = TAG.padding;
  const drawn = parts.map((part) => {
    let piece: Container;
    const written = typeof part === "string" || "toned" in part;
    if (written) {
      const [text, fill] = typeof part === "string" ? [part, words] : [part.toned, color];
      piece = new Text({
        text,
        anchor: { x: 0, y: 0.5 },
        resolution,
        style: { fontFamily: "Rajdhani", fontWeight: "600", fontSize: TAG.font, fill },
      });
    } else {
      const paths = ICON_PATHS[part.icon].map((d) => `<path d="${d}"/>`).join("");
      piece = new Graphics({
        context: context(new GraphicsContext().svg(`<svg fill="none" stroke="#fff" stroke-width="2">${paths}</svg>`)),
        tint: color,
        scale: TAG.icon / 24,
        y: -TAG.icon / 2,
      });
    }
    piece.x = width;
    width += (written ? piece.width : TAG.icon) + TAG.gap;
    return piece;
  });
  width += TAG.padding - TAG.gap;

  const { height, cut } = TAG;
  const outline = [cut, 0, width, 0, width, height - cut, width - cut, height, 0, height, 0, cut];
  const plate = new Graphics({
    context: context(
      new GraphicsContext()
        .poly(outline)
        .fill({ color: tokenColor("--color-surface"), alpha: 0.96 })
        .poly(outline)
        .stroke({ width: 1, color, alignment: 1 }),
    ),
    y: -height / 2,
  });
  const inner = new Container({ x: -width / 2, y: -height / 2, children: [plate, ...drawn] });
  const tag = new Container({ children: [inner] });
  return {
    tag,
    destroy: () => {
      tag.destroy({ children: true });
      contexts.forEach((made) => made.destroy());
    },
  };
};
