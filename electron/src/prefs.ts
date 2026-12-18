// Desktop-window preferences in `<state_dir>/electron-prefs.json` (edit by hand or from the tray menu).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

export interface Prefs {
  /** Closing the window hides it to the tray instead of quitting it (agents run on either way). */
  hideOnClose: boolean;
  /** Global shortcut that shows/hides the window (Electron accelerator); "" turns it off. */
  hotkey: string;
}

// Not Ctrl+Alt+D: GNOME uses it for "show desktop" and takes it before any app.
export const DEFAULT_PREFS: Prefs = { hideOnClose: false, hotkey: "CommandOrControl+Alt+Shift+D" };
const FILE = "electron-prefs.json";

export function sanitizePrefs(raw: unknown): Prefs {
  const r = raw && typeof raw === "object" ? (raw as Record<string, unknown>) : {};
  const hotkey = typeof r.hotkey === "string" && r.hotkey.length <= 64 && /^[\w+]*$/.test(r.hotkey) ? r.hotkey : DEFAULT_PREFS.hotkey;
  return { hideOnClose: r.hideOnClose === true, hotkey };
}

export function loadPrefs(dir: string): Prefs {
  try {
    return sanitizePrefs(JSON.parse(readFileSync(path.join(dir, FILE), "utf8")));
  } catch {
    return { ...DEFAULT_PREFS };
  }
}

export function savePrefs(dir: string, p: Prefs): void {
  try {
    mkdirSync(dir, { recursive: true });
    writeFileSync(path.join(dir, FILE), JSON.stringify(sanitizePrefs(p), null, 2));
  } catch { /* the menu still reflects the change for this run */ }
}
