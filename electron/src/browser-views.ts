// Browser tabs of the UI as real Chromium pages (WebContentsView) laid over the UI where its page area is.
// Any http(s) address loads directly (no proxy). The Design Mode picker ships with the app and
// talks through `preload-page.ts`. Pages live in their own session and never see the UI, its token or Node.
// A pick carries `extras`: a screenshot of the element and the page's console errors / failed requests (CDP).
import { ipcMain, session, shell, WebContentsView } from "electron";
import type { BrowserWindow, IpcMainEvent, IpcMainInvokeEvent, WebContents } from "electron";
import path from "node:path";
import pickerSource from "./design.picker.js";
import { runAgent } from "./browser-agent";
import { agentRequest } from "./browser-agent-rules";
import { attachPageLog, type PageLog } from "./browser-cdp";
import { navAction, pageMessage, pageUrl, tabId, viewBounds } from "./page-rules";
import { isShotPath, saveShot, shotRect } from "./shots";

export interface BrowserViewsHost {
  window: () => BrowserWindow | null;
  /** The call comes from the UI's own top frame. */
  fromUi: (e: IpcMainInvokeEvent) => boolean;
  /** Where pick screenshots go (`<state_dir>/browser-shots`). */
  shotsDir: string;
}

const PARTITION = "persist:drover-browser";
const views = new Map<string, WebContentsView>(); // tab -> view
const tabOf = new Map<number, string>(); // webContents id -> tab
const logs = new Map<string, PageLog>(); // tab -> console / network log

/** Back/forward as Chromium will do them: it skips entries a page added without a user gesture, so these can be
 * false while the raw history has entries (an index check would enable buttons that do nothing). */
function historyState(wc: WebContents): { canBack: boolean; canForward: boolean } {
  return { canBack: wc.navigationHistory.canGoBack(), canForward: wc.navigationHistory.canGoForward() };
}

/** True for the web contents of a Browser-tab page (navigation rules differ from the UI's). */
export const isBrowserPage = (c: WebContents) => tabOf.has(c.id);

export function installBrowserViews(host: BrowserViewsHost): { closeAll: () => void } {
  const toUi = (tab: string, msg: Record<string, unknown>) => {
    const w = host.window();
    if (w && !w.isDestroyed()) w.webContents.send("drover:browser-event", { ...msg, tab });
  };

  session.fromPartition(PARTITION).setPermissionRequestHandler((_wc, permission, done) => done(permission === "clipboard-sanitized-write"));

  function create(tab: string): WebContentsView {
    const view = new WebContentsView({ webPreferences: { preload: path.join(__dirname, "preload-page.cjs"), partition: PARTITION,
      sandbox: true, contextIsolation: true, nodeIntegration: false, spellcheck: false } });
    view.setBackgroundColor("#ffffff");
    view.setVisible(false);
    host.window()?.contentView.addChildView(view);
    const wc = view.webContents;
    tabOf.set(wc.id, tab);
    logs.set(tab, attachPageLog(wc));
    const where = () => toUi(tab, { drover: "location", href: wc.getURL(), title: wc.getTitle(), ...historyState(wc) });
    wc.on("did-navigate", where);
    wc.on("did-navigate-in-page", where);
    wc.on("page-title-updated", where);
    wc.on("did-start-navigation", (d) => {
      if (!d.isMainFrame || d.isSameDocument) return;
      logs.get(tab)?.reset();
      toUi(tab, { drover: "loading" });
    });
    wc.on("dom-ready", async () => {
      const url = wc.getURL();
      try {
        await wc.executeJavaScript(pickerSource);
        if (wc.isDestroyed() || wc.getURL() !== url) return;
        wc.send("drover-page:to-page", { drover: "hello" });
        toUi(tab, { drover: "ready" });
      } catch {
        if (!wc.isDestroyed() && wc.getURL() === url) {
          toUi(tab, { drover: "error", message: "Design Mode could not start on this page. Reload to try again." });
        }
      }
    });
    wc.on("did-fail-load", (_e, code, desc, url, isMain) => {
      if (isMain && code !== -3) toUi(tab, { drover: "error", message: `${desc} (${url})` }); // -3: aborted by a new load
    });
    wc.on("render-process-gone", (_e, d) => toUi(tab, { drover: "error", message: `The page stopped (${d.reason}). Reload it.` }));
    views.set(tab, view);
    return view;
  }

  function close(tab: string): void {
    const view = views.get(tab);
    if (!view) return;
    views.delete(tab);
    logs.delete(tab);
    tabOf.delete(view.webContents.id);
    host.window()?.contentView.removeChildView(view);
    view.webContents.close();
  }

  const handle = (name: string, fn: (tab: string, arg: unknown) => unknown) =>
    ipcMain.handle(`drover:browser-${name}`, (e, rawTab: unknown, arg: unknown) => {
      const tab = tabId(rawTab);
      return host.fromUi(e) && tab ? fn(tab, arg) : null;
    });

  handle("open", (tab, url) => {
    const target = pageUrl(url);
    if (!target) return false;
    void (views.get(tab) ?? create(tab)).webContents.loadURL(target).catch(() => {});
    return true;
  });
  handle("bounds", (tab, rect) => {
    const view = views.get(tab), b = viewBounds(rect);
    if (view && b) { view.setBounds(b); view.setVisible(true); }
  });
  handle("hide", (tab) => views.get(tab)?.setVisible(false));
  handle("close", (tab) => close(tab));
  handle("nav", (tab, action) => {
    const wc = views.get(tab)?.webContents, a = navAction(action);
    if (!wc || !a) return;
    if (a === "back") wc.navigationHistory.goBack();
    else if (a === "forward") wc.navigationHistory.goForward();
    else wc.reload();
  });
  // `dr browser` (daemon -> UI -> here): {action, args} on this tab's page. Answers {text, path?} or {error}.
  handle("agent", async (tab, arg) => {
    const a = (arg && typeof arg === "object" ? arg : {}) as { action?: unknown; args?: unknown };
    const r = agentRequest(a.action, a.args);
    if (typeof r === "string") return { error: r };
    const view = views.get(tab);
    if (!view || view.webContents.isDestroyed()) return { error: "No page is open in this space's Browser. Open one with: dr browser open <url>" };
    try { return await runAgent(view, logs.get(tab), host.shotsDir, tab, r); }
    catch (e) { return { error: (e as Error).message }; }
  });
  handle("design", (tab, on) => views.get(tab)?.webContents.send("drover-page:to-page", { drover: "design", on: on === true }));

  // Open a pick screenshot in the system viewer: only files this window wrote.
  ipcMain.handle("drover:browser-shot-open", (e, file: unknown) =>
    host.fromUi(e) && isShotPath(host.shotsDir, file) ? shell.openPath(file as string).then((err) => !err) : false);

  ipcMain.on("drover-page:from-page", (e: IpcMainEvent, msg: unknown) => {
    const tab = tabOf.get(e.sender.id), ok = pageMessage(msg);
    if (!tab || !ok || e.senderFrame !== e.sender.mainFrame) return;
    if (ok.drover === "location") Object.assign(ok, historyState(e.sender)); // the picker's report lacks it
    if (ok.drover === "pick") return void withExtras(tab, ok).then((m) => toUi(tab, m));
    toUi(tab, ok);
  });

  /** The pick plus a screenshot of the element (after the picker's highlight is gone) and the page's log. */
  async function withExtras(tab: string, pick: Record<string, unknown>): Promise<Record<string, unknown>> {
    const view = views.get(tab), log = logs.get(tab);
    let screenshot: string | null = null, thumb: string | null = null, shotError: string | null = null;
    await new Promise((r) => setTimeout(r, 150)); // let the page repaint without the highlight box
    const rect = view && shotRect((pick.payload as { rect?: unknown } | undefined)?.rect, view.getBounds());
    if (view && rect && !view.webContents.isDestroyed()) {
      try {
        const img = await view.webContents.capturePage(rect);
        if (!img.isEmpty()) {
          screenshot = saveShot(host.shotsDir, tab, img.toPNG());
          const size = img.getSize();
          thumb = (size.width > 320 ? img.resize({ width: 320 }) : img).toDataURL();
        }
      } catch (e) {
        shotError = `Screenshot failed: ${(e as Error).message}`;
      }
    }
    const note = [log?.note(), shotError].filter(Boolean).join(" ") || null;
    return { ...pick, extras: { screenshot, thumb, console: log?.console() ?? [], network: log?.network() ?? [], note } };
  }

  return { closeAll: () => { for (const tab of [...views.keys()]) close(tab); } };
}
