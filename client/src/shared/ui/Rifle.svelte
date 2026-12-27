<script lang="ts">
  import { Icon, type LucideProps } from "@lucide/svelte";

  const props: LucideProps = $props();
</script>

<Icon
  {...props}
  icon={{
    name: "rifle",
    node: [
      [
        "path",
        {
          transform: "rotate(-45 12 12)",
          d: "M-1 9h6l2-1h12v4H6l-7 2z M19 10h6 M18 8V6 M8 8V6.8h3 M8 12l-2 5h2.5l2-5 M12 12q0 4 2 6l3-1.5Q15 14 15 12",
        },
      ],
    ],
  }}
/>
