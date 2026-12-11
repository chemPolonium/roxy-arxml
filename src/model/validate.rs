//! Checking the generated model against the matrix it came from.

use super::*;

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// Checks the generated model against the communication model.
pub fn validate(project: &mut Project) {
    project.diagnostics.retain(|d| d.phase != Phase::Validation);

    // AUTOSAR CONSTR_2508 compares SHORT-NAMEs case-insensitively. Units all
    // land in one /Units package, so `bar` and `Bar` cannot both be written even
    // though the matrix can hold both. Name the conflict before export; the
    // writer also suffixes the second one so the file stays importable.
    let mut unit_conflicts: Vec<Diagnostic> = vec![];
    let mut unit_names: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for unit in &project.comm.units {
        let key = unit.short_name.to_ascii_lowercase();
        if let Some(previous) = unit_names.get(&key) {
            unit_conflicts.push(
                Diagnostic::new(
                    Severity::Warning,
                    "RXA-2110",
                    format!(
                        "Unit short names {previous} and {} differ only by case; AUTOSAR CONSTR_2508 requires SHORT-NAME uniqueness even when case is ignored, so one /Units package cannot contain both.",
                        unit.short_name
                    ),
                    Phase::Validation,
                )
                .object(Key::new(Kind::Unit, unit.id))
                .action("Rename one of the units in Data Types / Units; export otherwise adds a numeric suffix to the second one."),
            );
        } else {
            unit_names.insert(key, unit.short_name.clone());
        }
    }
    project.diagnostics.extend(unit_conflicts);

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
        } // The generation report already named this type (RXA-2211), so repeating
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

    // FlexRay scheduling is cross-frame, so the frame editor cannot catch it.
    // The same issues block the matrix ARXML and FIBEX writers.
    for issue in flexray_schedule_issues(project) {
        project.diagnostics.push(
            Diagnostic::new(
                Severity::Error,
                issue.code,
                format!("{}: {}", issue.subject, issue.reason),
                Phase::Validation,
            )
            .object(issue.key)
            .action(issue.action),
        );
    }
    project.touch();
}

/// A FlexRay schedule problem that keeps the network from being written.
#[derive(Clone, Debug)]
pub struct ScheduleIssue {
    /// The network the frames are on; a scoped export only blocks its own.
    pub network: NetworkId,
    pub code: &'static str,
    pub key: Key,
    /// `Frame <name>`, the subject the report row shows.
    pub subject: String,
    /// The sentence that follows the subject; it does not repeat the name.
    pub reason: String,
    pub action: &'static str,
}

/// Cross-frame checks the per-frame editor cannot make: two frames claiming the
/// same static slot in an overlapping cycle, a slot the cluster cannot
/// schedule, a dynamic frame parked in the static segment, and a cycle
/// multiplexing window that starts outside its repetition.
pub fn flexray_schedule_issues(project: &Project) -> Vec<ScheduleIssue> {
    let comm = &project.comm;
    let mut issues = Vec::new();
    for network in &comm.networks {
        if !network.medium.eq_ignore_ascii_case("FlexRay") {
            continue;
        }
        let Some(cluster) = &network.flexray else {
            continue;
        };
        let frames: Vec<&Frame> = comm
            .frames
            .iter()
            .filter(|frame| frame.network == network.id && frame.flexray.is_some())
            .collect();

        for frame in &frames {
            let Some(schedule) = &frame.flexray else {
                continue;
            };
            let network_id = network.id;
            let key = Key::new(Kind::Frame, frame.id);
            let subject = format!("Frame {}", frame.name);
            if schedule.slot_id == 0 || schedule.slot_id > 2047 {
                issues.push(ScheduleIssue {
                    network: network_id,
                    code: "RXA-2107",
                    key,
                    subject: subject.clone(),
                    reason: format!(
                        "Its slot {} is outside the FlexRay slot range 1 to 2047.",
                        schedule.slot_id
                    ),
                    action: "Set a slot between 1 and 2047.",
                });
            } else if schedule.slot_id > cluster.static_slot_count {
                let dynamic = u32::from(schedule.slot_id) - u32::from(cluster.static_slot_count);
                if cluster.mini_slot_count == 0 {
                    issues.push(ScheduleIssue {
                        network: network_id,
                        code: "RXA-2107",
                        key,
                        subject: subject.clone(),
                        reason: format!(
                            "Its slot {} is beyond the {} static slots, but the cluster has no dynamic segment (0 minislots).",
                            schedule.slot_id, cluster.static_slot_count
                        ),
                        action: "Use a static slot, or give the cluster a dynamic segment.",
                    });
                } else if dynamic > u32::from(cluster.mini_slot_count) {
                    issues.push(ScheduleIssue {
                        network: network_id,
                        code: "RXA-2107",
                        key,
                        subject: subject.clone(),
                        reason: format!(
                            "Its slot {} is past the {} static slots and {} minislots, so the cluster never schedules it.",
                            schedule.slot_id, cluster.static_slot_count, cluster.mini_slot_count
                        ),
                        action: "Move the frame into the slots the cluster schedules.",
                    });
                }
            }
            if schedule.message_id.is_some() && schedule.slot_id <= cluster.static_slot_count {
                issues.push(ScheduleIssue {
                    network: network_id,
                    code: "RXA-2108",
                    key,
                    subject: subject.clone(),
                    reason: format!(
                        "It sets Message ID {} (a dynamic-segment filter) but uses static slot {}.",
                        schedule.message_id.unwrap_or_default(),
                        schedule.slot_id
                    ),
                    action: "Clear Message ID, or move the frame past the static slots.",
                });
            }
            if !matches!(schedule.cycle_repetition, 1 | 2 | 4 | 8 | 16 | 32 | 64) {
                issues.push(ScheduleIssue {
                    network: network_id,
                    code: "RXA-2109",
                    key,
                    subject: subject.clone(),
                    reason: format!(
                        "Its cycle repetition {} is not one of 1, 2, 4, 8, 16, 32 or 64.",
                        schedule.cycle_repetition
                    ),
                    action: "Pick a power-of-two cycle repetition.",
                });
            } else if schedule.base_cycle >= schedule.cycle_repetition {
                issues.push(ScheduleIssue {
                    network: network_id,
                    code: "RXA-2109",
                    key,
                    subject: subject.clone(),
                    reason: format!(
                        "Its base cycle {} is not below the cycle repetition {}, so its multiplexing window starts outside the repetition.",
                        schedule.base_cycle, schedule.cycle_repetition
                    ),
                    action: "Set the base cycle below the cycle repetition.",
                });
            } else if schedule.base_cycle > cluster.cycle_count_max {
                issues.push(ScheduleIssue {
                    network: network_id,
                    code: "RXA-2109",
                    key,
                    subject: subject.clone(),
                    reason: format!(
                        "Its base cycle {} exceeds the cluster's cycle counter maximum {}.",
                        schedule.base_cycle, cluster.cycle_count_max
                    ),
                    action: "Lower the base cycle, or raise the cluster's cycle counter maximum.",
                });
            }
        }

        // Two frames may share a slot only when cycle multiplexing keeps them
        // apart or when they use different physical channels.
        for (index, left) in frames.iter().enumerate() {
            for right in &frames[index + 1..] {
                let (Some(first), Some(second)) = (&left.flexray, &right.flexray) else {
                    continue;
                };
                if first.slot_id != second.slot_id
                    || !channels_overlap(first.channel, second.channel)
                {
                    continue;
                }
                let Some(cycle) = (0..=cluster.cycle_count_max)
                    .find(|cycle| first.is_active_in(*cycle) && second.is_active_in(*cycle))
                else {
                    continue;
                };
                issues.push(ScheduleIssue {
                    network: network.id,
                    code: "RXA-2106",
                    key: Key::new(Kind::Frame, right.id),
                    subject: format!("Frame {}", right.name),
                    reason: format!(
                        "It shares slot {} with frame {} on channels {} and {} in cycle {cycle} of network {}; two frames cannot use the same slot in one cycle on one channel.",
                        first.slot_id,
                        left.name,
                        first.channel.label(),
                        second.channel.label(),
                        network.name
                    ),
                    action: "Change one frame's slot, base cycle, cycle repetition or channel.",
                });
            }
        }
    }
    issues
}

fn channels_overlap(left: FlexRayChannels, right: FlexRayChannels) -> bool {
    match (left, right) {
        (FlexRayChannels::Ab, _) | (_, FlexRayChannels::Ab) => true,
        (FlexRayChannels::A, FlexRayChannels::A) => true,
        (FlexRayChannels::B, FlexRayChannels::B) => true,
        (FlexRayChannels::A, FlexRayChannels::B) | (FlexRayChannels::B, FlexRayChannels::A) => {
            false
        }
    }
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
