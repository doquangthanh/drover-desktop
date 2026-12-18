// Where the daemon keeps config and state. Same rules as drover-daemon `paths.rs` (Rust `dirs` crate):
// Windows `%LOCALAPPDATA%\drover` for both; Linux `$XDG_CONFIG_HOME|~/.config` and `$XDG_STATE_HOME|~/.local/state`;
// macOS `~/Library/Application Support`. `DROVER_CONFIG_DIR` / `DROVER_STATE_DIR` override.
import path from "node:path";

export interface PathEnv {
  env: Record<string, string | undefined>;
  platform: NodeJS.Platform;
  home: string;
}

const APP = "drover";

/** XDG variables only count when absolute (as in `dirs`). */
function xdg(value: string | undefined): string | null {
  return value && path.posix.isAbsolute(value) ? value : null;
}

function defaultDir(config: boolean, { env, platform, home }: PathEnv): string {
  if (platform === "win32") {
    if (env.LOCALAPPDATA) return path.win32.join(env.LOCALAPPDATA, APP);
    // No LOCALAPPDATA: `dirs` falls back to the known folders (config = Roaming, state = Local).
    return path.win32.join(home, "AppData", config ? "Roaming" : "Local", APP);
  }
  if (platform === "darwin") return path.posix.join(home, "Library", "Application Support", APP);
  const base = config
    ? xdg(env.XDG_CONFIG_HOME) ?? path.posix.join(home, ".config")
    : xdg(env.XDG_STATE_HOME) ?? path.posix.join(home, ".local", "state");
  return path.posix.join(base, APP);
}

export function stateDir(e: PathEnv): string {
  return e.env.DROVER_STATE_DIR || defaultDir(false, e);
}

export function configDir(e: PathEnv): string {
  return e.env.DROVER_CONFIG_DIR || defaultDir(true, e);
}

/** The running process's view (main process only). */
export function currentPathEnv(home: string): PathEnv {
  return { env: process.env, platform: process.platform, home };
}
