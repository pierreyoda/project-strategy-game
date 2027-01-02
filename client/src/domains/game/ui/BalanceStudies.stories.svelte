<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LandfallInspection from "./LandfallInspection.svelte";
  const { Story } = defineMeta({ title: "Game/Settlement Balance/On the map", parameters: { layout: "fullscreen" } });
</script>

<Story name="Landfall" asChild><LandfallInspection page="balance" /></Story>
