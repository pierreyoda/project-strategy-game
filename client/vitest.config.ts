import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

// Of the renderer's plugins, only Svelte is needed: for the runes of `.svelte.ts` modules, not Tailwind nor AssetPack
export default defineConfig({
  plugins: [svelte()],
  server: {
    // the game's scripts, as in the renderer: Vitest keeps modules from one run to the next, and Vite only lets
    // through what it has seen imported, so a script changed since would be refused to the module it kept
    fs: { allow: [".", "../scripts"] },
  },
  test: {
    include: ["src/**/*.test.ts"],
    // a DOM, for Svelte to compile modules as the renderer runs them and for the browser APIs they use
    environment: "happy-dom",
  },
});
