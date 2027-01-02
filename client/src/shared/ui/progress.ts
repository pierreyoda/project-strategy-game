/** What a progress bar is made of, each in percent of its width: what stays, then what is about to come or to go. */
export type ProgressSegments = { kept: number; coming: number; going: number };

const clamp = (figure: number): number => Math.min(Math.max(figure, 0), 1);

/** `change` is what is about to be added to `value`, or taken away from it when negative. Nothing goes past either end. */
export const progressSegments = (value: number, max: number, change = 0): ProgressSegments => {
  if (max <= 0) {
    return { kept: 0, coming: 0, going: 0 };
  }
  const now = clamp(value / max);
  const then = clamp((value + change) / max);
  return {
    kept: 100 * Math.min(now, then),
    coming: 100 * Math.max(then - now, 0),
    going: 100 * Math.max(now - then, 0),
  };
};
