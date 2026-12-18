// The tray menu as plain data (tested without Electron); `desktop-features.ts` turns it into a native menu.
import type { PaneInfo } from "./attention";
import type { Prefs } from "./prefs";

export type TrayAction =
  | { kind: "toggle-window" }
  | { kind: "open-pane"; id: string }
  | { kind: "toggle-hide-on-close" }
  | { kind: "quit" };

export type TrayItem =
  | { type: "item"; label: string; action: TrayAction; enabled?: boolean }
  | { type: "check"; label: string; checked: boolean; action: TrayAction }
  | { type: "label"; label: string }
  | { type: "separator" };

export function trayMenu(waiting: PaneInfo[], prefs: Prefs, windowShown: boolean): TrayItem[] {
  const items: TrayItem[] = [{ type: "item", label: windowShown ? "Hide Drover" : "Show Drover", action: { kind: "toggle-window" } }];
  if (waiting.length) {
    items.push({ type: "separator" }, { type: "label", label: "Needs you" });
    for (const p of waiting.slice(0, 10)) items.push({ type: "item", label: p.name, action: { kind: "open-pane", id: p.id } });
    if (waiting.length > 10) items.push({ type: "label", label: `and ${waiting.length - 10} more` });
  }
  items.push(
    { type: "separator" },
    { type: "check", label: "Keep in the tray when closed", checked: prefs.hideOnClose, action: { kind: "toggle-hide-on-close" } },
    { type: "item", label: "Quit window (agents keep running)", action: { kind: "quit" } },
  );
  return items;
}

/** The hash that makes the UI focus a pane (`#pane?id=..`, see drover-web shell/hash-routes.ts). */
export function paneHash(id: string): string {
  return `#pane?id=${encodeURIComponent(id)}`;
}
