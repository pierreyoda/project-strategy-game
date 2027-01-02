<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { expect, fn, userEvent, within } from "storybook/test";

  import { nationColor } from "../../nations";
  import {
    type Discoveries,
    type DiscoveryReport as Report,
    afterReport,
    discoveryReportOf,
  } from "../../state/research";
  import DiscoveryReport from "./DiscoveryReport.svelte";
  import { idle, learned, midway, technologies, templates } from "./researchSamples";

  const named = (name: string) => technologies.find((technology) => technology.name === name)!;
  const alone = (name: string): Report => ({ technology: named(name), place: 1, count: 1, next: null });

  const { Story } = defineMeta({
    title: "Game/Research/Discovery report",
    component: DiscoveryReport,
    tags: ["autodocs"],
    parameters: { layout: "fullscreen" },
    args: {
      report: alone("Assembly lines"),
      research: midway,
      templates,
      turn: 42,
      tint: nationColor(0),
      onTree: fn(),
      onPick: fn(),
      onClose: fn(),
    },
  });
</script>

<script lang="ts">
  let together = $state.raw<Discoveries>({ technologies: ["Assembly lines", "Irrigation"].map(named), read: 0 });
  const report = $derived(discoveryReportOf(together));
</script>

{#snippet onScreen(args: ComponentProps<typeof DiscoveryReport>)}
  <!-- stands in for the map -->
  <div class="h-170 bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)]">
    <DiscoveryReport {...args} />
  </div>
{/snippet}

<Story
  name="Better building"
  template={onScreen}
  play={async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole("dialog", { name: "Assembly lines" })).toHaveTextContent("12 → 22");
    await userEvent.click(canvas.getByRole("button", { name: "See the tree" }));
    await expect(args.onTree).toHaveBeenCalledWith("assembly_lines");
    await userEvent.click(canvas.getByRole("button", { name: "Continue" }));
    await expect(args.onClose).toHaveBeenCalledOnce();
  }}
/>
<!-- With nothing queued, no turn ends before something is: the button leads there. -->
<Story
  name="New division, nothing queued"
  args={{ report: alone("Motorization"), research: idle }}
  template={onScreen}
  play={async ({ canvasElement, args }) => {
    await userEvent.click(within(canvasElement).getByRole("button", { name: "Pick research" }));
    await expect(args.onPick).toHaveBeenCalledOnce();
  }}
/>
<!-- A bonus has no picture: its icon stands for it. -->
<Story name="Bonus for the whole nation" args={{ report: alone("Central bank") }} template={onScreen} />
<!-- One window after the other, the button saying what the next one is of. -->
<Story
  name="Two at once"
  asChild
  play={async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole("dialog", { name: "Assembly lines" })).toHaveTextContent("1 of 2");
    await userEvent.click(canvas.getByRole("button", { name: "Next: Irrigation" }));
    await expect(canvas.getByRole("dialog", { name: "Irrigation" })).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Continue" })).toBeVisible();
    together = { ...together, read: 0 };
  }}
>
  <div class="h-170 bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)]">
    {#if report}
      {#key report}
        <DiscoveryReport
          {report}
          research={midway}
          {templates}
          turn={42}
          tint={nationColor(0)}
          onTree={() => {}}
          onPick={() => {}}
          onClose={() => (together = afterReport(together))}
        />
      {/key}
    {/if}
  </div>
</Story>
<!-- The last of them all. -->
<Story
  name="Nothing left to learn"
  args={{ report: alone("Total mobilization"), research: learned, turn: 212 }}
  template={onScreen}
/>
