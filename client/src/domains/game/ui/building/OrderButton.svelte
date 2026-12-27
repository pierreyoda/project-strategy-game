<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import type { ResourceAmounts } from "../../session/protocol";
  import type { Shortfall } from "../../state/stocks";
  import Amounts from "./Amounts.svelte";
  import OrderTooltip from "./OrderTooltip.svelte";

  type OrderButtonProps = {
    label: string;
    icon?: IconName;
    variant?: "primary" | "secondary" | "ghost";
    /** What it costs: on the button itself when what it takes is too, and what the market makes up for. */
    cost?: ResourceAmounts;
    turns?: number;
    /** Why the order cannot be given, as its tooltip; `null` lets it be. */
    unavailable?: string | null;
    /** What the nation's stocks lack to pay for it, which greys it as well and has it say when they will not. */
    lacking?: readonly Shortfall[];
    /** As wide as its panel, what it costs at the other end from its name. */
    wide?: boolean;
    onclick?: () => void;
    class?: string;
  };
  const {
    label,
    icon,
    variant = "secondary",
    cost,
    turns,
    unavailable = null,
    lacking = [],
    wide = false,
    onclick,
    class: className,
  }: OrderButtonProps = $props();
</script>

<!-- An order to the simulation, with what it asks, and why it waits when it cannot be given. -->
<OrderTooltip {unavailable} {lacking} {cost}>
  {#snippet children(greyed)}
    <Button
      size={wide ? "md" : "sm"}
      {variant}
      {icon}
      disabled={greyed}
      class={["tabular-nums", wide && "w-full", className]}
      {onclick}
    >
      <span class={["inline-flex items-center gap-1.5", wide && "grow"]}>
        <span class={[wide && "mr-auto"]}>{label}</span>
        {#if turns !== undefined}
          {#if !wide}<span aria-hidden="true">·</span>{/if}
          <Amounts amounts={cost} plain={variant === "primary"} />
          <span class="normal-case">· {turns} {turns === 1 ? "turn" : "turns"}</span>
        {/if}
      </span>
    </Button>
  {/snippet}
</OrderTooltip>
