<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { type DiscoveryReport, type ResearchView, isIdle } from "../../state/research";
  import ReportWindow from "../ReportWindow.svelte";
  import { type Templates, gainLines, gainsOf, nextText } from "./technologyText";

  type DiscoveryReportProps = {
    report: DiscoveryReport;
    research: ResearchView;
    templates: Templates;
    turn: number;
    tint: number;
    /** Show the technology in the research screen. */
    onTree: (technology: string) => void;
    /** Open that screen for the next research to be picked, there being none. */
    onPick: () => void;
    onClose: () => void;
  };
  const { report, research, templates, turn, tint, onTree, onPick, onClose }: DiscoveryReportProps = $props();

  const gains = $derived(gainsOf(templates, report.technology));
  /** What the picture is of: the first thing that has one. */
  const pictured = $derived(gains.find(({ sprite }) => sprite !== null) ?? gains.at(0));
  const idle = $derived(isIdle(research));
</script>

<!-- A technology as it is discovered: what it brings, and what is researched next. -->
<ReportWindow
  title={report.technology.name}
  sky="linear-gradient(#1b5566, #5fa39f 55%, #ffd28b)"
  edge="var(--color-amber)"
  height={176}
  {onClose}
>
  {#snippet scene()}
    <svg viewBox="0 0 460 176" preserveAspectRatio="xMidYMax slice" aria-hidden="true">
      <circle cx="338" cy="84" r="88" fill="#ffe2a6" opacity="0.3" />
      <circle cx="338" cy="84" r="54" fill="#ffe9ba" opacity="0.95" />
      <path d="M0 118 60 88 118 112 176 74 244 108 300 84 372 114 420 94 460 110V176H0Z" fill="#2f7480" />
      <path d="M0 148 48 132 96 143 150 126 214 145 276 132 350 147 404 135 460 145V176H0Z" fill="#123a49" />
    </svg>
    {#if pictured?.sprite}
      <div class={["art", pictured.kind]}>
        <EntityPortrait sprite={pictured.sprite} {tint} width={168} height={194} />
      </div>
    {:else}
      <div class="sign">
        <svg viewBox="0 0 44 50" aria-hidden="true"><polygon points="22,1 43,13 43,37 22,49 1,37 1,13" /></svg>
        <Icon glyph name={pictured?.icon ?? "research"} size="xl" />
      </div>
    {/if}
  {/snippet}
  {#snippet about()}
    Research complete · Turn {turn}
  {/snippet}
  {#snippet lines()}
    {#each gains as gain (gain.key)}
      {#each gainLines(gain) as { name, note, figures } (name)}
        <dt>{name}</dt>
        <dd>
          {note}
          {#each figures as { icon, text } (icon)}
            <span class="figure"><Icon glyph name={icon} size="md" />{text}</span>
          {/each}
        </dd>
      {/each}
    {/each}
    <dt>Researching next</dt>
    <dd class={{ idle }}>{nextText(research)}</dd>
  {/snippet}
  {#snippet actions()}
    {#if report.next === null}
      <Button size="sm" variant="ghost" icon="research" onclick={() => onTree(report.technology.id)}>
        See the tree
      </Button>
    {:else}
      <span>{report.place} of {report.count}</span>
    {/if}
    {#if report.next !== null}
      <Button size="sm" variant="primary" onclick={onClose}>Next: {report.next}</Button>
    {:else if idle}
      <Button size="sm" variant="primary" onclick={onPick}>Pick research</Button>
    {:else}
      <Button size="sm" variant="primary" onclick={onClose}>Continue</Button>
    {/if}
  {/snippet}
</ReportWindow>

<style>
  .art,
  .sign {
    position: absolute;
    left: 50%;
    translate: -50% 0;
    filter: drop-shadow(0 4px 5px #0a2230aa);
  }
  .art {
    bottom: -8px;
  }
  /* lower in its frame than a building */
  .art.division {
    bottom: -28px;
  }
  .sign {
    bottom: 22px;
    display: grid;
    place-items: center;
    width: 116px;
    height: 132px;
    color: var(--color-amber);
  }
  .sign :global(svg) {
    position: relative;
    width: 60px;
    height: 60px;
  }
  .sign > svg:first-child {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    fill: #193b50;
    stroke: var(--color-amber);
  }
  .figure {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-left: 12px;
    /* or the icon would set the baseline of the line */
    vertical-align: top;
  }
  .figure :global(svg) {
    color: var(--color-accent);
  }
  .idle {
    color: var(--color-danger);
  }
</style>
