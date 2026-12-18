import { mkdtempSync, writeFileSync } from "node:fs";
import http from "node:http";
import type { AddressInfo } from "node:net";
import os from "node:os";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { applyEvent, needsYou, newlyBlocked, trayTooltip, type Panes } from "./attention";
import { parseFrame, watchDaemonEvents, wsUrl } from "./daemon-events";
import { DEFAULT_PREFS, loadPrefs, sanitizePrefs, savePrefs } from "./prefs";
import { paneHash, trayMenu } from "./tray-menu";

const pane = (id: string, name: string, state: string) => ({ id, name, state, kind: "claude", cwd: "/x" });

describe("attention", () => {
  it("builds the table from snapshots and pane updates", () => {
    let t: Panes = new Map();
    t = applyEvent(t, "state", { panes: [pane("%1", "api", "working"), pane("%2", "web", "blocked"), { junk: 1 }] });
    expect([...t.keys()]).toEqual(["%1", "%2"]);
    expect(needsYou(t).map((p) => p.name)).toEqual(["web"]);
    const before = t;
    t = applyEvent(t, "pane", pane("%1", "api", "blocked"));
    expect(newlyBlocked(before, t)).toEqual(["%1"]);
    expect(needsYou(t).map((p) => p.id)).toEqual(["%1", "%2"]);
    expect(applyEvent(t, "chat", {})).toBe(t);
    expect(applyEvent(t, "pane", { name: "no id" })).toBe(t);
    expect(applyEvent(t, "resync", null).size).toBe(0);
  });

  it("names the wait in the tooltip", () => {
    expect(trayTooltip([])).toBe("Drover");
    expect(trayTooltip([{ id: "%1", name: "api", state: "blocked" }])).toBe("Drover: api needs you");
    expect(trayTooltip([{ id: "%1", name: "a", state: "blocked" }, { id: "%2", name: "b", state: "blocked" }]))
      .toBe("Drover: 2 agents need you");
  });
});

describe("tray menu", () => {
  it("lists waiting agents and the window choices", () => {
    const waiting = [{ id: "%3", name: "api", state: "blocked" }];
    const menu = trayMenu(waiting, DEFAULT_PREFS, true);
    expect(menu.map((i) => (i.type === "separator" ? "-" : i.label))).toEqual(
      ["Hide Drover", "-", "Needs you", "api", "-", "Keep in the tray when closed", "Quit window (agents keep running)"]);
    expect(menu[3]).toMatchObject({ action: { kind: "open-pane", id: "%3" } });
    expect(trayMenu([], { ...DEFAULT_PREFS, hideOnClose: true }, false)[0]).toMatchObject({ label: "Show Drover" });
    const many = Array.from({ length: 12 }, (_, i) => ({ id: `%${i}`, name: `a${i}`, state: "blocked" }));
    expect(trayMenu(many, DEFAULT_PREFS, true).some((i) => i.type === "label" && i.label === "and 2 more")).toBe(true);
    expect(paneHash("%3")).toBe("#pane?id=%253");
  });
});

describe("prefs", () => {
  it("keeps sane values only and round-trips through the file", () => {
    expect(sanitizePrefs(null)).toEqual(DEFAULT_PREFS);
    expect(sanitizePrefs({ hideOnClose: "yes", hotkey: "Ctrl+Alt+D; rm -rf" })).toEqual(DEFAULT_PREFS);
    expect(sanitizePrefs({ hideOnClose: true, hotkey: "" })).toEqual({ hideOnClose: true, hotkey: "" });
    const dir = mkdtempSync(path.join(os.tmpdir(), "drover-prefs-"));
    expect(loadPrefs(dir)).toEqual(DEFAULT_PREFS);
    savePrefs(dir, { hideOnClose: true, hotkey: "Super+D" });
    expect(loadPrefs(dir)).toEqual({ hideOnClose: true, hotkey: "Super+D" });
    writeFileSync(path.join(dir, "electron-prefs.json"), "{broken");
    expect(loadPrefs(dir)).toEqual(DEFAULT_PREFS);
  });
});

describe("daemon events", () => {
  it("reads only event frames", () => {
    expect(parseFrame('{"t":"ev","name":"pane","data":{"id":"%1"}}')).toEqual(["pane", { id: "%1" }]);
    for (const bad of ['{"t":"out","pane":"%1","data":"x"}', '{"t":"ev"}', "nope", "null"]) expect(parseFrame(bad), bad).toBeNull();
    expect(wsUrl({ port: 9, token: "a+b" })).toBe("ws://127.0.0.1:9/ws?token=a%2Bb&label=electron");
  });

  it("reconnects when the link drops", async () => {
    const seen: string[] = [];
    const server = http.createServer();
    await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
    const port = (server.address() as AddressInfo).port;
    server.close(); // nothing listens: every attempt fails and is retried
    const stop = watchDaemonEvents(() => ({ port, token: "t" }), (n) => seen.push(n), 20);
    await new Promise((r) => setTimeout(r, 150));
    stop();
    const n = seen.length;
    expect(n).toBeGreaterThanOrEqual(2);
    expect(seen.every((s) => s === "disconnected")).toBe(true);
    await new Promise((r) => setTimeout(r, 80));
    expect(seen.length).toBe(n); // stopped: no more attempts
  });
});
