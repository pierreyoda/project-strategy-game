import type { ScaleLinear } from "d3-scale";
import { createContext } from "svelte";

/** A point of a chart, in the units of its axes. */
export type ChartPoint = { x: number; y: number };

/** The room a chart keeps around its plot for what its axes say, in pixels. */
export type ChartPad = { top: number; right: number; bottom: number; left: number };

/** What the parts of a chart draw themselves with: the frame's, as it is now. */
export type ChartFrame = {
  /** From the units of an axis to pixels. */
  readonly x: ScaleLinear<number, number>;
  readonly y: ScaleLinear<number, number>;
  readonly width: number;
  readonly height: number;
  readonly pad: ChartPad;
  /** Where the pointer is along the horizontal axis, in its units; `null` when it is not over the chart. */
  readonly at: number | null;
};

export const [chartFrame, setChartFrame] = createContext<ChartFrame>();

/** The point nearest to `x` along the horizontal axis: `null` when there are none. */
export const nearestPoint = (points: readonly ChartPoint[], x: number): ChartPoint | null =>
  points.reduce<ChartPoint | null>(
    (nearest, point) => (nearest === null || Math.abs(point.x - x) < Math.abs(nearest.x - x) ? point : nearest),
    null,
  );

/** The least and the most of some values, and always those of `around`: the vertical axis of a chart. */
export const extentOf = (values: readonly number[], around: readonly [number, number]): [number, number] => [
  Math.min(around[0], ...values),
  Math.max(around[1], ...values),
];
