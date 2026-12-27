import { contextBridge, ipcRenderer } from "electron";
contextBridge.exposeInMainWorld("asterra", { quit: () => ipcRenderer.send("asterra:quit") });
