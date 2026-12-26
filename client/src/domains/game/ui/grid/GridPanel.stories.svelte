<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import type { GridMeta, ResourceChanges } from "../../session/protocol";
  import type { GridBuilding } from "../../state/grid";
  import GridPanel from "./GridPanel.svelte";

  const { Story } = defineMeta({
    title: "Game/Grid panel",
    component: GridPanel,
    tags: ["autodocs"],
  });

  const building = (id: number, type: string, level: number, power: number, housing = 0): GridBuilding => ({
    id,
    tile: id,
    coords: { col: 14 + ((id * 3) % 7), row: 9 + ((id * 2) % 5) },
    type,
    level,
    power,
    housing,
    on: true,
    short: false,
    cutOff: false,
  });

  const SUPPLY = 4;
  const SETTLEMENTS = 1;
  const BUILDINGS = [
    building(3, "solar_plant", 1, 3),
    building(0, "mine", 2, -2),
    building(1, "water_pump", 1, -1),
    building(2, "mine", 3, -3),
    building(4, "mine", 1, -1),
    building(5, "habitat", 1, -1, 2000),
  ];

  /** The grid of some buildings, settled as the simulation does: the story's stand-in for its forecast. */
  const settled = (buildings: readonly GridBuilding[], coming = 0) => {
    const made = buildings.filter(({ on, power }) => on && power > 0).reduce((sum, { power }) => sum + power, SUPPLY);
    let left = made - SETTLEMENTS;
    let demand = SETTLEMENTS;
    const served = buildings.map((building) => {
      if (!building.on || building.power > 0) {
        return { ...building, short: false };
      }
      demand -= building.power;
      const short = left + building.power < 0;
      left += short ? 0 : building.power;
      return { ...building, short };
    });
    const short = served.filter((building) => building.short).map(({ id }) => id);
    const grid: GridMeta = { supply: made, demand, settlements: SETTLEMENTS, coming, short, dark: [] };
    return { grid, buildings: served };
  };
</script>

<script lang="ts">
  let playing = $state.raw<readonly GridBuilding[]>(BUILDINGS);
  const played = $derived(settled(playing));
</script>

{#snippet panel(props: {
  grid: GridMeta;
  buildings: readonly GridBuilding[];
  outposts?: ResourceChanges;
  unavailable?: string;
})}
  <!-- stands in for the map, which the panel's glass lets show through -->
  <div
    class="flex justify-end bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] p-8"
  >
    <GridPanel
      {...props}
      onSwitch={(ids, on) =>
        (playing = playing.map((building) => (ids.includes(building.id) ? { ...building, on } : building)))}
      onShow={() => {}}
      onClose={() => {}}
    />
  </div>
{/snippet}

<!-- What a turn that cannot end opens. Its switches work, "Balance for me" too. -->
<Story name="Short" asChild>
  {@render panel(played)}
</Story>

<Story name="Balanced" asChild>
  {@render panel(settled(BUILDINGS.slice(0, 3), -2))}
</Story>

<!-- The works under way will ask for more than there is: said before they are finished. -->
<Story name="Short once works finish" asChild>
  {@render panel(settled(BUILDINGS.slice(0, 3), -5))}
</Story>

<!-- Its settlements alone ask for more than there is: they have no switch, and the turn ends all the same. -->
<Story name="Settlements in the dark" asChild>
  {@render panel({
    grid: { supply: 4, demand: 6, settlements: 6, coming: 0, short: [], dark: [1] },
    buildings: [{ ...BUILDINGS[1], on: false }],
  })}
</Story>

<!-- Its outposts on their own line, and one of them out of supply: it draws nothing until it is back. -->
<Story name="With outposts" asChild>
  {@render panel({
    grid: { supply: 7, demand: 4, settlements: 1, coming: 0, short: [], dark: [] },
    buildings: [
      BUILDINGS[0],
      BUILDINGS[1],
      building(6, "extraction_node", 1, -1),
      { ...building(7, "logistics_node", 2, -2), cutOff: true },
    ],
    outposts: { credits: -2, electricity: -1 },
  })}
</Story>

<Story name="Nothing built" asChild>
  {@render panel(settled([]))}
</Story>

<Story name="While a turn resolves" asChild>
  {@render panel({ ...settled(BUILDINGS), unavailable: "Wait for the turn to resolve" })}
</Story>
