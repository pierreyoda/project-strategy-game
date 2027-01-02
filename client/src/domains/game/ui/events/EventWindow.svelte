<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import { type EventOutcome, type EventView, canChoose } from "../../state/events";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import Amounts from "../building/Amounts.svelte";
  import EventCard from "./EventCard.svelte";
  import EventLines from "./EventLines.svelte";
  import { costText, eventLines, refusalText } from "./eventText";

  type EventWindowProps = {
    /** Those that wait for an answer, the oldest first: that one is shown. */
    events: readonly EventView[];
    /** What came of the last answer, shown before any other event; `null` once it was seen. */
    outcome: EventOutcome | null;
    turn: number;
    chain?: ConceptChain;
    /** Why no answer can be given, `null` while one can. */
    unavailable?: string | null;
    onAnswer: (option: string) => void;
    /** Put the events aside, to look at the map: where the event is, if it is anywhere. */
    onAside: (tile: number | null) => void;
    /** Called once the outcome was seen. */
    onSeen: () => void;
  };
  const { events, outcome, turn, chain, unavailable = null, onAnswer, onAside, onSeen }: EventWindowProps = $props();

  const event = $derived(events.at(0));
</script>

{#if outcome}
  {@const { icon, title, about, chosen, came } = outcome}
  <EventCard {icon} {title} {about} {turn}>
    <p class="text">You chose: <b>{chosen}</b></p>
    <div class="came" aria-live="polite"><EventLines lines={eventLines(came)} /></div>
    {#snippet foot()}
      <span></span>
      <Button variant="primary" onclick={onSeen}>Continue</Button>
    {/snippet}
  </EventCard>
{:else if event}
  <!-- one card for each event: the next takes the keyboard in turn -->
  {#key event.number}
    <EventCard icon={event.icon} title={event.title} about={event.about} {turn}>
      <p class="text">{event.text}</p>
      {#each event.options as option (option.id)}
        {@const refusal = unavailable ?? refusalText(option)}
        <button
          type="button"
          class="option"
          class:refused={!canChoose(option)}
          aria-disabled={refusal !== null}
          onclick={() => refusal === null && onAnswer(option.id)}
        >
          <span class="choice">
            <b>{option.text}</b>
            <span class="cost">
              {#if costText(option.cost)}<Amounts amounts={option.cost} />{:else}<small>Free</small>{/if}
            </span>
            {#if option.closed !== null || option.lacking.length > 0}<small>{refusalText(option)}</small>{/if}
          </span>
          <span class="does"><EventLines lines={eventLines(option.does)} /></span>
        </button>
      {/each}
      {#snippet foot()}
        <span>
          {#if events.length > 1}
            {events.length - 1} more after this one.
          {:else}
            An <ConceptTerm id="event" text="event" {chain} /> is answered before the turn ends.
          {/if}
        </span>
        <Button size="sm" variant="ghost" icon="map" onclick={() => onAside(event.tile)}>Look at the map first</Button>
      {/snippet}
    </EventCard>
  {/key}
{/if}

<style>
  .text {
    margin: 0 4px 4px;
    font: 400 16px/23px var(--font-sans);
  }
  .came {
    padding: 9px 12px;
    border: 1px solid #d6c9ae;
    background: #fffaec;
  }
  .option {
    display: grid;
    grid-template-columns: minmax(0, 11fr) minmax(0, 14fr);
    align-items: center;
    width: 100%;
    border: 1px solid #d6c9ae;
    border-radius: 10px 0;
    corner-shape: bevel;
    background: #fffaec;
    color: var(--color-fg);
    text-align: left;
    cursor: pointer;
    transition:
      border-color 0.16s,
      background 0.16s;
  }
  .option:hover:not(.refused) {
    border-color: #c07f2c;
    background: #fff1cf;
  }
  .option:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }
  /* gray, like every order that has to wait */
  .refused {
    background: #e9e3d4;
    cursor: not-allowed;
    filter: grayscale(1);
  }
  .choice,
  .does {
    padding: 8px 12px;
  }
  .choice {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .choice b {
    font: 700 18px/20px var(--font-display);
  }
  .choice small {
    font: 500 13px/17px var(--font-sans);
  }
  .cost {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 10px;
    font: 700 16px/19px var(--font-display);
  }
  .does {
    align-self: stretch;
    display: grid;
    align-items: center;
    border-left: 1px solid #e4d6b7;
  }
  @media (width < 36rem) {
    .option {
      grid-template-columns: minmax(0, 1fr);
    }
    .does {
      border-top: 1px solid #e4d6b7;
      border-left: 0;
    }
  }
</style>
