import { mkdirSync, mkdtempSync, symlinkSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { openPathTarget, pickerStart, platformName } from "./bridge-actions";
import { externalUrl, hashArg, isDaemonPage } from "./nav-guard";
import { placeOnScreen, sanitizeState } from "./window-state";

describe("navigation", () => {
  it("keeps only the daemon's pages in the window", () => {
    expect(isDaemonPage("http://127.0.0.1:8765/?token=x#files", 8765)).toBe(true);
    expect(isDaemonPage("http://localhost:8765/ui/", 8765)).toBe(true);
    expect(isDaemonPage("about:blank", 8765)).toBe(true);
    for (const bad of ["http://127.0.0.1:9999/", "https://127.0.0.1:8765/", "http://evil.com:8765/", "file:///etc/passwd",
      "http://127.0.0.1.evil.com:8765/", "javascript:alert(1)", "nonsense"]) {
      expect(isDaemonPage(bad, 8765), bad).toBe(false);
    }
  });

  it("sends only http(s) links outside", () => {
    expect(externalUrl("https://github.com/x")).toBe("https://github.com/x");
    expect(externalUrl("http://localhost:3000/")).toBe("http://localhost:3000/");
    for (const bad of ["file:///etc/passwd", "javascript:alert(1)", "smb://host/share", "about:blank", ""]) {
      expect(externalUrl(bad), bad).toBeNull();
    }
  });

  it("reads --hash from the command line", () => {
    expect(hashArg(["drover", "--hash=#browser?space=s1&url=localhost%3A5173"])).toBe("#browser?space=s1&url=localhost%3A5173");
    expect(hashArg(["drover", "--hash", "#files?space=a"])).toBe("#files?space=a");
    expect(hashArg(["drover"])).toBe("");
    expect(hashArg(["drover", "--hash=files"])).toBe("");
    expect(hashArg(["drover", "--hash=#a\"+alert(1)+\""])).toBe("");
  });
});

describe("bridge actions", () => {
  const root = mkdtempSync(path.join(os.tmpdir(), "drover-bridge-"));
  const config = path.join(root, "config"), home = path.join(root, "home");
  mkdirSync(path.join(config, "agents"), { recursive: true });
  mkdirSync(home);
  symlinkSync(path.join(root, "home"), path.join(config, "escape"));

  it("opens only paths inside the config folder", () => {
    expect(openPathTarget(path.join(config, "settings.toml"), config, home, root)).toBe(path.join(config, "settings.toml"));
    expect(openPathTarget(path.join(config, "agents"), config, home, root)).toBe(path.join(config, "agents"));
    expect(openPathTarget(config, config, home, root)).toBe(config);
    expect(openPathTarget(path.join(config, "..", "home"), config, home, root)).toBeNull();
    expect(openPathTarget(path.join(config, "escape"), config, home, root)).toBeNull(); // symlink out
    expect(openPathTarget(path.join(root, "config-evil"), config, home, root)).toBeNull(); // prefix trick
    expect(openPathTarget("~/x", config, home, root)).toBeNull();
    expect(openPathTarget("", config, home, root)).toBeNull();
  });

  it("starts the picker in a real folder, else home", () => {
    const isDir = (p: string) => p === config;
    expect(pickerStart(config, home, isDir)).toBe(config);
    expect(pickerStart("/nope", home, isDir)).toBe(home);
    expect(pickerStart(42, home, isDir)).toBe(home);
    expect(platformName("freebsd")).toBe("linux");
    expect(platformName("win32")).toBe("win32");
  });
});

describe("window state", () => {
  it("sanitizes saved state", () => {
    expect(sanitizeState(null)).toEqual({ width: 1440, height: 900, maximized: false });
    expect(sanitizeState({ width: 10, height: 99999, x: 5.4, y: 7, maximized: true }))
      .toEqual({ width: 360, height: 10000, x: 5, y: 7, maximized: true });
    expect(sanitizeState({ width: "big", x: 1 })).toEqual({ width: 1440, height: 900, maximized: false });
  });

  it("drops a position that is off every screen", () => {
    const screens = [{ x: 0, y: 0, width: 1920, height: 1080 }];
    expect(placeOnScreen({ width: 800, height: 600, x: 100, y: 100, maximized: false }, screens).x).toBe(100);
    expect(placeOnScreen({ width: 800, height: 600, x: 3000, y: 100, maximized: false }, screens))
      .toEqual({ width: 800, height: 600, maximized: false });
  });
});
