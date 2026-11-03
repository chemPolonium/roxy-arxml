//! A compact baseline of the generated interface model.
//!
//! The baseline is captured when ARXML is exported (or explicitly by the
//! operator) and compared with the current model. It answers the change-impact
//! question the matrix editor cannot: which interfaces, data elements or type
//! references changed since the last handoff, before another file is exported.

use std::collections::BTreeMap;

use super::*;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MappingBaseline {
    pub stamp: String,
    pub interfaces: Vec<BaselineInterface>,
    #[serde(default)]
    pub ports: Vec<BaselinePort>,
    #[serde(default)]
    pub services: Vec<BaselineService>,
    #[serde(default)]
    pub communication: BaselineCommunication,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BaselineCommunication {
    pub signals: Vec<BaselineSignal>,
    pub frames: Vec<BaselineFrame>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaselineSignal {
    pub name: String,
    pub pdu: Option<String>,
    pub frame: Option<String>,
    pub network: Option<String>,
    pub length: u32,
    pub factor: f64,
    pub offset: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub unit: Option<String>,
    pub init_value: Option<f64>,
    pub base_type: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaselineFrame {
    pub name: String,
    pub network: Option<String>,
    pub length: u32,
    pub cycle_ms: Option<u32>,
    pub can_id: u32,
    pub senders: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BaselinePort {
    pub ecu: String,
    pub sent: Vec<String>,
    pub received: Vec<String>,
    #[serde(default)]
    pub provided_services: Vec<String>,
    #[serde(default)]
    pub required_services: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaselineService {
    pub name: String,
    pub service_id: u16,
    pub instance_id: u16,
    pub major_version: u8,
    pub minor_version: u32,
    pub provider: Option<String>,
    pub consumers: Vec<String>,
    pub operations: Vec<BaselineElement>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaselineInterface {
    pub id: u32,
    pub name: String,
    pub elements: Vec<BaselineElement>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaselineElement {
    pub name: String,
    pub type_name: Option<String>,
    pub source_signal: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum BaselineStatus {
    Added,
    Removed,
    Changed,
    Unchanged,
}

impl BaselineStatus {
    fn rank(self) -> u8 {
        match self {
            Self::Changed => 0,
            Self::Added => 1,
            Self::Removed => 2,
            Self::Unchanged => 3,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BaselineEntry {
    pub name: String,
    /// `Interface` or `Service`.
    pub kind: String,
    /// Present when the interface exists in the current model.
    pub key: Option<Key>,
    pub status: BaselineStatus,
    pub changes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BaselineDiff {
    pub stamp: String,
    pub baseline_interfaces: usize,
    pub current_interfaces: usize,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub unchanged: usize,
    pub ports_changed: usize,
    pub ports: Vec<PortChange>,
    pub baseline_services: usize,
    pub current_services: usize,
    pub services_added: usize,
    pub services_removed: usize,
    pub services_changed: usize,
    pub matrix_changed: usize,
    pub matrix_changes: Vec<MatrixChange>,
    pub entries: Vec<BaselineEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MatrixChange {
    pub name: String,
    pub kind: String,
    pub status: BaselineStatus,
    pub changes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PortChange {
    pub ecu: String,
    pub changes: Vec<String>,
}

pub fn capture(project: &Project) -> MappingBaseline {
    MappingBaseline {
        stamp: crate::stamp(),
        interfaces: interface_map(project).into_values().collect(),
        ports: port_map(project),
        services: service_map(project).into_values().collect(),
        communication: communication_map(project),
    }
}

impl MappingBaseline {
    pub fn diff(&self, project: &Project) -> BaselineDiff {
        let current = interface_map(project);
        let baseline: BTreeMap<&str, &BaselineInterface> = self
            .interfaces
            .iter()
            .map(|interface| (interface.name.as_str(), interface))
            .collect();
        let mut names: Vec<&str> = baseline
            .keys()
            .copied()
            .chain(current.keys().map(String::as_str))
            .collect();
        names.sort_unstable();
        names.dedup();
        let current_ports = port_map(project);
        let old_ports: BTreeMap<&str, &BaselinePort> = self
            .ports
            .iter()
            .map(|port| (port.ecu.as_str(), port))
            .collect();
        let new_ports: BTreeMap<&str, &BaselinePort> = current_ports
            .iter()
            .map(|port| (port.ecu.as_str(), port))
            .collect();
        let mut port_names: Vec<&str> = old_ports
            .keys()
            .copied()
            .chain(new_ports.keys().copied())
            .collect();
        port_names.sort_unstable();
        port_names.dedup();
        let mut ports = vec![];
        for ecu in port_names {
            let changes = port_changes(old_ports.get(ecu).copied(), new_ports.get(ecu).copied());
            if !changes.is_empty() {
                ports.push(PortChange {
                    ecu: ecu.to_string(),
                    changes,
                });
            }
        }
        let current_communication = communication_map(project);
        let mut matrix_changes = vec![];
        if !self.communication.signals.is_empty() || !self.communication.frames.is_empty() {
            let old_signals: BTreeMap<&str, &BaselineSignal> = self
                .communication
                .signals
                .iter()
                .map(|signal| (signal.name.as_str(), signal))
                .collect();
            let new_signals: BTreeMap<&str, &BaselineSignal> = current_communication
                .signals
                .iter()
                .map(|signal| (signal.name.as_str(), signal))
                .collect();
            let mut signal_names: Vec<&str> = old_signals
                .keys()
                .copied()
                .chain(new_signals.keys().copied())
                .collect();
            signal_names.sort_unstable();
            signal_names.dedup();
            for name in signal_names {
                let (status, changes) = signal_changes(
                    old_signals.get(name).copied(),
                    new_signals.get(name).copied(),
                );
                if status != BaselineStatus::Unchanged {
                    matrix_changes.push(MatrixChange {
                        name: name.to_string(),
                        kind: "Signal".into(),
                        status,
                        changes,
                    });
                }
            }
            let old_frames: BTreeMap<&str, &BaselineFrame> = self
                .communication
                .frames
                .iter()
                .map(|frame| (frame.name.as_str(), frame))
                .collect();
            let new_frames: BTreeMap<&str, &BaselineFrame> = current_communication
                .frames
                .iter()
                .map(|frame| (frame.name.as_str(), frame))
                .collect();
            let mut frame_names: Vec<&str> = old_frames
                .keys()
                .copied()
                .chain(new_frames.keys().copied())
                .collect();
            frame_names.sort_unstable();
            frame_names.dedup();
            for name in frame_names {
                let (status, changes) =
                    frame_changes(old_frames.get(name).copied(), new_frames.get(name).copied());
                if status != BaselineStatus::Unchanged {
                    matrix_changes.push(MatrixChange {
                        name: name.to_string(),
                        kind: "Frame".into(),
                        status,
                        changes,
                    });
                }
            }
            matrix_changes.sort_by(|left, right| {
                left.status
                    .rank()
                    .cmp(&right.status.rank())
                    .then_with(|| left.kind.cmp(&right.kind))
                    .then_with(|| left.name.cmp(&right.name))
            });
        }
        let mut entries = vec![];
        for name in names {
            let before = baseline.get(name).copied();
            let now = current.get(name);
            let (status, key, changes) = match (before, now) {
                (Some(before), Some(now)) => {
                    let changes = element_changes(before, now);
                    let status = if changes.is_empty() {
                        BaselineStatus::Unchanged
                    } else {
                        BaselineStatus::Changed
                    };
                    (status, Some(Key::new(Kind::Interface, now.id)), changes)
                }
                (Some(_), None) => (BaselineStatus::Removed, None, vec![]),
                (None, Some(now)) => (
                    BaselineStatus::Added,
                    Some(Key::new(Kind::Interface, now.id)),
                    vec![],
                ),
                (None, None) => continue,
            };
            entries.push(BaselineEntry {
                name: name.to_string(),
                kind: "Interface".into(),
                key,
                status,
                changes,
            });
        }
        let current_services = service_map(project);
        let old_services: BTreeMap<&str, &BaselineService> = self
            .services
            .iter()
            .map(|service| (service.name.as_str(), service))
            .collect();
        let mut service_names: Vec<&str> = old_services
            .keys()
            .copied()
            .chain(current_services.keys().map(String::as_str))
            .collect();
        service_names.sort_unstable();
        service_names.dedup();
        let mut services_added = 0;
        let mut services_removed = 0;
        let mut services_changed = 0;
        for name in service_names {
            let before = old_services.get(name).copied();
            let now = current_services.get(name);
            let (status, changes) = match (before, now) {
                (Some(before), Some(now)) => {
                    let changes = service_changes(before, now);
                    (
                        if changes.is_empty() {
                            BaselineStatus::Unchanged
                        } else {
                            BaselineStatus::Changed
                        },
                        changes,
                    )
                }
                (Some(_), None) => (BaselineStatus::Removed, vec![]),
                (None, Some(_)) => (BaselineStatus::Added, vec![]),
                (None, None) => continue,
            };
            match status {
                BaselineStatus::Added => services_added += 1,
                BaselineStatus::Removed => services_removed += 1,
                BaselineStatus::Changed => services_changed += 1,
                BaselineStatus::Unchanged => {}
            }
            entries.push(BaselineEntry {
                name: name.to_string(),
                kind: "Service".into(),
                key: None,
                status,
                changes,
            });
        }
        entries.sort_by(|left, right| {
            left.status
                .rank()
                .cmp(&right.status.rank())
                .then_with(|| left.kind.cmp(&right.kind))
                .then_with(|| left.name.cmp(&right.name))
        });
        let count = |wanted: BaselineStatus| {
            entries
                .iter()
                .filter(|entry| entry.kind == "Interface" && entry.status == wanted)
                .count()
        };
        BaselineDiff {
            stamp: self.stamp.clone(),
            baseline_interfaces: self.interfaces.len(),
            current_interfaces: current.len(),
            added: count(BaselineStatus::Added),
            removed: count(BaselineStatus::Removed),
            changed: count(BaselineStatus::Changed),
            unchanged: count(BaselineStatus::Unchanged),
            ports_changed: ports.len(),
            ports,
            baseline_services: self.services.len(),
            current_services: current_services.len(),
            services_added,
            services_removed,
            services_changed,
            matrix_changed: matrix_changes.len(),
            matrix_changes,
            entries,
        }
    }
}

fn port_map(project: &Project) -> Vec<BaselinePort> {
    let plan = super::plan_export(project);
    let mut ports: Vec<BaselinePort> = plan
        .ecus
        .iter()
        .map(|ecu| {
            let mut sent: Vec<String> = ecu.sent.iter().map(|port| port.name.clone()).collect();
            sent.sort();
            sent.dedup();
            let mut received: Vec<String> =
                ecu.received.iter().map(|port| port.name.clone()).collect();
            received.sort();
            received.dedup();
            let provided_services = ecu
                .provided_services
                .iter()
                .map(|port| port.name.clone())
                .collect();
            let required_services = ecu
                .required_services
                .iter()
                .map(|port| port.name.clone())
                .collect();
            BaselinePort {
                ecu: ecu.name.clone(),
                sent,
                received,
                provided_services,
                required_services,
            }
        })
        .collect();
    ports.sort_by(|left, right| left.ecu.cmp(&right.ecu));
    ports
}

fn port_changes(before: Option<&BaselinePort>, now: Option<&BaselinePort>) -> Vec<String> {
    let empty = BaselinePort::default();
    let before = before.unwrap_or(&empty);
    let now = now.unwrap_or(&empty);
    let mut changes = vec![];
    for (direction, old, new) in [
        ("Tx", &before.sent, &now.sent),
        ("Rx", &before.received, &now.received),
        ("Server", &before.provided_services, &now.provided_services),
        ("Client", &before.required_services, &now.required_services),
    ] {
        for name in new.iter().filter(|name| !old.contains(name)) {
            changes.push(format!("{direction} +{name}"));
        }
        for name in old.iter().filter(|name| !new.contains(name)) {
            changes.push(format!("{direction} -{name}"));
        }
    }
    changes.sort();
    changes
}

fn communication_map(project: &Project) -> BaselineCommunication {
    let signals = project
        .comm
        .signals
        .iter()
        .map(|signal| {
            let pdu = project.comm.pdu_of(signal.id);
            let frame = pdu.and_then(|id| project.comm.carrying_frame(id));
            let network = frame
                .and_then(|id| project.comm.frame(id))
                .and_then(|frame| project.comm.network(frame.network));
            BaselineSignal {
                name: signal.name.clone(),
                pdu: pdu
                    .and_then(|id| project.comm.pdu(id))
                    .map(|pdu| pdu.name.clone()),
                frame: frame
                    .and_then(|id| project.comm.frame(id))
                    .map(|frame| frame.name.clone()),
                network: network.map(|network| network.name.clone()),
                length: signal.length,
                factor: signal.factor,
                offset: signal.offset,
                min: signal.min,
                max: signal.max,
                unit: signal.unit.clone(),
                init_value: signal.init_value,
                base_type: signal
                    .base_type
                    .and_then(|id| project.comm.base_type(id))
                    .map(|base| base.name.clone()),
            }
        })
        .collect();
    let frames = project
        .comm
        .frames
        .iter()
        .map(|frame| {
            let mut senders: Vec<String> = project
                .comm
                .frame_relation_senders(frame.id)
                .into_iter()
                .filter_map(|id| project.comm.ecu(id))
                .map(|ecu| ecu.name.clone())
                .collect();
            senders.sort();
            BaselineFrame {
                name: frame.name.clone(),
                network: project
                    .comm
                    .network(frame.network)
                    .map(|network| network.name.clone()),
                length: frame.length,
                cycle_ms: frame.cycle_ms,
                can_id: frame.can_id,
                senders,
            }
        })
        .collect();
    BaselineCommunication { signals, frames }
}

fn signal_changes(
    before: Option<&BaselineSignal>,
    now: Option<&BaselineSignal>,
) -> (BaselineStatus, Vec<String>) {
    match (before, now) {
        (None, None) => (BaselineStatus::Unchanged, vec![]),
        (Some(_), None) => (BaselineStatus::Removed, vec![]),
        (None, Some(_)) => (BaselineStatus::Added, vec![]),
        (Some(before), Some(now)) => {
            let mut changes = vec![];
            change(&mut changes, "PDU", &before.pdu, &now.pdu);
            change(&mut changes, "Frame", &before.frame, &now.frame);
            change(&mut changes, "Network", &before.network, &now.network);
            if before.length != now.length {
                changes.push(format!("length {} → {}", before.length, now.length));
            }
            if before.factor != now.factor {
                changes.push(format!("factor {} → {}", before.factor, now.factor));
            }
            if before.offset != now.offset {
                changes.push(format!("offset {} → {}", before.offset, now.offset));
            }
            change(&mut changes, "minimum", &opt(before.min), &opt(now.min));
            change(&mut changes, "maximum", &opt(before.max), &opt(now.max));
            change(&mut changes, "unit", &before.unit, &now.unit);
            change(
                &mut changes,
                "initial value",
                &opt(before.init_value),
                &opt(now.init_value),
            );
            change(&mut changes, "base type", &before.base_type, &now.base_type);
            (
                if changes.is_empty() {
                    BaselineStatus::Unchanged
                } else {
                    BaselineStatus::Changed
                },
                changes,
            )
        }
    }
}

fn frame_changes(
    before: Option<&BaselineFrame>,
    now: Option<&BaselineFrame>,
) -> (BaselineStatus, Vec<String>) {
    match (before, now) {
        (None, None) => (BaselineStatus::Unchanged, vec![]),
        (Some(_), None) => (BaselineStatus::Removed, vec![]),
        (None, Some(_)) => (BaselineStatus::Added, vec![]),
        (Some(before), Some(now)) => {
            let mut changes = vec![];
            change(&mut changes, "network", &before.network, &now.network);
            if before.length != now.length {
                changes.push(format!("length {} → {}", before.length, now.length));
            }
            if before.cycle_ms != now.cycle_ms {
                changes.push(format!(
                    "cycle {} → {}",
                    opt_u32(before.cycle_ms),
                    opt_u32(now.cycle_ms)
                ));
            }
            if before.can_id != now.can_id {
                changes.push(format!("CAN ID 0x{:X} → 0x{:X}", before.can_id, now.can_id));
            }
            if before.senders != now.senders {
                changes.push(format!(
                    "senders {} → {}",
                    names_text(&before.senders),
                    names_text(&now.senders)
                ));
            }
            (
                if changes.is_empty() {
                    BaselineStatus::Unchanged
                } else {
                    BaselineStatus::Changed
                },
                changes,
            )
        }
    }
}

fn change<T: PartialEq + std::fmt::Display>(
    changes: &mut Vec<String>,
    label: &str,
    before: &Option<T>,
    now: &Option<T>,
) {
    if before != now {
        changes.push(format!(
            "{label} {} → {}",
            before
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| "—".into()),
            now.as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| "—".into())
        ));
    }
}

fn opt(value: Option<f64>) -> Option<String> {
    value.map(|value| value.to_string())
}

fn opt_u32(value: Option<u32>) -> String {
    value.map_or_else(|| "event".into(), |value| format!("{value} ms"))
}

fn names_text(names: &[String]) -> String {
    if names.is_empty() {
        "—".into()
    } else {
        names.join(", ")
    }
}

fn interface_map(project: &Project) -> BTreeMap<String, BaselineInterface> {
    project
        .model
        .interfaces
        .iter()
        .map(|interface| {
            let mut elements: Vec<BaselineElement> = interface
                .elements
                .iter()
                .filter_map(|id| project.model.element(*id))
                .map(|element| BaselineElement {
                    name: element.name.clone(),
                    type_name: element
                        .data_type
                        .and_then(|id| project.model.data_type(id))
                        .map(|data_type| data_type.name.clone()),
                    source_signal: element
                        .source_signal
                        .and_then(|id| project.comm.signal(id))
                        .map(|signal| signal.name.clone()),
                })
                .collect();
            elements.sort_by(|left, right| left.name.cmp(&right.name));
            (
                interface.name.clone(),
                BaselineInterface {
                    id: interface.id.get(),
                    name: interface.name.clone(),
                    elements,
                },
            )
        })
        .collect()
}

fn service_map(project: &Project) -> BTreeMap<String, BaselineService> {
    let type_name = |signal: Option<IsignalId>| {
        let signal = signal?;
        project
            .model
            .elements
            .iter()
            .find(|element| element.source_signal == Some(signal))
            .and_then(|element| element.data_type)
            .and_then(|id| project.model.data_type(id))
            .map(|data_type| data_type.name.clone())
    };
    let signature = |arguments: &[(String, Option<IsignalId>, &str)]| {
        arguments
            .iter()
            .map(|(name, signal, direction)| {
                format!(
                    "{direction} {name}:{}",
                    type_name(*signal).unwrap_or_else(|| "?".into())
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    project
        .comm
        .someip_services
        .iter()
        .filter_map(|service| {
            let mut operations = vec![];
            for method in &service.methods {
                let arguments = method
                    .arguments
                    .iter()
                    .map(|argument| {
                        (
                            argument.name.clone(),
                            argument.signal,
                            match argument.direction {
                                crate::model::SomeIpArgumentDirection::In => "IN",
                                crate::model::SomeIpArgumentDirection::Out => "OUT",
                                crate::model::SomeIpArgumentDirection::InOut => "INOUT",
                            },
                        )
                    })
                    .collect::<Vec<_>>();
                operations.push(BaselineElement {
                    name: method.name.clone(),
                    type_name: Some(signature(&arguments)),
                    source_signal: None,
                });
            }
            for field in &service.fields {
                if field.getter_id.is_some() {
                    operations.push(BaselineElement {
                        name: format!("Get{}", field.name),
                        type_name: Some(signature(&[(field.name.clone(), field.signal, "OUT")])),
                        source_signal: None,
                    });
                }
                if field.setter_id.is_some() {
                    operations.push(BaselineElement {
                        name: format!("Set{}", field.name),
                        type_name: Some(signature(&[(field.name.clone(), field.signal, "IN")])),
                        source_signal: None,
                    });
                }
            }
            if operations.is_empty() {
                return None;
            }
            operations.sort_by(|left, right| left.name.cmp(&right.name));
            let mut consumers = service
                .consumers
                .iter()
                .map(|consumer| {
                    let ecu = project
                        .comm
                        .ecu(consumer.ecu)
                        .map(|ecu| ecu.name.clone())
                        .unwrap_or_else(|| format!("#{}", consumer.ecu.get()));
                    if consumer.event_groups.is_empty() {
                        ecu
                    } else {
                        format!("{ecu} · groups {:?}", consumer.event_groups)
                    }
                })
                .collect::<Vec<_>>();
            consumers.sort();
            Some((
                service.name.clone(),
                BaselineService {
                    name: service.name.clone(),
                    service_id: service.service_id,
                    instance_id: service.instance_id,
                    major_version: service.major_version,
                    minor_version: service.minor_version,
                    provider: service
                        .provider
                        .and_then(|id| project.comm.ecu(id))
                        .map(|ecu| ecu.name.clone()),
                    consumers,
                    operations,
                },
            ))
        })
        .collect()
}

fn service_changes(before: &BaselineService, now: &BaselineService) -> Vec<String> {
    let mut changes = vec![];
    if before.service_id != now.service_id || before.instance_id != now.instance_id {
        changes.push(format!(
            "service {} #{} → {} #{}",
            before.service_id, before.instance_id, now.service_id, now.instance_id
        ));
    }
    if (before.major_version, before.minor_version) != (now.major_version, now.minor_version) {
        changes.push(format!(
            "version {}.{} → {}.{}",
            before.major_version, before.minor_version, now.major_version, now.minor_version
        ));
    }
    change(&mut changes, "provider", &before.provider, &now.provider);
    if before.consumers != now.consumers {
        changes.push(format!(
            "consumers {} → {}",
            names_text(&before.consumers),
            names_text(&now.consumers)
        ));
    }
    let old: BTreeMap<&str, &BaselineElement> = before
        .operations
        .iter()
        .map(|operation| (operation.name.as_str(), operation))
        .collect();
    let new: BTreeMap<&str, &BaselineElement> = now
        .operations
        .iter()
        .map(|operation| (operation.name.as_str(), operation))
        .collect();
    let mut names: Vec<&str> = old.keys().copied().chain(new.keys().copied()).collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        match (old.get(name), new.get(name)) {
            (None, Some(_)) => changes.push(format!("operation {name} added")),
            (Some(_), None) => changes.push(format!("operation {name} removed")),
            (Some(old), Some(new)) if old.type_name != new.type_name => {
                changes.push(format!(
                    "operation {name} {} → {}",
                    old.type_name.as_deref().unwrap_or("—"),
                    new.type_name.as_deref().unwrap_or("—")
                ));
            }
            _ => {}
        }
    }
    changes
}

fn element_changes(before: &BaselineInterface, now: &BaselineInterface) -> Vec<String> {
    let old: BTreeMap<&str, &BaselineElement> = before
        .elements
        .iter()
        .map(|element| (element.name.as_str(), element))
        .collect();
    let new: BTreeMap<&str, &BaselineElement> = now
        .elements
        .iter()
        .map(|element| (element.name.as_str(), element))
        .collect();
    let mut names: Vec<&str> = old.keys().copied().chain(new.keys().copied()).collect();
    names.sort_unstable();
    names.dedup();
    let mut changes = vec![];
    for name in names {
        match (old.get(name), new.get(name)) {
            (None, Some(_)) => changes.push(format!("element {name} added")),
            (Some(_), None) => changes.push(format!("element {name} removed")),
            (Some(old), Some(new)) => {
                if old.type_name != new.type_name {
                    changes.push(format!(
                        "element {name} type {} → {}",
                        old.type_name.as_deref().unwrap_or("—"),
                        new.type_name.as_deref().unwrap_or("—")
                    ));
                }
                if old.source_signal != new.source_signal {
                    changes.push(format!(
                        "element {name} source {} → {}",
                        old.source_signal.as_deref().unwrap_or("—"),
                        new.source_signal.as_deref().unwrap_or("—")
                    ));
                }
            }
            (None, None) => {}
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mock, model};

    fn generated() -> Project {
        let mut project = mock::sample(None);
        model::apply_generation(&mut project);
        project
    }

    #[test]
    fn a_fresh_baseline_matches_the_generated_model() {
        let project = generated();
        let baseline = capture(&project);
        let diff = baseline.diff(&project);
        assert_eq!(diff.baseline_interfaces, project.model.interfaces.len());
        assert_eq!(diff.current_interfaces, project.model.interfaces.len());
        assert_eq!(diff.changed, 0);
        assert_eq!(diff.added, 0);
        assert_eq!(diff.removed, 0);
        assert_eq!(diff.unchanged, project.model.interfaces.len());
        assert_eq!(diff.matrix_changed, 0);
    }

    #[test]
    fn a_matrix_field_change_is_reported() {
        let mut project = generated();
        let baseline = capture(&project);
        let signal = project
            .comm
            .signals
            .iter_mut()
            .find(|signal| signal.name == "EngineSpeed")
            .expect("EngineSpeed");
        signal.factor = 2.0;
        let frame = project
            .comm
            .frames
            .iter_mut()
            .find(|frame| frame.name == "EngineStatus")
            .expect("EngineStatus");
        frame.cycle_ms = Some(20);
        let diff = baseline.diff(&project);
        assert!(diff.matrix_changed >= 2, "{diff:?}");
        let signal_change = diff
            .matrix_changes
            .iter()
            .find(|change| change.kind == "Signal" && change.name == "EngineSpeed")
            .expect("signal change");
        assert!(
            signal_change
                .changes
                .iter()
                .any(|change| change.contains("factor 1 → 2")),
            "{:?}",
            signal_change.changes
        );
        let frame_change = diff
            .matrix_changes
            .iter()
            .find(|change| change.kind == "Frame" && change.name == "EngineStatus")
            .expect("frame change");
        assert!(
            frame_change
                .changes
                .iter()
                .any(|change| change.contains("cycle 10 ms → 20 ms")),
            "{:?}",
            frame_change.changes
        );
    }

    #[test]
    fn a_changed_element_type_is_reported_as_change_impact() {
        let mut project = generated();
        let baseline = capture(&project);
        let interface = project.model.interfaces[0].name.clone();
        let element = project.model.interfaces[0]
            .elements
            .iter()
            .filter_map(|id| project.model.element(*id))
            .next()
            .expect("the interface has an element");
        let type_id = element.data_type.expect("the element has a type");
        let old_name = project
            .model
            .data_type(type_id)
            .expect("the type")
            .name
            .clone();
        if let Some(data_type) = project
            .model
            .types
            .iter_mut()
            .find(|item| item.id == type_id)
        {
            data_type.name = format!("{old_name}Changed");
        }
        let diff = baseline.diff(&project);
        assert_eq!(diff.changed, 1, "{diff:?}");
        let entry = diff
            .entries
            .iter()
            .find(|entry| entry.name == interface)
            .expect("the changed interface");
        assert!(
            entry
                .changes
                .iter()
                .any(|change| change.contains("type") && change.contains("Changed")),
            "{:?}",
            entry.changes
        );
    }

    #[test]
    fn a_changed_sender_is_reported_as_a_port_change() {
        let mut project = generated();
        let baseline = capture(&project);
        let receivers = project.comm.pdu_relation_receivers(PduId(0));
        project
            .comm
            .replace_pdu_ecus(PduId(0), &[EcuId(2)], &receivers);
        let diff = baseline.diff(&project);
        assert!(diff.ports_changed > 0, "{diff:?}");
        let engine = diff
            .ports
            .iter()
            .find(|port| port.ecu == "EngineControl")
            .expect("EngineControl lost its transmit port");
        assert!(
            engine
                .changes
                .iter()
                .any(|change| change == "Tx -EngineStatus"),
            "{:?}",
            engine.changes
        );
        let body = diff
            .ports
            .iter()
            .find(|port| port.ecu == "BodyControl")
            .expect("BodyControl gained a transmit port");
        assert!(
            body.changes
                .iter()
                .any(|change| change == "Tx +EngineStatus"),
            "{:?}",
            body.changes
        );
    }

    #[test]
    fn a_removed_interface_is_reported() {
        let mut project = generated();
        let baseline = capture(&project);
        project.model.interfaces.remove(0);
        let diff = baseline.diff(&project);
        assert_eq!(diff.removed, 1);
        assert!(
            diff.entries
                .iter()
                .any(|entry| entry.status == BaselineStatus::Removed)
        );
    }

    #[test]
    fn a_service_contract_change_is_in_the_baseline() {
        let mut project = crate::mock::sample(None);
        crate::model::apply_generation(&mut project);
        let baseline = capture(&project);
        project.comm.someip_services[0].minor_version += 1;
        let diff = baseline.diff(&project);
        assert_eq!(diff.services_changed, 1);
        let entry = diff
            .entries
            .iter()
            .find(|entry| entry.kind == "Service")
            .expect("the changed service");
        assert_eq!(entry.name, "CameraService");
        assert!(
            entry
                .changes
                .iter()
                .any(|change| change.contains("version"))
        );
    }

    #[test]
    fn service_ports_are_in_the_baseline_port_map() {
        let project = crate::mock::sample(None);
        let baseline = capture(&project);
        let camera = baseline
            .ports
            .iter()
            .find(|port| port.ecu == "CameraSensor")
            .expect("CameraSensor port");
        assert_eq!(camera.provided_services, vec!["CameraService"]);
        let safety = baseline
            .ports
            .iter()
            .find(|port| port.ecu == "SafetyController")
            .expect("SafetyController port");
        assert_eq!(safety.required_services, vec!["CameraService"]);
    }
}
