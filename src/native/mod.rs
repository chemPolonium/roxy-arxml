//! Native canvat window for Roxy ARXML.
//!
//! The window talks to the shared model and writers directly through
//! [`session::Session`]; there is no browser or HTTP service at runtime.

mod app;
mod editors;
mod form;
mod graph;
mod pages;
mod session;
mod tables;
mod theme;

use std::path::PathBuf;
use std::time::Duration;

const TITLE: &str = "Roxy ARXML — 通信矩阵工作台";

fn window_state_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA")) {
        return PathBuf::from(dir).join("roxy-arxml").join("window.state");
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("roxy-arxml.window-state")
}

/// Run the native window on the main thread.
pub fn run() -> Result<(), String> {
    #[cfg(windows)]
    {
        let state_path = window_state_path();
        // Restore the theme before constructing/drawing the app so the first
        // frame already uses the persisted Roxy/Orange/Dark mode; the same
        // window.state file also carries the window placement.
        let persisted = canvat::PersistedState::load(&state_path);
        if let Some(value) = persisted.value(theme::THEME_STATE_KEY) {
            theme::restore_theme(value);
        }
        let app = app::NativeApp::new();
        let icon = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("roxy-arxml.ico");
        let config = canvat::WindowConfig::new(TITLE, 140, 40)
            .min_size(96, 28)
            .borderless(true)
            .borderless_chrome(canvat::BorderlessChrome::Integrated)
            .icon_path(icon)
            .state_path(state_path)
            .background(theme::palette().background)
            // Background work wakes the loop through RepaintHandle; avoid a
            // periodic tick repaint when the window is idle.
            .tick_rate(Duration::from_secs(3600));
        canvat::run_window_with(app, config)
            .map_err(|error| format!("Native window stopped: {error}"))
    }
    #[cfg(not(windows))]
    {
        Err("The native canvat window is currently built on Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::app::NativeApp;
    use canvat::{App, Buffer};

    #[test]
    fn the_native_shell_draws_a_buffer() {
        let mut app = NativeApp::new();
        let mut buffer = Buffer::new(140, 40);
        {
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        let mut rendered = String::new();
        for y in 0..40 {
            for x in 0..140 {
                let ch = buffer.cell(x, y).ch;
                if ch != '\0' {
                    rendered.push(ch);
                }
            }
            rendered.push('\n');
        }
        assert!(rendered.contains("Roxy ARXML"));
        assert!(rendered.contains("概览"));
        assert!(rendered.contains("属性"));
    }
}
