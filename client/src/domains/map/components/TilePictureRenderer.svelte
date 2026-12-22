<script lang="ts">
  import type { PixiContext } from "../../../shared/pixi";
  import type { GroundPicture, MapGround } from "../mapGround";

  type TilePictureRendererProps = {
    pixi: PixiContext;
    /** The ground to picture, `null` until it is drawn. */
    ground: MapGround | null;
    /** What to picture of it. A new object pictures it again. */
    wanted: GroundPicture;
    /** The tiles the last projection changed: a new list pictures the ground again. */
    dirtyTiles?: Uint32Array | null;
    /** Called with each picture, and with `null` when there is none any more. */
    onPicture: (picture: HTMLCanvasElement | null) => void;
  };
  const { pixi, ground, wanted, dirtyTiles = null, onPicture }: TilePictureRendererProps = $props();

  $effect(() => {
    void dirtyTiles;
    const [currentGround, currentWanted] = [ground, wanted];
    if (!currentGround) {
      onPicture(null);
      return;
    }
    // with the next frame, once every layer has caught up with the world
    const paint = () => onPicture(currentGround.picture(currentWanted));
    const { ticker } = pixi.app;
    ticker.addOnce(paint);
    return () => {
      ticker.remove(paint);
    };
  });
  $effect(() => () => onPicture(null));
</script>
