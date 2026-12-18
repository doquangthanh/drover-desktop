// What may load inside the Drover window, and what goes to the system browser instead.

/** Only the daemon's own pages (its current port on loopback) load in the main window. */
export function isDaemonPage(url: string, daemonPort: number): boolean {
  if (url === "about:blank") return true;
  try {
    const u = new URL(url);
    return u.protocol === "http:" && (u.hostname === "127.0.0.1" || u.hostname === "localhost")
      && u.port === String(daemonPort);
  } catch {
    return false;
  }
}

/** Links (terminals, docs) open in the system browser; only http(s), never file: or custom schemes. */
export function externalUrl(url: string): string | null {
  try {
    const u = new URL(url);
    return u.protocol === "http:" || u.protocol === "https:" ? u.toString() : null;
  } catch {
    return null;
  }
}

/** `--hash=#browser?...` or `--hash #files?...` from the command line (launcher, native hand-off, 2nd instance). */
export function hashArg(argv: string[]): string {
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    const v = a.startsWith("--hash=") ? a.slice(7) : a === "--hash" ? argv[i + 1] ?? "" : null;
    if (v !== null) return v.startsWith("#") && v.length <= 4096 && !/[\s<>"'`\\]/.test(v) ? v : "";
  }
  return "";
}
