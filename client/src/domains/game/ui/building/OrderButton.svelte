<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import type { ResourceAmounts } from "../../session/protocol";
  import Amounts from "./Amounts.svelte";

  type OrderButtonProps = {
    label: string;
    icon?: IconName;
    variant?: "primary" | "secondary" | "ghost";
    /** What it costs and takes, on the button itself. */
    cost?: ResourceAmounts;
    turns?: number;
    /** Why the order cannot be given, as its tooltip; `null` lets it be. */
    unavailable?: string | null;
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
    onclick,
    class: className,
  }: OrderButtonProps = $props();
</script>

{#snippet button(disabled: boolean)}
  <Button size="sm" {variant} {icon} {disabled} class={["tabular-nums", className]} {onclick}>
    <span class="inline-flex items-center gap-1.5">
      {label}
      {#if turns !== undefined}
        <span aria-hidden="true">·</span>
        <Amounts amounts={cost} plain={variant === "primary"} />
        <span class="normal-case">· {turns} {turns === 1 ? "turn" : "turns"}</span>
      {/if}
    </span>
  </Button>
{/snippet}

<!-- An order to the simulation, with what it asks, and why it waits when it cannot be given. -->
{#if unavailable !== null}
  <Tooltip content={unavailable}>{@render button(true)}</Tooltip>
{:else}
  {@render button(false)}
{/if}
