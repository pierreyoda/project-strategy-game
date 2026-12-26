import path from "node:path";
import { fileURLToPath } from "node:url";

import { AssetPack, type AssetPackConfig } from "@assetpack/core";
import { pixiPipes } from "@assetpack/core/pixi";
import type { Plugin, ViteDevServer } from "vite";

// independent of Vite's root, which Storybook sets differently
const CLIENT_DIR = path.dirname(fileURLToPath(import.meta.url));

const ASSETPACK_CONFIG: AssetPackConfig = {
  entry: path.join(CLIENT_DIR, "raw-assets"),
  output: path.join(CLIENT_DIR, "public/assets"),
  cacheLocation: path.join(CLIENT_DIR, ".assetpack"),
  pipes: pixiPipes({
    // the raw assets are drawn for high density screens
    resolutions: { high: 2, default: 1 },
    // - mipmaps average blocks of pixels: wider gaps keep the textures of a sprite sheet from bleeding into each other;
    // - unrotated, which AssetPack is not by default: the portraits draw frames straight onto a canvas (see
    //   `EntityPortrait`), and a rotated one would need the whole transform for a little packing density
    texturePacker: { texturePacker: { padding: 8, allowRotation: false } },
  }),
};

/**
 * Builds the game's assets from `raw-assets/` with AssetPack, into Vite's public directory along with their
 * manifest for PixiJS's `Assets`: once when building, or watching them when serving.
 *
 * A page being served is reloaded whenever they are packed again, as Vite itself does for the code it cannot
 * swap in place. The game loads its sprite sheets once and keeps them: without a reload, art added since is
 * missing from the map, a new game included, and nothing but a warning in the console says so.
 */
export function assetPack(): Plugin {
  let isServing = false;
  let watcher: AssetPack | null = null;
  let server: ViteDevServer | null = null;

  return {
    name: "asterra:assetpack",
    configResolved(config) {
      isServing = config.command === "serve";
    },
    configureServer(devServer) {
      server = devServer;
    },
    async buildStart() {
      if (!isServing) {
        await new AssetPack(ASSETPACK_CONFIG).run();
      } else if (!watcher) {
        watcher = new AssetPack(ASSETPACK_CONFIG);
        // called after the first pack too, before any page could have loaded what was there earlier
        let isPacked = false;
        await watcher.watch(() => {
          if (isPacked) {
            server?.ws?.send?.({ type: "full-reload" });
          }
        });
        isPacked = true;
      }
    },
    async buildEnd() {
      await watcher?.stop();
      watcher = null;
    },
  };
}
