import http from "node:http";
import type { AddressInfo } from "node:net";
import path from "node:path";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { configDir, stateDir } from "./daemon-paths";
import { drBinary, ensureDaemon, followDaemon, isAlive, parseInfo, uiUrl, type DaemonInfo } from "./daemon-link";

describe("daemon paths (same as paths.rs)", () => {
  const linux = { env: {}, platform: "linux" as const, home: "/home/u" };
  it("linux defaults and XDG", () => {
    expect(stateDir(linux)).toBe("/home/u/.local/state/drover");
    expect(configDir(linux)).toBe("/home/u/.config/drover");
    expect(stateDir({ ...linux, env: { XDG_STATE_HOME: "/x/state" } })).toBe("/x/state/drover");
    expect(stateDir({ ...linux, env: { XDG_STATE_HOME: "relative" } })).toBe("/home/u/.local/state/drover");
  });
  it("windows, macOS and overrides", () => {
    const win = { env: { LOCALAPPDATA: "C:\\Users\\u\\AppData\\Local" }, platform: "win32" as const, home: "C:\\Users\\u" };
    expect(stateDir(win)).toBe("C:\\Users\\u\\AppData\\Local\\drover");
    expect(configDir(win)).toBe("C:\\Users\\u\\AppData\\Local\\drover");
    expect(stateDir({ env: {}, platform: "darwin", home: "/Users/u" })).toBe("/Users/u/Library/Application Support/drover");
    expect(stateDir({ ...linux, env: { DROVER_STATE_DIR: "/tmp/s" } })).toBe("/tmp/s");
    expect(configDir({ ...linux, env: { DROVER_CONFIG_DIR: "/tmp/c" } })).toBe("/tmp/c");
  });
});

describe("daemon.json", () => {
  it("reads port and token, refuses junk", () => {
    expect(parseInfo('{"port":8765,"token":"abc","pid":1}')).toEqual({ port: 8765, token: "abc" });
    for (const bad of ["", "{", "null", '{"port":0,"token":"a"}', '{"port":"80","token":"a"}', '{"port":80}', '{"port":80,"token":""}']) {
      expect(parseInfo(bad), bad).toBeNull();
    }
    expect(uiUrl({ port: 8765, token: "a-b_c" })).toBe("http://127.0.0.1:8765/?token=a-b_c");
  });

  it("finds the daemon program", () => {
    const has = (...names: string[]) => (p: string) => names.includes(p);
    expect(drBinary("/opt/d", "linux", { DROVER_BIN: "/x/dr" })).toBe("/x/dr");
    expect(drBinary("/opt/d", "linux", {}, has(path.join("/opt/d", "dr")))).toBe(path.join("/opt/d", "dr"));
    expect(drBinary("/opt/d", "linux", {}, has(path.join("/opt/d", "drover-server"), path.join("/opt/d", "dr"))))
      .toBe(path.join("/opt/d", "drover-server"));
    expect(drBinary("/opt/d", "win32", {}, has())).toBe("dr.exe");
    const inBundle = path.join("/b/drover", "_internal", "electron");
    expect(drBinary(inBundle, "linux", {}, has(path.join("/b/drover", "dr")))).toBe(path.join("/b/drover", "dr"));
  });
});

describe("health check", () => {
  let server: http.Server, port = 0, body = '{"ok":true,"app":"drover"}';
  beforeAll(async () => {
    server = http.createServer((req, res) => res.end(req.url === "/health" ? body : "no"));
    await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
    port = (server.address() as AddressInfo).port;
  });
  afterAll(() => new Promise<void>((r) => server.close(() => r())));

  it("knows a drover daemon from anything else", async () => {
    expect(await isAlive(port)).toBe(true);
    body = '{"app":"other"}';
    expect(await isAlive(port)).toBe(false);
    server.close();
    expect(await isAlive(port, 300)).toBe(false);
  });
});

describe("ensureDaemon", () => {
  const info: DaemonInfo = { port: 1, token: "t" };
  it("uses a live daemon without starting one", async () => {
    const start = vi.fn(async () => {});
    expect(await ensureDaemon({ read: () => info, alive: async () => true, start })).toEqual(info);
    expect(start).not.toHaveBeenCalled();
  });

  it("starts one and waits for it", async () => {
    let up = false, t = 0;
    const got = await ensureDaemon({ read: () => (up ? info : null), alive: async () => true,
      start: async () => { up = true; }, sleep: async (ms) => { t += ms; }, now: () => t });
    expect(got).toEqual(info);
  });

  it("gives up after the budget and reports a failed start", async () => {
    let t = 0;
    const deps = { read: () => null, alive: async () => false, sleep: async (ms: number) => { t += ms; }, now: () => t };
    await expect(ensureDaemon({ ...deps, start: async () => {} })).rejects.toThrow(/did not start within 15 s/);
    await expect(ensureDaemon({ ...deps, start: async () => { throw new Error("ENOENT"); } })).rejects.toThrow(/cannot start.*ENOENT/);
  });
});

describe("followDaemon", () => {
  it("navigates once per new address and stops when the window is gone", async () => {
    vi.useFakeTimers();
    let current: DaemonInfo = { port: 1, token: "a" };
    const seen: number[] = [];
    let open = true;
    const stop = followDaemon(current, () => current, async () => true, (i) => { seen.push(i.port); return open; }, 10);
    await vi.advanceTimersByTimeAsync(30);
    expect(seen).toEqual([]);
    current = { port: 2, token: "b" };
    await vi.advanceTimersByTimeAsync(30);
    expect(seen).toEqual([2]);
    open = false;
    current = { port: 3, token: "c" };
    await vi.advanceTimersByTimeAsync(30);
    current = { port: 4, token: "d" };
    await vi.advanceTimersByTimeAsync(30);
    expect(seen).toEqual([2, 3]);
    stop();
    vi.useRealTimers();
  });
});
