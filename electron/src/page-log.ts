// What went wrong in a Browser-tab page, from CDP events (pure, tested): console errors/warnings and failed requests,
// newest 50 of each, one short line per entry.

export const KEEP_LINES = 50;
const LINE_MAX = 300;

export class Ring {
  private items: string[] = [];
  constructor(private readonly max = KEEP_LINES) {}
  push(line: string): void {
    this.items.push(line.length > LINE_MAX ? line.slice(0, LINE_MAX - 1) + "…" : line);
    if (this.items.length > this.max) this.items.splice(0, this.items.length - this.max);
  }
  list(): string[] { return [...this.items]; }
  clear(): void { this.items = []; }
}

type P = Record<string, any>;
const oneLine = (s: unknown) => String(s ?? "").replace(/\s+/g, " ").trim();
const at = (url: unknown, line: unknown) => (url ? ` (${oneLine(url)}${typeof line === "number" ? `:${line + 1}` : ""})` : "");

function argText(a: P): string {
  if (a?.value !== undefined) return typeof a.value === "string" ? a.value : JSON.stringify(a.value);
  return a?.description ?? a?.type ?? "";
}

/** A console line for `Runtime.consoleAPICalled` / `Runtime.exceptionThrown` / `Log.entryAdded`, or null when it
 * is not an error or warning. */
export function consoleLine(method: string, p: P): string | null {
  if (method === "Runtime.consoleAPICalled") {
    const level = p.type === "error" || p.type === "assert" ? "error" : p.type === "warning" ? "warning" : null;
    if (!level) return null;
    const frame = p.stackTrace?.callFrames?.[0];
    return `${level}: ${oneLine((p.args ?? []).map(argText).join(" "))}${at(frame?.url, frame?.lineNumber)}`;
  }
  if (method === "Runtime.exceptionThrown") {
    const d = p.exceptionDetails ?? {};
    return `error: ${oneLine(d.exception?.description?.split("\n")[0] ?? d.text)}${at(d.url, d.lineNumber)}`;
  }
  if (method === "Log.entryAdded") {
    const e = p.entry ?? {};
    if (e.level !== "error" && e.level !== "warning") return null;
    if (e.source === "network") return null; // failed requests are listed on their own
    return `${e.level}: ${oneLine(e.text)}${at(e.url, e.lineNumber)}`;
  }
  return null;
}

/** Failed requests: HTTP status >= 400, or no response at all (`Network.loadingFailed`, not cancelled). */
export class RequestLog {
  readonly failed = new Ring();
  private methods = new Map<string, string>(); // requestId -> "GET url"
  event(method: string, p: P): void {
    if (method === "Network.requestWillBeSent") {
      if (this.methods.size > 500) this.methods.clear();
      this.methods.set(p.requestId, `${p.request?.method ?? "GET"} ${oneLine(p.request?.url)}`);
    } else if (method === "Network.responseReceived") {
      const r = p.response ?? {};
      if (r.status >= 400) this.failed.push(`${r.status} ${this.methods.get(p.requestId) ?? oneLine(r.url)}`);
    } else if (method === "Network.loadingFailed") {
      if (!p.canceled) this.failed.push(`${oneLine(p.errorText) || "failed"} ${this.methods.get(p.requestId) ?? ""}`.trim());
      this.methods.delete(p.requestId);
    } else if (method === "Network.loadingFinished") {
      this.methods.delete(p.requestId);
    }
  }
  clear(): void { this.failed.clear(); this.methods.clear(); }
}
