//! The window entry point and the keyboard bindings.

use super::*;

pub(super) fn panel_button(
    id: &'static str,
    icon: IconName,
    tip: &'static str,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Button::new(id)
        .icon(icon)
        .ghost()
        .selected(on)
        .tooltip(tip)
        .on_click(on_click)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn run() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            // A desktop table keeps its scrollbars in view: the operator should see
            // that there is more to scroll without having to hover the table first.
            gpui_kit::component::Theme::set_scrollbar_mode(
                gpui_kit::component::scroll::ScrollbarMode::Always,
                cx,
            );
            cx.activate(true);
            bind_keys(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1280.), px(800.)),
                    cx,
                ))),
                window_min_size: Some(size(px(1180.), px(700.))),
                ..TitleBar::window_options()
            };
            let (_handle, entity) = gpui_kit::open_window(options, cx, |window, cx| {
                let view = cx.new(|cx| Workbench::new(window, cx));
                view
            })
            .expect("failed to open the workbench window");
            let _ = entity;
        });
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-i", ImportArxml, None),
        KeyBinding::new("ctrl-g", GenerateInterfaces, None),
        KeyBinding::new("ctrl-e", ExportArxml, None),
        KeyBinding::new("ctrl-s", SaveProject, None),
        KeyBinding::new("ctrl-o", OpenProject, None),
        KeyBinding::new("f3", ReviewNext, None),
        KeyBinding::new("shift-f3", ReviewPrev, None),
        KeyBinding::new("ctrl-f", FindInModel, None),
        KeyBinding::new("ctrl-z", Undo, None),
        KeyBinding::new("ctrl-shift-z", Redo, None),
    ]);
}

