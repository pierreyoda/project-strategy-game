/** Shared SVG and Pixi artwork in a 48-unit square. Green units carry no shield. */
export function rankShield(count: number) {
  const [shadow, light, face] =
    count === 1
      ? ["#ba662e", "#ffe2ab", "#ec924b"]
      : count === 2
        ? ["#799cba", "#fffef2", "#b9ddf6"]
        : ["#db8a19", "#fff6b8", "#ffbf38"];
  const stops = [
    [0, shadow],
    [0.38, light],
    [0.66, face],
    [1, light],
  ] as const;
  const pitch = Math.min(8, 24 / count);
  const stripes = Array.from({ length: count }, (_, i) => {
    const y = 22 + (i - (count - 1) / 2) * pitch;
    const thickness = pitch * 0.725;
    return `M10 ${y}l14 -7 14 7v${thickness}l-14 -7 -14 7Z`;
  }).join("");
  return {
    stops,
    layers: [
      { path: "M1 1H47V29L43 36 24 48 5 36 1 29Z", fill: "#081e2f" },
      { path: "M4 4H44V29L41 34 24 45 7 34 4 29Z", fill: "metal" },
      { path: "M6 6H42V29L39 32 24 43 9 32 6 29Z", fill: "#17384d" },
      { path: "M24 7H41V29L38 32 24 41Z", fill: "#0b2337" },
      { path: stripes, fill: "metal" },
    ],
  };
}
