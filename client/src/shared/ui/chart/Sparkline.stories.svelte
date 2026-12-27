<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import Sparkline from "./Sparkline.svelte";

  const points = Array.from({ length: 30 }, (_, turn) => ({
    x: turn - 29,
    y: turn < 13 ? 1000 : 1000 + 340 * 0.92 ** (turn - 13),
  }));

  const { Story } = defineMeta({
    title: "UI/Sparkline",
    component: Sparkline,
    tags: ["autodocs"],
    args: { points, x: [-29, 0], y: [900, 1400], reference: 1000, color: "var(--color-resource-metals)" },
  });
</script>

<Story name="Against a reference" />

<Story name="A single point" args={{ points: [{ x: 0, y: 1000 }], y: [900, 1100] }} />
