// Rules for Browser-tab pages (pure, tested): which addresses load, what the page may say to the UI, view bounds.

/** http(s) only, no user:password@, at most 4 KB. */
export function pageUrl(input: unknown): string | null {
  if (typeof input !== "string" || input.length > 4096) return null;
  try {
    const u = new URL(input);
    if ((u.protocol !== "http:" && u.protocol !== "https:") || u.username || u.password) return null;
    return u.toString();
  } catch {
    return null;
  }
}

/** A Browser-tab id from the UI (its space id). */
export function tabId(input: unknown): string | null {
  return typeof input === "string" && /^[\w:.-]{1,80}$/.test(input) ? input : null;
}

export interface Bounds { x: number; y: number; width: number; height: number }

/** The page's rectangle in window DIPs (CSS px of the UI times its zoom); null when unusable. */
export function viewBounds(input: unknown): Bounds | null {
  if (!input || typeof input !== "object") return null;
  const r = input as Record<string, unknown>;
  const n = (v: unknown) => (typeof v === "number" && Number.isFinite(v) ? Math.round(v) : NaN);
  const b = { x: n(r.x), y: n(r.y), width: n(r.width), height: n(r.height) };
  if (Object.values(b).some(Number.isNaN) || b.width < 1 || b.height < 1 || b.width > 20000 || b.height > 20000) return null;
  return { ...b, x: Math.max(0, b.x), y: Math.max(0, b.y) };
}

const PAGE_MESSAGES = new Set(["location", "pick", "design"]);

/** What the picker may send to the UI: one of its three messages, plain JSON, at most 64 KB. The UI checks the
 * pick's fields again (`readPick`). */
export function pageMessage(msg: unknown): Record<string, unknown> | null {
  if (!msg || typeof msg !== "object" || !PAGE_MESSAGES.has((msg as { drover?: unknown }).drover as string)) return null;
  try {
    const text = JSON.stringify(msg);
    return text.length <= 65536 ? JSON.parse(text) : null;
  } catch {
    return null;
  }
}

export type NavAction = "back" | "forward" | "reload";
export const navAction = (v: unknown): NavAction | null => (v === "back" || v === "forward" || v === "reload" ? v : null);
