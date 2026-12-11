//! Validation, export pricing, and the invariants the model keeps.

use super::*;

/// The guard behind the buttons: a row from an older report may not run the
/// opposite of its label, so a fix only applies while its object waits for it.
#[test]
fn a_fix_only_applies_while_its_object_waits_for_it() {
    let mut project = sample_with_guess();
    apply_generation(&mut project);
    let flagged = project
        .model
        .types
        .iter()
        .find(|data_type| data_type.needs_review)
        .expect("the sample guesses a type")
        .id
        .get();
    assert!(project.fix_applies(Fix::ConfirmType(flagged)));
    assert!(
        !project.fix_applies(Fix::ConfirmType(9_999)),
        "a row from a model that no longer exists has nothing to confirm"
    );
    assert!(
        !project.fix_applies(Fix::ResetElement(9_999)),
        "a row from a model that no longer exists has nothing to reset"
    );

    confirm_data_types(&mut project, &[flagged]);
    apply_generation(&mut project);
    assert!(
        !project.fix_applies(Fix::ConfirmType(flagged)),
        "pressing Confirm twice must not undo the confirmation"
    );
}

/// A preview writes nothing, so none of its rows may offer to change
/// something: the operator would be accepting a model that does not exist.
#[test]
fn a_preview_report_offers_no_buttons() {
    let preview = preview_generation(&sample_with_guess());
    assert!(!preview.applied, "a preview writes nothing");
    assert!(
        preview.lines.iter().any(|line| line.code == "RXA-2211"),
        "the sample must have rows that a real generation would offer a button for"
    );
    let offered: Vec<&str> = preview
        .lines
        .iter()
        .filter_map(|line| line.fix.map(|fix| fix.label()))
        .collect();
    assert!(offered.is_empty(), "the preview offers {offered:?} buttons");
}

/// The button on a report row is only worth pressing while its object still
/// waits for that fix. A row may state a fact and still offer one (a kept hand
/// edit can be written back), but then the button and the sentence beside it
/// have to name the same command.
#[test]
fn a_report_row_offers_only_a_fix_that_still_applies() {
    let mut project = sample_with_guess();
    apply_generation(&mut project);
    let edited = project
        .model
        .elements
        .iter()
        .position(|element| element.source_signal.is_some())
        .expect("the sample generates elements");
    project.model.elements[edited].name = "HandChosen".into();
    project.model.elements[edited].status = GenStatus::Modified;
    apply_generation(&mut project);

    let mut offered_words: Vec<&str> = vec![];
    for round in 0..6 {
        let report = project.generation.clone().expect("a report");
        let fixes: Vec<Fix> = report.lines.iter().filter_map(|line| line.fix).collect();
        for fix in &fixes {
            assert!(
                project.fix_applies(*fix),
                "round {round}: a row offers {} for an object that does not wait for it",
                fix.label()
            );
        }
        for line in report.lines.iter().filter(|line| line.fix.is_some()) {
            let action = line.action.clone().unwrap_or_default();
            assert!(
                action.contains(line.fix.expect("checked").label()),
                "round {round}: {} offers a {} button its action does not name: {action}",
                line.code,
                line.fix.expect("checked").label()
            );
        }
        let Some(fix) = fixes
            .into_iter()
            .find(|fix| !offered_words.contains(&fix.label()))
        else {
            break;
        };
        offered_words.push(fix.label());
        press_fix(&mut project, fix);
    }
    for word in ["Confirm", "Reset"] {
        assert!(
            offered_words.contains(&word),
            "the sample never offered a {word} button, so the other one proves nothing"
        );
    }
}

#[test]
fn the_rule_choices_are_priced_with_the_real_numbers() {
    let project = sample();
    let options = rule_options(&project);
    assert_eq!(
        options.len(),
        3,
        "grouping, naming and type mapping are the choice rules"
    );
    assert_eq!(options[0].1.len(), Grouping::all().len());
    assert_eq!(options[1].1.len(), Naming::all().len());
    assert_eq!(options[2].1.len(), TypeMapping::all().len());

    fn current(rows: &[RuleOption]) -> &RuleOption {
        rows.iter().find(|row| row.current).expect("one current")
    }
    let real = build_generation(&project).0.expect("the sample generates");
    assert_eq!(
        current(&options[0].1).result,
        format!(
            "{} interfaces · {} data elements",
            real.interfaces.len(),
            real.elements.len()
        ),
        "the current grouping choice must state exactly what generation gives"
    );
    assert!(
        options
            .iter()
            .all(|(_, rows)| rows.iter().all(|row| !row.result.is_empty())),
        "every choice must say something"
    );
    let single = options[0]
        .1
        .iter()
        .find(|row| row.name == describe_grouping(Grouping::SingleInterface))
        .expect("single interface is offered");
    assert_eq!(
        single.result,
        format!("1 interfaces · {} data elements", real.elements.len()),
        "one common interface must collect every element"
    );
    assert_ne!(
        single.result,
        current(&options[0].1).result,
        "the choices must actually differ on this matrix"
    );
}

#[test]
fn an_invalid_rule_prices_every_choice_as_blocked() {
    let mut broken = sample();
    broken.rules.interface_prefix = "9not-an-identifier".into();
    for (_, rows) in rule_options(&broken) {
        assert!(
            rows.iter()
                .all(|row| row.result.contains("invalid rule input")),
            "a blocked rule set must not show counts it cannot produce: {:?}",
            rows.iter()
                .map(|row| row.result.clone())
                .collect::<Vec<_>>()
        );
    }
}

/// A flagged data type is one problem, not one from the report and one from
/// validation.
#[test]
fn a_flagged_type_appears_in_the_problems_once() {
    let mut project = sample_with_guess();
    apply_generation(&mut project);
    validate(&mut project);
    let mut counts: HashMap<u32, usize> = HashMap::new();
    for diagnostic in project
        .diagnostics
        .iter()
        .filter(|d| matches!(d.code.as_str(), "RXA-2104" | "RXA-2211"))
    {
        if let Some(key) = diagnostic.object.filter(|key| key.kind == Kind::DataType) {
            *counts.entry(key.id).or_default() += 1;
        }
    }
    assert!(
        !counts.is_empty(),
        "the sample leaves data types unconfirmed"
    );
    assert!(
        counts.values().all(|n| *n == 1),
        "each flagged type must be named once, got {:?}",
        counts
    );
}

/// Validation and generation use the same range facts as the editor, so a
/// signal that cannot honor its stated range is named once, not once per phase.
#[test]
fn a_range_problem_is_named_once_across_validation_and_generation() {
    let mut project = sample();
    let id = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineTemperature")
        .expect("the sample has a scaled temperature signal")
        .id;
    let key = Key::new(Kind::Signal, id);
    let signal = project.comm.signal_mut(id).expect("the signal");
    signal.min = Some(0.0);
    signal.max = Some(300.0);

    validate(&mut project);
    let warnings: Vec<&Diagnostic> = project
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "RXA-1149" && diagnostic.object == Some(key))
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:#?}");
    assert_eq!(warnings[0].phase, Phase::Validation);

    apply_generation(&mut project);
    let report = project.generation.as_ref().expect("a report");
    assert!(
        report.lines.iter().any(|line| {
            line.kind == ReportKind::NeedsReview
                && line.code == "RXA-1149"
                && line.object == Some(key)
        }),
        "the generation log must still ask for a review: {:?}",
        report.lines
    );
    let warnings = project
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "RXA-1149" && diagnostic.object == Some(key))
        .count();
    assert_eq!(warnings, 1, "the Problems list must not repeat the row");
}

/// Generation is a pre-check as well: a range no earlier phase reported still
/// becomes a Needs Review row instead of an error.
#[test]
fn generation_flags_a_range_that_no_earlier_phase_reported() {
    let mut project = sample();
    let id = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineTemperature")
        .expect("the sample has a scaled temperature signal")
        .id;
    let key = Key::new(Kind::Signal, id);
    let signal = project.comm.signal_mut(id).expect("the signal");
    signal.min = Some(0.0);
    signal.max = Some(300.0);

    apply_generation(&mut project);
    let report = project.generation.as_ref().expect("a report");
    assert!(
        report.lines.iter().any(|line| {
            line.kind == ReportKind::NeedsReview
                && line.code == "RXA-1149"
                && line.object == Some(key)
        }),
        "{:?}",
        report.lines
    );
    let warnings: Vec<&Diagnostic> = project
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "RXA-1149" && diagnostic.object == Some(key))
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:#?}");
    assert_eq!(warnings[0].phase, Phase::Generation);
}

/// The decision walk has to lead with what is actually broken, visit each
/// object once, and be empty before anything was generated.
#[test]
fn the_review_queue_leads_with_the_serious_stops() {
    let fresh = sample();
    assert!(
        review_queue(&fresh).is_empty(),
        "nothing has been generated, so nothing waits"
    );

    let mut project = sample();
    for signal in &mut project.comm.signals {
        if signal.name == "CentralLockState" {
            signal.name = "DoorLockStatus".into();
        }
        if signal.name == "DoorLockState" {
            signal.name = "DoorLockStatus".into();
            signal.length = 1;
        }
    }
    apply_generation(&mut project);
    let queue = review_queue(&project);
    assert!(!queue.is_empty(), "the fixture leaves decisions open");

    let keys: std::collections::HashSet<Key> = queue.iter().map(|(key, _)| *key).collect();
    assert_eq!(
        keys.len(),
        queue.len(),
        "an object is one stop, not several"
    );

    let conflict = project
        .generation
        .as_ref()
        .expect("a report")
        .lines
        .iter()
        .find(|line| line.code == "RXA-2202" && line.object.is_some())
        .and_then(|line| line.object)
        .expect("the sample produces a name conflict");
    assert_eq!(
        queue.first().map(|(key, _)| *key),
        Some(conflict),
        "the error must be the first stop of the walk"
    );
    assert!(
        queue.iter().all(|(_, action)| !action.is_empty()),
        "every stop has to say what to do there"
    );
}

#[test]
fn a_rule_change_reports_every_field_it_rewrote() {
    let mut project = sample();
    apply_generation(&mut project);
    let before = project
        .model
        .elements
        .iter()
        .map(|element| element.name.clone())
        .collect::<Vec<_>>();

    project.rules.grouping = Grouping::SingleInterface;
    project.rules.naming = Naming::PrefixEcu;
    let report = apply_generation(&mut project);
    let changed: Vec<&ReportLine> = report
        .lines
        .iter()
        .filter(|line| line.kind == ReportKind::Changed)
        .collect();
    assert!(
        !changed.is_empty(),
        "regrouping and renaming the whole model must be reported, not just applied"
    );
    assert!(
        changed.len() == project.model.elements.len(),
        "every element the rules rewrote gets a line: {} of {}",
        changed.len(),
        project.model.elements.len()
    );
    let line = changed
        .iter()
        .find(|line| line.reason.contains("interface ") && line.reason.contains("name "))
        .expect("one line must carry both the rename and the move");
    assert_eq!(line.code, "RXA-2210");
    assert_eq!(line.object.map(|key| key.kind), Some(Kind::DataElement));
    assert!(
        line.reason.contains(" → "),
        "the reason must show the old and the new value: {}",
        line.reason
    );
    assert!(
        line.action.is_some(),
        "a change must say what to do about it"
    );
    assert!(
        !before.contains(&line.subject.replace("Data element ", "")),
        "the new name must really differ from the one reported before"
    );
}

#[test]
fn the_same_rules_again_report_no_changes() {
    let mut project = sample();
    apply_generation(&mut project);
    let again = apply_generation(&mut project);
    assert_eq!(
        again.count(ReportKind::Changed),
        0,
        "a regenerate with unchanged rules must not claim it rewrote anything: {:?}",
        again
            .lines
            .iter()
            .filter(|line| line.kind == ReportKind::Changed)
            .map(|line| line.reason.clone())
            .collect::<Vec<_>>()
    );
}

/// AUTOSAR CONSTR_2508 compares SHORT-NAMEs case-insensitively, so `bar` and
/// `Bar` cannot share one /Units package even though the matrix can hold both.
#[test]
fn units_whose_short_names_differ_only_by_case_are_reported() {
    let mut project = sample();
    project.comm.units.clear();
    for (id, short) in [(100, "bar"), (101, "Bar")] {
        project.comm.units.push(Unit {
            id: UnitId(id),
            short_name: short.into(),
            long_name: short.into(),
            display_name: short.into(),
            factor_si_to_unit: 1.0,
            offset_si_to_unit: 0.0,
        });
    }
    validate(&mut project);
    let rows: Vec<&Diagnostic> = project
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "RXA-2110")
        .collect();
    assert_eq!(rows.len(), 1, "{rows:#?}");
    assert_eq!(rows[0].severity, Severity::Warning);
    assert!(
        rows[0].message.contains("bar") && rows[0].message.contains("Bar"),
        "the row must name both units: {}",
        rows[0].message
    );
    assert!(
        rows[0]
            .suggested_action
            .as_deref()
            .unwrap_or_default()
            .contains("Rename"),
        "the row must say what to do: {:?}",
        rows[0].suggested_action
    );
}

/// Merging two units must move every reference and remove the source, so the
/// case-insensitive conflict disappears instead of merely being hidden.
#[test]
fn merging_units_moves_every_reference_and_removes_the_source() {
    let mut project = sample();
    apply_generation(&mut project);
    project.comm.units.clear();
    for (id, short) in [(100, "bar"), (101, "Bar")] {
        project.comm.units.push(Unit {
            id: UnitId(id),
            short_name: short.into(),
            long_name: short.into(),
            display_name: short.into(),
            factor_si_to_unit: 1.0,
            offset_si_to_unit: 0.0,
        });
    }
    project.comm.compu_methods.push(CompuMethod {
        id: CompuMethodId(100),
        name: "UnitMergeSource".into(),
        category: CompuMethodCategory::Linear,
        unit: Some(UnitId(100)),
        factor: 1.0,
        offset: 0.0,
        values: vec![],
    });
    let signal_id = project.comm.signals[0].id;
    {
        let signal = project.comm.signal_mut(signal_id).expect("a signal");
        signal.compu_method = Some(CompuMethodId(100));
        signal.unit = Some("bar".into());
    }
    let type_id = project.model.types[0].id;
    {
        let data_type = project
            .model
            .types
            .iter_mut()
            .find(|data_type| data_type.id == type_id)
            .expect("a generated type");
        data_type.compu_method = Some(CompuMethodId(100));
        data_type.unit = Some("bar".into());
    }

    merge_units(&mut project, UnitId(100), UnitId(101)).expect("merge the units");

    assert!(
        project.comm.units.iter().all(|unit| unit.id != UnitId(100)),
        "the source unit must be gone"
    );
    assert_eq!(
        project
            .comm
            .units
            .iter()
            .find(|unit| unit.id == UnitId(101))
            .expect("the target unit")
            .short_name,
        "Bar"
    );
    assert_eq!(
        project
            .comm
            .compu_methods
            .iter()
            .find(|method| method.id == CompuMethodId(100))
            .expect("the method")
            .unit,
        Some(UnitId(101)),
        "the method must point at the target unit"
    );
    assert_eq!(
        project
            .comm
            .signal(signal_id)
            .expect("the signal")
            .unit
            .as_deref(),
        Some("Bar")
    );
    assert_eq!(
        project
            .model
            .types
            .iter()
            .find(|data_type| data_type.id == type_id)
            .expect("the type")
            .unit
            .as_deref(),
        Some("Bar")
    );
}

#[test]
fn merging_units_with_different_scaling_is_refused() {
    let mut project = sample();
    project.comm.units.clear();
    for (id, short, factor) in [(100, "bar", 1.0), (101, "Bar", 2.0)] {
        project.comm.units.push(Unit {
            id: UnitId(id),
            short_name: short.into(),
            long_name: short.into(),
            display_name: short.into(),
            factor_si_to_unit: factor,
            offset_si_to_unit: 0.0,
        });
    }
    let error = merge_units(&mut project, UnitId(100), UnitId(101))
        .expect_err("different scaling must not be merged silently");
    assert!(error.contains("different SI factors"), "{error}");
    assert_eq!(project.comm.units.len(), 2, "nothing may be removed");
}
