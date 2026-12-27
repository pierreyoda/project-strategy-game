export const WIDTH = 1671,
  HEIGHT = 941;
export const T = 2 * Math.PI;
export const wrap = (x: number) => x - Math.floor(x);
export const wave = (x: number) => Math.sin(T * x);
export const fade = (x: number) => Math.sin(Math.PI * x) ** 2;

export function surface(width: number, height: number) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  return canvas;
}
