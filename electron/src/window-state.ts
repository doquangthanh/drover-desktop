// Window size and position, remembered in `<state_dir>/electron-window.json`.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

export interface WindowState { x?: number; y?: number; width: number; height: number; maximized: boolean }
export interface Area { x: number; y: number; width: number; height: number }

export const DEFAULT_STATE: WindowState = { width: 1440, height: 900, maximized: false };
export const MIN_SIZE = { width: 360, height: 480 };

const int = (v: unknown) => (typeof v === "number" && Number.isFinite(v) ? Math.round(v) : undefined);

/** Junk-safe: unknown input gives the default; sizes are kept within [min, 10000]. */
export function sanitizeState(raw: unknown): WindowState {
  if (!raw || typeof raw !== "object") return { ...DEFAULT_STATE };
  const r = raw as Record<string, unknown>;
  const clamp = (v: number | undefined, min: number, def: number) => Math.min(10000, Math.max(min, v ?? def));
  const out: WindowState = {
    width: clamp(int(r.width), MIN_SIZE.width, DEFAULT_STATE.width),
    height: clamp(int(r.height), MIN_SIZE.height, DEFAULT_STATE.height),
    maximized: r.maximized === true,
  };
  const x = int(r.x), y = int(r.y);
  if (x !== undefined && y !== undefined) { out.x = x; out.y = y; }
  return out;
}

/** Drop the position when the title bar would be off every screen (a monitor was unplugged). */
export function placeOnScreen(s: WindowState, areas: Area[]): WindowState {
  if (s.x === undefined || s.y === undefined) return s;
  const { x, y } = s;
  const visible = areas.some((a) => x + 100 > a.x && x < a.x + a.width - 50 && y >= a.y && y < a.y + a.height - 30);
  if (visible) return s;
  const { x: _x, y: _y, ...rest } = s;
  return rest;
}

export function loadState(dir: string): WindowState {
  try {
    return sanitizeState(JSON.parse(readFileSync(path.join(dir, "electron-window.json"), "utf8")));
  } catch {
    return { ...DEFAULT_STATE };
  }
}

export function saveState(dir: string, s: WindowState): void {
  try {
    mkdirSync(dir, { recursive: true });
    writeFileSync(path.join(dir, "electron-window.json"), JSON.stringify(sanitizeState(s)));
  } catch { /* not worth failing a window close over */ }
}
