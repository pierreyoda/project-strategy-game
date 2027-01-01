<script lang="ts">
  import Icon from "../../../shared/ui/Icon.svelte";
  const {
    centerLabel,
    onCenter,
    onZoom,
    atMin = false,
    atMax = false,
  }: {
    centerLabel: string;
    onCenter: () => void;
    onZoom: (direction: 1 | -1) => void;
    atMin?: boolean;
    atMax?: boolean;
  } = $props();
</script>

<div class="tools chamfer">
  <button disabled={atMax} aria-label="Zoom in" onclick={() => onZoom(1)}><Icon name="plus" size="lg" /></button>
  <button class="compass" aria-label={centerLabel} title={centerLabel} onclick={onCenter}>
    <Icon name="locate" size="lg" />
  </button>
  <button disabled={atMin} aria-label="Zoom out" onclick={() => onZoom(-1)}><Icon name="minus" size="lg" /></button>
</div>

<style>
  .tools {
    --ink: #122f43;
    display: grid;
    justify-items: center;
    gap: 2px;
    padding: 1px;
    overflow: hidden;
    background: var(--ink);
    border: 1px solid #0e283b;
    border-radius: 9px 0;
    filter: drop-shadow(0 3px 4px #0b243c59);
  }
  button {
    width: 34px;
    height: 31px;
    corner-shape: bevel;
    cursor: pointer;
    padding: 0;
    display: grid;
    place-items: center;
    color: var(--ink);
    background: linear-gradient(120deg, #fff9e9, #f2e3bf);
    border: 0;
    box-shadow: inset 0 1px #ffffff77;
    position: relative;
    transition:
      filter 0.12s,
      color 0.12s;
  }
  button :global(svg) {
    width: 20px;
    height: 20px;
    stroke-width: 2.4;
  }
  button:first-child {
    border-top-left-radius: 7px;
  }
  button:last-child {
    border-bottom-right-radius: 7px;
  }
  button.compass {
    height: 34px;
    border-radius: 50%;
    corner-shape: round;
    background:
      radial-gradient(circle at 42% 32%, #fff5ce, transparent 46%),
      radial-gradient(closest-side, #ffc36a 73%, #9a6031 75%, transparent 80%),
      repeating-conic-gradient(from -2deg, #ffdf94 0deg 4deg, #19374b 4deg 30deg);
    box-shadow: inset 0 0 0 1px #e8ad5a;
  }
  button.compass :global(svg) {
    width: 20px;
    height: 20px;
    stroke-width: 2.3;
  }
  button.compass::after {
    content: "";
    position: absolute;
    top: 0;
    width: 7px;
    height: 6px;
    clip-path: polygon(0 0, 100% 0, 50% 100%);
    background: #ffcc77;
  }
  button:disabled {
    opacity: 1;
    filter: saturate(0.2);
    cursor: default;
  }
  button:disabled :global(svg) {
    opacity: 0.32;
  }
  button:enabled:hover {
    filter: brightness(1.13);
    box-shadow: inset 0 0 0 2px #e9a43e;
  }
  button:enabled:active {
    filter: brightness(0.91);
  }
  button:focus-visible {
    outline: 2px solid #269da6;
    outline-offset: -4px;
  }
  button.compass:hover {
    filter: brightness(1.09) drop-shadow(0 0 3px #ffd78a);
    box-shadow: inset 0 0 0 1px #fff0ae;
  }
  @media (prefers-reduced-motion: reduce) {
    button {
      transition: none;
    }
  }
</style>
