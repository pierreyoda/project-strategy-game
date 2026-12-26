<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { expect, fn } from "storybook/test";

  import ConfirmButton from "./ConfirmButton.svelte";

  const { Story } = defineMeta({
    title: "Game/Building/Confirm button",
    component: ConfirmButton,
    tags: ["autodocs"],
    args: { label: "Demolish", icon: "demolish", warning: "Nothing is paid back", onConfirm: fn() },
  });
</script>

<Story
  name="Asks first"
  play={async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Demolish" }));
    await expect(args.onConfirm).not.toHaveBeenCalled();
    // anything else takes the question back
    await userEvent.tab();
    await userEvent.click(canvas.getByRole("button", { name: "Demolish" }));
    await userEvent.click(canvas.getByRole("button", { name: "Confirm" }));
    await expect(args.onConfirm).toHaveBeenCalledOnce();
  }}
/>

<!-- What is lost stays there until it is answered, wherever the pointer goes. -->
<Story
  name="Asking"
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Demolish" }));
    const confirm = canvas.getByRole("button", { name: "Confirm" });
    await userEvent.unhover(confirm);
    await expect(canvas.getByRole("tooltip")).toBeVisible();
    await expect(confirm).toHaveAccessibleDescription("Nothing is paid back");
  }}
/>

<!-- While a turn resolves. -->
<Story name="Waiting" args={{ unavailable: "Wait for the turn to resolve" }} />
