//! Rule inputs, their consequences, and the model they produce.

use super::*;

/// Every problem the tool raises has to say what to do next: the Problems list
/// carries a Suggested action column, and an empty one leaves the operator with
/// a finding and no way forward.
#[test]
fn every_problem_offers_a_suggested_action() {
    let mut project = sample();
    project.rules.interface_prefix = "2Bad".into();
    let blocked = apply_generation(&mut project);
    project.rules.interface_prefix = "If_".into();
    let report = apply_generation(&mut project);
    // Empty one interface so the validation code for it is in play too.
    project
        .model
        .interfaces
        .last_mut()
        .expect("an interface")
        .elements
        .clear();
    validate(&mut project);
    // Narrow the export so the excluded-object lines appear as well.
    project.export_ecus = vec![project.comm.ecus[0].id];
    let plan = plan_export(&project);
    let (_text, export) = crate::export::arxml(&project, &plan);
    assert!(
        !plan.excluded.is_empty(),
        "the scenario must leave objects out of the export"
    );

    let mut missing: Vec<String> = project
        .diagnostics
        .iter()
        .filter(|entry| entry.severity != Severity::Info)
        .filter(|entry| {
            entry
                .suggested_action
                .as_deref()
                .unwrap_or_default()
                .is_empty()
        })
        .map(|entry| entry.code.clone())
        .collect();
    for line in blocked
        .lines
        .iter()
        .chain(report.lines.iter())
        .chain(export.lines.iter())
    {
        if line.issue() == Issue::Ok {
            continue;
        }
        if line.action.as_deref().unwrap_or_default().is_empty() {
            missing.push(line.code.clone());
        }
    }
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "problems with no suggested action: {missing:?}"
    );
}

/// The headline is the one line the operator reads to know what happened, and
/// it quotes counts stored beside the lines. They have to agree with the model
/// the same call just wrote.
#[test]
fn the_headline_counts_match_the_model_it_describes() {
    for value in Grouping::all() {
        let mut project = sample();
        project.rules.grouping = value;
        let report = apply_generation(&mut project);
        let headline = report.headline();
        assert_eq!(
            report.created,
            project.model.elements.len(),
            "a fresh generation creates every element: {headline}"
        );
        assert_eq!(
            report.interfaces,
            project.model.interfaces.len(),
            "the headline's interface count must match the model: {headline}"
        );
        assert_eq!(
            report.types,
            project.model.types.len(),
            "the headline's type count must match the model: {headline}"
        );
        assert!(
            headline.contains(&format!("{} data elements", report.created))
                && headline.contains(&format!("in {} interfaces", report.interfaces))
                && headline.contains(&format!("{} data types", report.types)),
            "the headline must state those counts: {headline}"
        );
    }
}

/// One problem, one row. Two rows for the same object read as two separate
/// troubles and inflate the count in the status bar — including the pair that
/// differs only by code, which is how validation used to repeat the generator.
#[test]
fn no_problem_is_listed_twice() {
    const OVERLAPS: &[(&str, &str)] = &[("RXA-2104", "RXA-2211"), ("RXA-2100", "RXA-2201")];
    let mut project = sample();
    apply_generation(&mut project);
    validate(&mut project);
    let problems: Vec<(String, Option<Key>)> = project
        .diagnostics
        .iter()
        .filter(|entry| entry.severity != Severity::Info)
        .map(|entry| (entry.code.clone(), entry.object))
        .collect();

    let mut seen: Vec<(String, Option<Key>)> = vec![];
    let mut doubled: Vec<String> = vec![];
    for entry in &problems {
        if seen.contains(entry) {
            doubled.push(format!("{} on {:?}", entry.0, entry.1));
        }
        seen.push(entry.clone());
    }
    assert!(
        doubled.is_empty(),
        "the same problem listed more than once: {doubled:?}"
    );

    let mut both: Vec<String> = vec![];
    for (first, second) in OVERLAPS {
        for object in problems.iter().filter_map(|(_, object)| *object) {
            let has = |code: &str| {
                problems
                    .iter()
                    .any(|(at, at_object)| at == code && *at_object == Some(object))
            };
            if has(first) && has(second) {
                both.push(format!("{first} + {second} on {object:?}"));
            }
        }
    }
    assert!(
        both.is_empty(),
        "one object reported under two codes for the same thing: {both:?}"
    );
}

/// The `On this matrix` numbers are the promise behind every rule choice, so
/// each row has to equal what really happens when that choice is applied.
#[test]
fn the_rules_page_numbers_match_a_real_generation() {
    let base = sample();
    let options = rule_options(&base);
    let row = |title: &str| -> Vec<&RuleOption> {
        options
            .iter()
            .find(|(name, _)| *name == title)
            .expect("a rule section")
            .1
            .iter()
            .collect()
    };

    for value in Grouping::all() {
        let option = row("Interface grouping")
            .into_iter()
            .find(|option| option.name == describe_grouping(value))
            .expect("the grouping option");
        let mut applied = sample();
        applied.rules.grouping = value;
        let (model, _) = plan_generation(&applied);
        assert_eq!(
            option.result,
            format!(
                "{} interfaces · {} data elements",
                model.interfaces.len(),
                model.elements.len()
            ),
            "the grouping row must state what applying it gives",
        );
    }

    for value in TypeMapping::all() {
        let option = row("Data type mapping")
            .into_iter()
            .find(|option| option.name == describe_type_mapping(value))
            .expect("the type option");
        let mut applied = sample();
        applied.rules.type_mapping = value;
        let (model, _) = plan_generation(&applied);
        assert_eq!(
            option.result,
            format!(
                "{} data types · {} flagged for review",
                model.types.len(),
                model
                    .types
                    .iter()
                    .filter(|data_type| data_type.needs_review)
                    .count()
            ),
            "the type row must count the same types generation makes",
        );
    }

    for value in Naming::all() {
        let option = row("Data element naming")
            .into_iter()
            .find(|option| option.name == describe_naming(value))
            .expect("the naming option");
        let mut applied = sample();
        applied.rules.naming = value;
        let (model, _) = plan_generation(&applied);
        let example = option.result.split(" · ").next().expect("an example");
        let (signal_name, element_name) = example.split_once(" → ").expect("signal → element");
        let element = model
            .elements
            .iter()
            .find(|element| element.name == element_name)
            .unwrap_or_else(|| {
                panic!(
                    "{} names no element {element_name}; it claimed {example}",
                    option.name
                )
            });
        let source = applied
            .comm
            .signal(element.source_signal.expect("a sourced element"))
            .expect("the source signal");
        assert_eq!(
            source.name, signal_name,
            "the example must pair that signal with that element"
        );
    }
}

/// A grouping the matrix cannot satisfy is a rule-choice problem, so the report
/// states the cause once instead of leaving the operator to read thirty
/// identical lines and infer it.
#[test]
fn a_grouping_the_matrix_cannot_satisfy_says_so_once() {
    let mut project = sample();
    project.comm.groups.clear();
    project.rules.grouping = Grouping::PerSignalGroup;
    let report = apply_generation(&mut project);
    let causes: Vec<&ReportLine> = report
        .lines
        .iter()
        .filter(|line| line.code == "RXA-2212")
        .collect();
    assert_eq!(causes.len(), 1, "the cause must stand once: {causes:?}");
    assert_eq!(
        causes[0].object, None,
        "it is about the rules, not an object"
    );
    assert!(
        causes[0].reason.contains("no signal groups"),
        "{}",
        causes[0].reason
    );
    assert!(
        causes[0]
            .action
            .as_deref()
            .unwrap_or_default()
            .contains("another grouping"),
        "{:?}",
        causes[0].action
    );
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-2204" && line.object.is_some()),
        "the per-signal lines must still account for every signal"
    );

    let mut declared = sample();
    declared.rules.grouping = Grouping::PerSignalGroup;
    assert!(
        apply_generation(&mut declared)
            .lines
            .iter()
            .all(|line| line.code != "RXA-2212"),
        "a matrix that does declare groups must not be told it declares none"
    );

    // The same cause has to reach the rules page, where the choice is made.
    let marked = rule_options(&project)
        .into_iter()
        .flat_map(|(_, options)| options)
        .find(|option| option.name.contains("signal group"))
        .expect("the signal-group option");
    assert!(
        marked.result.contains("cannot satisfy"),
        "the option row must say the matrix cannot supply it: {}",
        marked.result
    );
    let satisfied = rule_options(&declared)
        .into_iter()
        .flat_map(|(_, options)| options)
        .find(|option| option.name.contains("signal group"))
        .expect("the signal-group option");
    assert!(
        !satisfied.result.contains("cannot satisfy"),
        "a matrix with groups must not mark the option unusable: {}",
        satisfied.result
    );
}

/// Every signal in the matrix must end up either as a data element or as a
/// report line saying why it did not. A signal that simply vanishes is the one
/// thing the operator cannot be left with.
#[test]
fn every_signal_is_either_generated_or_explained() {
    let unexplained = |project: &Project, report: &GenerationReport| -> Vec<String> {
        project
            .comm
            .signals
            .iter()
            .filter(|signal| {
                !project
                    .model
                    .elements
                    .iter()
                    .any(|element| element.source_signal == Some(signal.id))
            })
            .filter(|signal| {
                !report.lines.iter().any(|line| {
                    line.subject.contains(&signal.name)
                        || line.reason.contains(&signal.name)
                        || line.object == Some(Key::new(Kind::Signal, signal.id))
                })
            })
            .map(|signal| signal.name.clone())
            .collect()
    };

    let mut project = sample();
    let report = apply_generation(&mut project);
    assert!(
        unexplained(&project, &report).is_empty(),
        "signals with no data element and no report line: {:?}",
        unexplained(&project, &report)
    );

    // The check above is only worth having if it bites, so take a whole PDU out
    // of the generation: every signal it carried must now be explained instead
    // of quietly disappearing from the model.
    let (pdu_id, pdu_name, dropped) = {
        let pdu = project
            .comm
            .pdus
            .iter()
            .find(|pdu| !project.comm.pdu_signal_ids(pdu.id).is_empty())
            .expect("a PDU with signals");
        let dropped: Vec<String> = project
            .comm
            .pdu_signal_ids(pdu.id)
            .into_iter()
            .filter_map(|id| project.comm.signal(id))
            .map(|signal| signal.name.clone())
            .collect();
        (pdu.id, pdu.name.clone(), dropped)
    };
    let before = project.model.elements.len();
    project.rules.excluded_pdus = vec![pdu_id];
    let report = apply_generation(&mut project);
    assert!(
        dropped.len() > 1,
        "the scenario must actually drop several signals"
    );
    assert_eq!(
        before - project.model.elements.len(),
        dropped.len(),
        "excluding {pdu_name} must remove exactly its {} data elements",
        dropped.len()
    );
    let silent: Vec<String> = dropped
        .iter()
        .filter(|name| {
            !report
                .lines
                .iter()
                .any(|line| line.code == "RXA-2201" && line.subject.contains(name.as_str()))
        })
        .cloned()
        .collect();
    assert!(
        silent.is_empty(),
        "excluding {pdu_name} left these signals with no skip line saying why: {silent:?}"
    );
}

/// The report tells the operator to reset a hand edit, so the command has to
/// write back exactly what the rules would have produced.
#[test]
fn resetting_a_hand_edit_writes_back_what_the_rules_produce() {
    let mut project = sample();
    apply_generation(&mut project);
    let edited = project.model.elements[0].id;
    let rule_name = project.model.elements[0].name.clone();
    let rule_type = project.model.elements[0].data_type;
    let other = project
        .model
        .types
        .iter()
        .find(|data_type| Some(data_type.id) != rule_type)
        .expect("a type this element does not use yet")
        .id;
    let element = project.model.element_mut(edited).expect("element exists");
    element.name = "OperatorChosenName".into();
    element.data_type = Some(other);
    element.status = GenStatus::Modified;
    element.note = Some("Kept: hand edit, the rules would have written X.".into());

    assert_eq!(
        reset_to_rules(&mut project, edited.get()).as_deref(),
        Some("name and data type"),
        "the reset must say what it moved back"
    );
    let element = project.model.element(edited).expect("element exists");
    assert_eq!(element.name, rule_name, "the rule's name must come back");
    assert_eq!(
        element.data_type, rule_type,
        "the rule's type must come back"
    );
    assert_eq!(element.status, GenStatus::Generated);
    assert_eq!(element.note, None, "the stale hand-edit note must go");

    let report = apply_generation(&mut project);
    assert!(
        !report
            .lines
            .iter()
            .any(|line| line.code == "RXA-2205"
                && line.subject == format!("Data element {rule_name}")),
        "a reset element must not come back asking for the same decision"
    );
}

#[test]
fn an_invalid_prefix_blocks_generation_and_says_why() {
    let mut project = sample();
    project.rules.interface_prefix = "2Bad".into();

    let report = apply_generation(&mut project);
    assert!(report.blocked());
    assert!(
        project.model.elements.is_empty(),
        "nothing may be written while the rules are invalid"
    );
    assert!(report.headline().contains("Generation stopped"));
    let diagnostic = project
        .diagnostics
        .iter()
        .find(|d| d.code == "RXA-2206")
        .expect("the rule error is a diagnostic too");
    assert_eq!(diagnostic.severity, Severity::Error);
    assert!(diagnostic.suggested_action.is_some());
}

#[test]
fn a_preview_never_writes_the_model() {
    let mut project = sample();
    apply_generation(&mut project);
    let before = project.model.clone();
    let report = preview_generation(&project);
    assert!(!report.applied);
    assert_eq!(project.model.elements.len(), before.elements.len());
    assert!(
        !project
            .diagnostics
            .iter()
            .any(|d| { d.phase == Phase::Generation && d.message.contains("Preview") }),
        "a preview must not add problems"
    );
}

#[test]
fn the_same_input_and_rules_produce_the_same_model() {
    let project = sample();
    let names = |model: &IfModel| {
        model
            .elements
            .iter()
            .map(|element| element.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&plan_generation(&project).0),
        names(&plan_generation(&project).0)
    );
}

#[test]
fn every_reported_object_still_resolves() {
    let mut project = sample();
    apply_generation(&mut project);
    let report = project.generation.clone().expect("applied report");
    assert!(report.applied);
    for line in &report.lines {
        if let Some(key) = line.object {
            assert!(
                project.describe(key).is_some(),
                "{} points at a missing object",
                line.subject
            );
        }
    }
    assert!(
        project
            .model
            .elements
            .iter()
            .all(|element| element.source_signal.is_some())
    );
}

#[test]
fn the_inspector_can_explain_any_object_on_the_report() {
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
    let conflict = project
        .model
        .elements
        .iter()
        .find(|element| element.status == GenStatus::Conflict)
        .expect("the sample produces a conflict");
    let notes = notes_for(&project, Key::new(Kind::DataElement, conflict.id));
    assert!(
        notes.iter().any(|d| d.code == "RXA-2202"),
        "the conflict reason must reach the object that owns it"
    );
    let groups = properties(&project, Key::new(Kind::DataElement, conflict.id));
    assert!(
        groups.iter().any(|g| g.title == "Why This Needs Attention"),
        "the inspector must show why"
    );
}
