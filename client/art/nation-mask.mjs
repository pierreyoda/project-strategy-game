const clamp = (x) => Math.max(0, Math.min(1, x));

/** Neutralize coral paint in an RGBA buffer and return its white tint mask. */
export function extractNationMask(base) {
  const mark = Buffer.alloc(base.length);
  // Separate coral paint from cream walls and amber lighting before resizing.
  // Use partial coverage on edges and highlights to retain the white insignia.
  for (let i = 0; i < base.length; i += 4) {
    const r = base[i],
      g = base[i + 1],
      b = base[i + 2],
      a = base[i + 3];
    const red = r - g - Math.max(0, g - b) * 0.85;
    if (red <= 22 || !a) continue;
    const coverage = clamp((red - 22) / 142);
    const shade = clamp((r - 125) / 100);
    mark.fill(255, i, i + 3);
    mark[i + 3] = Math.round(a * coverage * shade);
    // Neutral underpaint avoids red seams when the mask is filtered at low zoom.
    const neutral = Math.round(g + (r - g) * 0.22);
    base[i] = neutral;
    base[i + 1] = neutral;
    base[i + 2] = neutral;
  }
  return mark;
}
