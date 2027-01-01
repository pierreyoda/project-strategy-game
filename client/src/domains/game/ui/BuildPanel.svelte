<script lang="ts">
  const sky = $props.id();
  import Tooltip from "../../../shared/ui/Tooltip.svelte";
  import { ROAD_HOTKEY } from "../state/roads";

  type BuildPanelProps = {
    /** Whether the road tool is out. */
    road: boolean;
    onRoad: () => void;
  };
  const { road, onRoad }: BuildPanelProps = $props();
</script>

<!-- What is built on the map itself rather than from a tile's panel: roads, so far. -->
<section aria-label="Build on the map">
  <Tooltip
    title="Road"
    content="From a settlement, a building, an outpost or a road to anywhere but over mountains. Units and supply go twice as far along it, or more."
    hotkey={ROAD_HOTKEY}
  >
    <button type="button" aria-label="Lay a road" aria-pressed={road} onclick={onRoad}>
      <svg viewBox="0 0 68 48" preserveAspectRatio="xMidYMid slice">
        <defs>
          <linearGradient id={sky} x2="0" y2="1">
            <stop stop-color="#47899a" /><stop offset="1" stop-color="#ffe2a6" />
          </linearGradient>
        </defs>
        <path fill="url(#{sky})" d="M0 0H68V48H0Z" />
        <circle cx="44" cy="15" r="10" fill="#ffe5ab" />
        <path fill="#47717b" d="M0 11L13 18 23 10 39 22 59 12 68 17V48H0Z" />
        <path fill="#193b50" d="M0 15L31 26 54 22 68 17V48H0Z" />
        <path fill="#608b74" d="M0 31L36 24 68 29V48H0Z" />
        <path fill="#eac88e" d="M35 23H41Q59 26 40 33Q31 36 58 48H5Q11 36 31 31Q51 26 35 23" />
        <path fill="#233e52" d="M36 23H40Q57 26 37 33Q26 37 52 48H11Q15 37 33 31Q50 26 36 23" />
        <path fill="none" stroke="#ffd088" stroke-width="2" d="M26 48L27 43M28 40L30 37M32 35L35 33M38 31L41 30" />
        <path fill="#102d40" d="M0 48V32L7 29 11 34 6 36 0 48M61 38V20H63V38M55 22V15H67V22Z" />
        <path fill="#ffbf62" d="M56 16H66V20H56Z" />
      </svg>
      <strong>Road</strong>
      <kbd>{ROAD_HOTKEY}</kbd>
    </button>
  </Tooltip>
</section>

<style>
  section {
    display: flex;
    margin-left: 64px;
  }
  button {
    position: relative;
    width: 50px;
    height: 48px;
    background: #142d40;
    color: var(--color-ivory);
    border: 2px solid transparent;
    border-radius: 11px 0;
    corner-shape: bevel;
    padding: 3px;
    cursor: pointer;
    font-family: var(--font-display);
    box-shadow: 0 4px 12px #102d4055;
  }
  svg {
    width: 100%;
    height: 100%;
    border-radius: 8px 0;
    corner-shape: bevel;
  }
  kbd {
    position: absolute;
    right: 2px;
    top: 3px;
    background: #102d40;
    color: #ffe0a6;
    font: 700 11px var(--font-display);
    padding: 0 3px;
    border-radius: 3px;
  }
  strong {
    position: absolute;
    right: 100%;
    top: 0;
    bottom: 0;
    display: flex;
    align-items: center;
    padding: 0 12px;
    font-size: 17px;
    line-height: 1;
    text-transform: uppercase;
    letter-spacing: 0.055em;
    background: #142d40;
    border-radius: 10px 0 0 0;
    corner-shape: bevel;
    pointer-events: none;
    opacity: 0;
    transform: translateX(6px);
    transition:
      opacity 0.14s,
      transform 0.14s;
  }
  button:focus-visible {
    outline: 2px solid var(--color-ivory);
    outline-offset: 2px;
  }
  button:is(:hover, :focus-visible, [aria-pressed="true"]) {
    border-color: var(--color-amber);
    border-top-left-radius: 0;
  }
  button:is(:hover, :focus-visible, [aria-pressed="true"]) strong {
    opacity: 1;
    transform: none;
  }
  button[aria-pressed="true"],
  button[aria-pressed="true"] :is(strong, kbd) {
    background: var(--color-amber);
    color: #102d40;
  }
  @media (prefers-reduced-motion: reduce) {
    strong {
      transition: none;
    }
  }
</style>
