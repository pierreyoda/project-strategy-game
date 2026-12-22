/** A piece of the ground to picture: what surrounds a tile, itself in the middle. Sizes in CSS pixels. */
export type GroundPicture = {
  /** Row-major tile index. */
  tile: number;
  width: number;
  height: number;
  /** Height of a hex in the picture. */
  hexHeight: number;
};

/**
 * The map's ground as it is drawn, for the panels to show a piece of it.
 *
 * Relief, forests and water, in full detail whatever the zoom and the lens; neither what stands on the
 * tiles nor the fog over them. Each call draws the map once more: worth it when the world changes, not
 * on every frame.
 */
export type MapGround = {
  picture: (wanted: GroundPicture) => HTMLCanvasElement;
};
