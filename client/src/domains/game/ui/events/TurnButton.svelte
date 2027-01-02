<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import type { EventView } from "../../state/events";
  import { iconOf } from "../alerts/alertText";
  import { answerText } from "./eventText";

  type TurnButtonProps = {
    /** The events that wait for an answer: the turn ends once there is none. */
    events: readonly Pick<EventView, "icon" | "title" | "about">[];
    /** Whether nothing is being researched while something could be: the turn ends once something is. */
    researchIdle?: boolean;
    disabled?: boolean;
    hidden?: boolean;
    onEndTurn: () => void;
    /** Bring the events back. */
    onEvents: () => void;
    /** Open the research screen. */
    onResearch: () => void;
  };
  const {
    events,
    researchIdle = false,
    disabled = false,
    hidden = false,
    onEndTurn,
    onEvents,
    onResearch,
  }: TurnButtonProps = $props();

  const answer = $derived(events.length > 0 ? answerText(events) : null);
</script>

<!-- What ends the turn, or leads to what keeps it from ending. -->
{#if answer}
  <Button
    variant="primary"
    size="lg"
    icon={iconOf(events[0].icon)}
    class={["max-w-72", { invisible: hidden }]}
    {disabled}
    onclick={onEvents}
  >
    <span class="flex min-w-0 flex-col items-start text-base leading-5">
      {answer.action}
      <span class="max-w-full truncate font-sans text-xs leading-4 font-medium tracking-normal normal-case">
        {answer.name}
      </span>
    </span>
  </Button>
{:else if researchIdle}
  <Button variant="primary" size="lg" icon="research" class={{ invisible: hidden }} {disabled} onclick={onResearch}>
    Pick research
  </Button>
{:else}
  <Button variant="primary" size="lg" icon="turn" class={{ invisible: hidden }} {disabled} onclick={onEndTurn}>
    End turn
  </Button>
{/if}
