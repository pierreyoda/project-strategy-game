import { Application, RendererType } from "pixi.js";
import { createBackdrop } from "./backdrop";
import { width, height } from "./artwork";
import { radius } from "./planet/planet";

export async function createScene(canvas: HTMLCanvasElement) {
  const app = new Application();
  await app.init({ canvas, preference: "webgl", width: 1920, height: 1080, autoStart: false });
  if (!canvas.isConnected || app.renderer.type !== RendererType.WEBGL || !canvas.getContext("webgl2")) {
    app.destroy(false);
    return;
  }
  app.stage.scale.set(canvas.width / width, canvas.height / height);
  const size = Math.max(1024, Math.min(1536, Math.round((canvas.clientWidth * window.devicePixelRatio * 2) / 3)));
  let backdrop: ReturnType<typeof createBackdrop>;
  try {
    backdrop = createBackdrop(app.stage, app.renderer, size);
  } catch (error) {
    app.destroy(false, { children: true });
    throw error;
  }
  let time = 0,
    spin = 0,
    tilt = 0,
    playing = false,
    previous = 0,
    frame = 0;
  let drag: undefined | { id: number; x: number; y: number; spin: number; tilt: number };
  const events = new AbortController();
  const options = { signal: events.signal };
  function render() {
    backdrop.draw(time, spin, tilt);
    app.render();
  }
  function tick(now: number) {
    frame = 0;
    if (document.hidden) return;
    if (playing) {
      if (!drag && previous && now - previous < 31) {
        frame = requestAnimationFrame(tick);
        return;
      }
      if (previous) time += Math.min(80, now - previous) / 1000;
      previous = now;
      frame = requestAnimationFrame(tick);
    }
    render();
  }
  function restart() {
    cancelAnimationFrame(frame);
    frame = 0;
    previous = 0;
    if (!document.hidden) frame = requestAnimationFrame(tick);
  }
  document.addEventListener("visibilitychange", restart, options);
  canvas.addEventListener("webglcontextrestored", restart, options);
  canvas.addEventListener(
    "pointerdown",
    (e) => {
      if (e.button !== 0 || drag) return;
      canvas.setPointerCapture(e.pointerId);
      drag = { id: e.pointerId, x: e.clientX, y: e.clientY, spin, tilt };
    },
    options,
  );
  canvas.addEventListener(
    "pointermove",
    (e) => {
      if (!drag || drag.id !== e.pointerId) return;
      const scale = (canvas.clientWidth / width) * radius;
      spin = drag.spin + (e.clientX - drag.x) / scale;
      tilt = Math.max(-1.3, Math.min(1.3, drag.tilt - (e.clientY - drag.y) / scale));
      if (!frame) frame = requestAnimationFrame(tick);
    },
    options,
  );
  function endDrag(e: PointerEvent) {
    if (drag?.id === e.pointerId) drag = undefined;
  }
  canvas.addEventListener("pointerup", endDrag, options);
  canvas.addEventListener("pointercancel", endDrag, options);
  canvas.addEventListener("lostpointercapture", endDrag, options);
  function destroy() {
    events.abort();
    cancelAnimationFrame(frame);
    // Release Pixi’s shader bindings before disposing the textures they reference.
    app.destroy(false, { children: true });
    backdrop.destroy();
  }
  try {
    render();
  } catch (error) {
    destroy();
    throw error;
  }
  return {
    setPlaying(value: boolean) {
      playing = value;
      restart();
    },
    destroy,
  };
}
