<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { expect, waitFor } from "storybook/test";

  import { lockOn } from "../../state/research";
  import { researchOfNone, worldOf } from "../../state/testWorld";
  import OrderButton from "../building/OrderButton.svelte";
  import { giveResearchAccess } from "./access";
  import LockedOrder from "./LockedOrder.svelte";

  const { Story } = defineMeta({
    title: "Game/Research/Locked order",
    component: LockedOrder,
    tags: ["autodocs"],
    parameters: { layout: "centered" },
  });
</script>

<script lang="ts">
  let own = $state.raw(researchOfNone({ queue: ["census"] }));
  const { meta } = $derived(worldOf(1, { research: own }, [{}]));
  const lock = $derived(lockOn(meta, { type: "building", template: "mine", level: 2 }) ?? undefined);

  // as the game gives it to its panels
  giveResearchAccess({
    get research() {
      return { technologies: meta.technologies, own };
    },
    order: (queue) => {
      own = { ...own, queue: [...queue] };
      return Promise.resolve();
    },
    show: () => {},
  });
</script>

<!-- A level nobody taught the nation yet: what it needs, how long that takes, and the queue a click away. -->
<!-- `asChild`: the story is the markup below, not what the button says given it as children -->
<Story
  name="Queue what it needs"
  asChild
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByRole("button", { name: /Level 2/ })).toBeDisabled();
    await userEvent.hover(canvas.getByRole("group", { name: "" }));
    await userEvent.click(await canvas.findByRole("button", { name: "Queue it" }));
    // the focus goes back to the order, whose tooltip fades in again
    await waitFor(() => expect(canvas.getByText("Being researched")).toBeVisible());
  }}
>
  <OrderButton
    label="Level 2"
    icon="upgrade"
    variant="primary"
    cost={{ credits: 300 }}
    turns={4}
    {lock}
    lacking={[{ resource: "credits", missing: 60, turns: 5, noRoom: false }]}
  />
</Story>
