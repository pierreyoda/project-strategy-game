import type { Texture } from "pixi.js";

/**
 * Draw a sprite sheet's frame on a canvas of the page, at the place it held in its untrimmed image, scaled
 * to `width` × `height`: the sheet's units are its pixels over its resolution, and trimming cut the empty
 * margins off the frame.
 *
 * AssetPack packs its sheets unrotated: a rotated frame would need the whole transform, for nothing.
 */
export const drawFrame = (
  context: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
  texture: Texture,
  width: number,
  height: number,
) => {
  const source = texture.source.resource as Parameters<CanvasRenderingContext2D["drawImage"]>[0];
  const resolution = texture.source.resolution;
  const { frame, orig, trim } = texture;
  const scale = { x: width / orig.width, y: height / orig.height };
  const placed = trim ?? { x: 0, y: 0, width: orig.width, height: orig.height };
  context.drawImage(
    source,
    frame.x * resolution,
    frame.y * resolution,
    frame.width * resolution,
    frame.height * resolution,
    placed.x * scale.x,
    placed.y * scale.y,
    placed.width * scale.x,
    placed.height * scale.y,
  );
};
