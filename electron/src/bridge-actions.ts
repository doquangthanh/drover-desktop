// The checks behind the four `window.pywebview.api` actions (same rules the removed Tauri window had).
import { existsSync, realpathSync } from "node:fs";
import path from "node:path";

/** `~` expanded, made absolute, `..` folded, then symlinks resolved on the part that exists
 * (as drover-daemon `fs_access::resolve`). */
export function resolvePath(p: string, home: string, cwd: string): string {
  const expanded = p === "~" ? home : p.startsWith("~/") || p.startsWith("~\\") ? path.join(home, p.slice(2)) : p;
  const rest: string[] = [];
  let existing = path.resolve(cwd, expanded);
  while (!existsSync(existing)) {
    const parent = path.dirname(existing);
    if (parent === existing) break;
    rest.unshift(path.basename(existing));
    existing = parent;
  }
  let real = existing;
  try { real = realpathSync.native(existing); } catch { /* keep the folded path */ }
  return rest.length ? path.join(real, ...rest) : real;
}

function inside(child: string, parent: string): boolean {
  const rel = path.relative(parent, child);
  return rel === "" || (!rel.startsWith("..") && !path.isAbsolute(rel));
}

/** The real path to open, or null when it is outside the config folder. */
export function openPathTarget(p: string, configDir: string, home: string, cwd: string): string | null {
  if (typeof p !== "string" || !p) return null;
  const real = resolvePath(p, home, cwd);
  return inside(real, resolvePath(configDir, home, cwd)) ? real : null;
}

/** The folder the picker starts in: `start` when it is a folder, else home. */
export function pickerStart(start: unknown, home: string, isDir: (p: string) => boolean): string {
  return typeof start === "string" && start && isDir(start) ? start : home;
}

export function platformName(p: NodeJS.Platform): "win32" | "darwin" | "linux" {
  return p === "win32" ? "win32" : p === "darwin" ? "darwin" : "linux";
}
