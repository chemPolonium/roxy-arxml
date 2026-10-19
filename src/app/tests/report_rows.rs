//! Report rows, problem rows and the model-change marks.

use super::*;

/// The other button: the row saying a hand edit was kept can write the element
/// back, and the row retires with it.
#[gpui_kit::test]
fn a_report_row_reset_writes_the_hand_edit_back(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate the model");

    let edited = view.update(cx, |view, _| {
        let index = view
            .project
            .model
            .elements
            .iter()
            .position(|element| element.source_signal.is_some())
            .expect("the sample generates elements");
        view.project.model.elements[index].name = "OperatorChosenName".into();
        view.project.model.elements[index].status = model::GenStatus::Modified;
        view.project.model.elements[index].id
    });
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.regenerate(window, cx));
        window.render_frame(cx);
    })
    .expect("report the hand edit");

    let before = report_levels(&view, cx);
    let (row, apply_column) = view
        .read_with(cx, |view, app| {
            let report = view.project.generation.clone();
            let report = report.as_ref()?;
            let rows = report
                .lines
                .iter()
                .enumerate()
                .filter(|(_, line)| line.code == "RXA-2205")
                .map(|(ix, _)| ix)
                .collect::<Vec<_>>();
            assert_eq!(
                rows.len(),
                1,
                "the hand edit must produce exactly one Reset row, got {rows:?}"
            );
            assert_eq!(
                report.lines[rows[0]].severity(),
                Severity::Info,
                "a kept hand edit is a record of what generation did, not a warning"
            );
            let state = view.report.read(app);
            let delegate = state.delegate();
            let apply_column = delegate
                .columns
                .iter()
                .position(|column| column.name.as_ref() == "Apply")?;
            assert_eq!(
                delegate.cells[rows[0]][apply_column].text(),
                "Reset",
                "the row about a hand edit must carry the reset button"
            );
            Some((rows[0], apply_column))
        })
        .expect("the report offers a Reset button");

    // The table only paints the rows that fit, so bring this one on screen the
    // same way the review walk does before clicking it.
    let report = view.read_with(cx, |view, _| view.report.clone());
    cx.update_window(handle.into(), |_, window, cx| {
        report.update(cx, |state, cx| state.scroll_to_row(row, cx));
        window.render_frame(cx);
    })
    .expect("scroll the Reset row into view");

    cx.update_window(handle.into(), |_, window, cx| {
        window.click(format!("generation-fix-{row}-{apply_column}"), cx);
        window.render_frame(cx);
    })
    .expect("press Reset in the report row");

    view.read_with(cx, |view, _| {
        let element = view.project.model.element(edited).expect("the element");
        assert_ne!(
            element.name, "OperatorChosenName",
            "the hand name must be written back to what the rules produce"
        );
        assert_eq!(
            element.status,
            model::GenStatus::Generated,
            "the element must read as generated again, not as a hand edit"
        );
        let report = view.project.generation.clone().expect("a fresh report");
        assert!(
            !report.lines.iter().any(|line| line.code == "RXA-2205"),
            "the row about that hand edit must be gone from the report"
        );
    });
    let after = report_levels(&view, cx);
    assert_eq!(
        after.1,
        before.1 - 1,
        "pressing Reset must retire exactly the row it answered, got {} info from {}",
        after.1,
        before.1
    );
    assert_eq!(
        after.0, before.0,
        "a kept hand edit was never a warning, so resetting it must not move that count"
    );
}

/// The same button has to be where the problem is listed, not only in the
/// report: the status bar and the page dots send the operator to `Problems`.
#[gpui_kit::test]
fn a_problem_row_confirms_its_type(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate the model");

    cx.update_window(handle.into(), |_, window, cx| {
        window.within("panel-tabs").click(0usize, cx);
        window.render_frame(cx);
    })
    .expect("show the Problems tab");

    let (row, apply_column) = view
        .read_with(cx, |view, app| {
            let state = view.problems.read(app);
            let delegate = state.delegate();
            let apply_column = delegate
                .columns
                .iter()
                .position(|column| column.name.as_ref() == "Apply")?;
            let code_column = delegate
                .columns
                .iter()
                .position(|column| column.name.as_ref() == "Code")?;
            let row = delegate
                .cells
                .iter()
                .position(|cells| cells[code_column].text() == "RXA-2211")?;
            assert_eq!(
                delegate.cells[row][apply_column].text(),
                "Confirm",
                "the problem row for an unconfirmed type must carry the button"
            );
            Some((row, apply_column))
        })
        .expect("the Problems list names the unconfirmed type");

    let problems = view.read_with(cx, |view, _| view.problems.clone());
    cx.update_window(handle.into(), |_, window, cx| {
        problems.update(cx, |state, cx| state.scroll_to_row(row, cx));
        window.render_frame(cx);
    })
    .expect("scroll the problem row into view");

    cx.update_window(handle.into(), |_, window, cx| {
        window.click(format!("problems-fix-{row}-{apply_column}"), cx);
        window.render_frame(cx);
    })
    .expect("confirm the type from its problem row");

    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.confirmed_types.len(),
            1,
            "one row answers one type: {:?}",
            view.project.confirmed_types
        );
        let answered = view
            .project
            .model
            .types
            .iter()
            .find(|data_type| data_type.name == view.project.confirmed_types[0])
            .expect("the confirmed type");
        let asked = view
            .project
            .diagnostics
            .iter()
            .filter(|entry| {
                entry.code == "RXA-2211"
                    && entry.object == Some(Key::new(Kind::DataType, answered.id))
            })
            .count();
        assert_eq!(
            asked, 0,
            "{} must be gone from the problem list once answered",
            answered.name
        );
        let still_asked = view
            .project
            .diagnostics
            .iter()
            .filter(|entry| entry.code == "RXA-2211")
            .count();
        assert!(
            still_asked > 0,
            "one click answers one type, so the others must still be listed"
        );
    });
}

#[gpui_kit::test]
fn a_model_change_rebuilds_the_page_shown_next(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.load_sample(None, window, cx));
        window.render_frame(cx);
    })
    .expect("load the sample model");
    let before = rebuilds(&view, Page::Signals, cx);

    // Generating replaces the model, so the Signals mapping column is stale.
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.regenerate(window, cx);
            this.show_page(Page::Signals, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("regenerate and reopen Signals");
    assert!(
        rebuilds(&view, Page::Signals, cx) > before,
        "showing Signals again after generating must rebuild its cells"
    );
}

/// A/B harness for the repaint cost: prints milliseconds for 200 repaints of
/// an unchanged Signals page together with how many times the cells were
/// rebuilt. Run with `cargo test --release -- --nocapture repaint_cost`.
#[gpui_kit::test]
fn repaint_cost_of_an_unchanged_page(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
            this.show_page(Page::DataElements, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("load and generate the sample model");
    let built = rebuilds(&view, Page::Signals, cx);
    // The inspector is the part that rebuilds rows from the model, so it has to
    // have something selected to be worth counting.
    view.update(cx, |view, _| {
        view.selected = Some(Key::new(
            Kind::DataElement,
            view.project.model.elements[0].id,
        ));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("select a data element");
    let rows = view.read_with(cx, |view, _| view.inspector_builds);
    assert!(
        rows > 0,
        "the first paint of the inspector must build its rows"
    );

    let start = std::time::Instant::now();
    for _ in 0..200 {
        repaint(cx, handle.into());
    }
    let elapsed = start.elapsed();
    let after = view.read_with(cx, |view, _| view.inspector_builds);
    println!(
        "repaint_cost: 200 frames in {:.1} ms ({:.3} ms/frame), cell rebuilds: {} → {}",
        elapsed.as_secs_f64() * 1000.0,
        elapsed.as_secs_f64() * 1000.0 / 200.0,
        built,
        rebuilds(&view, Page::Signals, cx)
    );
    assert_eq!(
        after, rows,
        "a repaint of an unchanged model must not rebuild the inspector rows"
    );

    // …and a real change must refresh them.
    view.update(cx, |view, _| {
        view.project.touch();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("repaint after a model change");
    assert_eq!(
        view.read_with(cx, |view, _| view.inspector_builds),
        rows + 1,
        "the inspector must follow the model, not the last cached object"
    );
}

/// The page row counts what waits on a page: an error outranks a warning on
/// the same page, and nothing is listed for a page with no problems.
#[test]
fn the_page_row_names_the_severity_it_counted() {
    let mut project = mock::sample(None);
    // The sample is clean by design; take one storage type so there is a
    // genuine warning for this test to count.
    if let Some(signal) = project
        .comm
        .signals
        .iter_mut()
        .find(|signal| signal.duplicate_of.is_none())
    {
        signal.base_type = None;
    }
    model::apply_generation(&mut project);
    let attention = page_attention(&object_tones(&project));
    assert!(
        !attention.is_empty(),
        "the sample leaves something to look at"
    );
    for (page, (errors, warnings)) in &attention {
        assert!(
            *errors + *warnings > 0,
            "{page:?} is listed with nothing to see"
        );
        let (note, tone) = attention_note(Some((*errors, *warnings)));
        if *errors > 0 {
            assert_eq!(tone, Some(style::Tone::Danger), "{page:?} holds an error");
            assert!(
                note.contains("error") && !note.contains("warning"),
                "a page with an error counts errors, not warnings: {note}"
            );
        } else {
            assert_eq!(tone, Some(style::Tone::Warning));
            assert!(
                note.contains("warning"),
                "a page with only warnings counts them: {note}"
            );
        }
    }
}

/// Renaming an element by hand is a fact about that row, not a problem the
/// page row should count - but the object keeps its mark in the search list.
#[test]
fn a_hand_edit_alone_adds_nothing_to_the_page_row() {
    let mut project = mock::sample(None);
    model::apply_generation(&mut project);
    let before = page_attention(&object_tones(&project));
    let clean = project
        .model
        .elements
        .iter()
        .find(|element| {
            !project.diagnostics.iter().any(|diagnostic| {
                diagnostic.object == Some(Key::new(Kind::DataElement, element.id))
                    && diagnostic.severity != Severity::Info
            })
        })
        .expect("a generated element nothing complains about");
    let key = Key::new(Kind::DataElement, clean.id);
    let mut edited = project.clone();
    for element in &mut edited.model.elements {
        if element.id == clean.id {
            element.status = GenStatus::Modified;
        }
    }
    let tones = object_tones(&edited);
    assert_eq!(
        page_attention(&tones).get(&Page::DataElements).copied(),
        before.get(&Page::DataElements).copied(),
        "a hand edit must not change what the page row counts"
    );
    assert!(
        tones.contains_key(&key),
        "the hand-edited row is still marked where the operator searches for it"
    );
}

/// The page list is the only navigation, so a click there has to work on the
/// very first frame with nothing focused - the state in which the old tab
/// strip answered nothing.
#[gpui_kit::test]
fn a_page_click_switches_pages_before_anything_is_focused(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.show_page(Page::Overview, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("load the sample");
    assert_eq!(
        view.read_with(cx, |view, _| view.page),
        Page::Overview,
        "the overview is where the operator starts"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.blur(cx);
        window.render_frame(cx);
        window.click(("nav-page", 5usize), cx);
        window.render_frame(cx);
    })
    .expect("click the Signals row with nothing focused");
    assert_eq!(
        view.read_with(cx, |view, _| view.page),
        Page::Signals,
        "clicking a page row must switch pages before any row has been selected"
    );
}
