import { describe, expect, it } from "vitest";
import { resized } from "./window-frame";

const b = { x: 100, y: 100, width: 800, height: 600 };
const min = { width: 500, height: 400 };

describe("edge resize", () => {
  it("grows from the right / bottom and keeps the left / top in place", () => {
    expect(resized(b, "se", 50, 20, min)).toEqual({ x: 100, y: 100, width: 850, height: 620 });
  });
  it("moves the left / top edge with the pointer", () => {
    expect(resized(b, "nw", -30, 40, min)).toEqual({ x: 70, y: 140, width: 830, height: 560 });
  });
  it("stops at the minimum size without moving the opposite edge", () => {
    expect(resized(b, "w", 500, 0, min)).toEqual({ x: 400, y: 100, width: 500, height: 600 });
    expect(resized(b, "n", 0, 900, min).height).toBe(400);
  });
});
