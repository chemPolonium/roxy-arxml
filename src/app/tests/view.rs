//! View behaviour.

use super::*;

#[gpui_kit::test]
fn repaints_and_scrolling_never_rebuild_the_cells(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.load_sample(None, window, cx));
        window.render_frame(cx);
    })
    .expect("load the sample model");

    assert_eq!(
        view.read_with(cx, |view, _| view.page),
        Page::Signals,
        "loading the sample opens the Signals page"
    );
    let first = rebuilds(&view, Page::Signals, cx);
    assert!(first >= 1, "showing the page builds its cells once");

    for _ in 0..5 {
        repaint(cx, handle.into());
    }
    assert_eq!(
        rebuilds(&view, Page::Signals, cx),
        first,
        "five repaints of an unchanged model rebuilt the cells again"
    );

    let grid = view.read_with(cx, |view, _| view.grids[&Page::Signals].clone());
    cx.update_window(handle.into(), |_, window, cx| {
        grid.update(cx, |state, cx| state.scroll_to_row(24, cx));
        window.render_frame(cx);
    })
    .expect("scroll the Signals table");
    assert_eq!(
        rebuilds(&view, Page::Signals, cx),
        first,
        "scrolling the Signals table rebuilt its cells"
    );
}

/// The repaint fast path keys on the selection as well as the model, so a
/// selection made in another pane must still highlight its row.
#[gpui_kit::test]
fn selecting_without_a_model_change_highlights_its_row(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.load_sample(None, window, cx));
        window.render_frame(cx);
    })
    .expect("load the sample model");

    let wanted = view.read_with(cx, |view, app| {
        view.grids[&Page::Signals].read(app).delegate().rows[4]
    });
    let built = rebuilds(&view, Page::Signals, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.select(Some(wanted), window, cx));
        window.render_frame(cx);
    })
    .expect("select the fifth signal");

    let grid = view.read_with(cx, |view, _| view.grids[&Page::Signals].clone());
    assert_eq!(
        grid.read_with(cx, |state, _| state.selected_row()),
        Some(4),
        "the table must highlight a selection made in the tree or inspector"
    );
    assert_eq!(
        rebuilds(&view, Page::Signals, cx),
        built,
        "moving the selection must not rebuild the cells"
    );
}

/// `Generate interfaces` must leave the explanation on screen, not only a
/// toast that disappears.
#[gpui_kit::test]
fn generating_leaves_the_report_on_screen(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    // Take the same path `--sample --generate` takes: both run inside a render.
    cx.update(|app| {
        view.update(app, |this, _| {
            this.pending_sample = true;
            this.pending_generate = true;
        })
    });
    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
        .expect("load the sample and generate on the first frame");

    let (tab, visible, rows, lines) = view.read_with(cx, |view, app| {
        (
            view.bottom_tab,
            view.show_problems,
            view.report.read(app).delegate().cells.len(),
            view.project
                .generation
                .clone()
                .map(|report| report.lines.len())
                .unwrap_or(0),
        )
    });
    assert!(visible, "the bottom panel is opened for the report");
    assert_eq!(tab, 2, "the Generation Log tab carries the report");
    assert_eq!(rows, lines, "every report line is a row");
    assert!(
        rows > 4,
        "the sample model reports more than the happy path"
    );

    // The sample is a fully specified matrix: generation has nothing to ask,
    // so the report is visible but the selection is not stolen by a question.
    let (selected, first_ask, warnings) = view.read_with(cx, |view, _| {
        let report = view.project.generation.clone().expect("a report exists");
        (
            view.selected,
            report.first_question().map(|ask| (ask.kind, ask.code.clone())),
            report
                .lines
                .iter()
                .filter(|line| line.severity() == Severity::Warning)
                .count(),
        )
    });
    assert_eq!(warnings, 0, "the fully specified sample must not warn");
    assert!(first_ask.is_none(), "there is no decision left to ask about");
    assert_eq!(selected, None, "no unrelated object was selected");

    // A repaint must not hand the inspector to another grid's selection.
    repaint(cx, handle.into());
    let after = view.read_with(cx, |view, _| view.selected);
    assert_eq!(
        after, selected,
        "the selection the report asked for survived a repaint"
    );
}

/// Switching a PDU out of generation is a click on the rules page, and the
/// report must then say which signals that dropped.
#[gpui_kit::test]
fn excluding_a_pdu_from_the_rules_page_is_reported(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.show_page(Page::MappingRules, window, cx);
            this.rules_section = 4;
        });
        window.render_frame(cx);
    })
    .expect("open the rules page");

    let pdu = view.read_with(cx, |view, _| view.project.comm.pdus[0].id);
    let label = view.read_with(cx, |view, _| view.project.comm.pdus[0].name.clone());
    let dropped = view.read_with(cx, |view, _| view.project.comm.pdus[0].signals.len());
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(("rule-pdu", pdu as usize), cx);
        window.render_frame(cx);
    })
    .expect("switch the PDU off");

    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.rules.excluded_pdus,
            vec![pdu],
            "the checkbox must take the PDU out of generation"
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.regenerate(window, cx));
        window.render_frame(cx);
    })
    .expect("regenerate with the PDU excluded");

    let (skipped, reason) = view.read_with(cx, |view, _| {
        let report = view.project.generation.clone().expect("a report");
        let skipped = report.count(model::ReportKind::Skipped);
        let reason = report
            .lines
            .iter()
            .find(|line| line.reason.contains(&label))
            .map(|line| line.reason.clone());
        (skipped, reason)
    });
    assert!(
        skipped >= dropped,
        "{dropped} signals sat on that PDU, the report dropped {skipped}"
    );
    assert!(
        reason.is_some(),
        "the report must name the excluded PDU {label}"
    );
}

/// The chips above a report table split it by level, and every row sits at
/// exactly one of them.
#[gpui_kit::test]
fn the_report_chips_split_the_table_by_level(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate the model");

    let all = view.read_with(cx, |view, app| view.report.read(app).delegate().cells.len());
    let mut totals = 0;
    for (id, severity) in [
        ("report-errors", Severity::Error),
        ("report-warnings", Severity::Warning),
        ("report-info", Severity::Info),
    ] {
        cx.update_window(handle.into(), |_, window, cx| {
            window.click(id, cx);
            window.render_frame(cx);
        })
        .expect("click a level chip");
        let (filter, shown, wanted) = view.read_with(cx, |view, app| {
            let report = view.project.generation.clone().expect("a report");
            (
                view.report_filter,
                view.report.read(app).delegate().cells.len(),
                report
                    .lines
                    .iter()
                    .filter(|line| line.severity() == severity)
                    .count(),
            )
        });
        assert_eq!(filter, Some(severity), "{id} must register as pressed");
        assert_eq!(shown, wanted, "{id} must list exactly its own lines");
        totals += shown;
    }
    assert!(totals > 0, "the sample report has no rows at all");
    assert_eq!(
        totals, all,
        "the three levels must cover the report without double-counting a row"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("report-all", cx);
        window.render_frame(cx);
    })
    .expect("click the All chip");
    view.read_with(cx, |view, app| {
        assert_eq!(
            view.report.read(app).delegate().cells.len(),
            all,
            "All brings every row back"
        );
    });
}

/// A report row whose fix needs no judgement carries a button, and one click
/// runs the same command the object table offers.
#[gpui_kit::test]
fn a_report_row_applies_its_own_fix(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate the model");

    // The guessed types sit below the per-signal rows, so narrow to the
    // warnings first: the virtualised table only paints what it shows.
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("report-warnings", cx);
        window.render_frame(cx);
    })
    .expect("narrow the report to its warnings");

    let (row, apply_column, name) = view
        .read_with(cx, |view, app| {
            let report = view.project.generation.clone();
            let report = report.as_ref()?;
            let shown: Vec<&model::ReportLine> = report
                .lines
                .iter()
                .filter(|line| line.severity() == Severity::Warning)
                .collect();
            let ix = shown
                .iter()
                .position(|line| line.code == "RXA-2211" && line.fix.is_some())?;
            let key = shown[ix].object?;
            let state = view.report.read(app);
            let delegate = state.delegate();
            let apply_column = delegate
                .columns
                .iter()
                .position(|column| column.name.as_ref() == "Apply")?;
            assert_eq!(
                delegate.cells[ix][apply_column].text(),
                "Confirm",
                "the row about {} must carry the button it names",
                shown[ix].subject
            );
            Some((
                ix,
                apply_column,
                view.project
                    .model
                    .data_type(key.id)
                    .expect("the row's type")
                    .name
                    .clone(),
            ))
        })
        .expect("the sample report offers a Confirm button");

    let (before_warnings, before_infos, before_problems) = report_levels(&view, cx);

    // A row's fix is only worth naming if the button is somewhere to press it,
    // inside the window the operator has: the test window is 1440 x 900.
    let box_bounds = cx
        .update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window
                .try_find(gpui_kit::ElementId::Name(
                    format!("generation-fix-{row}-{apply_column}").into(),
                ))
                .map(|found| found.bounds())
        })
        .expect("measure the fix button");
    let box_bounds = box_bounds.expect("the Confirm button is painted");
    assert!(
        box_bounds.size.width.as_f32() >= 40.0 && box_bounds.size.height.as_f32() >= 16.0,
        "the button must be big enough to hit, got {} x {}",
        box_bounds.size.width.as_f32(),
        box_bounds.size.height.as_f32()
    );
    assert!(
        box_bounds.origin.x + box_bounds.size.width <= px(1440.)
            && box_bounds.origin.y + box_bounds.size.height <= px(900.),
        "the button must be inside the window, got x {} wide {} of 1440, y {} tall {} of 900",
        box_bounds.origin.x.as_f32(),
        box_bounds.size.width.as_f32(),
        box_bounds.origin.y.as_f32(),
        box_bounds.size.height.as_f32(),
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.click(format!("generation-fix-{row}-{apply_column}"), cx);
        window.render_frame(cx);
    })
    .expect("apply the fix from the report row");

    view.read_with(cx, |view, _| {
        assert!(
            view.project.confirmed_types.contains(&name),
            "{name} must be confirmed by the click"
        );
        assert_eq!(
            view.project.confirmed_types.len(),
            1,
            "one click confirms the one type the row named, not the whole batch: {:?}",
            view.project.confirmed_types
        );
        assert!(
            view.project
                .model
                .types
                .iter()
                .find(|data_type| data_type.name == name)
                .is_some_and(|data_type| !data_type.needs_review),
            "{name} must no longer be flagged on the model behind the table"
        );
        let report = view.project.generation.clone().expect("a fresh report");
        let still_asked = report
            .lines
            .iter()
            .filter(|line| line.code == "RXA-2211")
            .count();
        assert!(
            report
                .lines
                .iter()
                .any(|line| line.code == "RXA-2209" && line.subject.contains(&name)),
            "the row must answer itself instead of going quiet"
        );
        assert!(
            still_asked > 0,
            "confirming one type may not answer the types that were not clicked"
        );
    });

    // The counts the operator reads are the point of pressing the button.
    let (warnings, infos, problems) = report_levels(&view, cx);
    assert_eq!(
        warnings,
        before_warnings - 1,
        "pressing Confirm must take exactly one warning away, got {warnings} from {before_warnings}"
    );
    assert_eq!(
        infos,
        before_infos + 1,
        "the answered row must stay readable as info, not vanish"
    );
    assert_eq!(
        problems,
        before_problems - 1,
        "the answered row must leave Problems too, not only the report"
    );
}
