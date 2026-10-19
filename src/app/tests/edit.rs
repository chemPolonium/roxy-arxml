//! Edit behaviour.

use super::*;

/// Shortcuts reach the workbench through the focus path, so the window has
/// to open with the workbench already holding the focus.
#[gpui_kit::test]
fn the_window_opens_with_the_workbench_focused(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    let focused = cx
        .update_window(handle.into(), |_, window, cx| {
            view.read(cx).focus.is_focused(window)
        })
        .expect("ask where the new window put its focus");
    assert!(
        focused,
        "a keystroke must reach the workbench without the operator clicking first"
    );
}

/// The editor used to stay on the previously double-clicked row, because
/// which row was editing had been baked into the cached cells.
#[gpui_kit::test]
fn the_inline_editor_follows_the_latest_double_click(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
            this.show_page(Page::DataElements, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate interfaces and open Data Elements");

    let (first, second) = view.read_with(cx, |view, app| {
        let rows = view.grids[&Page::DataElements]
            .read(app)
            .delegate()
            .rows
            .clone();
        (rows[0].id, rows[1].id)
    });
    let built = rebuilds(&view, Page::DataElements, cx);

    for id in [first, second] {
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.start_cell_edit(id, window, cx));
            window.render_frame(cx);
        })
        .expect("double-click a name cell");
    }

    let grid = view.read_with(cx, |view, _| view.grids[&Page::DataElements].clone());
    let row = grid.read_with(cx, |state, _| state.delegate().edited_row());
    assert_eq!(
        row,
        Some(1),
        "the editor must sit on the row double-clicked last, not the one before it"
    );
    assert_eq!(
        rebuilds(&view, Page::DataElements, cx),
        built,
        "starting an edit is a paint-time decision and must not rebuild cells"
    );
}

/// Row selection stays single, so a tick box per row is what lets one action
/// cover several objects. These clicks go through the tick boxes themselves.
#[gpui_kit::test]
fn ticking_rows_selects_more_than_one_row_at_a_time(cx: &mut TestAppContext) {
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

    let rows = view.read_with(cx, |view, app| {
        view.grids[&Page::DataElements]
            .read(app)
            .delegate()
            .rows
            .clone()
    });
    let tick = |row: usize| {
        gpui_kit::ElementId::Name(format!("{}-tick-{row}", Page::DataElements.title()).into())
    };
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(tick(0), cx);
        window.render_frame(cx);
        window.click(tick(2), cx);
        window.render_frame(cx);
        window.click(tick(0), cx);
        window.render_frame(cx);
    })
    .expect("tick two rows, then untick the first");

    view.read_with(cx, |view, app| {
        let checked = grid::checked_keys(view.grids[&Page::DataElements].read(app));
        assert_eq!(
            checked,
            vec![rows[2]],
            "unticking one row must leave the other tick: {checked:?}"
        );
    });
}

#[gpui_kit::test]
fn copying_ticked_rows_leaves_the_other_rows_out(cx: &mut TestAppContext) {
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

    let tick = |row: usize| {
        gpui_kit::ElementId::Name(format!("{}-tick-{row}", Page::DataElements.title()).into())
    };
    let names = view.read_with(cx, |view, app| {
        view.grids[&Page::DataElements]
            .read(app)
            .delegate()
            .rows
            .iter()
            .take(4)
            .filter_map(|key| view.project.model.element(key.id).map(|e| e.name.clone()))
            .collect::<Vec<String>>()
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(tick(0), cx);
        window.render_frame(cx);
        window.click(tick(1), cx);
        window.render_frame(cx);
        window.click("batch-copy", cx);
        window.render_frame(cx);
    })
    .expect("tick two rows and copy them");

    let copied = view.read_with(cx, |_, app| {
        app.read_from_clipboard()
            .expect("the ticked rows must reach the clipboard")
            .text()
            .expect("the clipboard holds text")
    });
    assert!(
        copied.starts_with("Name\t"),
        "the copy must carry the column titles: {copied}"
    );
    assert_eq!(
        copied.lines().count(),
        3,
        "only the two ticked rows may be copied: {copied}"
    );
    assert!(
        copied.contains(&names[0]) && copied.contains(&names[1]),
        "the two ticked names must be there: {copied}"
    );
    assert!(
        !copied.contains(&names[2]),
        "an unticked row must not be copied: {copied}"
    );
}

#[gpui_kit::test]
fn setting_a_data_type_writes_every_ticked_element(cx: &mut TestAppContext) {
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

    let tick = |row: usize| {
        gpui_kit::ElementId::Name(format!("{}-tick-{row}", Page::DataElements.title()).into())
    };
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(tick(0), cx);
        window.render_frame(cx);
        window.click(tick(1), cx);
        window.render_frame(cx);
    })
    .expect("tick two data elements");

    let (keys, before, wanted) = view.read_with(cx, |view, app| {
        let keys = grid::checked_keys(view.grids[&Page::DataElements].read(app));
        let before: Vec<Option<u32>> = keys
            .iter()
            .filter_map(|key| view.project.model.element(key.id))
            .map(|element| element.data_type)
            .collect();
        let pick = view
            .project
            .model
            .types
            .iter()
            .find(|data_type| !before.contains(&Some(data_type.id)))
            .expect("a type neither element already uses")
            .id;
        (keys, before, pick)
    });
    assert_eq!(keys.len(), 2, "both ticks must still stand");

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.assign_type_dialog(Page::DataElements, window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        window.click(
            gpui_kit::ElementId::Name(format!("type-{wanted}").into()),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("pick one type for both rows");

    let after = view.read_with(cx, |view, _| {
        keys.iter()
            .filter_map(|key| view.project.model.element(key.id))
            .map(|element| (element.data_type, element.status))
            .collect::<Vec<(Option<u32>, model::GenStatus)>>()
    });
    for (data_type, status) in &after {
        assert_eq!(*data_type, Some(wanted), "both rows must take the type");
        assert_eq!(
            *status,
            model::GenStatus::Modified,
            "a type set by hand must read as Modified, not Generated"
        );
    }

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(Undo), cx);
        window.render_frame(cx);
    })
    .expect("undo the batch write");

    let undone = view.read_with(cx, |view, _| {
        keys.iter()
            .filter_map(|key| view.project.model.element(key.id))
            .map(|element| element.data_type)
            .collect::<Vec<Option<u32>>>()
    });
    assert_eq!(
        undone, before,
        "one undo must roll back the whole batch, not one row"
    );
}

/// The batch dialog has to say what each choice really changes, and name the
/// hand-picked types it is about to replace.
#[gpui_kit::test]
fn the_batch_type_list_says_what_each_choice_changes(cx: &mut TestAppContext) {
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

    let keys: Vec<Key> = view.read_with(cx, |view, _| {
        view.project
            .model
            .elements
            .iter()
            .take(3)
            .map(|element| Key::new(Kind::DataElement, element.id))
            .collect()
    });
    let (labels, hand) = view.read_with(cx, |view, _| {
        (view.type_choices(&keys), view.hand_set_types(&keys))
    });
    assert_eq!(hand, 0, "a fresh generation has no hand-picked types");
    assert!(
        labels.iter().all(|(_, label)| label.contains("changes")),
        "every choice must state its effect: {labels:?}"
    );

    // Pick one type by hand, then ask again.
    let chosen = view.read_with(cx, |view, _| {
        let first = view.project.model.elements[0].data_type.expect("a type");
        view.project
            .model
            .types
            .iter()
            .find(|data_type| data_type.id != first)
            .expect("another type")
            .id
    });
    view.update(cx, |view, _| {
        let element = view.project.model.element_mut(keys[0].id).expect("element");
        element.data_type = Some(chosen);
        element.status = model::GenStatus::Modified;
        view.project.touch();
    });

    let (labels, hand, current) = view.read_with(cx, |view, _| {
        let current: Vec<Option<u32>> = keys
            .iter()
            .filter_map(|key| view.project.model.element(key.id))
            .map(|element| element.data_type)
            .collect();
        (
            view.type_choices(&keys),
            view.hand_set_types(&keys),
            current,
        )
    });
    assert_eq!(hand, 1, "one element now carries a hand-picked type");
    assert_eq!(current.len(), keys.len(), "the sample rows must resolve");
    for (id, label) in &labels {
        let expected = current.iter().filter(|at| **at != Some(*id)).count();
        assert!(
            label.contains(&format!("changes {expected}"))
                || (expected == 0 && label.contains("already set on all of them")),
            "{label} must state that it changes {expected} of {}",
            current.len()
        );
    }
}

/// §4.3: with nothing loaded the main actions are disabled, and the ones still
/// reachable have to say why they did nothing rather than report a success the
/// project cannot support.
#[gpui_kit::test]
fn an_empty_project_answers_with_a_reason_not_a_fake_success(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.regenerate(window, cx);
            this.validate(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("run the main actions with nothing loaded");

    view.read_with(cx, |view, _| {
        assert!(view.project.is_empty(), "an empty project must stay empty");
        assert!(
            view.project.model.elements.is_empty() && view.project.generation.is_none(),
            "no report may be written for a matrix that was never read"
        );
        let logs: Vec<String> = view
            .project
            .logs
            .iter()
            .map(|line| line.text.clone())
            .collect();
        assert!(
            logs.iter()
                .any(|line| line.contains("Nothing to generate from")),
            "the attempt must be explained in the log: {logs:?}"
        );
        assert!(
            logs.iter()
                .any(|line| line.contains("Nothing to validate yet")),
            "validation must say the same: {logs:?}"
        );
        assert!(
            !logs.iter().any(|line| line.contains("Validation finished")),
            "an empty model must not be reported as validated: {logs:?}"
        );
    });
}

/// The chips are the column filter: they list the states the page holds with
/// their counts, and picking one leaves only those rows on screen.
#[gpui_kit::test]
fn a_state_chip_narrows_the_grid_to_the_rows_that_need_looking_at(cx: &mut TestAppContext) {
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

    let (all, choices) = view.read_with(cx, |view, app| {
        let grid = view.grids[&Page::Signals].read(app).delegate();
        (grid.rows.len(), grid.status_choices.clone())
    });
    assert!(
        choices.iter().any(|(label, _)| label == "Unmapped"),
        "the sample leaves signals unmapped: {choices:?}"
    );
    assert_eq!(
        choices.iter().map(|(_, count)| count).sum::<usize>(),
        all,
        "the chips must account for every row on the page"
    );
    let unmapped = choices
        .iter()
        .find(|(label, _)| label == "Unmapped")
        .expect("Unmapped")
        .1;

    let chip = |label: &str| {
        gpui_kit::ElementId::Name(format!("chip-{}-{label}", Page::Signals.title()).into())
    };
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(chip("Unmapped"), cx);
        window.render_frame(cx);
    })
    .expect("click the Unmapped chip");

    let shown = view.read_with(cx, |view, app| {
        let grid = view.grids[&Page::Signals].read(app).delegate();
        (
            grid.rows.len(),
            grid.filter.clone(),
            grid.status_choices.len(),
        )
    });
    assert_eq!(shown.0, unmapped, "only the unmapped rows may stay");
    assert_eq!(shown.1.as_deref(), Some("Unmapped"));
    assert_eq!(
        shown.2,
        choices.len(),
        "the chips must keep offering the states the page holds"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.click(chip("all"), cx);
        window.render_frame(cx);
    })
    .expect("clear the chip");

    let back = view.read_with(cx, |view, app| {
        let grid = view.grids[&Page::Signals].read(app).delegate();
        (grid.rows.len(), grid.filter.clone())
    });
    assert_eq!(back.0, all, "All must give the whole page back");
    assert_eq!(back.1, None);
}
