<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";

  type ConfirmButtonProps = {
    label: string;
    compact?: boolean;
    icon?: IconName;
    /** What is lost for good, as its tooltip, which stays there while it asks. */
    warning: string;
    /** Why the order cannot be given, as its tooltip instead; `null` lets it be. */
    unavailable?: string | null;
    onConfirm: () => void;
  };
  const { label, compact = false, icon, warning, unavailable = null, onConfirm }: ConfirmButtonProps = $props();

  let asking = $state(false);
  let hovered = $state(false);

  const press = () => {
    if (asking) {
      onConfirm();
    }
    asking = !asking;
  };
</script>

<!--
  An order nothing undoes, hence the second click: the first only asks for it, and anything else the player does
  instead takes the question back. What is lost is said over the button, never next to it: it would move from under
  the pointer.
-->
{#if unavailable !== null}
  <Tooltip content={unavailable}>
    <Button size="sm" variant="ghost" {icon} disabled aria-label={label}>
      <span class:sr-only={compact}>{label}</span>
    </Button>
  </Tooltip>
{:else}
  <Tooltip content={warning} bind:open={() => asking || hovered, (open) => (hovered = open)}>
    <Button size="sm" variant={asking ? "danger" : "ghost"} {icon} onclick={press} onblur={() => (asking = false)}>
      <span class:sr-only={compact && !asking}>{asking ? "Confirm" : label}</span>
    </Button>
  </Tooltip>
{/if}
