// CDP (Chrome DevTools Protocol, via `webContents.debugger`) on a Browser-tab page: collects console errors/warnings
// and failed requests for the Design Mode pick. Attaching fails while DevTools is open on the page: then the pick
// carries a note instead of the lists.
import type { WebContents } from "electron";
import { consoleLine, RequestLog, Ring } from "./page-log";

export interface PageLog {
  console: () => string[];
  network: () => string[];
  /** Why the lists are missing, or null. */
  note: () => string | null;
  /** A new document: forget the old page's entries. */
  reset: () => void;
}

export function attachPageLog(wc: WebContents): PageLog {
  const errors = new Ring(), requests = new RequestLog();
  let note: string | null = null;
  try {
    wc.debugger.attach("1.3");
    for (const m of ["Runtime.enable", "Log.enable", "Network.enable"]) {
      wc.debugger.sendCommand(m).catch(() => { note = "Console and network capture did not start on this page."; });
    }
    wc.debugger.on("message", (_e, method: string, params: Record<string, unknown>) => {
      if (method.startsWith("Network.")) return requests.event(method, params);
      const line = consoleLine(method, params);
      if (line) errors.push(line);
    });
    wc.debugger.on("detach", (_e, reason: string) => { note = `Console and network capture stopped (${reason}).`; });
  } catch (e) {
    note = `Console and network capture is off: ${(e as Error).message}`;
  }
  return {
    console: () => errors.list(),
    network: () => requests.failed.list(),
    note: () => note,
    reset: () => { errors.clear(); requests.clear(); },
  };
}
