// Runs before the React UI (sandboxed, isolated). Gives it `window.pywebview.api` (the API the older
// windows gave, so the UI needs no change), plus `window.droverDesktop`: which shell it is in and the
// Browser tabs as real pages (browser-views.ts).
import { contextBridge, ipcRenderer, webFrame } from "electron";

const api = {
  pick_folder: (start?: string) => ipcRenderer.invoke("drover:pick_folder", String(start ?? "")),
  open_path: (path: string) => ipcRenderer.invoke("drover:open_path", String(path)),
  platform: () => ipcRenderer.invoke("drover:platform"),
  set_dark_title: (dark: boolean) => ipcRenderer.invoke("drover:set_dark_title", !!dark),
};

interface Rect { x: number; y: number; width: number; height: number }

const browser = {
  open: (tab: string, url: string) => ipcRenderer.invoke("drover:browser-open", tab, url),
  /** `rect` in the UI's CSS px; the window wants DIPs, so the UI zoom is applied here. */
  setBounds: (tab: string, rect: Rect) => {
    const z = webFrame.getZoomFactor();
    return ipcRenderer.invoke("drover:browser-bounds", tab,
      { x: rect.x * z, y: rect.y * z, width: rect.width * z, height: rect.height * z });
  },
  hide: (tab: string) => ipcRenderer.invoke("drover:browser-hide", tab),
  close: (tab: string) => ipcRenderer.invoke("drover:browser-close", tab),
  nav: (tab: string, action: string) => ipcRenderer.invoke("drover:browser-nav", tab, action),
  design: (tab: string, on: boolean) => ipcRenderer.invoke("drover:browser-design", tab, !!on),
  /** `dr browser` request on this tab's page: {text, path?} or {error}. */
  agent: (tab: string, action: string, args: unknown) => ipcRenderer.invoke("drover:browser-agent", tab, { action: String(action), args }),
  /** Open a pick screenshot (a path from a pick's `extras.screenshot`) in the system viewer. */
  openShot: (file: string) => ipcRenderer.invoke("drover:browser-shot-open", String(file)),
  /** Page events `{tab, drover: "location"|"loading"|"ready"|"pick"|"design"|"error", ...}`; returns unsubscribe. */
  onEvent: (fn: (msg: unknown) => void) => {
    const h = (_e: unknown, msg: unknown) => fn(msg);
    ipcRenderer.on("drover:browser-event", h);
    return () => { ipcRenderer.removeListener("drover:browser-event", h); };
  },
};

contextBridge.exposeInMainWorld("pywebview", { api });
/** The window's own buttons (Linux / Windows draw them in the UI's top bar: window-frame.ts). */
const frame = {
  /** "minimize" | "maximize" (toggles) | "close" | "state"; resolves {custom, maximized}. */
  act: (action: string) => ipcRenderer.invoke("drover:window", String(action)),
  /** Edge drag: ("se", "start") on pointer down, then ("se", dx, dy) = screen px moved since. */
  resize: (edge: string, dx: number | "start", dy?: number) =>
    ipcRenderer.invoke("drover:window-resize", String(edge), dx === "start" ? "start" : Number(dx), Number(dy ?? 0)),
  onState: (fn: (s: { maximized: boolean }) => void) => {
    const h = (_e: unknown, s: { maximized: boolean }) => fn(s);
    ipcRenderer.on("drover:window-state", h);
    return () => { ipcRenderer.removeListener("drover:window-state", h); };
  },
};

contextBridge.exposeInMainWorld("droverDesktop", { shell: "electron", browser, frame });

// DOM events are shared between worlds: the UI's `pywebviewready` listener (core/theme.ts) hears this.
const ready = () => window.dispatchEvent(new Event("pywebviewready"));
if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", ready);
else ready();
