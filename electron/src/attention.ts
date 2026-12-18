// Which agents need you, from the daemon's /ws events (`state`/`resync` snapshots, `pane` updates). The daemon
// already sends the desktop notifications (`[notify]` settings); the window only adds the tray list and a taskbar
// flash, so nothing is announced twice.

export interface PaneInfo { id: string; name: string; state: string }
export type Panes = ReadonlyMap<string, PaneInfo>;

function paneOf(raw: unknown): PaneInfo | null {
  if (!raw || typeof raw !== "object") return null;
  const p = raw as Record<string, unknown>;
  if (typeof p.id !== "string" || !p.id) return null;
  const name = typeof p.name === "string" && p.name ? p.name : typeof p.title === "string" && p.title ? p.title : p.id;
  return { id: p.id, name: name.slice(0, 60), state: typeof p.state === "string" ? p.state : "" };
}

/** The pane table after one daemon event; other events leave it as it is (same object). */
export function applyEvent(panes: Panes, name: string, data: unknown): Panes {
  if (name === "state" || name === "resync") {
    const list = (data as { panes?: unknown[] } | null)?.panes;
    const next = new Map<string, PaneInfo>();
    for (const raw of Array.isArray(list) ? list : []) {
      const p = paneOf(raw);
      if (p) next.set(p.id, p);
    }
    return next;
  }
  if (name === "pane") {
    const p = paneOf(data);
    if (!p) return panes;
    return new Map(panes).set(p.id, p); // closed panes leave with the next full `state`
  }
  return panes;
}

/** Agents waiting for an answer or approval, by name. */
export function needsYou(panes: Panes): PaneInfo[] {
  return [...panes.values()].filter((p) => p.state === "blocked").sort((a, b) => a.name.localeCompare(b.name));
}

/** Ids that became blocked between two tables (to flash the taskbar once per new wait). */
export function newlyBlocked(before: Panes, after: Panes): string[] {
  return needsYou(after).filter((p) => before.get(p.id)?.state !== "blocked").map((p) => p.id);
}

export function trayTooltip(waiting: PaneInfo[]): string {
  if (!waiting.length) return "Drover";
  return waiting.length === 1 ? `Drover: ${waiting[0].name} needs you` : `Drover: ${waiting.length} agents need you`;
}
