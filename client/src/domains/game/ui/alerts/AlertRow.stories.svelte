<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { fn, userEvent, within } from "storybook/test";

  import AlertRow from "./AlertRow.svelte";
  import { ATTACKED, FULL, FULL_EVERYWHERE, LOW, MANY, NONE_LEFT } from "./alertSamples";

  const { Story } = defineMeta({
    title: "Game/Alerts",
    component: AlertRow,
    tags: ["autodocs"],
    args: {
      open: { panels: [], settlement: null, page: "districts", unit: null, tile: null },
      onFollow: fn(),
      onPutAway: fn(),
    },
    parameters: { layout: "fullscreen" },
  });

  type Play = { canvasElement: HTMLElement };
  /** Point at an alert, for its card. */
  const explain =
    (name: RegExp) =>
    async ({ canvasElement }: Play) => {
      await userEvent.hover(within(canvasElement).getByRole("button", { name }));
    };
</script>

<!-- stands in for the map, which stays in sight around them -->
{#snippet over(args: ComponentProps<typeof AlertRow>, width: string)}
  <div
    class="h-90 bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] pt-2"
    style:width
  >
    <AlertRow {...args} />
  </div>
{/snippet}
{#snippet wide(args: ComponentProps<typeof AlertRow>)}{@render over(args, "100%")}{/snippet}
{#snippet narrow(args: ComponentProps<typeof AlertRow>)}{@render over(args, "335px")}{/snippet}

<!-- What the default script raises: amber, an outline, for what soon goes wrong. -->
<Story name="Electricity is low" args={{ alerts: [LOW] }} template={wide} play={explain(/low/)} />

<!-- Red and filled for what goes wrong now. It glows three times as it appears, and cannot be put away. -->
<Story name="No more electricity" args={{ alerts: [NONE_LEFT, FULL] }} template={wide} play={explain(/No more/)} />

<!-- Several settlements, one icon: their number on it, and a click for each. -->
<Story name="Population full" args={{ alerts: [LOW, FULL] }} template={wide} play={explain(/full/)} />

<!-- With the first settlement open, the next click goes to the second. -->
<Story
  name="Between two settlements"
  args={{ alerts: [FULL], open: { panels: [], settlement: 1, page: "people", unit: null, tile: null } }}
  template={wide}
  play={explain(/full/)}
/>

<!-- The card lists the first of them and counts the others. -->
<Story name="Many places" args={{ alerts: [FULL_EVERYWHERE] }} template={wide} play={explain(/full/)} />

<!-- The most pressing first; blue is for what could be done, not for a problem. -->
<Story name="Nine at once" args={{ alerts: MANY }} template={wide} />

<!-- What a settlement open in a window 800 pixels wide leaves: they go on to a second line. -->
<Story name="In a narrow window" args={{ alerts: MANY }} template={narrow} />

<!-- After a rival's turn: a click goes from one division to the next. -->
<Story name="Divisions attacked" args={{ alerts: [ATTACKED, LOW] }} template={wide} play={explain(/attacked/)} />
