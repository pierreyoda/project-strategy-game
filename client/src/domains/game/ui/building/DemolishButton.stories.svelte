<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { expect, fn } from "storybook/test";

  import DemolishButton from "./DemolishButton.svelte";

  const { Story } = defineMeta({
    title: "Game/Building/Demolish button",
    component: DemolishButton,
    tags: ["autodocs"],
    args: { onDemolish: fn() },
  });
</script>

<Story
  name="Asks first"
  play={async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Demolish" }));
    await expect(args.onDemolish).not.toHaveBeenCalled();
    // anything else takes the question back
    await userEvent.tab();
    await userEvent.click(canvas.getByRole("button", { name: "Demolish" }));
    await userEvent.click(canvas.getByRole("button", { name: "Confirm" }));
    await expect(args.onDemolish).toHaveBeenCalledOnce();
  }}
/>

<Story
  name="Asking"
  play={async ({ canvas, userEvent }) => userEvent.click(canvas.getByRole("button", { name: "Demolish" }))}
/>

<!-- While a turn resolves. -->
<Story name="Waiting" args={{ unavailable: "Wait for the turn to resolve" }} />
