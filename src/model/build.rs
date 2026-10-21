//! Rebuilding the model around the hand edits the operator made, then reporting
//! what the current rules changed about the objects that already existed.

use super::*;

/// The model the current rules produce, plus the report of every decision.
/// `None` model means the rule inputs are unusable and nothing may be written.
pub fn build_generation(project: &Project) -> (Option<IfModel>, GenerationReport) {
    let rules = &project.rules;
    let blocking = rule_errors(rules);
    if !blocking.is_empty() {
        let report = GenerationReport {
            stamp: crate::stamp(),
            applied: false,
            rules: rules.clone(),
            created: 0,
            interfaces: 0,
            types: 0,
            lines: blocking
                .iter()
                .map(|d| ReportLine {
                    kind: ReportKind::Blocked,
                    code: d.code.clone(),
                    object: d.object,
                    subject: "Mapping rules".into(),
                    reason: d.message.clone(),
                    action: d.suggested_action.clone(),
                    fix: None,
                })
                .collect(),
        };
        return (None, report);
    }

    let previous = project.model.clone();
    let (mut fresh, mut report) = plan_generation(project);
    let interface_map = map_interfaces(&previous, &fresh);
    preserve_edited_interfaces(
        &previous,
        &mut fresh,
        &interface_map,
        &mut report.lines,
    );

    // Hand-edited and hand-created elements are never overwritten or dropped.
    for old in previous
        .elements
        .iter()
        .filter(|element| element.status == GenStatus::Modified || element.source_signal.is_none())
    {
        let hand_made = old.source_signal.is_none();
        let twin = old.source_signal.and_then(|signal| {
            fresh
                .elements
                .iter()
                .position(|e| e.source_signal == Some(signal))
        });
        match twin {
            Some(index) => {
                let written = fresh.elements[index].name.clone();
                let interface_id = interface_map
                    .get(&old.interface_id)
                    .copied()
                    .unwrap_or(fresh.elements[index].interface_id);
                fresh.elements[index].interface_id = interface_id;
                // The rules' own type for this element, before the hand edit wins.
                let written_type = fresh.elements[index]
                    .data_type
                    .and_then(|id| fresh.data_type(id))
                    .map(|data_type| data_type.name.clone());
                let type_edit =
                    old.data_type.is_some() && old.data_type != fresh.elements[index].data_type;
                if fresh.elements[index].name != old.name || hand_made {
                    fresh.elements[index].name = old.name.clone();
                }
                fresh.elements[index].status = GenStatus::Modified;
                let reason = if written != old.name {
                    format!("Hand-edited name kept; the current rule writes \"{written}\".")
                } else {
                    format!(
                        "Hand-set data type kept; the rules derive \"{}\".",
                        written_type.as_deref().unwrap_or("no type")
                    )
                };
                fresh.elements[index].note = old.note.clone().or_else(|| {
                    Some(if written != old.name {
                        format!("Kept: hand edit, the rules would have written {written}.")
                    } else {
                        format!(
                            "Kept: hand-set type, the rules derive \"{}\".",
                            written_type.as_deref().unwrap_or("no type")
                        )
                    })
                });
                fresh.elements[index].data_type = old.data_type.or(fresh.elements[index].data_type);
                fresh.elements[index].comment = old.comment.clone();
                report.lines.push(
                    ReportLine::new(
                        ReportKind::Kept,
                        "RXA-2205",
                        Some(Key::new(Kind::DataElement, fresh.elements[index].id)),
                        format!("Data element {}", old.name),
                        reason,
                    )
                    .action(if type_edit {
                        "Accept the type you set, or choose Reset to the rules."
                    } else {
                        "Keep the name, or choose Reset to the rules."
                    })
                    .fix(Fix::ResetElement(fresh.elements[index].id.get())),
                );
            }
            None => {
                let mut element = old.clone();
                element.id = DataElementId(fresh.elements.len() as u32);
                let signal_gone = old
                    .source_signal
                    .is_some_and(|id| project.comm.signal(id).is_none());
                element.status = if signal_gone {
                    GenStatus::Orphaned
                } else {
                    GenStatus::Modified
                };
                let reason = if hand_made {
                    "Created by hand, so no rule produces or removes it.".to_string()
                } else if signal_gone {
                    format!(
                        "Its source signal #{} is no longer in the matrix.",
                        old.source_signal.map(|id| id.get()).unwrap_or_default()
                    )
                } else {
                    "The current rules skip its source signal, so it was kept as it is.".to_string()
                };
                let action = if hand_made {
                    "Keep it as it is; it has no source signal, so nothing regenerates it."
                } else if signal_gone {
                    "Import a matrix that still contains the signal, or keep the element as a record of it."
                } else {
                    "Check the mapping rules or the skip-duplicate-signals option."
                };
                report.lines.push(
                    ReportLine::new(
                        if signal_gone {
                            ReportKind::Removed
                        } else {
                            ReportKind::Kept
                        },
                        if signal_gone { "RXA-2101" } else { "RXA-2205" },
                        Some(Key::new(Kind::DataElement, element.id)),
                        format!("Data element {}", element.name),
                        reason,
                    )
                    .action(action),
                );
                element.interface_id = interface_map
                    .get(&element.interface_id)
                    .copied()
                    .unwrap_or(element.interface_id);
                fresh.elements.push(element);
            }
        }
    }

    // Objects the previous model had and this one no longer produces.
    for old in &previous.elements {
        let kept = fresh
            .elements
            .iter()
            .any(|e| e.source_signal.is_some() && e.source_signal == old.source_signal)
            || fresh
                .elements
                .iter()
                .any(|e| e.id == old.id && e.source_signal.is_none());
        if kept || old.source_signal.is_none() {
            continue;
        }
        let signal = old
            .source_signal
            .and_then(|id| project.comm.signal(id))
            .map(|s| s.name.clone());
        let reason = match signal {
            Some(name) => format!(
                "Its source signal {name} produces no data element under the current rules."
            ),
            None => "Its source signal is no longer in the imported matrix.".into(),
        };
        report.lines.push(
            ReportLine::new(
                ReportKind::Removed,
                "RXA-2207",
                old.source_signal.map(|id| Key::new(Kind::Signal, id)),
                format!("Data element {}", old.name),
                reason,
            )
            .action("If it was edited by hand, recreate it or relax the rule that dropped it."),
        );
    }

    preserve_edited_types(&previous, &mut fresh, &mut report.lines);
    for interface in fresh.interfaces.iter_mut() {
        interface.elements = fresh
            .elements
            .iter()
            .filter(|element| element.interface_id == interface.id)
            .map(|element| element.id)
            .collect();
    }
    report_changes(&previous, &fresh, &mut report.lines);
    report.created = fresh.elements.len();
    report.interfaces = fresh.interfaces.len();
    report.types = fresh.types.len();
    (Some(fresh), report)
}

/// The source signals an interface carries. Interface ids change with the
/// grouping rule, so regeneration matches an old interface to a fresh one by
/// the signals its elements came from rather than by id.
fn interface_signals(model: &IfModel, id: InterfaceId) -> Vec<IsignalId> {
    let mut signals: Vec<IsignalId> = model
        .elements
        .iter()
        .filter(|element| element.interface_id == id)
        .filter_map(|element| element.source_signal)
        .collect();
    signals.sort_unstable();
    signals.dedup();
    signals
}

fn map_interfaces(previous: &IfModel, fresh: &IfModel) -> HashMap<InterfaceId, InterfaceId> {
    previous
        .interfaces
        .iter()
        .filter_map(|old| {
            let old_signals = interface_signals(previous, old.id);
            let mut best: Option<(usize, InterfaceId)> = None;
            for new in &fresh.interfaces {
                let new_signals = interface_signals(fresh, new.id);
                let score = old_signals
                    .iter()
                    .filter(|signal| new_signals.contains(signal))
                    .count();
                if score > 0 && best.is_none_or(|(best_score, _)| score > best_score) {
                    best = Some((score, new.id));
                }
            }
            best.map(|(_, id)| id)
                .or_else(|| {
                    fresh
                        .interfaces
                        .iter()
                        .find(|new| new.name.eq_ignore_ascii_case(&old.name))
                        .map(|new| new.id)
                })
                .map(|new_id| (old.id, new_id))
        })
        .collect()
}

fn preserve_edited_interfaces(
    previous: &IfModel,
    fresh: &mut IfModel,
    interface_map: &HashMap<InterfaceId, InterfaceId>,
    lines: &mut Vec<ReportLine>,
) {
    for old in previous.interfaces.iter().filter(|interface| interface.edited) {
        let Some(new_id) = interface_map.get(&old.id).copied() else {
            continue;
        };
        let Some(new) = fresh
            .interfaces
            .iter_mut()
            .find(|interface| interface.id == new_id)
        else {
            continue;
        };
        let generated = new.name.clone();
        new.name = old.name.clone();
        new.edited = true;
        new.comment = old.comment.clone();
        let reason = if generated != old.name {
            format!("Hand-edited interface name kept; the current rules write \"{generated}\".")
        } else {
            "Hand-edited interface kept.".into()
        };
        lines.push(ReportLine::new(
            ReportKind::Kept,
            "RXA-2205",
            Some(Key::new(Kind::Interface, new.id)),
            format!("Interface {}", old.name),
            reason,
        ));
    }
}

/// Restore a hand-edited type onto the fresh type used by the same source
/// signal. The type owns its name, base type and scaling; the signal still
/// owns the matrix encoding, so regeneration does not overwrite this choice.
fn preserve_edited_types(
    previous: &IfModel,
    fresh: &mut IfModel,
    lines: &mut Vec<ReportLine>,
) {
    let mut updated: Vec<DataTypeId> = vec![];
    for old_type in previous.types.iter().filter(|data_type| data_type.edited) {
        let Some(signal) = previous
            .elements
            .iter()
            .filter(|element| element.data_type == Some(old_type.id))
            .find_map(|element| element.source_signal)
        else {
            continue;
        };
        let Some(new_id) = fresh
            .elements
            .iter()
            .find(|element| element.source_signal == Some(signal))
            .and_then(|element| element.data_type)
        else {
            continue;
        };
        if updated.contains(&new_id) {
            continue;
        }
        let Some(new_type) = fresh
            .types
            .iter_mut()
            .find(|data_type| data_type.id == new_id)
        else {
            continue;
        };
        let generated = new_type.name.clone();
        new_type.name = old_type.name.clone();
        new_type.impl_type = old_type.impl_type.clone();
        new_type.size_bits = old_type.size_bits;
        new_type.unit = old_type.unit.clone();
        new_type.factor = old_type.factor;
        new_type.offset = old_type.offset;
        new_type.category = old_type.category;
        new_type.needs_review = old_type.needs_review;
        new_type.edited = true;
        new_type.comment = old_type.comment.clone();
        updated.push(new_id);
        let reason = if generated != old_type.name {
            format!(
                "Hand-edited data type kept; the current rules derive \"{generated}\"."
            )
        } else {
            "Hand-edited data type properties kept.".into()
        };
        lines.push(ReportLine::new(
            ReportKind::Kept,
            "RXA-2205",
            Some(Key::new(Kind::DataType, new_type.id)),
            format!("Data type {}", old_type.name),
            reason,
        ));
    }
}

/// What the rules now write differently about an object that already existed,
/// matched by its source signal. A rule edit that silently renames or re-types
/// the model is the thing an engineer must not have to discover by eye.
fn report_changes(previous: &IfModel, fresh: &IfModel, lines: &mut Vec<ReportLine>) {
    let type_name = |model: &IfModel, id: Option<DataTypeId>| {
        id.and_then(|id| model.data_type(id))
            .map(|data_type| data_type.name.clone())
    };
    let interface_name =
        |model: &IfModel, id: InterfaceId| model.interface(id).map(|interface| interface.name.clone());
    for element in &fresh.elements {
        let Some(signal) = element.source_signal else {
            continue;
        };
        // Hand-edited objects are reported as Kept, with the rule's answer named.
        if element.status == GenStatus::Modified {
            continue;
        }
        let Some(old) = previous
            .elements
            .iter()
            .find(|candidate| candidate.source_signal == Some(signal))
        else {
            continue;
        };
        let mut changes = vec![];
        if old.name != element.name {
            changes.push(format!("name {} → {}", old.name, element.name));
        }
        match (
            type_name(previous, old.data_type),
            type_name(fresh, element.data_type),
        ) {
            (Some(before), Some(now)) if before != now => {
                changes.push(format!("data type {before} → {now}"))
            }
            (None, Some(now)) => changes.push(format!("data type none → {now}")),
            (Some(before), None) => changes.push(format!("data type {before} → none")),
            _ => {}
        }
        match (
            interface_name(previous, old.interface_id),
            interface_name(fresh, element.interface_id),
        ) {
            (Some(before), Some(now)) if before != now => {
                changes.push(format!("interface {before} → {now}"))
            }
            (None, Some(now)) => changes.push(format!("interface none → {now}")),
            (Some(before), None) => changes.push(format!("interface {before} → none")),
            _ => {}
        }
        if changes.is_empty() {
            continue;
        }
        lines.push(
            ReportLine::new(
                ReportKind::Changed,
                "RXA-2210",
                Some(Key::new(Kind::DataElement, element.id)),
                format!("Data element {}", element.name),
                format!("The rules now write: {}.", changes.join("; ")),
            )
            .action("Accept the new result, or change the rule back and regenerate."),
        );
    }
}

/// The base types the exporter can write as a platform `SW-BASE-TYPE`.
pub(crate) fn known_base(name: &str) -> bool {
    matches!(
        name,
        "boolean"
            | "sint8"
            | "uint8"
            | "sint16"
            | "uint16"
            | "sint32"
            | "uint32"
            | "sint64"
            | "uint64"
            | "float32"
            | "float64"
    )
}
