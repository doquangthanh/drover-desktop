// Find or start the daemon and follow it when it restarts on a new port. Port of the drover launcher's
// `daemon_link.rs`; works with any daemon that writes daemon.json and answers /health.
import { spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import http from "node:http";
import path from "node:path";

export interface DaemonInfo { port: number; token: string }

export function parseInfo(text: string): DaemonInfo | null {
  try {
    const v = JSON.parse(text);
    const port = v?.port, token = v?.token;
    if (!Number.isInteger(port) || port < 1 || port > 65535 || typeof token !== "string" || !token) return null;
    return { port, token };
  } catch {
    return null;
  }
}

export function readInfo(file: string): DaemonInfo | null {
  try {
    return parseInfo(readFileSync(file, "utf8"));
  } catch {
    return null;
  }
}

export function uiUrl(info: DaemonInfo): string {
  return `http://127.0.0.1:${info.port}/?token=${encodeURIComponent(info.token)}`;
}

/** A Drover daemon answers GET /health with `{"app":"drover"}`. */
export function isAlive(port: number, timeoutMs = 1500): Promise<boolean> {
  return new Promise((resolve) => {
    const req = http.get({ host: "127.0.0.1", port, path: "/health", timeout: timeoutMs }, (res) => {
      let body = "";
      res.setEncoding("utf8");
      res.on("data", (c: string) => { if (body.length < 4096) body += c; });
      res.on("end", () => {
        try { resolve(JSON.parse(body)?.app === "drover"); } catch { resolve(false); }
      });
    });
    req.on("timeout", () => req.destroy());
    req.on("error", () => resolve(false));
  });
}

/** One JSON-RPC call to the daemon (`/rpc`, bearer token); the result, or an Error with the daemon's message. */
export async function rpc<T>(info: DaemonInfo, method: string, params: object = {}, timeoutMs = 5000): Promise<T> {
  const res = await fetch(`http://127.0.0.1:${info.port}/rpc`, {
    method: "POST", signal: AbortSignal.timeout(timeoutMs),
    headers: { "content-type": "application/json", authorization: `Bearer ${info.token}` },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  const body = await res.json().catch(() => null);
  if (!body || body.error || !("result" in body)) throw new Error(body?.error?.message ?? `HTTP ${res.status}`);
  return body.result as T;
}

/** `DROVER_BIN` (set by the `drover` launcher), else `drover-server` / `dr` next to this program or at the bundle
 * root (this program sits in `drover/_internal/electron/`), else `dr` on PATH. */
export function drBinary(exeDir: string, platform: NodeJS.Platform, env: Record<string, string | undefined>,
  exists: (p: string) => boolean = existsSync): string {
  if (env.DROVER_BIN) return env.DROVER_BIN;
  const exe = (n: string) => (platform === "win32" ? `${n}.exe` : n);
  for (const dir of [exeDir, path.join(exeDir, "..", "..")]) {
    for (const n of ["drover-server", "dr"]) {
      const p = path.join(dir, exe(n));
      if (exists(p)) return p;
    }
  }
  return exe("dr");
}

/** Detached and without a console: closing the window must never stop the agents. */
export function startBackground(bin: string): Promise<void> {
  return new Promise((resolve, reject) => {
    const child = spawn(bin, ["server", "run", "--background"], { detached: true, stdio: "ignore", windowsHide: true });
    child.once("error", reject);
    child.once("spawn", () => { child.unref(); resolve(); });
  });
}

export interface EnsureDeps {
  read: () => DaemonInfo | null;
  alive: (port: number) => Promise<boolean>;
  start: () => Promise<void>;
  sleep?: (ms: number) => Promise<void>;
  now?: () => number;
  budgetMs?: number;
}

const wait = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** The running daemon, starting one when none answers (15 s budget). */
export async function ensureDaemon(d: EnsureDeps): Promise<DaemonInfo> {
  const sleep = d.sleep ?? wait, now = d.now ?? Date.now;
  const live = async () => {
    const info = d.read();
    return info && (await d.alive(info.port)) ? info : null;
  };
  const first = await live();
  if (first) return first;
  try {
    await d.start();
  } catch (e) {
    throw new Error(`cannot start the daemon: ${(e as Error).message}`);
  }
  const deadline = now() + (d.budgetMs ?? 15000);
  while (now() < deadline) {
    const info = await live();
    if (info) return info;
    await sleep(100);
  }
  throw new Error("the daemon did not start within 15 s (see the daemon log in the state folder)");
}

/** Restarting the server changes port and token; `navigate` gets the new daemon (return false when the window
 * is gone). Without this the page retries the dead address forever. Returns a stop function. */
export function followDaemon(loaded: DaemonInfo, read: () => DaemonInfo | null, alive: (port: number) => Promise<boolean>,
  navigate: (info: DaemonInfo) => boolean, everyMs = 1500): () => void {
  let current = uiUrl(loaded), busy = false;
  const timer = setInterval(async () => {
    if (busy) return;
    busy = true;
    try {
      const info = read();
      if (info && uiUrl(info) !== current && (await alive(info.port))) {
        if (!navigate(info)) clearInterval(timer);
        else current = uiUrl(info);
      }
    } finally {
      busy = false;
    }
  }, everyMs);
  return () => clearInterval(timer);
}
