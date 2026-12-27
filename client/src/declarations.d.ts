/// <reference types="@electron-forge/plugin-vite/forge-vite-env" />
interface Window {
  asterra?: { quit: () => void };
}
