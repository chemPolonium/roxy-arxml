//! What a generation decides, and what it says about the matrix.

use super::*;

/// A signal typed with an array or record must not become a primitive scalar:
/// the generator skips it and says why, while the rest of the matrix still
/// produces elements.
#[test]
fn a_structured_signal_is_skipped_instead_of_becoming_a_scalar() {
    let mut project = sample();
    let id = {
        let signal = project
            .comm
            .signals
            .iter_mut()
            .find(|signal| signal.name == "EngineSpeed")
            .expect("the sample has EngineSpeed");
        signal.structured_type = Some("/Types/EngineSpeedArray".into());
        signal.id
    };
    let (model, report) = plan_generation(&project);
    let line = report
        .lines
        .iter()
        .find(|line| line.code == "RXA-2217")
        .expect("the structured signal is reported");
    assert_eq!(line.kind, ReportKind::Skipped);
    assert_eq!(line.object, Some(Key::new(Kind::Signal, id)));
    assert!(line.reason.contains("EngineSpeedArray"), "{}", line.reason);
    assert!(
        model
            .elements
            .iter()
            .all(|element| element.source_signal != Some(id)),
        "a structured signal must not get a data element"
    );
    assert!(
        model
            .elements
            .iter()
            .any(|element| element.source_signal.is_some()),
        "the other signals still generate"
    );
}

fn add_door_twins(project: &mut Project) -> [IsignalId; 2] {
    let template = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "DriverDoorOpen")
        .expect("the door template")
        .clone();
    let mut ids = [IsignalId::NONE; 2];
    for (at, length) in [1, 2].into_iter().enumerate() {
        let id = IsignalId(project.comm.signals.len() as u32);
        let mut twin = template.clone();
        twin.id = id;
        twin.name = "DoorLockStatus".into();
        twin.length = length;
        twin.base_type = project.comm.ensure_platform_base("uint8");
        twin.duplicate_of = None;
        project.comm.signals.push(twin);
        project.comm.isignal_pdu_mappings.push(IsignalPduMapping {
            id: IsignalPduMappingId(project.comm.isignal_pdu_mappings.len() as u32),
            isignal: id,
            pdu: PduId(3),
            start_bit: 0,
            byte_order: ByteOrder::LeastSignificantFirst,
            update_bit: None,
        });
        ids[at] = id;
    }
    ids
}

/// Interface names, type fields and an element's owner are interface-model
/// decisions; regeneration must keep them and say so.
#[test]
fn hand_edited_interfaces_types_and_element_owners_survive_regeneration() {
    let mut project = sample();
    apply_generation(&mut project);
    let from = project
        .model
        .interfaces
        .iter()
        .max_by_key(|interface| interface.elements.len())
        .map(|interface| interface.id)
        .expect("an interface with elements");
    let to = project
        .model
        .interfaces
        .iter()
        .find(|interface| interface.id != from && !interface.elements.is_empty())
        .map(|interface| interface.id)
        .expect("a second interface with elements");
    let to_name = project.model.interface(to).unwrap().name.clone();
    let element_id = project.model.interface(from).unwrap().elements[0];
    let source = project.model.element(element_id).unwrap().source_signal;
    let type_id = project
        .model
        .element(element_id)
        .unwrap()
        .data_type
        .unwrap();

    edit_interface(&mut project, from.get(), "HandPickedInterface").unwrap();
    edit_data_type(
        &mut project,
        type_id.get(),
        "HandPickedType",
        "uint64",
        Some("rpm"),
        2.0,
        1.0,
    )
    .unwrap();
    edit_element(
        &mut project,
        element_id.get(),
        None,
        None,
        Some(to.get()),
        Some("Moved by hand"),
    )
    .unwrap();

    let report = apply_generation(&mut project);
    let interface = project
        .model
        .interfaces
        .iter()
        .find(|interface| interface.name == "HandPickedInterface")
        .expect("the edited interface");
    let target = project
        .model
        .interfaces
        .iter()
        .find(|interface| interface.name == to_name)
        .expect("the target interface");
    let moved = project
        .model
        .elements
        .iter()
        .find(|element| element.source_signal == source)
        .expect("the moved element");
    assert_eq!(moved.interface_id, target.id);
    assert_eq!(moved.note.as_deref(), Some("Moved by hand"));
    let data_type = moved
        .data_type
        .and_then(|id| project.model.data_type(id))
        .expect("the edited type");
    assert_eq!(data_type.name, "HandPickedType");
    assert_eq!(data_type.impl_type, "uint64");
    assert_eq!(data_type.unit.as_deref(), Some("rpm"));
    assert_eq!(data_type.factor, Some(2.0));
    assert_eq!(data_type.offset, Some(1.0));
    assert!(data_type.edited);
    assert!(interface.edited);
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-2205"
            && line.object == Some(Key::new(Kind::Interface, interface.id))),
        "the kept interface has to be reported: {:?}",
        codes(&report)
    );
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-2205"
            && line.object == Some(Key::new(Kind::DataType, data_type.id))),
        "the kept data type has to be reported: {:?}",
        codes(&report)
    );
}

#[test]
fn hand_edited_descriptions_survive_regeneration() {
    let mut project = sample();
    apply_generation(&mut project);
    let interface = project.model.interfaces[0].id;
    let element = project.model.interface(interface).unwrap().elements[0];
    let source = project.model.element(element).unwrap().source_signal;
    let type_id = project.model.element(element).unwrap().data_type.unwrap();
    let interface_name = project.model.interface(interface).unwrap().name.clone();
    let type_name = project.model.data_type(type_id).unwrap().name.clone();
    project
        .model
        .interfaces
        .iter_mut()
        .find(|item| item.id == interface)
        .unwrap()
        .comment = Some("Interface description".into());
    project
        .model
        .interfaces
        .iter_mut()
        .find(|item| item.id == interface)
        .unwrap()
        .edited = true;
    project.model.element_mut(element).unwrap().comment = Some("Element description".into());
    project.model.element_mut(element).unwrap().status = GenStatus::Modified;
    project
        .model
        .types
        .iter_mut()
        .find(|item| item.id == type_id)
        .unwrap()
        .comment = Some("Type description".into());
    project
        .model
        .types
        .iter_mut()
        .find(|item| item.id == type_id)
        .unwrap()
        .edited = true;

    apply_generation(&mut project);
    let interface = project
        .model
        .interfaces
        .iter()
        .find(|item| item.name == interface_name)
        .expect("the kept interface");
    assert_eq!(interface.comment.as_deref(), Some("Interface description"));
    let element = project
        .model
        .elements
        .iter()
        .find(|item| item.source_signal == source)
        .expect("the kept element");
    assert_eq!(element.comment.as_deref(), Some("Element description"));
    let data_type = project
        .model
        .types
        .iter()
        .find(|item| item.name == type_name)
        .expect("the kept type");
    assert_eq!(data_type.comment.as_deref(), Some("Type description"));
}

#[test]
fn generated_type_edits_are_validated() {
    let mut project = sample();
    apply_generation(&mut project);
    let element = project
        .model
        .elements
        .iter()
        .find(|element| {
            element
                .source_signal
                .and_then(|id| project.comm.signal(id))
                .is_some_and(|signal| signal.length > 8)
        })
        .expect("a signal wider than one byte");
    let type_id = element.data_type.unwrap();
    assert!(
        edit_data_type(
            &mut project,
            type_id.get(),
            "TooNarrow",
            "uint8",
            None,
            1.0,
            0.0,
        )
        .is_err(),
        "a type cannot become narrower than its source signal"
    );
    assert!(
        edit_data_type(
            &mut project,
            type_id.get(),
            "ZeroFactor",
            "uint64",
            None,
            0.0,
            0.0,
        )
        .is_err(),
        "a zero factor is not a scaling"
    );
    let other_name = project
        .model
        .types
        .iter()
        .find(|data_type| data_type.id != type_id)
        .map(|data_type| data_type.name.clone())
        .unwrap();
    assert!(
        edit_data_type(
            &mut project,
            type_id.get(),
            &other_name,
            "uint64",
            None,
            1.0,
            0.0,
        )
        .is_err(),
        "type names are unique in the package"
    );
}

#[test]
fn the_sample_generates_without_warnings() {
    let mut project = mock::sample(None);
    assert!(
        project
            .comm
            .signals
            .iter()
            .all(|signal| signal.base_type.is_some()),
        "a compliant sample declares a storage type for every signal"
    );
    let report = apply_generation(&mut project);
    assert!(
        report
            .lines
            .iter()
            .all(|line| line.severity() == Severity::Info),
        "the built-in sample must generate with 0 warnings: {:?}",
        report
            .lines
            .iter()
            .filter(|line| line.severity() != Severity::Info)
            .map(|line| (&line.code, &line.reason))
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_skipped_signal_is_reported_with_its_reason() {
    let mut project = sample();
    let mut duplicate = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineSpeed")
        .expect("the engine speed")
        .clone();
    duplicate.id = IsignalId(project.comm.signals.len() as u32);
    duplicate.duplicate_of = Some(IsignalId(0));
    project.comm.isignal_pdu_mappings.push(IsignalPduMapping {
        id: IsignalPduMappingId(project.comm.isignal_pdu_mappings.len() as u32),
        isignal: duplicate.id,
        pdu: PduId(7),
        start_bit: 0,
        byte_order: ByteOrder::LeastSignificantFirst,
        update_bit: None,
    });
    project.comm.signals.push(duplicate);
    let report = preview_generation(&project);
    let line = line(&report, ReportKind::Note, "EngineSpeed")
        .expect("the duplicate EngineSpeed signal is skipped by the default rules");
    assert!(
        line.reason.contains("duplicate of EngineSpeed"),
        "the reason must name the original: {}",
        line.reason
    );
    assert!(line.action.is_some(), "a skip must say how to undo it");
    assert_eq!(line.object.map(|key| key.kind), Some(Kind::Signal));
}

#[test]
fn a_name_conflict_names_both_source_signals() {
    let mut project = sample();
    add_door_twins(&mut project);
    let report = preview_generation(&project);
    let line = line(&report, ReportKind::Conflict, "DoorLockStatus")
        .expect("the twin DoorLockStatus signals collide");
    assert_eq!(line.code, "RXA-2202");
    assert!(
        line.reason.contains("naming rule") && line.reason.contains("data element #"),
        "the reason must name the twin: {}",
        line.reason
    );
    assert_eq!(line.object.map(|key| key.kind), Some(Kind::DataElement));
}

/// Two signals of one interface that share a name *and* an encoding are one
/// data element, not a collision - that is what a matrix carrying the same
/// signal in two frames means. Give them different encodings and the
/// collision is real, and stays reported.
/// A matrix that really repeats a signal name is malformed; only then may the
/// generator fall back to a visible suffix so the type names stay unique.
#[test]
fn duplicate_semantic_type_names_fall_back_to_a_marked_suffix() {
    let mut project = sample();
    add_door_twins(&mut project);
    let (model, report) = plan_generation(&project);
    let mut names: Vec<&str> = model
        .types
        .iter()
        .filter(|data_type| data_type.name.starts_with("DoorLockStatus"))
        .map(|data_type| data_type.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["DoorLockStatus", "DoorLockStatusX2"]);
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-2208"),
        "the fallback suffix has to be reported: {:?}",
        codes(&report)
    );
}

#[test]
fn one_signal_in_two_frames_becomes_one_element() {
    let mut project = sample();
    let twins = add_door_twins(&mut project);
    // This test is about width/sign deciding the type; both declarations are
    // removed so the guessed type follows the width as the test changes it.
    for signal in &mut project.comm.signals {
        if twins.contains(&signal.id) {
            signal.base_type = None;
        }
    }

    let (model, report) = plan_generation(&project);
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-2202"),
        "two different widths under one name must collide: {:?}",
        codes(&report)
    );
    assert_eq!(
        model
            .elements
            .iter()
            .filter(|element| element.name == "DoorLockStatus")
            .count(),
        2,
        "a real collision keeps both elements for the operator to settle"
    );

    // Same width, same type: one element, and the other signal is named.
    for signal in &mut project.comm.signals {
        if signal.id == twins[1] {
            signal.length = 1;
        }
    }
    let (model, report) = plan_generation(&project);
    assert!(
        !report.lines.iter().any(|line| line.code == "RXA-2202"),
        "identical encodings must not be called a collision: {:?}",
        codes(&report)
    );
    let merged = report
        .lines
        .iter()
        .find(|line| line.code == "RXA-2214")
        .expect("the merged signal has to be named somewhere");
    assert_eq!(
        merged.object,
        Some(Key::new(Kind::Signal, twins[1])),
        "the line must name the signal that did not get its own element"
    );
    assert_eq!(
        model
            .elements
            .iter()
            .filter(|element| element.name == "DoorLockStatus")
            .count(),
        1,
        "one element carries both PDUs"
    );

    // The same two signals in two different interfaces do not collide: a data
    // element name only has to be unique inside its own interface.
    for mapping in &mut project.comm.isignal_pdu_mappings {
        if mapping.isignal == twins[1] {
            mapping.pdu = PduId(2);
        }
    }
    let (model, report) = plan_generation(&project);
    assert!(
        !report.lines.iter().any(|line| line.code == "RXA-2202"),
        "one name in two interfaces is not a collision: {:?}",
        codes(&report)
    );
    assert_eq!(
        model
            .elements
            .iter()
            .filter(|element| element.name == "DoorLockStatus")
            .count(),
        2,
        "each interface carries its own element"
    );
}

/// A type taken from a base type the matrix named is not a guess, so nothing
/// asks about it; a type taken from the bit length alone is. The scaling is
/// not the question - the type carries it either way.
#[test]
fn only_an_undeclared_base_type_is_flagged() {
    /// The platform type a matrix would name for a signal of this width.
    fn base_for(length: u32) -> &'static str {
        match length {
            0..=1 => "boolean",
            2..=8 => "uint8",
            9..=16 => "uint16",
            17..=32 => "uint32",
            _ => "uint64",
        }
    }

    let mut project = sample();
    let bases: Vec<Option<BaseTypeId>> = project
        .comm
        .signals
        .iter()
        .map(|signal| {
            project
                .comm
                .base_type_by_name(base_for(signal.length))
                .map(|base| base.id)
        })
        .collect();
    for (signal, base) in project.comm.signals.iter_mut().zip(bases) {
        signal.base_type = base;
    }
    let declared = preview_generation(&project);
    let asked: Vec<&str> = declared
        .lines
        .iter()
        .filter(|line| line.code == "RXA-2211" || line.reason.contains("guess"))
        .map(|line| line.reason.as_str())
        .collect();
    assert!(
        asked.is_empty(),
        "a matrix that named every base type still got asked to confirm a guessed type: \
         {asked:?}"
    );

    project.comm.signals[0].base_type = None;
    let guessed = preview_generation(&project);
    let line = guessed
        .lines
        .iter()
        .find(|line| line.code == "RXA-2211")
        .expect("the signal without a base type makes its type a guess");
    assert!(
        line.reason.contains("no storage type"),
        "the line has to say what is missing: {}",
        line.reason
    );
    assert!(
        !line.reason.contains("scaling") && !line.reason.contains("factor"),
        "a carried scaling is not a reason to review: {}",
        line.reason
    );
}

#[test]
fn hand_edited_names_survive_regeneration_and_are_reported() {
    let mut project = sample();
    apply_generation(&mut project);
    let edited = project.model.elements[0].id;
    let element = project.model.element_mut(edited).expect("element exists");
    element.name = "OperatorChosenName".into();
    element.status = GenStatus::Modified;

    let report = apply_generation(&mut project);
    assert!(
        project
            .model
            .elements
            .iter()
            .any(|element| element.name == "OperatorChosenName"),
        "a hand edit must not be overwritten"
    );
    let kept = line(&report, ReportKind::Kept, "OperatorChosenName")
        .expect("the protection is reported, not silent");
    assert!(
        kept.reason.contains("Hand-edited name kept"),
        "{}",
        kept.reason
    );
}

/// Setting a type by hand changes no name, so the protection line has to talk
/// about the type. Saying "name kept" would point at an edit never made.
#[test]
fn a_hand_set_type_is_reported_as_a_type_not_a_name() {
    let mut project = sample();
    apply_generation(&mut project);
    let edited = project.model.elements[0].id;
    let name = project.model.elements[0].name.clone();
    let other = project
        .model
        .types
        .iter()
        .find(|data_type| Some(data_type.id) != project.model.elements[0].data_type)
        .expect("a type this element does not use yet")
        .id;
    let element = project.model.element_mut(edited).expect("element exists");
    element.data_type = Some(other);
    element.status = GenStatus::Modified;

    let report = apply_generation(&mut project);
    let kept = line(&report, ReportKind::Kept, &name).expect("the hand type is reported");
    assert!(
        kept.reason.contains("Hand-set data type kept"),
        "{}",
        kept.reason
    );
    assert!(
        !kept.reason.contains("name kept"),
        "no name was edited: {}",
        kept.reason
    );
    assert_eq!(
        kept.action,
        Some("Accept the type you set, or choose Reset to the rules.".into()),
        "the suggested action must name the command that does it"
    );
    assert_eq!(
        project.model.element(edited).expect("element").data_type,
        Some(other),
        "the rules must not overwrite a type set by hand"
    );
}
