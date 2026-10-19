//! Report behaviour.

use super::*;

/// The page-list mark for an object comes from the diagnostics that name it,
/// and only from those: an Info note must not look like a problem.
#[test]
fn object_tones_carry_the_worst_severity_and_ignore_info() {
    let mut project = mock::sample(None);
    let clean = (0..project.comm.signals.len() as u32)
        .map(|id| Key::new(Kind::Signal, id))
        .find(|key| {
            !project
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.object == Some(*key))
        })
        .expect("a signal nothing complains about");
    assert_eq!(object_tones(&project).get(&clean), None);

    project.diagnostics.push(
        model::Diagnostic::new(Severity::Info, "TEST", "note", Phase::Generation).object(clean),
    );
    assert_eq!(
        object_tones(&project).get(&clean),
        None,
        "an info note is not a warning"
    );

    project.diagnostics.push(
        model::Diagnostic::new(Severity::Warning, "TEST", "note", Phase::Generation)
            .object(clean),
    );
    assert_eq!(
        object_tones(&project).get(&clean),
        Some(&style::Tone::Warning)
    );

    project.diagnostics.push(
        model::Diagnostic::new(Severity::Error, "TEST", "note", Phase::Generation)
            .object(clean),
    );
    assert_eq!(
        object_tones(&project).get(&clean),
        Some(&style::Tone::Danger),
        "an error outranks the warning on the same object"
    );
}

/// After a real generation the marks must land on the objects the report
/// asked about, whatever kind they are.
#[test]
fn generating_the_sample_marks_the_objects_it_flagged() {
    let mut project = mock::sample(None);
    // One interface per sending ECU is what puts the sample's two door signals
    // in the same interface, so there is an error to mark.
    project.rules.grouping = model::Grouping::PerSendingEcu;
    // The sample declares every storage type; take one so a guessed type is
    // also present for the warning half of this test.
    if let Some(signal) = project
        .comm
        .signals
        .iter_mut()
        .find(|signal| signal.duplicate_of.is_none())
    {
        signal.base_type = None;
    }
    model::apply_generation(&mut project);
    let marks = object_tones(&project);
    assert!(
        marks.values().any(|tone| *tone == style::Tone::Danger),
        "the sample's duplicate name must be marked as an error"
    );
    let flagged = project
        .model
        .types
        .iter()
        .find(|data_type| data_type.needs_review)
        .expect("the test left a type unconfirmed");
    assert_eq!(
        marks.get(&Key::new(Kind::DataType, flagged.id)),
        Some(&style::Tone::Warning),
        "an unconfirmed data type must be marked in the page list"
    );
    let skipped = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.duplicate_of.is_some())
        .expect("the sample still carries a duplicate signal");
    assert_eq!(
        marks.get(&Key::new(Kind::Signal, skipped.id)),
        None,
        "the duplicate is Information now, so it must not light a problem mark"
    );
}

/// The hand-edit guard asks before replacing the model, and its answer has
/// to reach the workbench: a dialog is its own node tree, so the button
/// cannot dispatch an action the way a toolbar item does.
#[gpui_kit::test]
fn the_regenerate_confirmation_reaches_the_workbench(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate once");

    let name = view.read_with(cx, |view, _| view.project.model.elements[0].name.clone());
    view.update(cx, |view, _| {
        view.project.model.elements[0].name = "HandName".into();
        view.project.model.elements[0].status = GenStatus::Modified;
        view.project.touch();
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(GenerateInterfaces), cx);
        window.render_frame(cx);
    })
    .expect("ask the guard");
    view.read_with(cx, |view, _| {
        assert!(
            view.project
                .generation
                .as_ref()
                .is_some_and(|report| report.lines.iter().all(|line| line.code != "RXA-2205")),
            "the hand edit is not reported until generation runs again"
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("do-generate", cx);
        window.render_frame(cx);
    })
    .expect("confirm the regeneration");

    view.read_with(cx, |view, _| {
        let element = &view.project.model.elements[0];
        assert_eq!(element.name, "HandName", "the hand name must survive");
        let report = view.project.generation.as_ref().expect("a fresh report");
        assert!(
            report
                .lines
                .iter()
                .any(|line| line.code == "RXA-2205" && line.reason.contains(&name)),
            "the confirmation must have run generation, naming {name} as the rule's answer"
        );
    });
}
