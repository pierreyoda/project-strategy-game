<script lang="ts">
  import type { Resource } from "../../resources";
  const { resource }: { resource: Resource | "population" } = $props();
  const shapes = {
    population: "M12 3 16 5V10L12 12 8 10V5ZM5 20V16L12 13 19 16V20ZM2 9 6 7V11L2 13ZM22 9 18 7V11L22 13Z",
    credits: "M12 1 22 7V17L12 23 2 17V7ZM12 5 6 8.5V15.5L12 19 18 15.5V8.5ZM12 8 16 12 12 16 8 12Z",
    water: "M12 1 20 13V18L15 22H9L4 18V13ZM12 8 7 15V17L12 20Z",
    food: "M12 1 15 5 12 9 9 5ZM4 5 10.8 9V14L4 10ZM20 5 13.2 9V14L20 10ZM4 13 10.8 17V22L4 18ZM20 13 13.2 17V22L20 18Z",
    electricity: "M13 1H21L14 10H20L6 23 10 14H4Z",
    metals: "M9 4H15L18 11H6ZM4 13H10L12 20H1ZM14 13H20L23 20H12.8Z",
    oil: "M5 3H19V6H5ZM5 8H19V16H5ZM12 8.5 9.5 13 12 15.5 14.5 13ZM5 18H19V21H5Z",
    uranium: "M7 3H17L14 9H10ZM9 12 7 16 9 20H1L5 12ZM15 12 19 12 23 20H15L17 16ZM12 10 15 12 15 15 12 17 9 15 9 12Z",
    small_arms: "M2 8 5 3 8 8V17H2ZM10 8 13 3 16 8V17H10ZM18 8 21 3 23 8V17H18ZM2 19H23V22H2Z",
    vehicles: "M2 8 8 4H16L22 8 19 14H5ZM1 16H23L20 21H4ZM6 18V19H18V18Z",
  };
</script>

<svg viewBox="-2 -2 28 28" width="100%" height="100%" fill="currentColor" aria-hidden="true">
  <path fill-rule="evenodd" d={shapes[resource]} />
</svg>
