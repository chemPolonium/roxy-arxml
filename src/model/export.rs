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

/// One interface a selected ECU uses. The component in System Composer gets a
/// port for each of these; the interface itself is what this tool exports.
#[derive(Clone, Debug, Serialize)]
pub struct ExportPort {
    pub key: Key,
    pub name: String,
    pub package: String,
    pub elements: Vec<String>,
    /// False when no data element of the interface survives the ECU selection
    /// and export blockers.
    pub exported: bool,
}

/// A signal an ECU sends or receives but that has no generated data element to
/// bind to. It is the gap between the matrix and the component's ports.
#[derive(Clone, Debug, Serialize)]
pub struct ExportMissing {
    pub key: Key,
    pub name: String,
    pub reason: String,
}

/// A PDU gateway route. It is not part of the interface ARXML; it is listed so
/// the export report accounts for a matrix object the file cannot carry.
#[derive(Clone, Debug, Serialize)]
pub struct ExportGatewayRoute {
    pub gateway: String,
    pub source_network: String,
    pub source_pdu: String,
    pub source_cycle_ms: Option<u32>,
    pub target_network: String,
    pub target_pdu: String,
    pub target_cycle_ms: Option<u32>,
    pub signal_mappings: usize,
}

/// A SOME/IP service instance that becomes a Client-Server interface.
#[derive(Clone, Debug, Serialize)]
pub struct ExportService {
    pub name: String,
    pub service_id: u16,
    pub instance_id: u16,
    pub major_version: u8,
    pub minor_version: u32,
    pub provider: Option<String>,
    pub event_groups: usize,
    pub events: usize,
    pub fields: usize,
    pub consumers: usize,
    pub methods: usize,
    pub arguments: usize,
    /// True when at least one method or field operation is written.
    pub exported: bool,
}

/// A Client-Server service port an ECU provides or requires.
#[derive(Clone, Debug, Serialize)]
pub struct ExportServicePort {
    pub name: String,
    pub service_id: u16,
    pub instance_id: u16,
    /// Event groups the client subscribes to; empty for a provider.
    pub event_groups: Vec<u16>,
}

/// The ports one selected ECU needs, split by direction.
#[derive(Clone, Debug, Serialize)]
pub struct ExportEcuPorts {
    pub key: Key,
    pub name: String,
    pub sent: Vec<ExportPort>,
    pub received: Vec<ExportPort>,
    pub provided_services: Vec<ExportServicePort>,
    pub required_services: Vec<ExportServicePort>,
    pub missing: Vec<ExportMissing>,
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
    /// What each selected ECU needs as an input/output port in System Composer.
    pub ecus: Vec<ExportEcuPorts>,
    /// Cross-network PDU routes kept in the matrix but not written to the
    /// interface ARXML.
    pub gateway_routes: Vec<ExportGatewayRoute>,
    /// SOME/IP service instances and the Client-Server interfaces they produce.
    pub services: Vec<ExportService>,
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

    plan.ecus = ecu_ports(project, &selected, &plan);
    attach_service_ports(project, &selected, &mut plan.ecus);
    plan.gateway_routes = gateway_routes(project);
    plan.services = service_exports(project);
    plan
}

fn attach_service_ports(project: &Project, selected: &[EcuId], ecus: &mut [ExportEcuPorts]) {
    let port = |service: &crate::model::SomeIpService, event_groups: Vec<u16>| ExportServicePort {
        name: service.name.clone(),
        service_id: service.service_id,
        instance_id: service.instance_id,
        event_groups,
    };
    for ecu in ecus.iter_mut() {
        let ecu_id = EcuId(ecu.key.id);
        if !selected.contains(&ecu_id) {
            continue;
        }
        for service in &project.comm.someip_services {
            if service.provider == Some(ecu_id) {
                ecu.provided_services.push(port(service, vec![]));
            }
            for consumer in &service.consumers {
                if consumer.ecu == ecu_id {
                    ecu.required_services
                        .push(port(service, consumer.event_groups.clone()));
                }
            }
        }
        ecu.provided_services
            .sort_by(|left, right| left.name.cmp(&right.name));
        ecu.required_services
            .sort_by(|left, right| left.name.cmp(&right.name));
        ecu.provided_services
            .dedup_by(|left, right| left.name == right.name);
        ecu.required_services.dedup_by(|left, right| {
            left.name == right.name && left.event_groups == right.event_groups
        });
    }
}

fn service_exports(project: &Project) -> Vec<ExportService> {
    project
        .comm
        .someip_services
        .iter()
        .map(|service| ExportService {
            name: service.name.clone(),
            service_id: service.service_id,
            instance_id: service.instance_id,
            major_version: service.major_version,
            minor_version: service.minor_version,
            provider: service
                .provider
                .and_then(|id| project.comm.ecu(id))
                .map(|ecu| ecu.name.clone()),
            event_groups: service.event_groups.len(),
            events: service
                .event_groups
                .iter()
                .map(|group| group.events.len())
                .sum(),
            fields: service.fields.len(),
            consumers: service.consumers.len(),
            methods: service.methods.len(),
            arguments: service
                .methods
                .iter()
                .map(|method| method.arguments.len())
                .sum(),
            exported: !service.methods.is_empty()
                || service
                    .fields
                    .iter()
                    .any(|field| field.getter_id.is_some() || field.setter_id.is_some()),
        })
        .collect()
}

fn gateway_routes(project: &Project) -> Vec<ExportGatewayRoute> {
    let comm = &project.comm;
    comm.gateway_routes
        .iter()
        .map(|route| {
            let pdu = |id: PduId| {
                comm.pdu(id)
                    .map(|pdu| pdu.name.clone())
                    .unwrap_or_else(|| format!("#{}", id.get()))
            };
            let network = |id: NetworkId| {
                comm.network(id)
                    .map(|network| network.name.clone())
                    .unwrap_or_else(|| format!("#{}", id.get()))
            };
            ExportGatewayRoute {
                gateway: comm
                    .ecu(route.gateway)
                    .map(|ecu| ecu.name.clone())
                    .unwrap_or_else(|| format!("#{}", route.gateway.get())),
                source_network: network(route.source_network),
                source_pdu: pdu(route.source_pdu),
                source_cycle_ms: comm.frame_cycle_on(route.source_pdu, route.source_network),
                target_network: network(route.target_network),
                target_pdu: pdu(route.target_pdu),
                target_cycle_ms: comm.frame_cycle_on(route.target_pdu, route.target_network),
                signal_mappings: route.signal_mappings.len(),
            }
        })
        .collect()
}

/// The port map follows the same signal-to-PDU path as generation, including
/// container/multiplexed/secured parents and signal-level sender overrides.
fn ecu_ports(project: &Project, selected: &[EcuId], plan: &ExportPlan) -> Vec<ExportEcuPorts> {
    let exported: std::collections::HashSet<Key> =
        plan.elements.iter().map(|item| item.key).collect();
    let mut out = Vec::with_capacity(selected.len());
    for ecu in selected {
        let Some(ecu_row) = project.comm.ecu(*ecu) else {
            continue;
        };
        let mut sent = BTreeMap::new();
        let mut received = BTreeMap::new();
        let mut missing = vec![];
        for signal in &project.comm.signals {
            let is_sender = port_senders(&project.comm, signal).contains(ecu);
            let is_receiver = port_receivers(&project.comm, signal).contains(ecu);
            if !is_sender && !is_receiver {
                continue;
            }
            let Some(element) = project
                .model
                .elements
                .iter()
                .find(|element| element.source_signal == Some(signal.id))
            else {
                missing.push(ExportMissing {
                    key: Key::new(Kind::Signal, signal.id),
                    name: signal.name.clone(),
                    reason: if signal.duplicate_of.is_some() && project.rules.skip_duplicate_signals
                    {
                        "Skipped duplicate".into()
                    } else {
                        "No generated data element".into()
                    },
                });
                continue;
            };
            let Some(interface) = project.model.interface(element.interface_id) else {
                continue;
            };
            let is_exported = exported.contains(&Key::new(Kind::DataElement, element.id));
            if is_sender {
                add_port(&mut sent, interface, element, is_exported);
            }
            if is_receiver {
                add_port(&mut received, interface, element, is_exported);
            }
        }
        missing.sort_by(|left, right| left.name.cmp(&right.name));
        out.push(ExportEcuPorts {
            key: Key::new(Kind::Ecu, ecu.get()),
            name: ecu_row.name.clone(),
            sent: finish_ports(sent),
            received: finish_ports(received),
            provided_services: vec![],
            required_services: vec![],
            missing,
        });
    }
    out
}

struct PortDraft {
    name: String,
    package: String,
    elements: std::collections::BTreeSet<String>,
    exported: bool,
}

fn add_port(
    ports: &mut BTreeMap<InterfaceId, PortDraft>,
    interface: &Interface,
    element: &DataElement,
    exported: bool,
) {
    let port = ports.entry(interface.id).or_insert_with(|| PortDraft {
        name: interface.name.clone(),
        package: interface.package.clone(),
        elements: std::collections::BTreeSet::new(),
        exported: false,
    });
    port.elements.insert(element.name.clone());
    port.exported |= exported;
}

fn finish_ports(ports: BTreeMap<InterfaceId, PortDraft>) -> Vec<ExportPort> {
    let mut ports: Vec<ExportPort> = ports
        .into_iter()
        .map(|(id, draft)| ExportPort {
            key: Key::new(Kind::Interface, id),
            name: draft.name,
            package: draft.package,
            elements: draft.elements.into_iter().collect(),
            exported: draft.exported,
        })
        .collect();
    ports.sort_by(|left, right| left.name.cmp(&right.name));
    ports
}

fn pdu_chain(comm: &Comm, pdu_id: PduId) -> Vec<PduId> {
    let mut chain = vec![pdu_id];
    let mut current = pdu_id;
    while let Some(parent) = comm
        .secured_parent(current)
        .or_else(|| comm.multiplexed_parent(current))
        .or_else(|| comm.pdu_container(current))
    {
        if chain.contains(&parent) {
            break;
        }
        chain.push(parent);
        current = parent;
    }
    chain
}

fn port_senders(comm: &Comm, signal: &Signal) -> Vec<EcuId> {
    let overrides = comm.signal_relation_senders(signal.id);
    if !overrides.is_empty() {
        return overrides;
    }
    let Some(pdu_id) = comm.pdu_of(signal.id) else {
        return vec![];
    };
    let chain = pdu_chain(comm, pdu_id);
    let root = *chain.last().unwrap_or(&pdu_id);
    let mut senders = comm.pdu_senders(root);
    if senders.is_empty() {
        senders = chain
            .iter()
            .filter_map(|id| comm.carrying_frame(*id))
            .flat_map(|frame| comm.frame_relation_senders(frame))
            .collect();
    }
    senders.sort_unstable();
    senders.dedup();
    senders
}

fn port_receivers(comm: &Comm, signal: &Signal) -> Vec<EcuId> {
    let Some(pdu_id) = comm.pdu_of(signal.id) else {
        return vec![];
    };
    let chain = pdu_chain(comm, pdu_id);
    let root = *chain.last().unwrap_or(&pdu_id);
    let mut receivers = comm.pdu_receivers(root);
    receivers.sort_unstable();
    receivers.dedup();
    receivers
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
