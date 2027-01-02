<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { formatQuantity } from "../../resources";

  const { name, count, onclick }: { name: string; count: number; onclick: () => void } = $props();
</script>

<button type="button" class="plate" {onclick} aria-label={"Open " + name + ", population " + formatQuantity(count)}>
  <span class="flag"><Icon name="territory" size="xs" /></span>
  <b>{name}</b>
  <span class="count"><Icon name="population" size="xs" />{formatQuantity(count)}</span>
</button>

<style>
  .plate {
    --ink: #132f43;
    --gold: #ffcc78;
    --ivory: #fff4d8;
    position: relative;
    display: flex;
    align-items: center;
    width: max-content;
    transform: translateX(-50%);
    white-space: nowrap;
    cursor: pointer;
    background: linear-gradient(#254659, #112d40);
    border: 1px solid #102638;
    color: var(--ivory);
    font: 700 15px/1 var(--font-display);
    letter-spacing: 0.028em;
    text-transform: uppercase;
    filter: drop-shadow(0 2px 2px #091c2c66);
    height: 27px;
    border-radius: 7px 0;
    corner-shape: bevel;
    padding-right: 3px;
    box-shadow:
      inset 0 1px #ffffff38,
      inset 0 -1px #ffc772;
    transition: filter 0.15s;
  }
  .plate:hover,
  .plate:focus-visible {
    filter: brightness(1.13) drop-shadow(0 0 3px #ffd78a);
    outline: 2px solid #ffcf82;
    outline-offset: 1px;
  }
  .plate:active {
    translate: 0 1px;
  }
  .plate::before,
  .plate::after {
    content: "";
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    width: 14px;
    height: 7px;
    top: -7px;
    background: #102638;
    clip-path: polygon(0 100%, 50% 0, 100% 100%);
    pointer-events: none;
  }
  .plate::after {
    width: 10px;
    height: 5px;
    top: -5px;
    background: var(--gold);
  }
  .flag,
  .count {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
  }
  .count {
    letter-spacing: 0.01em;
    font-variant-numeric: tabular-nums;
  }
  .flag {
    width: 25px;
    height: 100%;
    background: linear-gradient(130deg, #ffe4a8, #f2ad50);
    color: var(--ink);
    clip-path: polygon(6px 0, 100% 0, calc(100% - 4px) 100%, 0 100%, 0 6px);
  }
  b {
    padding: 0 7px 1px 4px;
  }
  .count {
    background: #0d2639;
    color: var(--gold);
    corner-shape: bevel;
    box-shadow: inset 0 0 0 1px #ffe4ab40;
    margin-bottom: 1px;
    font-size: 14px;
    padding: 2px 5px;
    gap: 3px;
    border-radius: 0 0 5px;
  }
  @media (prefers-reduced-motion: reduce) {
    .plate {
      transition: none;
    }
  }
</style>
