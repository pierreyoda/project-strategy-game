/**
 * What is written on the map for a moment, over the tiles it is about: what an attack has just cost, say. It rises a
 * little, then fades.
 */

export type NoteTone = "danger" | "warning" | "neutral";
export type NoteLine = { text: string; tone: NoteTone; size: "large" | "small" };

export type MapNote = {
  id: number;
  /** When it was written, as `performance.now()` has it. */
  since: number;
  /** Row-major indices of the tiles, and what is written over each. */
  words: readonly { tile: number; lines: readonly NoteLine[] }[];
  /** From a tile to another: the way something has just gone, drawn as an arrow. */
  trail: { from: number; to: number } | null;
  /** Tiles that light up in a color, under what stands on them: land that has just changed hands. */
  glow: { tiles: readonly number[]; color: number } | null;
};

/** How long a note stays as it is, then takes to fade, in milliseconds. */
export const NOTE_TIME = { shown: 2600, fading: 900 };

export const isOver = ({ since }: Pick<MapNote, "since">, now: number): boolean =>
  now - since >= NOTE_TIME.shown + NOTE_TIME.fading;

/** How opaque a note is at some point. */
export const noteAlpha = ({ since }: Pick<MapNote, "since">, now: number): number =>
  Math.min(Math.max(1 - (now - since - NOTE_TIME.shown) / NOTE_TIME.fading, 0), 1);
