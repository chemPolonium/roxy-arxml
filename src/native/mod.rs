//! Native canvat window for Roxy ARXML.
//!
//! The old browser workbench remains available via `--web` while the page
//! editors are migrated. The native app talks to the same model and writers
//! directly through [`session::Session`].

mod app;
mod pages;
mod session;
mod tables;

use std::path::PathBuf;
use std::time::Duration;

const TITLE: &str = "Roxy ARXML — 通信矩阵工作台";

/// Run the native window on the main thread.
pub fn run() -> Result<(), String> {
    #[cfg(windows)]
    {
        let app = app::NativeApp::new();
        let icon = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("roxy-arxml.ico");
        let config = canvat::WindowConfig::new(TITLE, 140, 40)
            .min_size(96, 28)
            .icon_path(icon)
            // Background work wakes the loop through RepaintHandle; avoid a
            // periodic tick repaint when the window is idle.
            .tick_rate(Duration::from_secs(3600));
        canvat::run_window_with(app, config)
            .map_err(|error| format!("Native window stopped: {error}"))
    }
    #[cfg(not(windows))]
    {
        Err(
            "The native canvat window is currently built on Windows; use --web for the browser UI."
                .into(),
        )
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
