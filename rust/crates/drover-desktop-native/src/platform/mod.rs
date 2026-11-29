//! Everything that depends on the operating system, behind one API. The views, the terminal and the features never
//! test the OS themselves: they ask this module. Each OS has its own file with the same items; GPUI covers the rest
//! (drawing, windows, keyboard, IME).
//!
//! Items every OS file provides:
//! - `CUSTOM_TITLEBAR`: the system title bar is hidden and the top bar carries minimize / maximize / close.
//! - `CLIENT_DECORATIONS`: the app draws its own window frame, so it also moves / resizes the window and handles the
//!   window buttons itself (gpui ignores `window_control_area` there).
//! - `URL_OPENER`: the program that opens a URL or folder with the default app.
//! - `SCROLL_LINES_PER_NOTCH`: lines per wheel notch the system has already applied to a scroll event.
//! - `CASE_INSENSITIVE_PATHS`: two paths differing only in case name the same folder.
//! - `hide_console(cmd)`: a child process opens no console window.
//! - `prefers_dark()`: the desktop is set to a dark appearance (the "auto" theme).

use std::process::Command;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

/// Linux and the other freedesktop systems (BSD).
#[cfg(not(any(windows, target_os = "macos")))]
mod linux;
#[cfg(not(any(windows, target_os = "macos")))]
pub use linux::*;

/// The trimmed stdout of `program args`, None when it cannot run or fails. No console window on Windows.
fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    hide_console(&mut cmd);
    let out = cmd.output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

// Drawing the window frame ourselves needs the app's own title bar to carry the window buttons.
const _: () = assert!(!CLIENT_DECORATIONS || CUSTOM_TITLEBAR);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_output_is_none_for_a_missing_program() {
        assert_eq!(command_output("drover-no-such-program", &[]), None);
    }
}
