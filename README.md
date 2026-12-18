# drover-desktop

The Drover desktop app: the daemon's React UI (drover-web) in Electron. The GPUI window (`drover-native`) and the
Tauri window were removed. Plan: drover-core `plans/261203-1648-electron-shell-in-drover-desktop/`.

## Electron window (`electron/`)

- Finds the daemon through `<state_dir>/daemon.json` (same rules as `drover-daemon/src/paths.rs`), starts
  `dr server run --background` when none answers (`DROVER_BIN`, else `drover-server`/`dr` next to the program, else PATH),
  and follows it when it restarts on a new port.
- Gives the UI `window.pywebview.api` (pick_folder, open_path, platform, set_dark_title)
  plus `window.droverDesktop.shell = "electron"`. F12 opens DevTools. No app menu (its keys would steal Drover's).
- Tray (agents that need you; "Keep in the tray when closed"), global shortcut `Ctrl+Alt+Shift+D` (minimizes/restores),
  taskbar flash when an agent starts waiting. Settings: `<state_dir>/electron-prefs.json` (`hideOnClose`, `hotkey`).
  Desktop notifications come from the daemon (`[notify]`), not from this window. GNOME shows the tray only with the
  AppIndicator extension enabled.
- Dev: `cd electron && npm ci && npm start` (needs a daemon or `dr` on PATH). Checks: `npm run typecheck`, `npm test`.
