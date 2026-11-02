//! Hand edits, fixes, and the decisions that remain open.

use super::*;

#[test]
fn validation_does_not_repeat_what_the_report_already_explained() {
    let mut project = sample();
    apply_generation(&mut project);
    validate(&mut project);
    let twice: Vec<u32> = project
        .diagnostics
        .iter()
        .filter(|d| d.code == "RXA-2100")
        .filter_map(|d| d.object.filter(|key| key.kind == Kind::Signal))
        .map(|key| key.id)
        .filter(|id| {
            project.diagnostics.iter().any(|other| {
                other.code == "RXA-2201" && other.object == Some(Key::new(Kind::Signal, *id))
            })
        })
        .collect();
    assert!(
        twice.is_empty(),
        "signal reported by both passes: {twice:?}"
    );
    assert!(
        preview_generation(&project).count(ReportKind::Note) > 0,
        "the sample still has a skipped signal to talk about"
    );
}

#[test]
fn sharing_by_encoding_reuses_one_application_type() {
    let mut project = sample();
    project.rules.data_type_sharing = DataTypeSharing::PerEncoding;
    let (model, report) = plan_generation(&project);
    assert!(
        model.types.len() < model.elements.len(),
        "sharing must reduce the type count"
    );
    let left = model
        .elements
        .iter()
        .find(|element| {
            element
                .source_signal
                .and_then(|id| project.comm.signal(id))
                .is_some_and(|signal| signal.name == "WheelSpeedFrontLeft")
        })
        .expect("WheelSpeedFrontLeft");
    let right = model
        .elements
        .iter()
        .find(|element| {
            element
                .source_signal
                .and_then(|id| project.comm.signal(id))
                .is_some_and(|signal| signal.name == "WheelSpeedFrontRight")
        })
        .expect("WheelSpeedFrontRight");
    assert_eq!(left.data_type, right.data_type);
    assert!(
        report
            .lines
            .iter()
            .any(|line| { line.code == "RXA-2213" && line.reason.contains("share") }),
        "{:?}",
        report.lines
    );
}

/// Every data element owns an ApplicationDataType, under either mapping rule.
/// The type still carries the element's scaling, unit and text table, so making
/// it independent cannot drop the encoding.
#[test]
fn each_element_gets_its_own_application_type() {
    for rule in [TypeMapping::Conservative, TypeMapping::WithApplicationTypes] {
        let mut project = sample();
        project.rules.type_mapping = rule;
        let (model, report) = plan_generation(&project);
        assert_eq!(
            model.types.len(),
            model.elements.len(),
            "{rule:?}: every element must get one type"
        );
        let mut names: Vec<&str> = vec![];
        for data_type in &model.types {
            assert_eq!(
                data_type.category,
                TypeCategory::Application,
                "{rule:?}: generated type {} is not an application type",
                data_type.name
            );
            assert!(
                data_type
                    .name
                    .starts_with(|ch: char| ch.is_ascii_alphabetic())
                    && data_type.name.chars().all(|ch| ch.is_ascii_alphanumeric()),
                "{rule:?}: type name {} must be a valid C identifier",
                data_type.name
            );
            assert!(
                data_type.name.len() <= 128,
                "{rule:?}: type name {} exceeds the ARXML limit",
                data_type.name
            );
            assert!(
                !names
                    .iter()
                    .any(|other| other.eq_ignore_ascii_case(&data_type.name)),
                "{rule:?}: type name {} differs only by case from another type",
                data_type.name
            );
            names.push(&data_type.name);
            let used: Vec<&DataElement> = model
                .elements
                .iter()
                .filter(|element| element.data_type == Some(data_type.id))
                .collect();
            assert_eq!(
                used.len(),
                1,
                "{rule:?}: type {} is shared by {} elements",
                data_type.name,
                used.len()
            );
            let signal = used[0]
                .source_signal
                .and_then(|id| project.comm.signal(id))
                .expect("a generated element has a source signal");
            assert_eq!(
                data_type.unit, signal.unit,
                "{rule:?}: type {} lost or invented a unit",
                data_type.name
            );
            assert_eq!(
                data_type.factor.unwrap_or(1.0),
                signal.factor,
                "{rule:?}: type {} does not carry its signal's factor",
                data_type.name
            );
            assert_eq!(
                data_type.offset.unwrap_or(0.0),
                signal.offset,
                "{rule:?}: type {} does not carry its signal's offset",
                data_type.name
            );
        }
        let type_for = |signal_name: &str| {
            model.types.iter().find(|data_type| {
                model.elements.iter().any(|element| {
                    element.data_type == Some(data_type.id)
                        && element
                            .source_signal
                            .and_then(|id| project.comm.signal(id))
                            .is_some_and(|signal| signal.name == signal_name)
                })
            })
        };
        assert_eq!(
            type_for("EngineSpeed").map(|data_type| data_type.name.as_str()),
            Some("EngineSpeed"),
            "{rule:?}: the type name must not carry the base type or a sequence number"
        );
        assert_eq!(
            type_for("GearPosition").map(|data_type| data_type.name.as_str()),
            Some("GearPosition"),
            "{rule:?}: the type name must match the signal's meaning"
        );
        assert!(
            report.lines.iter().any(|line| line.code == "RXA-2213"),
            "{rule:?}: one type per element has to be reported"
        );
    }
}

/// An enumerated signal must not hide behind "no scaling": the type carries
/// the table, the Data Types page says so, and the inspector lists the values.
#[test]
fn an_enumerated_type_carries_its_table_into_the_inspector() {
    let mut project = sample();
    let signal = project
        .comm
        .signals
        .iter_mut()
        .find(|signal| signal.name == "GearPosition")
        .expect("the plain signal");
    signal.values = vec![(0, "Park".into()), (1, "Reverse".into())];
    apply_generation(&mut project);

    let data_type = project
        .model
        .types
        .iter()
        .find(|data_type| data_type.values.iter().any(|(_, label)| label == "Park"))
        .expect("the GearPosition enumerated type");
    assert_eq!(data_type.category, TypeCategory::Application);
    assert_eq!(scaling_of(data_type), "text table, 2 values");

    let groups = properties(&project, Key::new(Kind::DataType, data_type.id));
    let values = groups
        .iter()
        .flat_map(|group| group.rows.iter())
        .find(|row| row.label == "Values")
        .expect("the inspector row");
    assert!(
        matches!(&values.value, Value::Text(text) if text == "0 = Park · 1 = Reverse"),
        "the values row must list the table"
    );
    assert_eq!(values.tooltip.as_deref(), Some("0 = Park · 1 = Reverse"));
}

/// The inspector's `Used by` is a list of the data elements, not a count: the
/// engineer can read which field will change when the type changes.
#[test]
fn the_type_inspector_lists_the_elements_that_use_it() {
    let mut project = sample();
    apply_generation(&mut project);
    let data_type = project
        .model
        .types
        .iter()
        .find(|data_type| {
            project
                .model
                .elements
                .iter()
                .any(|element| element.data_type == Some(data_type.id))
        })
        .expect("a type used by a data element");
    let expected: Vec<(String, Key)> = project
        .model
        .elements
        .iter()
        .filter(|element| element.data_type == Some(data_type.id))
        .map(|element| {
            (
                element.name.clone(),
                Key::new(Kind::DataElement, element.id),
            )
        })
        .collect();

    let groups = properties(&project, Key::new(Kind::DataType, data_type.id));
    let row = groups
        .iter()
        .flat_map(|group| group.rows.iter())
        .find(|row| row.label == "Used by")
        .expect("the Used by row");
    assert!(
        matches!(&row.value, Value::Refs(items) if items == &expected),
        "the Used by row must be a list of clickable element references, got {:?}",
        row.value
    );
    assert!(!expected.is_empty(), "the row must not be a bare count");
}

#[test]
fn confirming_a_data_type_clears_its_flag_and_says_so_next_time() {
    let mut project = sample_with_guess();
    apply_generation(&mut project);
    let flagged = reviewable_types(&project);
    assert!(
        !flagged.is_empty(),
        "the sample has bit-length guesses the operator can confirm"
    );
    let ids: Vec<u32> = flagged.iter().map(|(id, _, _)| *id).collect();
    assert!(
        project
            .generation
            .as_ref()
            .is_some_and(|report| report.lines.iter().any(|line| line.code == "RXA-2211")),
        "the first report must ask about them"
    );
    // The width facts are not questions, so confirming types may not silence them.
    let rows = |report: &GenerationReport, code: &str| {
        report.lines.iter().filter(|line| line.code == code).count()
    };
    let infos = rows(project.generation.as_ref().expect("a report"), "RXA-2203");

    let names = confirm_data_types(&mut project, &ids);
    assert_eq!(names.len(), ids.len(), "every flagged type is confirmed");
    let report = apply_generation(&mut project);
    assert!(
        report.lines.iter().all(|line| line.code != "RXA-2211"),
        "a confirmed type must not be flagged again"
    );
    assert_eq!(
        rows(&report, "RXA-2203"),
        infos,
        "the info rows are facts, so they stay whether or not a type was confirmed"
    );
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-2209" && line.reason.contains("You confirmed")),
        "the report says why the flag is gone instead of going quiet"
    );
    assert!(
        project
            .model
            .types
            .iter()
            .all(|data_type| !data_type.needs_review),
        "the model on screen matches the report"
    );

    let first = project.confirmed_types[0].clone();
    assert!(clear_type_confirmation(&mut project, &first));
    let report = apply_generation(&mut project);
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-2211"),
        "dropping the confirmation hands the decision back to the rules"
    );
}

/// Answering a warning has to take the warning away. A row that stays a
/// warning after the operator decided trains them to ignore the count.
#[test]
fn answering_a_warning_leaves_no_warning() {
    let mut project = sample_with_guess();
    apply_generation(&mut project);
    let asked = project
        .generation
        .as_ref()
        .expect("a report")
        .lines
        .iter()
        .filter(|line| line.code == "RXA-2211")
        .count();
    assert!(
        asked > 1,
        "the sample must offer more than one type to confirm, got {asked}"
    );

    let ids: Vec<u32> = reviewable_types(&project)
        .iter()
        .map(|(id, _, _)| *id)
        .collect();
    confirm_data_types(&mut project, &ids);
    apply_generation(&mut project);
    let report = project.generation.as_ref().expect("a fresh report");
    let settled: Vec<&ReportLine> = report
        .lines
        .iter()
        .filter(|line| line.code == "RXA-2209")
        .collect();
    assert_eq!(
        report
            .lines
            .iter()
            .filter(|line| line.code == "RXA-2211")
            .count(),
        0,
        "every type the operator answered still asks"
    );
    assert_eq!(
        settled.len(),
        asked,
        "each answered row must stay readable as a record"
    );
    assert!(
        settled.iter().all(|line| line.severity() == Severity::Info),
        "an answered question may not still count as a warning"
    );
    assert!(
        project
            .diagnostics
            .iter()
            .all(|entry| entry.code != "RXA-2209" && entry.code != "RXA-2211"),
        "the answered types must leave Problems, not only the report"
    );
    assert!(
        review_queue(&project)
            .iter()
            .all(|(key, _)| key.kind != Kind::DataType),
        "the review walk may not stop at a type that was already confirmed"
    );
}

/// A frame or SoAd bundle is what actually carries the signals, so one interface
/// per message is the choice a new project starts on: the same signal name in two
/// frames of one ECU is two data elements, not a collision.
#[test]
fn the_default_groups_one_interface_per_frame() {
    assert_eq!(
        Rules::default().grouping,
        Grouping::PerFrame,
        "a new project must start on the frame grouping"
    );
    let mut project = mock::sample(None);
    project.rules.grouping = Grouping::PerFrame;
    let (model, report) = plan_generation(&project);
    assert!(
        !report.lines.iter().any(|line| line.code == "RXA-2202"),
        "two door signals in two frames must not be called a collision: {:?}",
        codes(&report)
    );
    let mut from_frames: Vec<&str> = model
        .elements
        .iter()
        .filter_map(|element| element.source_signal)
        .filter_map(|id| project.comm.signal(id))
        .filter_map(|signal| project.comm.pdu_of(signal.id))
        .filter_map(|pdu| project.comm.carrying_frame(pdu))
        .filter_map(|id| project.comm.frame(id))
        .map(|frame| frame.name.as_str())
        .collect();
    from_frames.sort();
    from_frames.dedup();
    assert_eq!(
        model.interfaces.len(),
        from_frames.len() + 1,
        "one interface per frame plus the SoAd bundle that contributed a signal"
    );
    for interface in &model.interfaces {
        let signals: Vec<IsignalId> = model
            .elements
            .iter()
            .filter(|element| element.interface_id == interface.id)
            .filter_map(|element| element.source_signal)
            .collect();
        let frame_of = |id: IsignalId| {
            project
                .comm
                .pdu_of(id)
                .and_then(|pdu| project.comm.carrying_frame(pdu))
        };
        assert!(
            signals.len() < 2
                || signals
                    .iter()
                    .all(|second| frame_of(*second) == frame_of(signals[0])),
            "{} mixes signals from more than one frame",
            interface.name
        );
        let Some(first) = signals.first().and_then(|id| frame_of(*id)) else {
            assert!(
                project
                    .comm
                    .soad_bundles
                    .iter()
                    .any(|bundle| bundle.name == interface.name),
                "an interface without a frame must be named after its SoAd bundle"
            );
            continue;
        };
        assert_eq!(
            interface.name,
            project.comm.frame(first).expect("the frame").name,
            "the interface must be named after the frame it carries"
        );
    }
    // The lock state is unique in the sample and must stay reachable exactly once.
    project.rules.naming = Naming::KeepSignalName;
    let (model, _) = plan_generation(&project);
    assert_eq!(
        model
            .elements
            .iter()
            .filter(|element| element.name == "DoorLockState")
            .count(),
        1,
        "the unique DoorLockState signal gets one data element"
    );
}

/// The rules page example is the one place a rule choice is shown as a name, so
/// it has to be the name the generator writes - for every grouping and naming.
#[test]
fn the_rules_page_example_names_what_generation_actually_writes() {
    let mut project = mock::sample(None);
    for grouping in Grouping::all() {
        for naming in Naming::all() {
            project.rules.grouping = grouping;
            project.rules.naming = naming;
            let (model, _) = plan_generation(&project);
            let signal = project
                .comm
                .signals
                .first()
                .expect("the sample has signals");
            let element = model
                .elements
                .iter()
                .find(|element| element.source_signal == Some(signal.id))
                .unwrap_or_else(|| {
                    panic!("{grouping:?} {naming:?}: no element for the example signal")
                });
            let interface = model
                .interface(element.interface_id)
                .expect("its interface");
            let example = rule_preview_example(&project);
            assert!(
                example.contains(&format!(
                    "Data Element: {}  →  Interface: {}",
                    element.name, interface.name
                )),
                "{grouping:?} {naming:?}: the example says {example}, generation wrote \
                 {} in {}",
                element.name,
                interface.name
            );
        }
    }
}
