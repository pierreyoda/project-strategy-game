<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { expect, fn } from "storybook/test";

  import { lackingOf } from "../../state/stocks";
  import { THIN_STOCKS } from "../tile/tileSamples";
  import OrderButton from "./OrderButton.svelte";

  const cost = { credits: 450, metals: 250 };
  const { Story } = defineMeta({
    title: "Game/Building/Order button",
    component: OrderButton,
    tags: ["autodocs"],
    args: { label: "Level 3", icon: "upgrade", variant: "primary", cost, turns: 5, onclick: fn() },
    parameters: { layout: "centered" },
  });
</script>

<Story
  name="Paid for"
  play={async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button"));
    await expect(args.onclick).toHaveBeenCalledOnce();
  }}
/>

<!-- Greyed, it says what is missing, and in how many turns there is enough at this turn's income. -->
<Story
  name="Not enough yet"
  args={{ lacking: lackingOf(cost, THIN_STOCKS) }}
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByRole("button")).toBeDisabled();
    await userEvent.hover(canvas.getByRole("button").parentElement!);
    await expect(await canvas.findByText("in 12 turns")).toBeVisible();
    await expect(canvas.getByText("in 44 turns")).toBeVisible();
  }}
/>

<!-- One thing missing, a turn away. -->
<Story
  name="A turn away"
  args={{ cost: { credits: 270 }, lacking: lackingOf({ credits: 270 }, THIN_STOCKS) }}
  play={async ({ canvas, userEvent }) => {
    await userEvent.hover(canvas.getByRole("button").parentElement!);
    await expect(await canvas.findByText("in 1 turn")).toBeVisible();
  }}
/>

<!-- None of it coming in, or more than there is room for: no number of turns makes up for that. -->
<Story
  name="Never enough"
  args={{
    cost: { uranium: 5, small_arms: 3000 },
    lacking: lackingOf({ uranium: 5, small_arms: 3000 }, THIN_STOCKS),
  }}
  play={async ({ canvas, userEvent }) => {
    await userEvent.hover(canvas.getByRole("button").parentElement!);
    await expect(await canvas.findByText("none coming in")).toBeVisible();
    await expect(canvas.getByText("no room for it")).toBeVisible();
  }}
/>

<!-- While a turn resolves, which comes before what it costs. -->
<Story name="Waiting" args={{ unavailable: "Wait for the turn to resolve", lacking: lackingOf(cost, THIN_STOCKS) }} />
