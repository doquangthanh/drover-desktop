// Preload of a Browser-tab page (any website or dev server: untrusted). Gives the Design Mode picker one narrow
// channel to the window, `window.__droverBridge`: post a message out, receive messages from the Drover UI.
// Nothing else of Electron or Node is reachable from the page.
import { contextBridge, ipcRenderer } from "electron";

let listener: ((msg: unknown) => void) | null = null;

ipcRenderer.on("drover-page:to-page", (_e, msg: unknown) => listener?.(msg));

contextBridge.exposeInMainWorld("__droverBridge", {
  post: (msg: unknown) => ipcRenderer.send("drover-page:from-page", msg),
  onMessage: (fn: (msg: unknown) => void) => { if (typeof fn === "function") listener = fn; },
});
