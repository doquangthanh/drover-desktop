import { describe, expect, it } from "vitest";
import { agentRequest, cap, logText, outlineText } from "./browser-agent-rules";

describe("dr browser requests", () => {
  it("accepts known actions and checks their arguments", () => {
    expect(agentRequest("click", { selector: " #pay " })).toMatchObject({ action: "click", selector: "#pay" });
    expect(agentRequest("type", { selector: "input", text: "hi", enter: true })).toMatchObject({ text: "hi", enter: true });
    expect(agentRequest("url", undefined)).toMatchObject({ action: "url", selector: null, timeoutMs: 15000 });
    expect(agentRequest("wait", { timeout: 999 })).toMatchObject({ timeoutMs: 60000 });
    expect(agentRequest("eval", {})).toMatch(/unknown/);
    expect(agentRequest("click", {})).toMatch(/needs a CSS selector/);
    expect(agentRequest("dom", { selector: "x".repeat(501) })).toMatch(/too long/);
  });

  it("caps long output and formats the outline and logs", () => {
    expect(cap("abcdef", 3)).toBe("abc\n… (3 more characters; narrow it with a selector)");
    const o = outlineText({ url: "http://localhost:5173/", title: "Shop", items: ["#pay  button \"Pay\""], text: " Checkout " });
    expect(o).toContain("interactive (1; selector, tag, label):\n  #pay  button \"Pay\"");
    expect(o.endsWith("text:\nCheckout")).toBe(true);
    expect(logText("console errors", [], null)).toBe("console errors (0):\n(none)");
    expect(logText("failed requests", ["501 POST /api"], "capture off")).toBe("failed requests (1):\n- 501 POST /api\nnote: capture off");
  });
});
