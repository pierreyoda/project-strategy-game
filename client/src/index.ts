import { app, BrowserWindow, ipcMain } from "electron";
import path from "node:path";
import started from "electron-squirrel-startup";

// Handle creating/removing shortcuts on Windows when installing/uninstalling.
if (started) {
  app.quit();
}

const createWindow = (): void => {
  const icon = app.isPackaged
    ? path.join(import.meta.dirname, `../renderer/${MAIN_WINDOW_VITE_NAME}/daybreak.png`)
    : path.join(app.getAppPath(), "public/daybreak.png");
  if (!app.isPackaged) app.dock?.setIcon(icon);
  const mainWindow = new BrowserWindow({
    icon,
    height: 720,
    width: 1280,
    useContentSize: true,
    webPreferences: {
      preload: path.join(import.meta.dirname, "preload.cjs"),
    },
  });

  // and load the index.html of the app.
  if (MAIN_WINDOW_VITE_DEV_SERVER_URL) {
    mainWindow.loadURL(MAIN_WINDOW_VITE_DEV_SERVER_URL);
  } else {
    mainWindow.loadFile(path.join(import.meta.dirname, `../renderer/${MAIN_WINDOW_VITE_NAME}/index.html`));
  }

  if (!app.isPackaged && process.env.ASTERRA_DEVTOOLS) mainWindow.webContents.openDevTools();
};

// NB: the WASM bridge is deliberately *not* loaded here. The game session lives in a dedicated
// worker in the renderer (`domains/game/session/gameSession.worker.ts`), because its map buffers
// have to reach Pixi: routing megabytes of typed arrays through `ipcRenderer` would copy them
// twice for nothing. The main process keeps what only it can do - windows, menus, and save files.

// This method will be called when Electron has finished
// initialization and is ready to create browser windows.
// Some APIs can only be used after this event occurs.
ipcMain.on("asterra:quit", (event) => {
  if (event.senderFrame === event.sender.mainFrame && BrowserWindow.fromWebContents(event.sender)) app.quit();
});
app.on("ready", createWindow);

// Quit when all windows are closed, except on macOS. There, it's common
// for applications and their menu bar to stay active until the user quits
// explicitly with Cmd + Q.
app.on("window-all-closed", () => {
  if (process.platform !== "darwin") {
    app.quit();
  }
});

app.on("activate", () => {
  // On OS X it's common to re-create a window in the app when the
  // dock icon is clicked and there are no other windows open.
  if (BrowserWindow.getAllWindows().length === 0) {
    createWindow();
  }
});

// In this file you can include the rest of your app's specific main process
// code. You can also put them in separate files and import them here.
