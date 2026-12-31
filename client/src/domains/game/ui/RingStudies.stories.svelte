<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LandfallInspection from "./LandfallInspection.svelte";
  const { Story } = defineMeta({ title: "Game/Settlement Ring/On the map", parameters: { layout: "fullscreen" } });
</script>

<Story
  name="Landfall"
  asChild
  play={async ({ canvasElement, userEvent }) => {
    const summary = canvasElement.querySelector<HTMLDetailsElement>("details.ring");
    if (summary && !summary.open) await userEvent.click(summary.querySelector("summary")!);
  }}
>
  <LandfallInspection page="districts" />
</Story>
