import { Application, CanvasSource, Sprite, Texture } from "pixi.js";
import { prepareClouds } from "./clouds";
import { createLights } from "./lights";
import { WIDTH, HEIGHT } from "./common";

export async function createScene(canvas: HTMLCanvasElement, image: HTMLImageElement) {
  await image.decode();
  if (!canvas.isConnected) return;
  const app = new Application();
  await app.init({ canvas, preference: "webgl", width: 1920, height: 1080, autoStart: false });
  if (!canvas.isConnected) {
    app.destroy(false);
    return;
  }
  // The art, cloud mattes and animation paths all use the original plate's coordinates.
  app.stage.scale.set(canvas.width / WIDTH, canvas.height / HEIGHT);
  const clouds = prepareClouds(image);
  const lights = createLights();
  const sky = new Texture({ source: new CanvasSource({ resource: clouds.sky }) });
  app.stage.addChild(new Sprite(sky), clouds.view, lights.view);
  return {
    draw(phase: number) {
      clouds.draw(phase);
      lights.draw(phase);
      app.render();
    },
    destroy() {
      app.destroy(false, { children: true });
      sky.destroy(true);
      clouds.destroy();
      lights.destroy();
    },
  };
}
