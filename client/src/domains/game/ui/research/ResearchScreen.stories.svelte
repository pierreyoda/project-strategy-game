<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { expect, fn, waitFor } from "storybook/test";

  import type { ResearchView } from "../../state/research";
  import { atStart, idle, learned, midway, templates } from "./researchSamples";
  import ResearchScreen from "./ResearchScreen.svelte";

  const { Story } = defineMeta({
    title: "Game/Research/Screen",
    component: ResearchScreen,
    tags: ["autodocs"],
    args: { research: midway, templates, turn: 37, fromPeople: 5, onResearch: fn(), onClose: fn() },
    parameters: { layout: "fullscreen" },
  });
</script>

<script lang="ts">
  let research = $state.raw<ResearchView>(midway);
</script>

<!-- As the game wires it: a click researches a technology with all it needs, Shift and a click put it last. -->
<!-- `asChild`: the story is the markup below, not the screen given it as children -->
<Story
  name="Mid game"
  asChild
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByRole("button", { name: /^Power grid.*Being researched 3 turns.*28 \/ 50/ })).toBeVisible();
    await expect(canvas.getByRole("button", { name: /^Deep drilling.*45\.5 \/ 130/ })).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: /^Motorization/ }));
    await expect(canvas.getByRole("button", { name: /^Motorization.*Being researched.*0 \/ 50/ })).toBeVisible();
    // what was put into the other one stays
    await expect(canvas.getByRole("button", { name: /^Power grid.*Queued.*28 \/ 50/ })).toBeVisible();
    await userEvent.keyboard("{Shift>}");
    await userEvent.click(canvas.getByRole("button", { name: /^Central bank/ }));
    await userEvent.keyboard("{/Shift}");
    await expect(canvas.getByRole("button", { name: /^Central bank.*Queued/ })).toBeVisible();
    await userEvent.click(canvas.getAllByRole("button", { name: "Take Power grid out of the queue" })[0]);
    await expect(canvas.getByRole("button", { name: /^Automation.*Needs others first/ })).toBeVisible();
  }}
>
  <div class="h-[836px]">
    <ResearchScreen
      {research}
      {templates}
      turn={37}
      fromPeople={5}
      onResearch={(queue) => (research = { ...research, own: { ...research.own, queue } })}
      onClose={() => {}}
    />
  </div>
</Story>

<!-- The first turn: a point comes every other turn. -->
<Story name="Start" asChild>
  <div class="h-[836px]">
    <ResearchScreen research={atStart} {templates} turn={1} fromPeople={0.8} onResearch={() => {}} onClose={() => {}} />
  </div>
</Story>

<!-- Nothing in the queue: what is made goes to waste, and the screen says so. -->
<Story name="Empty queue" asChild>
  <div class="h-[836px]">
    <ResearchScreen research={idle} {templates} turn={37} fromPeople={5} onResearch={() => {}} onClose={() => {}} />
  </div>
</Story>

<!-- Nothing left to learn. -->
<Story name="Everything known" asChild>
  <div class="h-[836px]">
    <ResearchScreen
      research={learned}
      {templates}
      turn={260}
      fromPeople={18.5}
      onResearch={() => {}}
      onClose={() => {}}
    />
  </div>
</Story>

<!-- While a turn resolves: everything can be read, nothing picked. -->
<Story
  name="Waiting"
  args={{ unavailable: "Wait for the turn to resolve" }}
  play={async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: /^Motorization/ }));
    await expect(args.onResearch).not.toHaveBeenCalled();
  }}
/>

<!-- Smaller cards in a window of 1280 by 800, where the whole tree still fits. -->
<Story name="Laptop" asChild>
  <div class="h-[736px] w-[1280px]">
    <ResearchScreen research={midway} {templates} turn={37} fromPeople={5} onResearch={() => {}} onClose={() => {}} />
  </div>
</Story>

<!-- Smaller cards as well in one that is wide but short: none of the tree is out of sight. -->
<Story
  name="Short window"
  asChild
  play={async ({ canvas }) => {
    const board = canvas.getByRole("button", { name: /^Optics/ }).closest(".board");
    await waitFor(() => expect(board?.scrollHeight).toBe(board?.clientHeight));
  }}
>
  <div class="h-[749px] w-[1440px]">
    <ResearchScreen research={midway} {templates} turn={37} fromPeople={5} onResearch={() => {}} onClose={() => {}} />
  </div>
</Story>

<!-- A small window: the tree scrolls, and opens on what is being researched. -->
<Story
  name="Small window"
  asChild
  play={async ({ canvas }) => {
    const current = canvas.getByRole("button", { name: /^Power grid.*Being researched/ });
    await waitFor(() => expect(current.getBoundingClientRect().left).toBeGreaterThan(200));
  }}
>
  <div class="h-[560px] w-[900px]">
    <ResearchScreen research={midway} {templates} turn={37} fromPeople={5} onResearch={() => {}} onClose={() => {}} />
  </div>
</Story>
