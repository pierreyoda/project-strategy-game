<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";

  type DemolishButtonProps = {
    /** Why the order cannot be given, as its tooltip; `null` lets it be. */
    unavailable?: string | null;
    onDemolish: () => void;
  };
  const { unavailable = null, onDemolish }: DemolishButtonProps = $props();

  let asking = $state(false);

  const press = () => {
    if (asking) {
      onDemolish();
    }
    asking = !asking;
  };
</script>

<!--
  The one order nothing undoes, hence the second click: the first only asks for it, and anything else the player
  does instead takes the question back.
-->
{#if unavailable !== null}
  <Tooltip content={unavailable}>
    <Button size="sm" variant="ghost" icon="demolish" disabled>Demolish</Button>
  </Tooltip>
{:else}
  <span class="inline-flex items-center gap-2">
    <Button
      size="sm"
      variant={asking ? "danger" : "ghost"}
      icon="demolish"
      onclick={press}
      onblur={() => (asking = false)}
    >
      {asking ? "Confirm" : "Demolish"}
    </Button>
    {#if asking}<span class="text-xs text-fg-muted" role="status">Nothing is paid back</span>{/if}
  </span>
{/if}
