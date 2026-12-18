import { describe, expect, it } from "vitest";
import { navAction, pageMessage, pageUrl, tabId, viewBounds } from "./page-rules";

describe("browser tab rules", () => {
  it("loads only http(s) pages", () => {
    expect(pageUrl("http://localhost:5173/x")).toBe("http://localhost:5173/x");
    expect(pageUrl("https://example.com")).toBe("https://example.com/");
    for (const bad of ["file:///etc/passwd", "javascript:alert(1)", "https://u:p@x.com/", "devtools://x", "", 5, "x".repeat(5000)]) {
      expect(pageUrl(bad), String(bad).slice(0, 20)).toBeNull();
    }
  });

  it("checks tab ids, bounds and nav actions", () => {
    expect(tabId("sp_1:a.b-c")).toBe("sp_1:a.b-c");
    for (const bad of ["", "a/b", "a b", 3, "x".repeat(81)]) expect(tabId(bad)).toBeNull();
    expect(viewBounds({ x: 10.4, y: -3, width: 800.6, height: 600 })).toEqual({ x: 10, y: 0, width: 801, height: 600 });
    for (const bad of [null, { x: 1, y: 1, width: 0, height: 5 }, { x: "1", y: 1, width: 5, height: 5 }, { x: 1, y: 1, width: 5e5, height: 5 }]) {
      expect(viewBounds(bad)).toBeNull();
    }
    expect(navAction("back")).toBe("back");
    expect(navAction("close")).toBeNull();
  });

  it("forwards only the picker's messages, as plain JSON, small", () => {
    expect(pageMessage({ drover: "pick", payload: { tag: "a" } })).toEqual({ drover: "pick", payload: { tag: "a" } });
    expect(pageMessage({ drover: "design", on: false, extra: undefined })).toEqual({ drover: "design", on: false });
    for (const bad of [null, "pick", { drover: "nav" }, { drover: "hello" }, { drover: "pick", payload: "x".repeat(70000) }]) {
      expect(pageMessage(bad)).toBeNull();
    }
    const loop: Record<string, unknown> = { drover: "pick" };
    loop.self = loop;
    expect(pageMessage(loop)).toBeNull();
  });
});
