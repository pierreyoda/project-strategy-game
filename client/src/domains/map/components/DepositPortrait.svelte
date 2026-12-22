<script lang="ts" module>
  import { type DepositTextures, type MapDeposit, depositFrame, loadDepositTextures } from "../deposits";
  import { drawFrame } from "../spriteCanvas";

  /** The textures, loaded once for every portrait: `Assets` caches them, this spares the promise. */
  let loading: Promise<DepositTextures> | undefined;
</script>

<script lang="ts">
  type DepositPortraitProps = {
    deposit: Pick<MapDeposit, "resource" | "level">;
    /** Size on the page, in CSS pixels: a hex's, which the art fills as it does its tile on the map. */
    width: number;
    height: number;
    class?: string;
  };
  const { deposit, width, height, class: className }: DepositPortraitProps = $props();

  let canvas: HTMLCanvasElement;
  let textures = $state.raw<DepositTextures | null>(null);

  $effect(() => {
    loading ??= loadDepositTextures();
    loading.then(
      (loaded) => (textures = loaded),
      (error) => console.error("Failed to load the deposit textures:", error),
    );
  });

  // the map's own art of a deposit, in the page
  $effect(() => {
    const context = canvas.getContext("2d");
    const texture = textures?.[depositFrame(deposit)];
    if (!context || !texture) {
      return;
    }
    const ratio = window.devicePixelRatio;
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    drawFrame(context, texture, canvas.width, canvas.height);
  });
</script>

<canvas
  bind:this={canvas}
  class={["block", className]}
  style:width="{width}px"
  style:height="{height}px"
  aria-hidden="true"
></canvas>
