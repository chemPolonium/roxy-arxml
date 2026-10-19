//! Workbench tests, split by the surface they exercise.

use super::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Bounds, Point, TestAppContext, WindowHandle, size};

mod edit;
mod layout;
mod matrix_edit;
mod nav;
mod report;
mod report_rows;
mod undo;
mod view;

/// Opens the real workbench through the production window entry point.
fn open(
    cx: &mut TestAppContext,
) -> (WindowHandle<gpui_kit::component::Root>, Entity<Workbench>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(1440.), px(900.)),
        };
        let (handle, view) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| Workbench::new(window, cx)),
        )
        .expect("open test window");
        (
            handle
                .downcast::<gpui_kit::component::Root>()
                .expect("the root view"),
            view,
        )
    })
}

fn repaint(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("repaint the test window");
}

/// How many report rows sit at each level, and how many problems that is.
fn report_levels(view: &Entity<Workbench>, cx: &mut TestAppContext) -> (usize, usize, usize) {
    view.read_with(cx, |view, _| {
        let report = view.project.generation.clone().expect("a report");
        let count = |severity: Severity| {
            report
                .lines
                .iter()
                .filter(|line| line.severity() == severity)
                .count()
        };
        (
            count(Severity::Warning),
            count(Severity::Info),
            view.project
                .diagnostics
                .iter()
                .filter(|entry| entry.severity != Severity::Info)
                .count(),
        )
    })
}

fn rebuilds(view: &Entity<Workbench>, page: Page, cx: &mut TestAppContext) -> u64 {
    cx.read(|app| {
        view.read(app)
            .grids
            .get(&page)
            .map(|grid| grid.read(app).delegate().rebuilds)
            .unwrap_or(0)
    })
}

/// The sample is deliberately a fully specified matrix with no warnings. Tests
/// about a decision still need one: take the storage type from one signal, so
/// generation has a genuine guessed type to report, and generate.
fn load_sample_with_guessed_type(
    this: &mut Workbench,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) {
    this.load_sample(None, window, cx);
    for signal in this.project.comm.signals.iter_mut() {
        if matches!(
            signal.name.as_str(),
            "EngineSpeed" | "EngineTemperature" | "OilPressure"
        ) && signal.duplicate_of.is_none()
        {
            signal.base_type = None;
        }
    }
    this.regenerate(window, cx);
}

fn load_sample_with_guessed_type_now(
    this: &mut Workbench,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) {
    this.load_sample(None, window, cx);
    for signal in this.project.comm.signals.iter_mut() {
        if matches!(
            signal.name.as_str(),
            "EngineSpeed" | "EngineTemperature" | "OilPressure"
        ) && signal.duplicate_of.is_none()
        {
            signal.base_type = None;
        }
    }
    this.regenerate_now(window, cx);
}


