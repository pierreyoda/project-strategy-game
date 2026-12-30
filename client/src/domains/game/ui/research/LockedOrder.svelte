<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { type Lock, researchedLater } from "../../state/research";
  import { researchAccess } from "./access";
  import { lockText, turnsText } from "./technologyText";

  type LockedOrderProps = {
    lock: Lock;
    /** Called once what it needs is queued. */
    onQueued?: () => void;
  };
  const { lock, onQueued }: LockedOrderProps = $props();

  const access = researchAccess();
  const queued = $derived(lock.status === "current" || lock.status === "queued");
  const queue = async () => {
    if (access?.research) {
      await access.order(researchedLater(access.research, lock.technology));
      onQueued?.();
    }
  };
</script>

<!-- What a nation has to learn for an order: what a greyed button says when pointed at, with a way to learn it. -->
<div class="flex flex-col gap-1.5 tabular-nums">
  <span class="font-display text-2xs font-semibold tracking-widest text-fg-subtle uppercase">
    {lock.status === "current" ? "Being researched" : queued ? "Queued" : "Not known yet"}
  </span>
  <span class="flex items-center gap-2 whitespace-nowrap">
    <Icon name="research" size="sm" style="color: var(--color-resource-research)" />
    <span class="text-fg">{lockText(lock)}</span>
    <span class="ml-auto pl-4 text-fg">{turnsText(lock.turns)}</span>
  </span>
  {#if access?.research}
    <div class="mt-1 flex gap-1.5 border-t border-line pt-2.5">
      {#if !queued}
        <Button variant="primary" size="sm" class="grow" onclick={() => void queue()}>Queue it</Button>
      {/if}
      <Button variant="secondary" size="sm" class="grow" onclick={() => access.show(lock.technology)}>
        See the tree
      </Button>
    </div>
  {/if}
</div>
