//! macOS keeps the system title bar and its traffic lights.

use std::process::Command;

pub const CUSTOM_TITLEBAR: bool = false;
pub const CLIENT_DECORATIONS: bool = false;
pub const URL_OPENER: &str = "open";
pub const SCROLL_LINES_PER_NOTCH: f32 = 1.0;
pub const CASE_INSENSITIVE_PATHS: bool = false;

pub fn hide_console(_cmd: &mut Command) {}

/// `AppleInterfaceStyle` is "Dark" in dark mode and missing (the command fails) in light mode.
pub fn prefers_dark() -> bool {
    super::command_output("defaults", &["read", "-g", "AppleInterfaceStyle"]).is_some_and(|s| s.contains("Dark"))
}
