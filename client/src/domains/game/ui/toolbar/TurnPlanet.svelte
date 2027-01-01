<script lang="ts">
  import { onMount } from "svelte";
  import { Application } from "pixi.js";
  import { createPlanet } from "../../../menu/planet/planet";
  let canvas: HTMLCanvasElement;
  let ready = $state(false);
  onMount(() => {
    const app = new Application();
    let closed = false;
    let planet: ReturnType<typeof createPlanet> | undefined;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const init = app
      .init({ canvas, width: 128, height: 128, backgroundAlpha: 0, preference: "webgl", autoStart: false })
      .then(() => {
        if (closed) return;
        const globe = (planet = createPlanet(app.renderer, 128));
        globe.view.position.set(64, 64);
        globe.view.width = globe.view.height = 128;
        app.stage.addChild(globe.view);
        let elapsed = 0;
        function draw() {
          globe.draw(elapsed, 0, 0);
          app.render();
          ready = true;
        }
        draw();
        app.ticker.maxFPS = 24;
        app.ticker.add((t) => {
          elapsed += t.deltaMS / 1000;
          globe.draw(elapsed, 0, 0);
        });
        function motion() {
          if (reduced.matches) app.stop();
          else app.start();
        }
        motion();
        reduced.addEventListener("change", motion);
        return () => reduced.removeEventListener("change", motion);
      });
    return () => {
      closed = true;
      void init.then((cleanup) => {
        cleanup?.();
        app.stop();
        planet?.destroy();
        app.destroy(false, { children: true });
      });
    };
  });
</script>

<div aria-hidden="true">
  {#if !ready}<img src="./favicon.png" alt="" />{/if}
  <canvas bind:this={canvas}></canvas>
  <i></i>
</div>

<style>
  div {
    position: relative;
    width: 52px;
    aspect-ratio: 1;
    flex: none;
    filter: drop-shadow(0 0 5px #5ad8ff66);
  }
  canvas,
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  i {
    position: absolute;
    inset: -1px;
    border-radius: 50%;
    border: 1px solid #ffce8855;
    animation: orbit 14s linear infinite;
  }
  i:after {
    content: "";
    position: absolute;
    left: 45%;
    top: -2px;
    width: 4px;
    height: 4px;
    background: #ffe4a5;
    border-radius: 50%;
    box-shadow: 0 0 6px 2px #ffae46;
  }
  @keyframes orbit {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    i {
      animation: none;
    }
  }
  @media (width<1100px) {
    div {
      width: 39px;
    }
  }
</style>
