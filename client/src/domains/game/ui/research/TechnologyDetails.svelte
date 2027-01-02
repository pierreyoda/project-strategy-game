<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import ProgressBar from "../../../../shared/ui/ProgressBar.svelte";
  import { formatQuantity } from "../../resources";
  import type { TechnologyMeta } from "../../session/protocol";
  import { type ResearchView, leftOf, routeTo, statusOf, turnsTo } from "../../state/research";
  import GainArt from "./GainArt.svelte";
  import { type Templates, gainsOf, pointsText, turnsText } from "./technologyText";

  type TechnologyDetailsProps = {
    technology: TechnologyMeta;
    research: ResearchView;
    templates: Templates;
    tint: number;
    /** Why nothing can be picked for now; `null` lets it be. */
    unavailable?: string | null;
  };
  const { technology, research, templates, tint, unavailable = null }: TechnologyDetailsProps = $props();

  const status = $derived(statusOf(research, technology));
  const gains = $derived(gainsOf(templates, technology));
  const needs = $derived(technology.needs.flatMap((need) => research.technologies.find(({ id }) => id === need) ?? []));
  const route = $derived(routeTo(research, technology.id));
  const turns = $derived(turnsText(turnsTo(research, technology.id)));
  const queued = $derived(status === "current" || status === "queued");
  const progress = $derived(research.own.progress[technology.id] ?? 0);
  const points = $derived(route.reduce((sum, technology) => sum + leftOf(research, technology), 0));
</script>

<!-- What a technology brings and takes, beside the card pointed at. -->
<div class="details ivory">
  <div class="head">
    <h3>{technology.name}</h3>
    <span>{status === "known" ? "Known" : queued ? `Ready in ${turns}` : turns}</span>
  </div>
  <ul class="gains">
    {#each gains as gain (gain.key)}
      <li>
        <GainArt {gain} {tint} size={40} />
        <span class="what"><b>{gain.name}</b><small>{gain.note}</small></span>
        <span class={["figures", { several: gain.figures.length > 2 }]}>
          {#each gain.figures as { icon, text } (icon)}
            <span><Icon glyph name={icon} size="sm" />{text}</span>
          {/each}
        </span>
      </li>
    {/each}
  </ul>
  {#if needs.length > 0}
    <p class="needs">
      Needs
      {#each needs as { id, name } (id)}
        {@const known = research.own.known.includes(id)}
        <span class={{ known }}>
          {#if known}<Icon name="check" size="xs" label="Known:" />{/if}{name}
        </span>
      {/each}
    </p>
  {/if}
  {#if status !== "known"}
    <footer>
      {#if progress > 0 || status === "current"}
        <span class="progress">
          <ProgressBar
            value={progress}
            max={technology.cost}
            change={status === "current" ? research.own.points : 0}
            height={12}
          />
          <strong>{pointsText(progress, technology.cost)} points</strong>
        </span>
      {:else if route.length > 1 && !queued}
        {route.length - 1} to research first · {formatQuantity(points)} points in all<br />
      {:else}
        {formatQuantity(technology.cost)} points<br />
      {/if}
      {#if unavailable !== null}
        {unavailable}
      {:else if status === "current"}
        Being researched
      {:else}
        <b>Click</b> to research it now
        {#if !queued}<span>· <b>Shift-click</b> to queue it</span>{/if}
      {/if}
    </footer>
  {/if}
</div>

<style>
  .details {
    padding: 0 14px 12px;
    display: grid;
    gap: 10px;
    font-size: 14px;
    border-radius: 12px 0;
    corner-shape: bevel;
  }
  .head {
    margin: 0 -14px;
    padding: 9px 14px;
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 10px;
    background: var(--color-navy);
    color: var(--color-ivory);
    border-bottom: 3px solid var(--color-amber);
  }
  h3 {
    font: 700 19px/1.1 var(--font-display);
  }
  .head span {
    font: 600 15px/1 var(--font-display);
    color: #ffd185;
    white-space: nowrap;
  }
  .gains {
    display: grid;
    gap: 7px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .what {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .what b {
    font: 700 16px/1.1 var(--font-display);
  }
  small {
    font-size: 13px;
    line-height: 1.25;
    color: var(--color-fg-muted);
  }
  .figures {
    display: grid;
    justify-items: end;
    gap: 1px;
    font: 700 15px/1.15 var(--font-display);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .several {
    display: flex;
    gap: 8px;
  }
  .figures span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .figures :global(svg) {
    color: var(--color-accent);
  }
  .needs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    font-size: 13px;
    color: var(--color-fg-muted);
  }
  .needs span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 5px 8px;
    font: 600 14px/1 var(--font-display);
    color: var(--color-fg);
    border: 1px solid var(--color-line-strong);
    border-radius: 6px 0;
    corner-shape: bevel;
  }
  .needs .known {
    background: #1d5a66;
    border-color: #1d5a66;
    color: var(--color-ivory);
  }
  footer {
    padding-top: 8px;
    font-size: 13px;
    line-height: 1.45;
    color: var(--color-fg-muted);
    border-top: 1px solid var(--color-line);
  }
  .progress {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 10px;
    margin: 2px 0 6px;
  }
  footer strong {
    font: 700 16px/1 var(--font-display);
    color: var(--color-fg);
    font-variant-numeric: tabular-nums;
  }
  footer b {
    font-weight: 600;
    color: var(--color-fg);
  }
</style>
