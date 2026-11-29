//! Linux (and the other freedesktop systems): client-side decorations, so the app draws the window buttons, moves
//! and resizes the window itself (window_controls.rs, topbar.rs).

use std::process::Command;

pub const CUSTOM_TITLEBAR: bool = true;
pub const CLIENT_DECORATIONS: bool = true;
pub const URL_OPENER: &str = "xdg-open";
pub const SCROLL_LINES_PER_NOTCH: f32 = 1.0;
pub const CASE_INSENSITIVE_PATHS: bool = false;

pub fn hide_console(_cmd: &mut Command) {}

/// GNOME's `color-scheme`: 'prefer-dark' (or 'prefer-light'), 'default' meaning light. Unknown desktops count as dark.
pub fn prefers_dark() -> bool {
    super::command_output("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"])
        .map(|out| !out.contains("default") && !out.contains("light"))
        .unwrap_or(true)
}
