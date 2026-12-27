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
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { LeaderMeta } from "../../session/protocol";

  type LeaderPortraitProps = {
    /** The seed of the playthrough. */
    seed: number;
    /** Whose it is, whatever they lead. */
    leader: Pick<LeaderMeta, "number" | "gender">;
    /** The colour of their nation. */
    tint: number;
  };
  const { seed, leader, tint }: LeaderPortraitProps = $props();
  let canvas = $state<HTMLCanvasElement>();
  let sheet = $state.raw<HTMLImageElement>();
  onMount(() => {
    loading ??= loadSheet();
    loading.then(
      (image) => (sheet = image),
      (error) => {
        loading = undefined;
        console.error("Could not load the leaders' portraits", error);
      },
    );
  });
  $effect(() => {
    if (sheet && canvas) paint(canvas, sheet, seed, leader, tint);
  });
</script>

{#if sheet}
  <canvas bind:this={canvas} width={WIDTH} height={HEIGHT} style="width:60px;height:69px" aria-hidden="true"></canvas>
{:else}
  <Icon name="mayor" size="lg" />
{/if}
