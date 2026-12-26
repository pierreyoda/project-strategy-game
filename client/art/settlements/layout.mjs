// Source crops and placement in the approved 340 × 392 preview.
export const sprites = [
  ["Foothold", 33, 249, 289, 300, 0.565, 0.699],
  ["Colony", 369, 218, 370, 347, 0.708, 0.741],
  ["Town", 785, 201, 383, 384, 0.796, 0.79],
  ["City", 1207, 225, 436, 354, 0.891, 0.805],
  ["Capital", 1680, 8, 489, 590, 0.906, 0.884],
].map(([name, left, top, width, height, scale, bottom], i) => {
  const px = Math.round(340 * scale);
  const ph = Math.round(((px * height) / width) * [1, 1, 0.87, 1.055, 0.895][i]);
  return { name, crop: { left, top, width, height }, scale, bottom, px, ph };
});
