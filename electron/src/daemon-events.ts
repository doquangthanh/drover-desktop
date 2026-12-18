// A small /ws client of the main process (label "electron"): only listens to events; reconnects, following the
// daemon to a new port after a restart.
import type { DaemonInfo } from "./daemon-link";

/** One /ws frame -> [event name, data], or null for anything that is not an event. */
export function parseFrame(text: string): [string, unknown] | null {
  try {
    const m = JSON.parse(text);
    return m && m.t === "ev" && typeof m.name === "string" ? [m.name, m.data] : null;
  } catch {
    return null;
  }
}

export function wsUrl(info: DaemonInfo): string {
  return `ws://127.0.0.1:${info.port}/ws?token=${encodeURIComponent(info.token)}&label=electron`;
}

/** Listen until `stop()`; `onEvent` also gets `("disconnected", null)` when the link drops. */
export function watchDaemonEvents(current: () => DaemonInfo | null, onEvent: (name: string, data: unknown) => void,
  retryMs = 2000): () => void {
  let stopped = false, ws: WebSocket | null = null, timer: ReturnType<typeof setTimeout> | null = null;
  const retry = () => { if (!stopped) timer = setTimeout(connect, retryMs); };
  function connect(): void {
    const info = current();
    if (!info) return retry();
    try {
      ws = new WebSocket(wsUrl(info));
    } catch {
      return retry();
    }
    const sock = ws;
    let ended = false;
    // A refused connection fires only `error` (no `close`) in Node's WebSocket; a dropped one fires both.
    const end = () => {
      if (ended) return;
      ended = true;
      if (ws === sock) ws = null;
      try { sock.close(); } catch { /* already closed */ }
      onEvent("disconnected", null);
      retry();
    };
    sock.onmessage = (e) => {
      const ev = typeof e.data === "string" ? parseFrame(e.data) : null;
      if (ev) onEvent(ev[0], ev[1]);
    };
    sock.onerror = end;
    sock.onclose = end;
  }
  connect();
  return () => {
    stopped = true;
    if (timer) clearTimeout(timer);
    ws?.close();
  };
}
