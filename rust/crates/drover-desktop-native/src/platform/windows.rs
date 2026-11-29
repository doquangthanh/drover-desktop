//! Windows: the white system title bar is hidden and the top bar carries the window buttons, which Windows itself
//! handles through `window_control_area` (snap layouts on hovering maximize included).

use std::os::windows::process::CommandExt;
use std::process::Command;

pub const CUSTOM_TITLEBAR: bool = true;
pub const CLIENT_DECORATIONS: bool = false;
pub const URL_OPENER: &str = "explorer";
/// Windows has already applied its "wheel scroll lines" setting, 3 by default.
pub const SCROLL_LINES_PER_NOTCH: f32 = 3.0;
pub const CASE_INSENSITIVE_PATHS: bool = true;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn hide_console(cmd: &mut Command) {
    cmd.creation_flags(CREATE_NO_WINDOW);
}

/// Settings > Personalization > Colors > "Choose your app mode": `AppsUseLightTheme` is 0x0 for dark, 0x1 for light.
pub fn prefers_dark() -> bool {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    super::command_output("reg", &["query", key, "/v", "AppsUseLightTheme"])
        .map(|out| apps_use_dark(&out))
        .unwrap_or(true)
}

/// The `reg query` output says dark (`0x0`); anything unreadable counts as dark, the app's default.
fn apps_use_dark(reg_output: &str) -> bool {
    !reg_output.lines().any(|l| l.contains("AppsUseLightTheme") && l.trim_end().ends_with("0x1"))
}

#[cfg(test)]
mod tests {
    use super::apps_use_dark;

    #[test]
    fn reads_the_app_mode_from_reg_output() {
        let light = "\r\nHKEY_CURRENT_USER\\...\\Personalize\r\n    AppsUseLightTheme    REG_DWORD    0x1\r\n";
        let dark = "\r\nHKEY_CURRENT_USER\\...\\Personalize\r\n    AppsUseLightTheme    REG_DWORD    0x0\r\n";
        assert!(!apps_use_dark(light));
        assert!(apps_use_dark(dark));
        assert!(apps_use_dark(""));
    }
}
