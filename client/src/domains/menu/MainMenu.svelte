<script lang="ts">
  import { onMount } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import Button from "../../shared/ui/Button.svelte";
  import { enabled, menuMotionKey, mapParticlesKey } from "../../shared/motion";
  import artwork from "./atlas.png";
  import { wrap } from "./common";
  import { createOverlay, labels } from "./overlay";
  import { createScene } from "./scene";

  const { newGame, planets }: { newGame: () => void; planets: () => void } = $props();
  let canvas: HTMLCanvasElement, foreground: HTMLCanvasElement, settings: HTMLDialogElement, nav: HTMLElement;
  let selected = $state(0),
    pressed = $state(-1);
  let motion = $state(enabled(menuMotionKey)),
    particles = $state(enabled(mapParticlesKey)),
    paused = $state(false);
  let playing = $derived(motion && !prefersReducedMotion.current && !paused);
  let overlay = $state<ReturnType<typeof createOverlay>>();
  let scene = $state.raw<Awaited<ReturnType<typeof createScene>>>();
  let phase = 0;
  let timer: number;
  onMount(() => {
    overlay = createOverlay(foreground);
    overlay.animate(0.28);
    document.fonts.load("700 24px Rajdhani").then(() => overlay?.ui(selected, pressed));
    const image = new Image();
    image.src = artwork;
    createScene(canvas, image)
      .then((result) => {
        if (!canvas?.isConnected) result?.destroy();
        else scene = result;
      })
      .catch((error) => console.error("Menu animation unavailable", error));
    return () => {
      clearTimeout(timer);
      scene?.destroy();
      overlay = undefined;
    };
  });
  $effect(() => overlay?.ui(selected, pressed));
  $effect(() => {
    if (!scene || !overlay) return;
    const background = scene,
      front = overlay;
    if (!playing && phase === 0) phase = 0.28;
    background.draw(phase);
    front.animate(phase);
    if (!playing) return;
    let prev = performance.now();
    function frame(now: number) {
      phase = wrap(phase + Math.min(80, now - prev) / 16000);
      prev = now;
      background.draw(phase);
      front.animate(phase);
      id = requestAnimationFrame(frame);
    }
    let id = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(id);
  });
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
<div class="grid size-full place-items-center bg-[#010d21]">
  <main aria-label="Asterra" style:background-image={"url(" + artwork + ")"}>
    <canvas bind:this={canvas} class:invisible={!scene} aria-hidden="true"></canvas>
    <canvas bind:this={foreground} width="1920" height="1080" aria-hidden="true"></canvas>
    <nav aria-label="Main menu" bind:this={nav}>
      {#each labels as label, i (label)}
        <button
          aria-label={label}
          onpointerenter={() => (selected = i)}
          onfocus={() => (selected = i)}
          onclick={() => activate(i)}
        ></button>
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
    background-size: 100% 100%;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  nav {
    position: absolute;
    inset: auto 16.28% 6.27%;
    height: 6.7%;
    display: grid;
    grid-template-columns: 274fr 361fr 274fr 218fr;
  }
  nav button {
    cursor: pointer;
    outline: none;
  }
</style>
