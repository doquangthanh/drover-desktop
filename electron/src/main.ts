// Drover's desktop window: starts (or finds) the daemon and shows its React UI. Closing the window never stops
// agents: they live in the daemon. A second launch focuses this window and passes its `--hash`. Tray, shortcut and
// taskbar flash: desktop-features.ts. Browser tabs as real pages: browser-views.ts.
import { app, BrowserWindow, dialog, ipcMain, Menu, nativeTheme, screen, session, shell } from "electron";
import type { IpcMainInvokeEvent } from "electron";
import { statSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { openPathTarget, pickerStart, platformName } from "./bridge-actions";
import { installBrowserViews, isBrowserPage } from "./browser-views";
import { configDir, currentPathEnv, stateDir } from "./daemon-paths";
import { startDesktopFeatures, type DesktopFeatures } from "./desktop-features";
import { drBinary, ensureDaemon, followDaemon, isAlive, readInfo, startBackground, uiUrl } from "./daemon-link";
import type { DaemonInfo } from "./daemon-link";
import { externalUrl, hashArg, isDaemonPage } from "./nav-guard";
import { pageUrl } from "./page-rules";
import { customFrame, installWindowFrame, installWindowResize, reportMaximized } from "./window-frame";
import { loadState, MIN_SIZE, placeOnScreen, saveState } from "./window-state";

const home = os.homedir();
const dirs = { state: stateDir(currentPathEnv(home)), config: configDir(currentPathEnv(home)) };
const infoFile = path.join(dirs.state, "daemon.json");
const read = () => readInfo(infoFile);
const ALLOWED_PERMISSIONS = new Set(["clipboard-read", "clipboard-sanitized-write", "notifications", "fullscreen"]);

let win: BrowserWindow | null = null;
let daemon: DaemonInfo | null = null;
let features: DesktopFeatures | null = null;
let quitting = false;

const isDir = (p: string) => { try { return statSync(p).isDirectory(); } catch { return false; } };

function focus(): void {
  if (!win) return;
  if (win.isMinimized()) win.restore();
  win.show();
  win.focus();
}

/** IPC only from the UI's own top frame (never from a dev-server page in an iframe). */
function fromUi(e: IpcMainInvokeEvent): boolean {
  return !!win && !!daemon && e.sender === win.webContents && e.senderFrame === win.webContents.mainFrame
    && isDaemonPage(e.senderFrame.url, daemon.port);
}

function registerBridge(): void {
  ipcMain.handle("drover:pick_folder", async (e, start: unknown) => {
    if (!fromUi(e) || !win) return null;
    const r = await dialog.showOpenDialog(win, { defaultPath: pickerStart(start, home, isDir),
      properties: ["openDirectory", "createDirectory"] });
    return r.canceled ? null : r.filePaths[0] ?? null;
  });
  ipcMain.handle("drover:open_path", async (e, p: unknown) => {
    const target = fromUi(e) && typeof p === "string" ? openPathTarget(p, dirs.config, home, process.cwd()) : null;
    return target ? (await shell.openPath(target)) === "" : false;
  });
  ipcMain.handle("drover:platform", (e) => (fromUi(e) ? platformName(process.platform) : null));
  ipcMain.handle("drover:set_dark_title", (e, dark: unknown) => {
    if (fromUi(e)) nativeTheme.themeSource = dark ? "dark" : "light";
  });
}

function guardContents(): void {
  app.on("web-contents-created", (_e, contents) => {
    contents.setWindowOpenHandler(({ url }) => {
      const ext = externalUrl(url);
      if (ext) void shell.openExternal(ext);
      return { action: "deny" };
    });
    contents.on("will-navigate", (e, url) => {
      if (isBrowserPage(contents) ? pageUrl(url) : daemon && isDaemonPage(url, daemon.port)) return;
      e.preventDefault();
      const ext = externalUrl(url);
      if (ext) void shell.openExternal(ext);
    });
    contents.on("will-attach-webview", (e) => e.preventDefault());
  });
  session.defaultSession.setPermissionRequestHandler((wc, permission, done, details) => {
    done(!!daemon && ALLOWED_PERMISSIONS.has(permission) && isDaemonPage(details.requestingUrl ?? wc.getURL(), daemon.port));
  });
}

function createWindow(info: DaemonInfo, hash: string): BrowserWindow {
  const state = placeOnScreen(loadState(dirs.state), screen.getAllDisplays().map((d) => d.workArea));
  const w = new BrowserWindow({
    ...state, minWidth: MIN_SIZE.width, minHeight: MIN_SIZE.height, title: "Drover", backgroundColor: "#131518",
    show: false, autoHideMenuBar: true, frame: !customFrame(process.platform), icon: path.join(__dirname, "..", "assets", "icon.png"),
    webPreferences: { preload: path.join(__dirname, "preload-ui.cjs"), contextIsolation: true, sandbox: true,
      nodeIntegration: false, spellcheck: false },
  });
  if (state.maximized) w.maximize();
  reportMaximized(w);
  w.once("ready-to-show", () => w.show());
  w.on("close", (e) => {
    saveState(dirs.state, { ...w.getNormalBounds(), maximized: w.isMaximized() });
    if (!quitting && features?.hideOnClose()) { e.preventDefault(); w.hide(); }
  });
  w.webContents.on("before-input-event", (e, input) => {
    if (input.type === "keyDown" && input.key === "F12") { w.webContents.toggleDevTools(); e.preventDefault(); }
  });
  void w.loadURL(uiUrl(info) + hash);
  return w;
}

function setHash(hash: string): void {
  if (win && hash) void win.webContents.executeJavaScript(`location.hash = ${JSON.stringify(hash)}`);
}

async function start(): Promise<void> {
  const bin = drBinary(path.dirname(app.getPath("exe")), process.platform, process.env);
  try {
    daemon = await ensureDaemon({ read, alive: isAlive, start: () => startBackground(bin) });
  } catch (e) {
    dialog.showErrorBox("Drover", `${(e as Error).message}\n\nDaemon program: ${bin}`);
    app.exit(10);
    return;
  }
  // No app menu: its accelerators (Ctrl+W, Ctrl+R, ...) would steal Drover's own keys. F12 opens DevTools.
  if (process.platform !== "darwin") Menu.setApplicationMenu(null);
  guardContents();
  registerBridge();
  installWindowFrame(() => win, fromUi);
  installWindowResize(() => win, fromUi, MIN_SIZE);
  win = createWindow(daemon, hashArg(process.argv));
  win.on("closed", () => { win = null; });
  const pages = installBrowserViews({ window: () => win, fromUi, shotsDir: path.join(dirs.state, "browser-shots") });
  win.webContents.on("did-navigate", () => pages.closeAll()); // a reloaded UI starts with no Browser tabs
  features = startDesktopFeatures({ window: () => win, daemon: () => daemon, stateDir: dirs.state,
    open: (hash) => { focus(); setHash(hash); } });
  followDaemon(daemon, read, isAlive, (next) => {
    if (!win) return false;
    daemon = next;
    void win.loadURL(uiUrl(next));
    return true;
  });
}

if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on("second-instance", (_e, argv) => { focus(); setHash(hashArg(argv)); });
  app.on("before-quit", () => { quitting = true; });
  app.on("will-quit", () => features?.stop());
  app.on("window-all-closed", () => app.quit());
  void app.whenReady().then(start);
}
