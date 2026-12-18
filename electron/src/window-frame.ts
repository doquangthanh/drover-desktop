// Linux and Windows: no system title bar, as the native window had. The UI draws minimize / maximize / close at the
// right end of its top bar and marks the empty parts of the bar as the drag area (CSS `app-region: drag`). macOS keeps
// its own title bar and buttons.
import { ipcMain } from "electron";
import type { BrowserWindow, IpcMainInvokeEvent } from "electron";

export const customFrame = (platform: NodeJS.Platform): boolean => platform !== "darwin";

export function installWindowFrame(window: () => BrowserWindow | null, fromUi: (e: IpcMainInvokeEvent) => boolean): void {
  ipcMain.handle("drover:window", (e, action: unknown) => {
    const w = window();
    if (!w || !fromUi(e)) return null;
    if (action === "minimize") w.minimize();
    else if (action === "maximize") { if (w.isMaximized()) w.unmaximize(); else w.maximize(); }
    else if (action === "close") w.close(); // the tray setting may hide it instead (desktop-features.ts)
    return { custom: customFrame(process.platform), maximized: w.isMaximized() };
  });
}

type Edge = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";
const EDGES = new Set<string>(["n", "s", "e", "w", "ne", "nw", "se", "sw"]);

/** New bounds when `edge` was dragged by (dx, dy) screen px from `b`; never smaller than `min`. Pure, tested. */
export function resized(b: { x: number; y: number; width: number; height: number }, edge: Edge, dx: number, dy: number,
  min: { width: number; height: number }) {
  let { x, y, width, height } = b;
  if (edge.includes("e")) width = Math.max(min.width, b.width + dx);
  if (edge.includes("s")) height = Math.max(min.height, b.height + dy);
  if (edge.includes("w")) { width = Math.max(min.width, b.width - dx); x = b.x + b.width - width; }
  if (edge.includes("n")) { height = Math.max(min.height, b.height - dy); y = b.y + b.height - height; }
  return { x: Math.round(x), y: Math.round(y), width: Math.round(width), height: Math.round(height) };
}

/** Resizing from the UI's edge strips: a window without a system frame gets no resize border on Linux. The UI sends
 * "start" on pointer down, then the pointer's travel since then; the window's bounds at "start" are the base. */
export function installWindowResize(window: () => BrowserWindow | null, fromUi: (e: IpcMainInvokeEvent) => boolean,
  min: { width: number; height: number }): void {
  let base: Electron.Rectangle | null = null;
  ipcMain.handle("drover:window-resize", (e, edge: unknown, dx: unknown, dy: unknown) => {
    const w = window();
    if (!w || !fromUi(e) || typeof edge !== "string" || !EDGES.has(edge) || w.isMaximized()) return;
    if (dx === "start") { base = w.getBounds(); return; }
    if (!base || typeof dx !== "number" || typeof dy !== "number" || !Number.isFinite(dx) || !Number.isFinite(dy)) return;
    w.setBounds(resized(base, edge as Edge, dx, dy, min));
  });
}

/** Tell the UI when the window is maximized or restored, so the middle button draws the right glyph. */
export function reportMaximized(w: BrowserWindow): void {
  const send = () => { if (!w.isDestroyed()) w.webContents.send("drover:window-state", { maximized: w.isMaximized() }); };
  w.on("maximize", send);
  w.on("unmaximize", send);
  w.webContents.on("did-finish-load", send);
}
