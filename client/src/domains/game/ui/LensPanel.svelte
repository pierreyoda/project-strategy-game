<script lang="ts" module>
  import Button from "../../../shared/ui/Button.svelte";
  import type { IconName } from "../../../shared/ui/icons";
  import Tooltip from "../../../shared/ui/Tooltip.svelte";
  import { DEPOSIT_RESOURCES } from "../../map/deposits";
  import { nationCssColor } from "../nations";
  import { RESOURCE_NAMES } from "../resources";
  import { LENS_HOTKEYS, LENS_KINDS, LENS_NAMES, type Lens, type LensKind, type ResourceFilter } from "../state/lens";

  const LENS_ICONS: Record<LensKind, IconName> = {
    resources: "deposits",
    political: "territory",
    supply: "supply",
  };

  const LENS_HINTS: Record<LensKind, string> = {
    resources: "Every deposit you know of, by resource and richness. Settlements and units are muted.",
    political: "Who holds which tiles, and how far each nation's influence reaches.",
    supply: "How far your supply reaches, what carries it, and what is cut off.",
  };

  /** What the supply lens draws, as its legend names it: see `WorldOverlayRenderer`. */
  const SUPPLY_LEGEND = [
    { name: "In supply", swatch: "bg-success/40" },
    { name: "Settlement or logistics node", swatch: "border-2 border-success" },
    { name: "Cut off", swatch: "border-2 border-danger bg-danger/40" },
    { name: "Unit out of supply", swatch: "border-2 border-warning" },
  ];
</script>

<script lang="ts">
  type LensPanelProps = {
    lens: Lens;
    /** The nations the political lens names, the viewer's first. */
    nations: readonly { id: number; name: string }[];
    /** The nation being played, marked in the legend. */
    viewer: number;
    onToggle: (kind: LensKind) => void;
    onFilter: (filter: ResourceFilter) => void;
  };
  const { lens, nations, viewer, onToggle, onFilter }: LensPanelProps = $props();
</script>

<section class="lenses" aria-label="Map lenses">
  <div class="lens-buttons flex items-center">
    {#each LENS_KINDS as kind (kind)}
      <Tooltip title={LENS_NAMES[kind]} content={LENS_HINTS[kind]} hotkey={LENS_HOTKEYS[kind]}>
        <Button
          variant="ghost"
          icon={LENS_ICONS[kind]}
          data-key={LENS_HOTKEYS[kind]}
          aria-label="{LENS_NAMES[kind]} lens"
          aria-pressed={lens.kind === kind}
          onclick={() => onToggle(kind)}
        />
      </Tooltip>
    {/each}
  </div>
  {#if lens.kind !== "none"}
    <div class="legend ivory" style:--step={LENS_KINDS.indexOf(lens.kind)}>
      <div class="heading" aria-hidden="true">
        <span>
          {lens.kind === "resources" && lens.filter !== "all" ? RESOURCE_NAMES[lens.filter] : LENS_NAMES[lens.kind]}
        </span><kbd>{LENS_HOTKEYS[lens.kind]}</kbd>
      </div>

      {#if lens.kind === "resources"}
        <div class="flex items-center" role="group" aria-label="Resources shown">
          <Button
            variant="ghost"
            size="sm"
            class="aria-pressed:border-line-strong"
            aria-pressed={lens.filter === "all"}
            onclick={() => onFilter("all")}
          >
            All
          </Button>
          {#each DEPOSIT_RESOURCES as resource (resource)}
            <Tooltip
              title={RESOURCE_NAMES[resource]}
              content="Show {RESOURCE_NAMES[resource].toLowerCase()} deposits only."
            >
              <Button
                variant="ghost"
                size="sm"
                icon={resource}
                aria-label={RESOURCE_NAMES[resource]}
                aria-pressed={lens.filter === resource}
                class={[
                  "aria-pressed:border-line-strong",
                  { "opacity-50": lens.filter !== "all" && lens.filter !== resource },
                ]}
                style="color: var(--color-resource-{resource})"
                onclick={() => onFilter(lens.filter === resource ? "all" : resource)}
              />
            </Tooltip>
          {/each}
        </div>
      {:else if lens.kind === "political"}
        <ul class="flex flex-col" aria-label="Nations">
          {#each nations as nation (nation.id)}
            <li class="flex items-center gap-2 px-1">
              <span class="size-3 shrink-0 rounded-xs" style="background: {nationCssColor(nation.id)}"></span>
              <span class="truncate">{nation.name}</span>
              {#if nation.id === viewer}
                <span class="ml-auto font-display text-2xs tracking-wider text-fg-muted uppercase">You</span>
              {/if}
            </li>
          {/each}
        </ul>
      {:else if lens.kind === "supply"}
        <ul class="flex flex-col" aria-label="What is shown">
          {#each SUPPLY_LEGEND as { name, swatch } (name)}
            <li class="flex items-center gap-2 px-1">
              <span class={["size-3 shrink-0 rounded-xs", swatch]}></span>
              {name}
            </li>
          {/each}
        </ul>
      {/if}
    </div>{/if}
</section>

<style>
  .lenses {
    position: relative;
    display: flex;
    flex-direction: column-reverse;
    align-items: flex-end;
    gap: 8px;
    filter: drop-shadow(0 5px 7px #091c3255);
  }
  .legend {
    width: 218px;
    border-radius: 11px 0;
    corner-shape: bevel;
  }
  .legend ul {
    max-height: var(--legend-room, 38dvh);
    overflow-y: auto;
    scrollbar-width: thin;
  }
  .legend::after {
    content: "";
    display: var(--lens-pointer, none);
    position: absolute;
    top: 15px;
    left: 100%;
    border: 6px solid transparent;
    border-left: 6px solid #ffc77d;
    border-right: 0;
    pointer-events: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .lenses .lens-buttons :global(button) {
      transition: none;
    }
  }
  .lens-buttons {
    background: #142d40;
    flex-direction: var(--lens-direction, row);
    gap: 0;
    padding: 3px;
    border-radius: 11px 0;
    corner-shape: bevel;
  }
  .lens-buttons :global(button) {
    width: 44px;
    height: 45px;
    color: #fff4db;
    position: relative;
    border: 0;
    border-radius: 8px 0;
  }
  .lens-buttons :global(button svg) {
    width: 21px;
    height: 21px;
  }
  .lens-buttons :global(button:hover) {
    background: #295265;
    color: var(--color-signal);
  }
  .lens-buttons :global(button[aria-pressed="true"]) {
    background: #23576b;
    color: #ffcd81;
    box-shadow: inset 3px 0 #ffc77d;
  }
  .lens-buttons :global(button)::after {
    position: absolute;
    content: attr(data-key);
    right: 3px;
    top: 2px;
    font: 700 10px var(--font-display);
    opacity: 0.84;
  }
  .heading {
    position: relative;
    isolation: isolate;
    display: flex;
    align-items: center;
    justify-content: space-between;
    font: 700 17px var(--font-display);
    letter-spacing: 0.07em;
    text-transform: uppercase;
    color: var(--color-ivory);
    padding: 0 12px;
    height: 42px;
    border-radius: 11px 0 0 0;
    corner-shape: bevel;
    border-bottom: 2px solid var(--color-amber);
    overflow: hidden;
    background:
      radial-gradient(circle at 73% 49%, #ffe4a8 0 14px, transparent 15px),
      linear-gradient(112deg, #102d40 32%, #458295 78%, #e0ab77);
  }
  .heading::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    background: #142d40b5;
    clip-path: polygon(0 68%, 25% 80%, 43% 38%, 62% 65%, 72% 45%, 92% 70%, 100% 52%, 100% 100%, 0 100%);
  }
  kbd {
    background: #102d40;
    color: var(--color-amber);
    font: 700 13px var(--font-display);
    padding: 2px 6px;
    border-radius: 4px;
  }
  .legend > :is(ul, [role="group"]) {
    width: 218px;
    max-width: none;
    padding: 8px 9px 9px;
    margin: 0;
    border: 1px solid #142d40;
    border-top: 0;
    border-radius: 0 0 11px 0;
    corner-shape: bevel;
    gap: 3px;
    justify-content: space-between;
    font: 400 13px var(--font-sans);
  }
  li {
    min-height: 24px;
  }
  li > span:first-child {
    border-radius: 50%;
    corner-shape: bevel;
  }
  [role="group"] :global(button) {
    background: #142d40;
    color: var(--color-ivory);
    height: 34px;
    min-width: 34px;
    padding: 0 7px;
    border-radius: 7px 0;
  }
  .lens-buttons :global(button) {
    transition:
      background 0.15s,
      color 0.15s,
      box-shadow 0.15s;
  }
  .lens-buttons :global(button[aria-pressed="true"]:hover) {
    background: #30667a;
  }
  [role="group"] :global(button[aria-pressed="true"]) {
    box-shadow: inset 0 -3px #ffc77d;
    background: #23576b;
    border-color: transparent;
  }
  [role="group"] :global(button:not([aria-pressed="true"])) {
    opacity: 0.83;
  }
  [role="group"] :global(button:hover) {
    opacity: 1;
    background: #30586d;
  }
  li + li {
    border-top: 1px solid #142d4015;
  }
  [role="group"] {
    --color-resource-water: #77d5ff;
    --color-resource-metals: #bfd3e4;
    --color-resource-oil: #c6bbfa;
    --color-resource-uranium: #aeef94;
  }
  [role="group"] :global(button svg) {
    width: 18px;
    height: 18px;
  }
</style>
