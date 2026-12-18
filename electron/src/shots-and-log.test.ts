import { existsSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { consoleLine, RequestLog, Ring } from "./page-log";
import { isShotPath, pruneShots, saveShot, shotName, shotRect } from "./shots";

const tmp: string[] = [];
afterEach(() => { for (const d of tmp.splice(0)) rmSync(d, { recursive: true, force: true }); });

describe("pick screenshots", () => {
  it("pads, clips to the page and caps the size", () => {
    const view = { width: 1000, height: 700 };
    expect(shotRect({ x: 100, y: 50, width: 200, height: 40 }, view)).toEqual({ x: 92, y: 42, width: 216, height: 56 });
    expect(shotRect({ x: -50, y: 690, width: 100, height: 100 }, view)).toEqual({ x: 0, y: 682, width: 58, height: 18 });
    expect(shotRect({ x: 0, y: 0, width: 5000, height: 5000 }, { width: 4000, height: 4000 })).toEqual({ x: 0, y: 0, width: 2000, height: 2000 });
    expect(shotRect({ x: 2000, y: 10, width: 10, height: 10 }, view)).toBeNull();
    expect(shotRect({ x: "1", y: 0, width: 1, height: 1 }, view)).toBeNull();
  });

  it("keeps the newest 50 and opens only its own files", () => {
    const dir = mkdtempSync(path.join(os.tmpdir(), "shots-")); tmp.push(dir);
    const t0 = Date.UTC(2026, 11, 3, 10, 0, 0);
    let last = "";
    for (let i = 0; i < 53; i++) last = saveShot(dir, "s2", Buffer.from("png"), new Date(t0 + i * 1000));
    const names = readdirSync(dir).sort();
    expect(names).toHaveLength(50);
    expect(names[0]).toBe(shotName("s2", new Date(t0 + 3000)));
    expect(existsSync(last)).toBe(true);
    expect(isShotPath(dir, last)).toBe(true);
    expect(isShotPath(dir, path.join(dir, "..", path.basename(last)))).toBe(false);
    expect(isShotPath(dir, path.join(dir, "notes.txt"))).toBe(false);
    expect(isShotPath(dir, 5)).toBe(false);
    pruneShots(path.join(dir, "missing")); // no folder: nothing to do
  });
});

describe("page log", () => {
  it("keeps the newest entries, each one short line", () => {
    const r = new Ring(3);
    for (const s of ["a", "b", "c", "d"]) r.push(s);
    expect(r.list()).toEqual(["b", "c", "d"]);
    r.push("x".repeat(400));
    expect(r.list()[2]).toHaveLength(300);
  });

  it("turns CDP console events into lines, errors and warnings only", () => {
    expect(consoleLine("Runtime.consoleAPICalled", { type: "error", args: [{ type: "string", value: "boom" }, { type: "number", value: 3 }],
      stackTrace: { callFrames: [{ url: "http://localhost:5173/app.js", lineNumber: 11 }] } })).toBe("error: boom 3 (http://localhost:5173/app.js:12)");
    expect(consoleLine("Runtime.consoleAPICalled", { type: "log", args: [{ value: "hi" }] })).toBeNull();
    expect(consoleLine("Runtime.exceptionThrown", { exceptionDetails: { text: "Uncaught", url: "http://x/a.js", lineNumber: 0,
      exception: { description: "TypeError: x is undefined\n    at f (a.js:1)" } } })).toBe("error: TypeError: x is undefined (http://x/a.js:1)");
    expect(consoleLine("Log.entryAdded", { entry: { level: "warning", source: "deprecation", text: "old API" } })).toBe("warning: old API");
    expect(consoleLine("Log.entryAdded", { entry: { level: "error", source: "network", text: "404" } })).toBeNull();
  });

  it("lists failed requests with their method", () => {
    const log = new RequestLog();
    log.event("Network.requestWillBeSent", { requestId: "1", request: { method: "POST", url: "http://x/api/pay" } });
    log.event("Network.responseReceived", { requestId: "1", response: { status: 500, url: "http://x/api/pay" } });
    log.event("Network.requestWillBeSent", { requestId: "2", request: { method: "GET", url: "http://x/ok" } });
    log.event("Network.responseReceived", { requestId: "2", response: { status: 200 } });
    log.event("Network.requestWillBeSent", { requestId: "3", request: { method: "GET", url: "http://down/x" } });
    log.event("Network.loadingFailed", { requestId: "3", errorText: "net::ERR_CONNECTION_REFUSED" });
    log.event("Network.loadingFailed", { requestId: "4", errorText: "net::ERR_ABORTED", canceled: true });
    expect(log.failed.list()).toEqual(["500 POST http://x/api/pay", "net::ERR_CONNECTION_REFUSED GET http://down/x"]);
  });
});
