<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import { type ResearchView, RESEARCH_HOTKEY, isLearned, projectOf } from "../../state/research";
  import { turnsText } from "../research/technologyText";

  type GameToolbarResearchProps = {
    research: ResearchView;
    /** Whether the research screen is open, and what opens it or closes it. */
    open: boolean;
    onToggle: () => void;
  };
  const { research, open, onToggle }: GameToolbarResearchProps = $props();

  const project = $derived(projectOf(research));
  const idle = $derived(!project && !isLearned(research));
  const share = $derived(project ? Math.min(100, (100 * project.done) / project.cost) : 0);
  const doing = $derived(
    project
      ? `${project.name}: ${turnsText(project.turns)}`
      : idle
        ? "Nothing is being researched."
        : "Everything is known.",
  );
</script>

<!-- What opens the research screen, how far the project of the moment is around it. -->
<Tooltip title="Research" content={doing} hotkey={RESEARCH_HOTKEY}>
  <button type="button" class={{ idle }} aria-label="Research" aria-pressed={open} onclick={onToggle}>
    <svg viewBox="0 0 40 40" aria-hidden="true">
      <circle cx="20" cy="20" r="17" />
      <circle
        class="done"
        cx="20"
        cy="20"
        r="17"
        pathLength="100"
        stroke-dasharray="{share} 100"
        transform="rotate(-90 20 20)"
      />
    </svg>
    <Icon name="research" size="lg" />
  </button>
</Tooltip>

<style>
  button {
    position: relative;
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    cursor: pointer;
    color: var(--color-ivory);
    background: #102d40f7;
    clip-path: polygon(8px 0, 100% 0, 100% calc(100% - 8px), calc(100% - 8px) 100%, 0 100%, 0 8px);
  }
  button:hover,
  button:focus-visible {
    background: var(--color-surface-overlay);
  }
  button[aria-pressed="true"] {
    background: var(--color-ivory);
    color: var(--color-ink);
  }
  .idle:not([aria-pressed="true"]) {
    color: var(--color-danger);
  }
  svg {
    position: absolute;
    inset: 6px;
  }
  circle {
    fill: none;
    stroke: #57818e88;
    stroke-width: 3.5;
  }
  .done {
    stroke: var(--color-signal);
  }
  [aria-pressed="true"] .done {
    stroke: #c87b25;
  }
</style>
