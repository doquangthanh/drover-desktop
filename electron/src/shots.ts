// Screenshots of picked elements: `<state_dir>/browser-shots/`, newest 50 kept, at most 2000x2000 px.
import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";

export const KEEP_SHOTS = 50;
const MAX_SIDE = 2000;
const PAD = 8; // a little room around the element

export interface Rect { x: number; y: number; width: number; height: number }

/** The element's box (page CSS px), padded, clipped to the visible page and capped; null when nothing is visible. */
export function shotRect(el: unknown, view: { width: number; height: number }): Rect | null {
  if (!el || typeof el !== "object") return null;
  const r = el as Record<string, unknown>;
  const n = (v: unknown) => (typeof v === "number" && Number.isFinite(v) ? v : NaN);
  const [x, y, w, h] = [n(r.x), n(r.y), n(r.width), n(r.height)];
  if ([x, y, w, h].some(Number.isNaN)) return null;
  const left = Math.max(0, Math.floor(x - PAD)), top = Math.max(0, Math.floor(y - PAD));
  const right = Math.min(view.width, Math.ceil(x + w + PAD)), bottom = Math.min(view.height, Math.ceil(y + h + PAD));
  if (right - left < 1 || bottom - top < 1) return null;
  return { x: left, y: top, width: Math.min(MAX_SIDE, right - left), height: Math.min(MAX_SIDE, bottom - top) };
}

/** `shot-<time>-<tab>.png`: sorts by time, so pruning keeps the newest. */
export function shotName(tab: string, now: Date): string {
  const t = now.toISOString().replace(/[-:]/g, "").replace(/\.(\d+)Z$/, "$1Z");
  return `shot-${t}-${tab.replace(/[^\w-]/g, "_")}.png`;
}

/** A screenshot this window wrote: directly in `dir`, named like `shotName`. */
export function isShotPath(dir: string, file: unknown): boolean {
  return typeof file === "string" && path.dirname(path.resolve(file)) === path.resolve(dir)
    && /^shot-[\w]+-[\w-]+\.png$/.test(path.basename(file));
}

/** Remove all but the newest `keep` shots. */
export function pruneShots(dir: string, keep = KEEP_SHOTS): void {
  let names: string[];
  try { names = readdirSync(dir).filter((n) => /^shot-.*\.png$/.test(n)).sort(); } catch { return; }
  for (const n of names.slice(0, Math.max(0, names.length - keep))) rmSync(path.join(dir, n), { force: true });
}

/** Write the PNG and prune; returns its path. */
export function saveShot(dir: string, tab: string, png: Buffer, now = new Date()): string {
  mkdirSync(dir, { recursive: true });
  const file = path.join(dir, shotName(tab, now));
  writeFileSync(file, png);
  pruneShots(dir);
  return file;
}
