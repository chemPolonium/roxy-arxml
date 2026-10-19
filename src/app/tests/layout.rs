//! Layout behaviour.

use super::*;

/// The chip, the sort and a dragged width are the operator's arrangement of the
/// table. Saving and reopening must give that arrangement back.
#[gpui_kit::test]
fn the_layout_on_screen_is_the_layout_that_comes_back(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
            this.show_page(Page::Signals, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("open Signals");

    let grid = view.read_with(cx, |view, _| view.grids[&Page::Signals].clone());
    let file = std::env::temp_dir().join("roxy-layout-test.roxyproj");
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(
            gpui_kit::ElementId::Name(
                format!("chip-{}-Unmapped", Page::Signals.title()).into(),
            ),
            cx,
        );
        window.render_frame(cx);
        view.update(cx, |this, cx| {
            let count = this.grids[&Page::Signals].read(cx).delegate().columns.len();
            grid::note_widths(&grid, &vec![gpui_kit::px(211.); count], cx);
            this.project.path = Some(file.clone());
            this.save_project(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("filter, drag a width and save");

    let loaded = project_file::load(&file).expect("reopen the project file");
    let recorded = loaded
        .layout
        .iter()
        .find(|layout| layout.page == Page::Signals.title())
        .expect("the Signals layout");
    assert_eq!(recorded.filter.as_deref(), Some("Unmapped"), "{recorded:?}");
    assert!(
        recorded.widths.iter().any(|(_, width)| *width == 211.),
        "the dragged width must be saved: {:?}",
        recorded.widths
    );

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.project = loaded.clone();
            this.apply_layouts(cx);
        });
        window.render_frame(cx);
    })
    .expect("apply the saved layout");

    let back = view.read_with(cx, |view, app| {
        let grid = view.grids[&Page::Signals].read(app).delegate();
        (
            grid.filter.clone(),
            grid.rows.len(),
            grid.columns
                .iter()
                .any(|column| column.width.as_f32() == 211.),
        )
    });
    assert_eq!(back.0.as_deref(), Some("Unmapped"));
    assert!(back.2, "the dragged width must come back");
    let choices = view.read_with(cx, |view, app| {
        view.grids[&Page::Signals]
            .read(app)
            .delegate()
            .status_choices
            .clone()
    });
    assert_eq!(
        back.1,
        choices
            .iter()
            .find(|(label, _)| label == "Unmapped")
            .expect("Unmapped")
            .1,
        "the reopened chip must narrow the page to the same rows"
    );
}

/// `Preferences` is the way back from a saved table layout: it lists what the
/// project remembers and clears it one table at a time.
#[gpui_kit::test]
fn preferences_clears_a_saved_table_layout(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
            this.show_page(Page::Signals, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("open Signals");

    let all = view.read_with(cx, |view, app| {
        view.grids[&Page::Signals].read(app).delegate().rows.len()
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(
            gpui_kit::ElementId::Name(
                format!("chip-{}-Unmapped", Page::Signals.title()).into(),
            ),
            cx,
        );
        window.render_frame(cx);
        view.update(cx, |this, cx| this.sync_layout(cx));
    })
    .expect("filter the Signals table");

    let remembered = view.read_with(cx, |view, _| {
        view.project.layout.iter().any(|layout| {
            layout.page == Page::Signals.title() && layout.filter.as_deref() == Some("Unmapped")
        })
    });
    assert!(
        remembered,
        "the chip must be remembered before it can be cleared"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.action_preferences(&Preferences, window, cx);
        });
        for _ in 0..3 {
            window.render_frame(cx);
        }
        window.click(
            gpui_kit::ElementId::Name(format!("pref-clear-{}", Page::Signals.title()).into()),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("open preferences and clear the Signals layout");

    let back = view.read_with(cx, |view, app| {
        let grid = view.grids[&Page::Signals].read(app).delegate();
        (grid.filter.clone(), grid.rows.len())
    });
    assert_eq!(back.0, None, "the state chip must be off again");
    assert_eq!(back.1, all, "every row must be back on the table");
    assert!(
        view.read_with(cx, |view, _| view
            .project
            .layout
            .iter()
            .all(|layout| layout.page != Page::Signals.title())),
        "a cleared table must not be remembered any more"
    );
}

/// Unticking the last ECU used to fall back to "no ECU ticked", which the export
/// reads as *every* ECU — the scope widened when the operator narrowed it.
#[gpui_kit::test]
fn unticking_the_last_ecu_does_not_widen_the_export(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.load_sample(None, window, cx));
        window.render_frame(cx);
    })
    .expect("load the sample");

    let ecus: Vec<u32> = view.read_with(cx, |view, _| {
        view.project.comm.ecus.iter().map(|ecu| ecu.id).collect()
    });
    assert!(ecus.len() > 2, "the sample must carry several ECUs");
    let all_text = view.read_with(cx, |view, _| crate::panels::export_scope(&view.project));
    assert!(
        all_text.starts_with("Exporting all "),
        "nothing ticked off means every ECU, and it must say so: {all_text}"
    );

    let last = ecus[ecus.len() - 1];
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            for id in ecus.iter().take(ecus.len() - 1) {
                this.set_export_ecu(*id, false, window, cx);
            }
        });
        window.render_frame(cx);
    })
    .expect("narrow the export to one ECU");

    let one = view.read_with(cx, |view, _| view.project.export_ecus.clone());
    assert_eq!(one, vec![last], "only the last ECU may stay: {one:?}");
    let scope = view.read_with(cx, |view, _| crate::panels::export_scope(&view.project));
    assert!(scope.starts_with("Exporting 1 of "), "{scope}");

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.set_export_ecu(last, false, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("try to untick the last ECU");

    let after = view.read_with(cx, |view, _| {
        (
            view.project.export_ecus.clone(),
            crate::panels::export_scope(&view.project),
        )
    });
    assert_eq!(
        after.0, one,
        "unticking the last ECU must not fall back to every ECU"
    );
    assert!(
        after.1.starts_with("Exporting 1 of "),
        "the scope line must still name one ECU: {}",
        after.1
    );
}

/// The `Kept` line tells the operator to reset a hand edit, so the command has
/// to be reachable from that row and step back as one undo.
#[gpui_kit::test]
fn resetting_a_row_rejoins_the_rules_in_one_undo(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
            this.show_page(Page::DataElements, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("open Data Elements");

    let (id, rule_name) = view.read_with(cx, |view, _| {
        (
            view.project.model.elements[0].id,
            view.project.model.elements[0].name.clone(),
        )
    });
    view.update(cx, |view, _| {
        let element = view.project.model.element_mut(id).expect("element");
        element.name = "OperatorChosenName".into();
        element.status = model::GenStatus::Modified;
        view.project.dirty = true;
        view.project.touch();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("repaint after the hand edit");

    let offered = view.read_with(cx, |view, app| {
        view.grids[&Page::DataElements]
            .read(app)
            .delegate()
            .hand_edited
            .contains(&id)
    });
    assert!(offered, "the hand-edited row must offer the reset");

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(ResetElement { id }), cx);
        window.render_frame(cx);
    })
    .expect("reset the row to the rules");

    view.read_with(cx, |view, _| {
        let element = view.project.model.element(id).expect("element");
        assert_eq!(element.name, rule_name, "the rule's name must come back");
        assert_eq!(element.status, model::GenStatus::Generated);
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(Undo), cx);
        window.render_frame(cx);
    })
    .expect("undo the reset");

    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.model.element(id).expect("element").name,
            "OperatorChosenName",
            "undo must give the hand edit back"
        );
    });
}
