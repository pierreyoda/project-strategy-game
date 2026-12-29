<script lang="ts">
  import { onMount } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import Button from "../../shared/ui/Button.svelte";
  import { enabled, menuMotionKey, mapParticlesKey } from "../../shared/motion";
  import artwork from "./afterglow.webp";
  import Wordmark from "./Wordmark.svelte";
  import { createScene } from "./scene";

  const labels = ["New Game", "Planet Generator", "Settings", "Quit"];
  const icons = [
    "M-8 -12L12 0 -8 12Z",
    "M0 -14L12 -7V7L0 14 -12 7V-7Z M-12 -7L0 0 12 -7M0 0V14",
    "M-12 -9H-6M1 -9H12M-12 0H3M10 0H12M-12 9H-6M1 9H12 M-6 -9a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1 -7 0M3 0a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1 -7 0M-6 9a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1 -7 0",
    "M0 -14V-1M-7 -10A12 12 0 1 0 7 -10",
  ];

  const { newGame, planets }: { newGame: () => void; planets: () => void } = $props();
  let canvas: HTMLCanvasElement, settings: HTMLDialogElement, nav: HTMLElement;
  let selected = $state(0),
    pressed = $state(-1);
  let motion = $state(enabled(menuMotionKey)),
    particles = $state(enabled(mapParticlesKey)),
    paused = $state(false);
  let playing = $derived(motion && !prefersReducedMotion.current && !paused);
  let scene = $state.raw<Awaited<ReturnType<typeof createScene>>>();
  let timer: number;
  onMount(() => {
    let disposed = false;
    createScene(canvas)
      .then((result) => {
        if (disposed) result?.destroy();
        else scene = result;
      })
      .catch((error) => console.error("Menu animation unavailable", error));
    return () => {
      disposed = true;
      clearTimeout(timer);
      scene?.destroy();
    };
  });
  $effect(() => scene?.setPlaying(playing));
  const actions = [
    () => newGame(),
    () => planets(),
    () => settings.showModal(),
    () => {
      if (window.asterra) window.asterra.quit();
      else window.close();
    },
  ];
  function activate(i: number) {
    if (pressed !== -1) return;
    selected = pressed = i;
    timer = window.setTimeout(() => {
      pressed = -1;
      actions[i]();
    }, 165);
  }
  function keyboard(e: KeyboardEvent) {
    if (settings.open || e.altKey || e.metaKey || e.ctrlKey) return;
    if (e.code === "KeyP" && !e.repeat) paused = !paused;
    if (["ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown"].includes(e.key)) {
      e.preventDefault();
      const delta = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : -1;
      nav.querySelectorAll("button")[(selected + delta + labels.length) % labels.length].focus();
    } else if (e.key === "Enter" && document.activeElement === document.body) activate(selected);
  }
</script>

<svelte:window onkeydown={keyboard} />
<div class="fixed inset-0 grid place-items-center bg-[#010d21]">
  <main aria-label="Asterra" style:background-image={"url(" + artwork + ")"}>
    <canvas bind:this={canvas} class:invisible={!scene} aria-hidden="true"></canvas>
    <Wordmark />
    <nav aria-label="Main menu" bind:this={nav}>
      {#each labels as label, i (label)}
        <button
          aria-label={label}
          class:active={selected === i}
          class:pressed={pressed === i}
          onpointerenter={() => (selected = i)}
          onfocus={() => (selected = i)}
          onclick={() => activate(i)}
        >
          <svg aria-hidden="true" viewBox="-18 -18 36 36">
            <path d={icons[i]} stroke="currentColor" stroke-width="2.3" stroke-linejoin="round" fill="none" />
          </svg>{label}
        </button>
      {/each}
    </nav>
  </main>
</div>
<dialog
  bind:this={settings}
  aria-labelledby="settings-title"
  class="m-auto w-80 border border-line-strong bg-surface p-6 text-fg backdrop:bg-black/60"
>
  <h2 id="settings-title" class="mb-4 font-display text-xl font-bold tracking-widest text-accent uppercase">
    Settings
  </h2>
  <label class="flex gap-3">
    <input
      type="checkbox"
      class="accent-accent"
      bind:checked={motion}
      onchange={(e) => {
        paused = false;
        localStorage.setItem(menuMotionKey, String(e.currentTarget.checked));
      }}
    />Menu animations
  </label>
  <label class="my-4 flex gap-3">
    <input
      type="checkbox"
      class="accent-accent"
      bind:checked={particles}
      onchange={(e) => localStorage.setItem(mapParticlesKey, String(e.currentTarget.checked))}
    />Map particles
  </label>
  {#if prefersReducedMotion.current}<p class="mb-4 text-sm text-fg-muted">
      Your system’s reduced motion setting pauses animations.
    </p>{/if}
  <Button variant="primary" onclick={() => settings.close()}>Done</Button>
</dialog>

<style>
  main {
    position: relative;
    width: min(100vw, 177.7778dvh);
    aspect-ratio: 16/9;
    container-type: inline-size;
    background-size: 100% 100%;
  }
  canvas:active {
    cursor: grabbing;
  }
  canvas {
    cursor: grab;
    touch-action: none;
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  nav {
    position: absolute;
    display: flex;
    flex-direction: column;
    gap: 0.45cqw;
    top: 42%;
    width: 25%;
    left: 7.45%;
    --hi: #ffc474;
    --ink: #091d30;
    --txt: #fff5e0;
    --bg: transparent;
    --line: #cbd2d463;
  }
  nav button {
    display: flex;
    cursor: pointer;
    outline: none;
    -webkit-font-smoothing: auto;
    align-items: center;
    font: 700 1.53cqw Rajdhani;
    letter-spacing: 0.1cqw;
    text-transform: uppercase;
    position: relative;
    height: 4.15cqw;
    gap: 1.15cqw;
    padding: 0 1.7cqw;
    white-space: nowrap;
    color: var(--txt);
    background: var(--bg);
    clip-path: polygon(0.7cqw 0, 100% 0, 100% calc(100% - 0.7cqw), calc(100% - 0.7cqw) 100%, 0 100%, 0 0.7cqw);
    box-shadow: inset 0 -1px var(--line);
  }
  nav svg {
    width: 1.75cqw;
    height: 1.75cqw;
    flex: none;
  }
  nav button.active {
    background: var(--hi);
    color: var(--ink);
    box-shadow: none;
  }
  nav button:active,
  nav button.pressed {
    transform: scale(0.97);
  }
  nav button.active:after {
    content: "›";
    font: 600 2cqw Rajdhani;
    position: absolute;
    right: 1.35cqw;
  }

  nav button:focus-visible {
    box-shadow: inset 0 0 0 2px #fff1d4;
  }
  @media (prefers-reduced-motion: no-preference) {
    nav button {
      transition:
        background 0.18s,
        color 0.18s,
        transform 0.18s;
    }
  }
</style>
