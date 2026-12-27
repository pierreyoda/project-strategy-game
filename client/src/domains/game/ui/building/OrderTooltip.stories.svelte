<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { expect } from "storybook/test";

  import type { ResourceStock, StoredResource } from "../../resources";
  import type { Deal, ResourceAmounts } from "../../session/protocol";
  import { linesOf } from "../../state/market";
  import { lackingOf } from "../../state/stocks";
  import { marketWith } from "../../state/testWorld";
  import { giveMarketAccess } from "../market/access";
  import OrderButton from "./OrderButton.svelte";
  import OrderTooltip from "./OrderTooltip.svelte";

  const { Story } = defineMeta({
    title: "Game/Market/Buy what is missing",
    component: OrderTooltip,
    tags: ["autodocs"],
    parameters: { layout: "centered" },
  });

  const stock = (quantity: number, income: number, limit: number | null = null): ResourceStock => ({
    quantity,
    income,
    depletion: 0,
    limit,
  });
  const market = marketWith();
</script>

<script lang="ts">
  let stocks = $state.raw<Record<StoredResource, ResourceStock>>({
    credits: stock(600, 10),
    water: stock(860, 0),
    food: stock(512, 0),
    metals: stock(38, 2),
    oil: stock(60, 0, 100),
    uranium: stock(0, 0),
    small_arms: stock(0, 0, 3000),
    vehicles: stock(0, 0, 30),
  });

  // as the game gives it to its panels
  giveMarketAccess({
    market,
    get stocks() {
      return stocks;
    },
    trade: (deal: Deal) => {
      const after = { ...stocks };
      for (const { resource, amount, cost } of linesOf(market, deal)) {
        after[resource] = { ...after[resource], quantity: after[resource].quantity + amount };
        after.credits = { ...after.credits, quantity: after.credits.quantity - cost };
      }
      stocks = after;
      return Promise.resolve();
    },
  });
</script>

{#snippet order(label: string, cost: ResourceAmounts)}
  <OrderButton {label} icon="plus" variant="primary" {cost} turns={3} lacking={lackingOf(cost, stocks)} />
{/snippet}

<!-- Metals are missing, and there are credits enough for both: once bought, the order is there to be given. -->
<Story
  name="Goods missing"
  asChild
  play={async ({ canvas, userEvent }) => {
    const mine = canvas.getByRole("button", { name: /Build a mine/ });
    await expect(mine).toBeDisabled();
    await userEvent.hover(canvas.getByRole("group", { name: "" }));
    await userEvent.click(await canvas.findByRole("button", { name: /Buy 70 metals/ }));
    await expect(mine).toBeEnabled();
    await expect(mine).toHaveFocus();
  }}
>
  {@render order("Build a mine", { credits: 200, metals: 100 })}
</Story>

<!-- Credits are missing: what is sold for them is the good it takes the smallest share of. -->
<Story
  name="Credits missing"
  asChild
  play={async ({ canvas, userEvent }) => {
    await userEvent.hover(canvas.getByRole("group", { name: "" }));
    await expect(await canvas.findByRole("button", { name: /Sell/ })).toBeVisible();
  }}
>
  {@render order("Lay a road", { credits: 620 })}
</Story>

<!-- Too dear for now: the market only makes it come sooner. -->
<Story
  name="Too dear yet"
  asChild
  play={async ({ canvas, userEvent }) => {
    await userEvent.hover(canvas.getByRole("group", { name: "" }));
    await expect(await canvas.findByRole("button", { name: /Buy 70 metals/ })).toBeDisabled();
    await expect(canvas.getByText(/The market brings it down to/)).toBeVisible();
  }}
>
  {@render order("Build a workshop", { credits: 350, metals: 100 })}
</Story>

<!-- Two goods at once, for a division. -->
<Story
  name="Several goods missing"
  asChild
  play={async ({ canvas, userEvent }) => {
    await userEvent.hover(canvas.getByRole("group", { name: "" }));
    await expect(await canvas.findByRole("button", { name: /Buy what is missing/ })).toBeVisible();
  }}
>
  {@render order("Raise", { credits: 100, small_arms: 800, vehicles: 1 })}
</Story>
