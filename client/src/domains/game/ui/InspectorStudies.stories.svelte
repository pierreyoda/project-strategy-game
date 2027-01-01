<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LandfallInspection from "./LandfallInspection.svelte";
  const { Story } = defineMeta({ title: "Game/Inspector bar/On the map", parameters: { layout: "fullscreen" } });
</script>

<Story name="Landfall" asChild><LandfallInspection /></Story>
