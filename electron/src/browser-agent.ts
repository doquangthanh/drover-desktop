// Runs a checked `dr browser` request on a Browser-tab page (browser-views.ts owns the pages). Helper scripts are
// fixed; the selector and text go in as JSON data. A page that was never shown gets a default size (still hidden)
// so it lays out and can be captured.
import type { WebContents, WebContentsView } from "electron";
import type { PageLog } from "./browser-cdp";
import { cap, logText, outlineText, type AgentRequest, type Outline } from "./browser-agent-rules";
import { saveShot, shotRect } from "./shots";

export interface AgentResult { text: string; path?: string }

const q = (s: string | null) => JSON.stringify(s);

/** Interactive elements with a short selector each, the page text, url, title. */
const OUTLINE_JS = `(() => {
  const shown = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
  const one = (e) => {
    if (e.id) return '#' + CSS.escape(e.id);
    let s = e.tagName.toLowerCase() + [...e.classList].slice(0, 2).map((c) => '.' + CSS.escape(c)).join('');
    const p = e.parentElement;
    if (!p) return s;
    const same = [...p.children].filter((x) => x.tagName === e.tagName);
    if (same.length > 1) s += ':nth-of-type(' + (same.indexOf(e) + 1) + ')';
    return p === document.body || p === document.documentElement ? 'body > ' + s : one(p) + ' > ' + s;
  };
  const label = (e) => (e.innerText || e.value || e.placeholder || e.getAttribute('aria-label') || e.getAttribute('href') || '').trim().replace(/\\s+/g, ' ').slice(0, 60);
  const items = [...document.querySelectorAll('a[href],button,input,select,textarea,[role=button],[onclick],[contenteditable=true]')]
    .filter(shown).map((e) => one(e) + '  ' + e.tagName.toLowerCase() + (e.type ? '[' + e.type + ']' : '') + ' "' + label(e) + '"');
  return { url: location.href, title: document.title, items, text: document.body ? document.body.innerText : '' };
})()`;

const htmlOf = (sel: string) => `(() => { const e = document.querySelector(${q(sel)}); return e ? e.outerHTML : null; })()`;
const rectOf = (sel: string) => `(() => { const e = document.querySelector(${q(sel)}); if (!e) return null;
  e.scrollIntoView({ block: 'center', inline: 'center' }); const r = e.getBoundingClientRect();
  return { x: r.x, y: r.y, width: r.width, height: r.height }; })()`;
const clickOn = (sel: string) => `(() => { const e = document.querySelector(${q(sel)}); if (!e) return null;
  e.scrollIntoView({ block: 'center' }); if (e.focus) e.focus(); e.click(); return e.tagName.toLowerCase(); })()`;
const focusOn = (sel: string) => `(() => { const e = document.querySelector(${q(sel)}); if (!e) return null;
  e.scrollIntoView({ block: 'center' }); e.focus();
  if ('value' in e && typeof e.select === 'function') e.select(); else if (e.isContentEditable) document.execCommand('selectAll');
  return document.activeElement === e; })()`;

/** Enter on the focused element, as the browser does it: keydown, the form's submit unless the page cancelled it,
 * keyup. In the page, because a hidden page gets no input events from the window. */
const PRESS_ENTER = `(() => { const e = document.activeElement; if (!e) return false;
  const key = (type) => e.dispatchEvent(new KeyboardEvent(type, { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true }));
  const go = key('keydown'); key('keypress');
  if (go && e.form && e.tagName === 'INPUT') e.form.requestSubmit();
  key('keyup'); return true; })()`;

const missing = (sel: string) => new Error(`no element matches ${sel} (see \`dr browser dom\`)`);

/** Resolve once the page has finished loading (or at the timeout), then give it a moment to settle. */
function settled(wc: WebContents, timeoutMs: number): Promise<void> {
  return new Promise((done) => {
    const finish = () => { clearTimeout(t); wc.removeListener("did-stop-loading", finish); setTimeout(done, 300); };
    const t = setTimeout(finish, timeoutMs);
    if (!wc.isLoading()) return finish();
    wc.once("did-stop-loading", finish);
  });
}

const where = (wc: WebContents) => `url: ${wc.getURL()}\ntitle: ${wc.getTitle()}`;

export async function runAgent(view: WebContentsView, log: PageLog | undefined, shotsDir: string, tab: string,
  r: AgentRequest): Promise<AgentResult> {
  const wc = view.webContents;
  if (view.getBounds().width < 2) view.setBounds({ x: 0, y: 0, width: 1280, height: 800 }); // never shown: lay it out
  const run = <T>(js: string) => wc.executeJavaScript(js, true) as Promise<T>;
  switch (r.action) {
    case "wait": await settled(wc, r.timeoutMs); return { text: where(wc) };
    case "url": return { text: `${where(wc)}\nloading: ${wc.isLoading() ? "yes" : "no"}` };
    case "reload": case "back": case "forward": {
      if (r.action === "reload") wc.reload();
      else if (r.action === "back") { if (!wc.navigationHistory.canGoBack()) return { text: `nothing to go back to\n${where(wc)}` }; wc.navigationHistory.goBack(); }
      else { if (!wc.navigationHistory.canGoForward()) return { text: `nothing to go forward to\n${where(wc)}` }; wc.navigationHistory.goForward(); }
      await new Promise((ok) => setTimeout(ok, 100));
      await settled(wc, r.timeoutMs);
      return { text: where(wc) };
    }
    case "console": return { text: logText("console errors and warnings", log?.console() ?? [], log?.note() ?? null) };
    case "network": return { text: logText("failed requests", log?.network() ?? [], log?.note() ?? null) };
    case "dom": {
      if (!r.selector) return { text: outlineText(await run<Outline>(OUTLINE_JS)) };
      const html = await run<string | null>(htmlOf(r.selector));
      if (html === null) throw missing(r.selector);
      return { text: cap(html) };
    }
    case "click": {
      const tag = await run<string | null>(clickOn(r.selector!));
      if (tag === null) throw missing(r.selector!);
      await new Promise((ok) => setTimeout(ok, 150));
      await settled(wc, r.timeoutMs);
      return { text: `clicked <${tag}> ${r.selector}\n${where(wc)}` };
    }
    case "type": {
      const ok = await run<boolean | null>(focusOn(r.selector!));
      if (ok === null) throw missing(r.selector!);
      await wc.insertText(r.text); // real text input: frameworks see it like typing
      if (r.enter) await run<boolean>(PRESS_ENTER);
      await new Promise((done) => setTimeout(done, 150));
      if (r.enter) await settled(wc, r.timeoutMs);
      return { text: `typed ${r.text.length} characters into ${r.selector}${r.enter ? " and pressed Enter" : ""}\n${where(wc)}` };
    }
    case "screenshot": {
      const bounds = view.getBounds();
      let rect: Electron.Rectangle | undefined;
      if (r.selector) {
        const box = await run<unknown>(rectOf(r.selector));
        if (box === null) throw missing(r.selector);
        await new Promise((ok) => setTimeout(ok, 100));
        rect = shotRect(box, bounds) ?? undefined;
        if (!rect) throw new Error(`${r.selector} is not visible on the page`);
      }
      // Chromium paints only a page on screen: the UI shows the Browser before asking (browser-agent-relay.ts).
      if (!view.getVisible()) throw new Error("the page is not on screen, so it cannot be captured (dom, console, click and type work without it)");
      const img = await wc.capturePage(rect);
      if (img.isEmpty()) throw new Error("the page gave an empty picture (is it still loading?)");
      const file = saveShot(shotsDir, tab, img.toPNG());
      const { width, height } = img.getSize();
      return { text: `screenshot: ${file} (${width}x${height}${r.selector ? `, ${r.selector}` : ""})\n${where(wc)}`, path: file };
    }
  }
}
