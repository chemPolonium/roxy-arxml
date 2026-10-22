//! Checking the generated model against the matrix it came from.

use super::*;

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// Checks the generated model against the communication model.
pub fn validate(project: &mut Project) {
    project.diagnostics.retain(|d| d.phase != Phase::Validation);

    // The generator already names the signals it left out and why, so validation
    // stays quiet about those and only reports what it can see.
    let reported: std::collections::HashSet<IsignalId> = project
        .diagnostics
        .iter()
        .filter(|d| d.phase == Phase::Generation && d.code == "RXA-2201")
        .filter_map(|d| d.object.filter(|key| key.kind == Kind::Signal))
        .map(|key| IsignalId(key.id))
        .collect();
    // Import, editing and generation all use the same range facts. A signal the
    // import or the editor already named keeps that row; validation only adds
    // what no earlier phase has reported.
    let range_reported: std::collections::HashSet<Key> = project
        .diagnostics
        .iter()
        .filter(|d| d.code == "RXA-1149")
        .filter_map(|d| d.object)
        .collect();
    for signal in &project.comm.signals {
        let key = Key::new(Kind::Signal, signal.id);
        if !range_reported.contains(&key) {
            let issues = signal_range_issues(&project.comm, signal);
            project.diagnostics.extend(signal_range_diagnostics(
                signal,
                &issues,
                Phase::Validation,
            ));
        }
        // A duplicate the generator left out is already explained at Info by
        // RXA-2201; validation must not turn the same source decision into a
        // warning about the generated model.
        if signal.duplicate_of.is_some() && project.rules.skip_duplicate_signals {
            continue;
        }
        let mapped = project
            .model
            .elements
            .iter()
            .any(|e| e.source_signal == Some(signal.id));
        if !mapped && !reported.contains(&signal.id) {
            let pdu_id = project.comm.pdu_of(signal.id);
            let pdu = pdu_id
                .and_then(|id| project.comm.pdu(id))
                .map(|pdu| pdu.name.clone())
                .unwrap_or_else(|| {
                    pdu_id
                        .map(|id| format!("PDU #{id}"))
                        .unwrap_or_else(|| "no PDU".into())
                });
            project.diagnostics.push(
                Diagnostic::new(
                    Severity::Warning,
                    "RXA-2100",
                    format!(
                        "Signal {} in {pdu} has no data element; the current rules exclude it.",
                        signal.name
                    ),
                    Phase::Validation,
                )
                .object(Key::new(Kind::Signal, signal.id))
                .action("Check the grouping rule, or clear skip-duplicate-signals."),
            );
        }
    }

    for element in &project.model.elements {
        if let Some(signal_id) = element.source_signal
            && project.comm.signal(signal_id).is_none()
        {
            project.diagnostics.push(
                Diagnostic::new(
                    Severity::Error,
                    "RXA-2101",
                    format!(
                        "Data element {} refers to source signal #{signal_id}, which is not in the imported model.",
                        element.name
                    ),
                    Phase::Validation,
                )
                .object(Key::new(Kind::DataElement, element.id))
                .action("Import a matrix that still contains the signal; the element has no data source without it."),
            );
        }
        if element.data_type.is_none() {
            project.diagnostics.push(
                Diagnostic::new(
                    Severity::Error,
                    "RXA-2102",
                    format!("Data element {} has no data type.", element.name),
                    Phase::Validation,
                )
                .object(Key::new(Kind::DataElement, element.id))
                .action("Pick an application or implementation data type in Properties."),
            );
        }
    }

    for interface in &project.model.interfaces {
        if interface.elements.is_empty() {
            project.diagnostics.push(
                Diagnostic::new(
                    Severity::Warning,
                    "RXA-2103",
                    format!("Interface {} has no data elements.", interface.name),
                    Phase::Validation,
                )
                .object(Key::new(Kind::Interface, interface.id))
                .action("Check the Skipped lines for the signals that should land here, or change the grouping rule."),
            );
        }
    }

    for system in &project.comm.system_signals {
        let instances = project.comm.system_signal_instances(system.id);
        let Some(first) = instances.first().copied() else {
            continue;
        };
        if instances.len() < 2 {
            continue;
        }
        let differs = instances.iter().skip(1).any(|signal| {
            signal.length != first.length
                || signal.signed != first.signed
                || signal.factor != first.factor
                || signal.offset != first.offset
                || signal.unit != first.unit
                || signal.values != first.values
        });
        if differs {
            project.diagnostics.push(
                Diagnostic::new(
                    Severity::Warning,
                    "RXA-2105",
                    format!(
                        "System signal {} has {} I-Signal instances with different lengths or encodings; fan-out should describe one logical signal.",
                        system.name,
                        instances.len()
                    ),
                    Phase::Validation,
                )
                .object(Key::new(Kind::Signal, first.id))
                .action("Align the instances, or give the differing I-Signals separate System signals."),
            );
        }
    }

    for data_type in &project.model.types {
        if !data_type.needs_review {
            continue;
        }        // The generation report already named this type (RXA-2211), so repeating
        // it here would give the same object two problem rows.
        let named = project.diagnostics.iter().any(|d| {
            d.phase == Phase::Generation
                && d.code == "RXA-2211"
                && d.object == Some(Key::new(Kind::DataType, data_type.id))
        });
        if named {
            continue;
        }
        project.diagnostics.push(
            Diagnostic::new(
                Severity::Warning,
                "RXA-2104",
                format!(
                    "Data type {} is derived from bit length only; its scaling and unit are not confirmed.",
                    data_type.name
                ),
                Phase::Validation,
            )
            .object(Key::new(Kind::DataType, data_type.id))
            .action("Confirm the application data type before exporting.")
            .fix(Fix::ConfirmType(data_type.id.get())),
        );
    }
    project.touch();
}

pub fn element_status(project: &Project, element: &DataElement) -> (GenStatus, Issue) {
    let orphaned = element
        .source_signal
        .is_some_and(|id| project.comm.signal(id).is_none());
    if orphaned {
        return (GenStatus::Orphaned, Issue::Error);
    }
    if element.status == GenStatus::Conflict {
        return (GenStatus::Conflict, Issue::Error);
    }
    let type_review = element
        .data_type
        .and_then(|id| project.model.data_type(id))
        .is_some_and(|t| t.needs_review);
    let issue = if element.data_type.is_none() {
        Issue::Error
    } else if type_review || element.status == GenStatus::Modified {
        Issue::Warning
    } else {
        Issue::Ok
    };
    (element.status, issue)
}

pub fn interface_status(project: &Project, interface: &Interface) -> Issue {
    interface
        .elements
        .iter()
        .filter_map(|id| project.model.element(*id))
        .map(|element| element_status(project, element).1)
        .fold(Issue::Ok, Issue::worse)
}

pub fn signal_map_status(project: &Project, signal_id: u32) -> MapStatus {
    let mapped: Vec<&DataElement> = project
        .model
        .elements
        .iter()
        .filter(|e| e.source_signal == Some(IsignalId(signal_id)))
        .collect();
    if mapped.is_empty() {
        MapStatus::Unmapped
    } else if mapped.len() > 1 || mapped[0].status == GenStatus::Conflict {
        MapStatus::Conflict
    } else {
        MapStatus::Mapped
    }
}
