<script lang="ts">
  import { progressSegments } from "./progress";

  type ProgressBarProps = {
    /** How much of `max` there is. */
    value: number;
    max: number;
    /** What is about to be added to it, hatched after what is there, or taken away when it is negative. */
    change?: number;
    tone?: "accent" | "amber" | "success" | "warning" | "danger";
    /** How thick it is, in CSS pixels. */
    height?: number;
    /** What it measures, for a screen reader. Left out, it is hidden from them: the figures beside it tell already. */
    label?: string;
    /** How much there is, in words, for a screen reader: in percent unless told. */
    valueText?: string;
  };
  const { value, max, change = 0, tone = "accent", height = 8, label, valueText }: ProgressBarProps = $props();

  const segments = $derived(progressSegments(value, max, change));
  const spoken = $derived(
    label === undefined
      ? ({ "aria-hidden": "true" } as const)
      : ({
          role: "progressbar",
          "aria-label": label,
          "aria-valuemin": 0,
          "aria-valuemax": max,
          "aria-valuenow": Math.min(value, max),
          "aria-valuetext": valueText,
        } as const),
  );
</script>

<span class={["bar", tone]} style:height="{height}px" {...spoken}>
  <i style:width="{segments.kept}%"></i>
  {#if segments.coming > 0}<i class="coming" style:width="{segments.coming}%"></i>{/if}
  {#if segments.going > 0}<i class="going" style:width="{segments.going}%"></i>{/if}
</span>

<style>
  .bar {
    --fill: var(--color-accent);
    display: flex;
    overflow: hidden;
    background: var(--color-surface-sunken);
    border: 1px solid var(--color-line-strong);
    border-radius: 4px 0;
    corner-shape: bevel;
  }
  .amber {
    --fill: var(--color-amber);
  }
  .success {
    --fill: var(--color-success);
  }
  .warning {
    --fill: var(--color-warning);
  }
  .danger {
    --fill: var(--color-danger);
  }
  i {
    background: var(--fill);
  }
  .coming {
    background: repeating-linear-gradient(115deg, var(--fill) 0 2.5px, transparent 2.5px 6px);
    opacity: 0.75;
  }
  .going {
    background: repeating-linear-gradient(115deg, var(--color-danger) 0 2.5px, transparent 2.5px 6px);
  }
  @media (prefers-reduced-motion: no-preference) {
    i {
      transition: width 0.35s ease;
    }
  }
</style>
