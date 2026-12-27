<script lang="ts">
  import { Icon, type LucideProps } from "@lucide/svelte";

  const props: LucideProps = $props();
</script>

<Icon
  {...props}
  icon={{
    name: "armored-carrier",
    node: [
      ["path", { d: "M1.5 13l1-5H15l3 3 4.5 1-1.5 3H3z M6 8l1-3.5h5L13.5 8 M12 4.5h7 M6 11.5h3 M13 11.5h1" }],
      ["circle", { cx: 5.5, cy: 17.25, r: 2.25 }],
      ["circle", { cx: 12, cy: 17.25, r: 2.25 }],
      ["circle", { cx: 18.5, cy: 17.25, r: 2.25 }],
    ],
  }}
/>
