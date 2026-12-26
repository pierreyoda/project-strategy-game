<script lang="ts" module>
  import sheetUrl from "./portraits.webp";
  import { HEIGHT, WIDTH, paint } from "./portrait";

  let loading: Promise<HTMLImageElement> | undefined;
  async function loadSheet() {
    const image = new Image();
    image.src = sheetUrl;
    await image.decode();
    return image;
  }
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "../../../../../shared/ui/Icon.svelte";
  const { seed, id, tint }: { seed: number; id: number; tint: number } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let sheet = $state.raw<HTMLImageElement>();
  onMount(() => {
    loading ??= loadSheet();
    loading.then(
      (image) => (sheet = image),
      (error) => {
        loading = undefined;
        console.error("Could not load mayor portraits", error);
      },
    );
  });
  $effect(() => {
    if (sheet && canvas) paint(canvas, sheet, seed, id, tint);
  });
</script>

{#if sheet}
  <canvas bind:this={canvas} width={WIDTH} height={HEIGHT} style="width:60px;height:69px" aria-hidden="true"></canvas>
{:else}
  <Icon name="mayor" size="lg" />
{/if}
