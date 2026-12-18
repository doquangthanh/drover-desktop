import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { expect, it, vi } from "vitest";

const source = readFileSync(new URL("./design.picker.js", import.meta.url), "utf8");

it("starts without a server, registers once and restores the page cursor on Escape", () => {
  const bridge = { post: vi.fn(), onMessage: vi.fn() };
  const style = { cursor: "pointer" };
  const listeners = new Map<string, (event: unknown) => void>();
  const page = {
    window: { __droverBridge: bridge, addEventListener: vi.fn() },
    location: { href: "http://localhost/" },
    document: { title: "Test", documentElement: { style }, addEventListener: listeners.set.bind(listeners) },
  };
  runInNewContext(source, page);
  runInNewContext(source, page);
  expect(bridge.onMessage).toHaveBeenCalledTimes(1);
  const receive = bridge.onMessage.mock.calls[0][0];
  receive({ drover: "hello" });
  expect(bridge.post).toHaveBeenCalledWith({ drover: "location", href: page.location.href, title: "Test" });
  receive({ drover: "design", on: true });
  expect(style.cursor).toBe("crosshair");
  listeners.get("keydown")!({ key: "Escape", preventDefault: vi.fn(), stopPropagation: vi.fn(), stopImmediatePropagation: vi.fn() });
  expect(style.cursor).toBe("pointer");
  expect(bridge.post).toHaveBeenLastCalledWith({ drover: "design", on: false });
});
