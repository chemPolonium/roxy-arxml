//! Deciding which model objects an export writes, and which are excluded.

use super::*;

// ---------------------------------------------------------------------------
// Export planning
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
pub struct ExportItem {
    pub key: Key,
    pub name: String,
    pub detail: String,
}

/// One signal inside a multiplexed layout. `exported` says whether the current
/// ECU selection puts it in the file.
#[derive(Clone, Debug, Serialize)]
pub struct ExportSignal {
    pub key: Key,
    pub name: String,
    pub exported: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExportVariant {
    pub code: u32,
    pub initial: bool,
    pub signals: Vec<ExportSignal>,
}

/// The layouts of one Multiplexed-I-PDU, so the preview can show which signals
/// share a selector value.
#[derive(Clone, Debug, Serialize)]
pub struct ExportMultiplexed {
    pub pdu: Key,
    pub name: String,
    pub selector: Option<ExportSignal>,
    pub dynamic: Vec<ExportVariant>,
    pub static_signals: Vec<ExportSignal>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ExportPlan {
    pub interfaces: Vec<ExportItem>,
    pub elements: Vec<ExportItem>,
    pub types: Vec<ExportItem>,
    /// Multiplexed PDUs with their selector codes and signals.
    pub multiplexed: Vec<ExportMultiplexed>,
    /// How many of `types` need an application type and a `DATA-TYPE-MAP`.
    /// Zero means the file carries no data type mapping set.
    pub mappings: usize,
    /// `(key, name, why it is out, what to do about it)`. Every model object that is
    /// not written has to appear here, so the export accounts for the whole model.
    pub excluded: Vec<(Key, String, String, String)>,
    pub blockers: Vec<Diagnostic>,
}

impl ExportPlan {
    pub fn total(&self) -> usize {
        self.interfaces.len() + self.elements.len() + self.types.len()
    }

    pub fn is_blocked(&self) -> bool {
        self.blockers.iter().any(|d| d.severity == Severity::Error)
    }
}

/// Dependency closure for the selected ECUs, following real references rather
/// than name filters.
pub fn plan_export(project: &Project) -> ExportPlan {
    let mut plan = ExportPlan::default();

    // A model generated under the old rules can outlive a later rule edit. The
    // export must show the invalid input before the operator tries it, not only
    // when the writer refuses.
    for diagnostic in rule_errors(&project.rules) {
        plan.blockers.push(diagnostic);
    }

    let selected: Vec<EcuId> = if project.export_ecus.is_empty() {
        project.comm.ecus.iter().map(|e| e.id).collect()
    } else {
        project.export_ecus.clone()
    };

    let mut wanted_signals: Vec<IsignalId> = vec![];
    // A PDU that names no sender and no receiver belongs to no ECU, so the target
    // selection cannot reach it. It is exported anyway: the matrix simply did not
    // write the relation, and dropping its signals would make the file depend on a
    // field the source never had. Interfaces are grouped by frame, not by ECU.
    for signal in &project.comm.signals {
        let unowned = project.comm.pdu_of(signal.id).is_some_and(|id| {
            project.comm.pdu(id).is_some_and(|pdu| {
                project.comm.pdu_senders(pdu.id).is_empty()
                    && project.comm.pdu_receivers(pdu.id).is_empty()
            })
        });
        if unowned && !wanted_signals.contains(&signal.id) {
            wanted_signals.push(signal.id);
        }
    }
    for ecu in &selected {
        for signal in &project.comm.signals {
            let Some(pdu) = project
                .comm
                .pdu_of(signal.id)
                .and_then(|id| project.comm.pdu(id))
            else {
                continue;
            };
            let touches = project.comm.pdu_senders(pdu.id).contains(ecu)
                || project.comm.pdu_receivers(pdu.id).contains(ecu);
            if touches && !wanted_signals.contains(&signal.id) {
                wanted_signals.push(signal.id);
            }
        }
    }

    let wanted: std::collections::HashSet<IsignalId> = wanted_signals.iter().copied().collect();
    let export_signal = |signal: &Signal| ExportSignal {
        key: Key::new(Kind::Signal, signal.id),
        name: signal.name.clone(),
        exported: wanted.contains(&signal.id),
    };
    for pdu in project
        .comm
        .pdus
        .iter()
        .filter(|pdu| pdu.kind == PduKind::Multiplexed)
    {
        let mut dynamic = vec![];
        let mut static_signals = vec![];
        let mut any_exported = false;
        for part in project.comm.multiplexed_parts(pdu.id) {
            let signals: Vec<ExportSignal> = project
                .comm
                .pdu_direct_signal_ids(part.part)
                .into_iter()
                .filter_map(|id| project.comm.signal(id))
                .map(|signal| export_signal(signal))
                .collect();
            if signals.iter().any(|signal| signal.exported) {
                any_exported = true;
            }
            match part.selector_code {
                Some(code) => dynamic.push(ExportVariant {
                    code,
                    initial: part.initial,
                    signals,
                }),
                None => static_signals.extend(signals),
            }
        }
        let selector = pdu
            .selector
            .as_ref()
            .and_then(|selector| selector.signal)
            .and_then(|id| project.comm.signal(id))
            .map(|signal| export_signal(signal));
        if selector.as_ref().is_some_and(|signal| signal.exported) {
            any_exported = true;
        }
        if !any_exported {
            continue;
        }
        dynamic.sort_by_key(|variant| variant.code);
        plan.multiplexed.push(ExportMultiplexed {
            pdu: Key::new(Kind::Pdu, pdu.id),
            name: pdu.name.clone(),
            selector,
            dynamic,
            static_signals,
        });
    }

    for signal_id in &wanted_signals {
        let Some(signal) = project.comm.signal(*signal_id) else {
            continue;
        };
        let matching: Vec<&DataElement> = project
            .model
            .elements
            .iter()
            .filter(|e| e.source_signal == Some(*signal_id))
            .collect();
        let Some(element) = matching.first() else {
            plan.excluded.push((
                Key::new(Kind::Signal, *signal_id),
                signal.name.clone(),
                "no generated data element".into(),
                "Generate interfaces for it, or leave it out of this export.".into(),
            ));
            continue;
        };
        if element.status == GenStatus::Conflict {
            plan.blockers.push(
                Diagnostic::new(
                    Severity::Error,
                    "RXA-3100",
                    format!(
                        "Data element {} conflicts with another element of the same name.",
                        element.name
                    ),
                    Phase::Export,
                )
                .object(Key::new(Kind::DataElement, element.id))
                .action("Rename it in Properties, or change the data element naming rule."),
            );
        }
        push_element(&mut plan, project, element);
    }

    // Account for what the selection leaves out. Without this the preview lists only
    // the survivors, so an object that is simply absent looks like nothing happened
    // rather than like a deliberate exclusion with a reason.
    for element in &project.model.elements {
        let key = Key::new(Kind::DataElement, element.id);
        if !plan.elements.iter().any(|item| item.key == key)
            && !plan.excluded.iter().any(|(at, _, _, _)| *at == key)
        {
            plan.excluded.push((
                key,
                element.name.clone(),
                "No selected ECU sends or receives its source signal.".into(),
                "Tick the ECU that uses it, or leave it out of this export.".into(),
            ));
        }
    }
    for interface in &project.model.interfaces {
        let key = Key::new(Kind::Interface, interface.id);
        if !plan.interfaces.iter().any(|item| item.key == key)
            && !plan.excluded.iter().any(|(at, _, _, _)| *at == key)
        {
            plan.excluded.push((
                key,
                interface.name.clone(),
                "None of its data elements are exported.".into(),
                "Tick the ECU that uses its data elements, or check the grouping rule.".into(),
            ));
        }
    }
    for data_type in &project.model.types {
        let key = Key::new(Kind::DataType, data_type.id);
        if !plan.types.iter().any(|item| item.key == key)
            && !plan.excluded.iter().any(|(at, _, _, _)| *at == key)
        {
            plan.excluded.push((
                key,
                data_type.name.clone(),
                "No exported data element uses it.".into(),
                "Nothing to do: it stays in the model and out of this file.".into(),
            ));
        }
    }
    plan.mappings = plan
        .types
        .iter()
        .filter(|item| {
            project
                .model
                .data_type(item.key.id)
                .is_some_and(|data_type| data_type.needs_mapping())
        })
        .count();

    // One row per unconfirmed type, not one per element that uses it: the decision is
    // per type, so an element row per user would repeat the same question.
    for item in &plan.types {
        let Some(data_type) = project.model.data_type(item.key.id) else {
            continue;
        };
        if !data_type.needs_review {
            continue;
        }
        let used = project
            .model
            .elements
            .iter()
            .filter(|element| element.data_type == Some(data_type.id))
            .count();
        plan.blockers.push(
            Diagnostic::new(
                Severity::Warning,
                "RXA-3101",
                format!(
                    "Data type {} is an unconfirmed candidate used by {used} data element(s).",
                    data_type.name
                ),
                Phase::Export,
            )
            .object(Key::new(Kind::DataType, data_type.id)),
        );
    }

    plan
}

fn push_element(plan: &mut ExportPlan, project: &Project, element: &DataElement) {
    if plan.elements.iter().any(|i| i.key.id == element.id) {
        return;
    }
    plan.elements.push(ExportItem {
        key: Key::new(Kind::DataElement, element.id),
        name: element.name.clone(),
        detail: format!("from {}", format_signal(project, element)),
    });

    if let Some(interface) = project.model.interface(element.interface_id)
        && !plan.interfaces.iter().any(|i| i.key.id == interface.id)
    {
        plan.interfaces.push(ExportItem {
            key: Key::new(Kind::Interface, interface.id),
            name: interface.name.clone(),
            detail: interface.package.clone(),
        });
    }

    if let Some(id) = element.data_type
        && let Some(data_type) = project.model.data_type(id)
    {
        if !plan.types.iter().any(|i| i.key.id == data_type.id) {
            plan.types.push(ExportItem {
                key: Key::new(Kind::DataType, data_type.id),
                name: data_type.name.clone(),
                detail: format!(
                    "{} · {} bit",
                    data_type.category.label(),
                    data_type.size_bits
                ),
            });
        }
    } else {
        plan.blockers.push(
            Diagnostic::new(
                Severity::Error,
                "RXA-3102",
                format!(
                    "Data element {} has no data type; it cannot be exported.",
                    element.name
                ),
                Phase::Export,
            )
            .object(Key::new(Kind::DataElement, element.id)),
        );
    }
}

fn format_signal(project: &Project, element: &DataElement) -> String {
    element
        .source_signal
        .and_then(|id| project.comm.signal(id))
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "manual object".into())
}
