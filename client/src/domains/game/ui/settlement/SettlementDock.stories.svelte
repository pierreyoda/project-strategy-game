<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { expect, fn, userEvent, within } from "storybook/test";

  import { YOU } from "../tile/tileSamples";
  import SettlementDock from "./SettlementDock.svelte";
  import { LANDFALL, RING, TASKMASTER, TOWN } from "./settlementSamples";

  const { Story } = defineMeta({
    title: "Game/Settlement dock",
    component: SettlementDock,
    tags: ["autodocs"],
    args: {
      settlement: LANDFALL,
      // no map to picture the ground of: the terrain's colours stand in for it
      picture: null,
      viewer: YOU.nation,
      tint: YOU.color,
      onPick: fn(),
      onBuild: fn(),
      onDistrict: fn(),
      onUpgrade: fn(),
      onSwitch: fn(),
      onDemolish: fn(),
      onRaise: fn(),
      onDivision: fn(),
      onLocate: fn(),
      onClose: fn(),
    },
    parameters: { layout: "fullscreen" },
  });
</script>

<!-- along the left edge, the height of what the toolbar leaves of the game's window -->
{#snippet docked(args: ComponentProps<typeof SettlementDock>)}
  <div class="h-[852px] bg-[#3d5236]">
    <SettlementDock {...args} />
  </div>
{/snippet}

<Story
  name="A building in hand"
  args={{ inHand: RING[1], inspecting: true }}
  template={docked}
  play={async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    const mine = canvas.getByRole("button", { name: /^Mine, level 2, tile 17, 9/i });
    await expect(mine).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(mine);
    await expect(args.onPick).toHaveBeenCalledWith(RING[1].details.index);
  }}
/>

<Story name="The settlement itself" args={{ inHand: RING[0] }} template={docked} />

<!-- What events changed for a while shows whatever page is open. -->
<Story
  name="Changed by events for a while"
  args={{
    inHand: RING[0],
    settlement: {
      ...LANDFALL,
      lasting: [
        {
          title: "No room left",
          settlement: LANDFALL.id,
          turns: 12,
          effects: [
            { figure: "housing", of: null, percent: 10, units: 0 },
            { figure: "taxes", of: null, percent: -25, units: 0 },
          ],
        },
        {
          title: "The lights are flickering",
          settlement: null,
          turns: 1,
          effects: [
            { figure: "production", of: "credits", percent: -15, units: 0 },
            { figure: "production", of: "metals", percent: -15, units: 0 },
          ],
        },
      ],
    },
  }}
  template={docked}
/>

<!-- The choices are longer than the dock: they scroll, under its header. -->
<Story name="A free district" args={{ inHand: RING[2] }} template={docked} />

<!-- The tiles next to it all taken, its districts go on to those around them, on nobody's land as well. -->
<Story name="Its second ring open" args={{ settlement: TOWN, inHand: TOWN.ring[7] }} template={docked} />

<Story
  name="Without electricity"
  args={{ settlement: { ...LANDFALL, dark: true }, inHand: RING[4] }}
  template={docked}
/>

<!-- What it makes and takes next turn, building by building. -->
<Story
  name="Balance"
  args={{ inHand: RING[0] }}
  template={docked}
  play={async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole("button", { name: "Balance" }));
  }}
/>

<!-- Who lives there, what they need, and what the settlement can be raised to. -->
<Story
  name="People"
  args={{ inHand: RING[0] }}
  template={docked}
  play={async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole("button", { name: "People" }));
  }}
/>

<!-- What it raises out of its people. -->
<Story
  name="Divisions"
  args={{ inHand: RING[0] }}
  template={docked}
  play={async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole("button", { name: "Divisions" }));
  }}
/>

<!-- Who runs it, and what their traits change of it. -->
<Story
  name="Mayor"
  args={{ inHand: RING[0] }}
  template={docked}
  play={async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole("button", { name: "Mayor" }));
  }}
/>

<!-- One that costs the settlement something, and changes nearly all it makes. -->
<Story
  name="A mayor with a flaw"
  args={{ settlement: { ...LANDFALL, mayor: TASKMASTER }, inHand: RING[0] }}
  template={docked}
  play={async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole("button", { name: "Mayor" }));
  }}
/>

<Story
  name="Without a mayor"
  args={{ settlement: { ...LANDFALL, mayor: null }, inHand: RING[0] }}
  template={docked}
  play={async ({ canvasElement }) => {
    await expect(within(canvasElement).queryByRole("button", { name: "Mayor" })).toBeNull();
  }}
/>

<Story
  name="Long name and crowded balance"
  args={{
    settlement: {
      ...LANDFALL,
      name: "Glasswater",
      balance: {
        ...LANDFALL.balance,
        total: { ...LANDFALL.balance.total, oil: 10, uranium: 4, small_arms: 1200, vehicles: 17 },
      },
    },
    inHand: RING[1],
    inspecting: true,
  }}
  template={docked}
/>
