// `dr browser` requests (daemon -> UI -> here), checked before they touch a page (pure, tested). Only these actions
// exist; a selector or text is data for fixed helper scripts, never code. Output is capped so an agent's context
// does not fill up.

export const AGENT_ACTIONS = ["wait", "reload", "back", "forward", "url", "screenshot", "console", "network", "dom", "click", "type"] as const;
export type AgentAction = typeof AGENT_ACTIONS[number];
export interface AgentRequest { action: AgentAction; selector: string | null; text: string; enter: boolean; timeoutMs: number }

const NEEDS_SELECTOR: AgentAction[] = ["click", "type"];
export const MAX_TEXT = 8000;   // characters of page text / HTML returned
export const MAX_ITEMS = 80;    // interactive elements listed by `dom`

/** The request, or a message saying what is wrong. */
export function agentRequest(action: unknown, args: unknown): AgentRequest | string {
  if (typeof action !== "string" || !(AGENT_ACTIONS as readonly string[]).includes(action)) return `unknown browser action: ${String(action)}`;
  const a = (args && typeof args === "object" ? args : {}) as Record<string, unknown>;
  const selector = typeof a.selector === "string" && a.selector.trim() ? a.selector.trim() : null;
  if (selector && selector.length > 500) return "the selector is too long (500 characters at most)";
  if (NEEDS_SELECTOR.includes(action as AgentAction) && !selector) return `${action} needs a CSS selector (see \`dr browser dom\`)`;
  const text = typeof a.text === "string" ? a.text : "";
  if (text.length > 10_000) return "the text is too long (10000 characters at most)";
  const t = typeof a.timeout === "number" && Number.isFinite(a.timeout) ? a.timeout : 15;
  return { action: action as AgentAction, selector, text, enter: a.enter === true, timeoutMs: Math.round(Math.min(60, Math.max(1, t)) * 1000) };
}

/** `s` cut to `max` characters with a note saying how much was left out. */
export function cap(s: string, max = MAX_TEXT): string {
  return s.length > max ? `${s.slice(0, max)}\n… (${s.length - max} more characters; narrow it with a selector)` : s;
}

export interface Outline { url: string; title: string; items: string[]; text: string }

/** What `dr browser dom` prints without a selector: where, what can be clicked or typed into, and the page text. */
export function outlineText(o: Outline): string {
  const items = o.items.slice(0, MAX_ITEMS);
  const more = o.items.length > items.length ? `\n  … ${o.items.length - items.length} more` : "";
  return [`url: ${o.url}`, `title: ${o.title}`, "",
    `interactive (${o.items.length}; selector, tag, label):`, ...(items.length ? items.map((i) => `  ${i}`) : ["  (none)"]),
    ...(more ? [more] : []), "", "text:", cap(o.text.trim())].join("\n");
}

/** A list from the page log, or a line saying it is empty. */
export function logText(title: string, lines: string[], note: string | null): string {
  const body = lines.length ? lines.map((l) => `- ${l}`).join("\n") : "(none)";
  return `${title} (${lines.length}):\n${body}${note ? `\nnote: ${note}` : ""}`;
}
