// Tray, global shortcut and taskbar flash around the Drover window. Notifications stay with the daemon
// (`[notify]` settings), so the window never announces a change twice.
import { app, globalShortcut, Menu, nativeImage, Tray } from "electron";
import type { BrowserWindow, MenuItemConstructorOptions } from "electron";
import path from "node:path";
import { applyEvent, needsYou, newlyBlocked, trayTooltip, type Panes } from "./attention";
import type { DaemonInfo } from "./daemon-link";
import { watchDaemonEvents } from "./daemon-events";
import { loadPrefs, savePrefs, type Prefs } from "./prefs";
import { paneHash, trayMenu, type TrayAction, type TrayItem } from "./tray-menu";

export interface DesktopHost {
  window: () => BrowserWindow | null;
  daemon: () => DaemonInfo | null;
  stateDir: string;
  /** Show and focus the window, then open a UI link (`#pane?id=..`), if any. */
  open: (hash: string) => void;
}

export interface DesktopFeatures {
  /** True when closing the window should hide it to the tray. */
  hideOnClose: () => boolean;
  stop: () => void;
}

export function startDesktopFeatures(host: DesktopHost): DesktopFeatures {
  let prefs: Prefs = loadPrefs(host.stateDir);
  let panes: Panes = new Map();
  let tray: Tray | null = null;

  const shown = () => { const w = host.window(); return !!w && w.isVisible() && !w.isMinimized(); };
  const toggle = () => {
    const w = host.window();
    if (!w) return;
    // Minimize, never hide: on GNOME without the AppIndicator extension the tray icon exists but is not shown,
    // and a hidden window would be out of reach. Hiding to the tray is only the opt-in close behaviour.
    if (shown() && w.isFocused()) w.minimize();
    else host.open("");
  };
  const run = (a: TrayAction) => {
    if (a.kind === "toggle-window") toggle();
    else if (a.kind === "open-pane") host.open(paneHash(a.id));
    else if (a.kind === "toggle-hide-on-close") { prefs = { ...prefs, hideOnClose: !prefs.hideOnClose }; savePrefs(host.stateDir, prefs); refresh(); }
    else app.quit();
  };
  const native = (i: TrayItem): MenuItemConstructorOptions =>
    i.type === "separator" ? { type: "separator" }
      : i.type === "label" ? { label: i.label, enabled: false }
      : i.type === "check" ? { type: "checkbox", label: i.label, checked: i.checked, click: () => run(i.action) }
      : { label: i.label, enabled: i.enabled ?? true, click: () => run(i.action) };
  function refresh(): void {
    if (!tray) return;
    const waiting = needsYou(panes);
    tray.setToolTip(trayTooltip(waiting));
    tray.setContextMenu(Menu.buildFromTemplate(trayMenu(waiting, prefs, shown()).map(native)));
  }

  try {
    const icon = nativeImage.createFromPath(path.join(__dirname, "..", "assets", "icon.png")).resize({ width: 22, height: 22 });
    tray = new Tray(icon);
    tray.on("click", toggle); // Windows; Linux tray hosts mostly open the menu instead
    refresh();
  } catch (e) {
    console.warn(`no tray icon (${(e as Error).message}); closing the window quits it`);
    tray = null;
  }

  if (prefs.hotkey) {
    try {
      if (!globalShortcut.register(prefs.hotkey, toggle)) console.warn(`shortcut ${prefs.hotkey} is taken by another program`);
    } catch (e) {
      console.warn(`bad shortcut ${prefs.hotkey}: ${(e as Error).message}`);
    }
  }

  const stopEvents = watchDaemonEvents(host.daemon, (name, data) => {
    const before = panes;
    panes = applyEvent(panes, name, data);
    if (panes === before) return;
    const w = host.window();
    if (w && !w.isFocused() && newlyBlocked(before, panes).length) w.flashFrame(true);
    refresh();
  });
  const onWindowChange = () => { host.window()?.flashFrame(false); refresh(); };
  for (const ev of ["focus", "show", "hide", "minimize", "restore"] as const) host.window()?.on(ev as "focus", onWindowChange);

  return {
    hideOnClose: () => prefs.hideOnClose && !!tray,
    stop: () => { stopEvents(); globalShortcut.unregisterAll(); tray?.destroy(); tray = null; },
  };
}
