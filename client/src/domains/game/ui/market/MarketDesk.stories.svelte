<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { expect, fn } from "storybook/test";

  import type { ResourceStock, StoredResource } from "../../resources";
  import type { Deal } from "../../session/protocol";
  import { dealWithin, withLots } from "../../state/market";
  import { marketWith } from "../../state/testWorld";
  import MarketDesk from "./MarketDesk.svelte";

  /** What a price pushed to `peak` on turn `from` was over the last ones: it eases back by a twentieth a turn. */
  const eased = (peak: number, from: number) =>
    Array.from({ length: 29 }, (_, turn) =>
      turn < from ? 1000 : Math.round(1000 + (peak - 1000) * 0.95 ** (turn - from)),
    );

  const market = marketWith({
    metals: { past: eased(1160, 9), rate: 1055, room: 65_000 },
    oil: { past: eased(860, 16), rate: 928, room: 12 },
    uranium: { past: eased(1000, 0) },
    small_arms: { past: eased(1000, 0), room: 1200 },
    vehicles: { past: eased(1340, 24), rate: 1270, room: 18 },
  });
  const stock = (quantity: number, limit: number | null = null): ResourceStock => ({
    quantity,
    income: 0,
    depletion: 0,
    limit,
  });
  const stocks: Record<StoredResource, ResourceStock> = {
    credits: stock(1240),
    water: stock(860),
    food: stock(512),
    metals: stock(30),
    oil: stock(88, 100),
    uranium: stock(4),
    small_arms: stock(1800, 3000),
    vehicles: stock(12, 30),
  };

  const { Story } = defineMeta({
    title: "Game/Market/Trading desk",
    component: MarketDesk,
    tags: ["autodocs"],
    args: { market, stocks, deal: {}, onLots: fn(), onDeal: fn(), onClose: fn() },
    parameters: { layout: "fullscreen" },
  });
</script>

<script lang="ts">
  let deal = $state.raw<Deal>({ metals: 7, oil: -4 });
</script>

<!-- As the game wires it: buy, sell, type an amount in, and look into a good by picking its line. -->
<!-- `asChild`: the story is the markup below, not the desk given it as children -->
<Story
  name="Making a deal up"
  asChild
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByText("Buy 70 metals")).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: "Buy more Vehicles" }));
    await expect(canvas.getByText("Buy 1 vehicle")).toBeVisible();
    const metals = canvas.getByRole("textbox", { name: /^Metals in this deal/ });
    await userEvent.clear(metals);
    await userEvent.type(metals, "-24");
    await expect(canvas.getByText("Sell 20 metals")).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Make the deal" })).toBeEnabled();
  }}
>
  <div class="h-[820px]">
    <MarketDesk
      {market}
      {stocks}
      {deal}
      onLots={(resource, lots) => (deal = dealWithin(market, withLots(deal, resource, lots), stocks))}
      onDeal={() => (deal = {})}
      onClose={() => {}}
    />
  </div>
</Story>

<!-- Nothing in the deal yet. -->
<Story name="Empty" />

<!-- More than the credits there are: it says how many are missing. -->
<Story
  name="Out of credits"
  args={{ deal: { metals: 20, small_arms: -5 } }}
  play={async ({ args, canvas }) => {
    await expect(canvas.getByText(/credits short/)).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Make the deal" })).toBeDisabled();
    await expect(args.onDeal).not.toHaveBeenCalled();
  }}
/>

<!-- Everything there is room for, and everything held: no further either way. -->
<Story
  name="At the limits"
  args={{ deal: { oil: 2, uranium: -4 } }}
  play={async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Buy more Oil" })).toBeDisabled();
    await expect(canvas.getByRole("button", { name: "Sell more Uranium" })).toBeDisabled();
  }}
/>

<!-- The first turn of a game: no price has a past. -->
<Story name="First turn" args={{ market: marketWith() }} />

<!-- While a turn resolves, no deal is made. -->
<Story name="Waiting" args={{ deal: { metals: 7 }, unavailable: "Wait for the turn to resolve" }} />

<!-- On a small window, the deal goes under the goods and stays in sight. -->
<Story name="Narrow" asChild>
  <div class="h-[720px] w-[640px]">
    <MarketDesk
      {market}
      {stocks}
      deal={{ metals: 7, oil: -4 }}
      onLots={() => {}}
      onDeal={() => {}}
      onClose={() => {}}
    />
  </div>
</Story>
