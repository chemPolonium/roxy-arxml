//! Compare a supplier file with the current master matrix without changing it.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Comm, EcuId, NetworkId, Project, SocketAddressId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum SupplierDiffStatus {
    Added,
    Changed,
    Missing,
    Conflict,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct SupplierDiffRow {
    pub kind: String,
    pub name: String,
    pub status: SupplierDiffStatus,
    pub changes: Vec<String>,
    /// One row per changed field, so the operator can merge a subset. `mergeable`
    /// is false for fields the merge does not know how to apply (structure,
    /// resolved references, or whole-object-only kinds such as SoAd).
    pub fields: Vec<SupplierField>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct SupplierField {
    pub label: String,
    pub before: String,
    pub after: String,
    pub mergeable: bool,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct SupplierDiff {
    pub file: String,
    pub added: usize,
    pub changed: usize,
    pub missing: usize,
    pub conflicts: usize,
    pub unchanged: usize,
    pub rows: Vec<SupplierDiffRow>,
}

impl SupplierDiff {
    pub fn headline(&self) -> String {
        format!(
            "Supplier file {}: {} added, {} changed, {} conflict(s), {} missing, {} unchanged.",
            self.file, self.added, self.changed, self.conflicts, self.missing, self.unchanged
        )
    }
}

/// Object-level differences between the master matrix and a parsed supplier
/// file. Matching is by object kind and short name; field rows are ordered so
/// the UI can show stable changes.
pub fn compare(project: &Project, next: &Comm, file: &str) -> SupplierDiff {
    let current = &project.comm;
    let mut report = SupplierDiff {
        file: file.to_string(),
        ..Default::default()
    };
    compare_entries(
        "ECU",
        entries(
            &current.ecus,
            |ecu| ecu.name.clone(),
            |ecu| vec![("MAC".into(), value(ecu.ethernet_mac.clone()))],
        ),
        entries(
            &next.ecus,
            |ecu| ecu.name.clone(),
            |ecu| vec![("MAC".into(), value(ecu.ethernet_mac.clone()))],
        ),
        &mut report,
    );
    compare_entries(
        "Network",
        entries(
            &current.networks,
            |network| network.name.clone(),
            |network| {
                vec![
                    ("Medium".into(), network.medium.clone()),
                    ("Cluster".into(), network.cluster.clone()),
                    ("CAN FD".into(), flag(network.can_fd)),
                    ("Data rate".into(), value(network.data_rate)),
                    (
                        "VLANs".into(),
                        list(network.vlans.iter().map(u16::to_string)),
                    ),
                    (
                        "PHY".into(),
                        value(
                            network
                                .physical_layer
                                .map(|layer| layer.label().to_string()),
                        ),
                    ),
                ]
            },
        ),
        entries(
            &next.networks,
            |network| network.name.clone(),
            |network| {
                vec![
                    ("Medium".into(), network.medium.clone()),
                    ("Cluster".into(), network.cluster.clone()),
                    ("CAN FD".into(), flag(network.can_fd)),
                    ("Data rate".into(), value(network.data_rate)),
                    (
                        "VLANs".into(),
                        list(network.vlans.iter().map(u16::to_string)),
                    ),
                    (
                        "PHY".into(),
                        value(
                            network
                                .physical_layer
                                .map(|layer| layer.label().to_string()),
                        ),
                    ),
                ]
            },
        ),
        &mut report,
    );
    compare_entries(
        "Frame",
        entries(
            &current.frames,
            |frame| frame.name.clone(),
            |frame| frame_fields(current, frame),
        ),
        entries(
            &next.frames,
            |frame| frame.name.clone(),
            |frame| frame_fields(next, frame),
        ),
        &mut report,
    );
    compare_entries(
        "PDU",
        entries(
            &current.pdus,
            |pdu| pdu.name.clone(),
            |pdu| pdu_fields(current, pdu),
        ),
        entries(
            &next.pdus,
            |pdu| pdu.name.clone(),
            |pdu| pdu_fields(next, pdu),
        ),
        &mut report,
    );
    compare_entries(
        "Signal",
        entries(
            &current.signals,
            |signal| signal.name.clone(),
            |signal| signal_fields(current, signal),
        ),
        entries(
            &next.signals,
            |signal| signal.name.clone(),
            |signal| signal_fields(next, signal),
        ),
        &mut report,
    );
    compare_entries(
        "SignalGroup",
        entries(
            &current.groups,
            |group| group.name.clone(),
            |group| {
                vec![(
                    "Members".into(),
                    list(
                        current
                            .group_members(group.id)
                            .into_iter()
                            .filter_map(|signal| current.signal(signal))
                            .map(|signal| signal.name.clone()),
                    ),
                )]
            },
        ),
        entries(
            &next.groups,
            |group| group.name.clone(),
            |group| {
                vec![(
                    "Members".into(),
                    list(
                        next.group_members(group.id)
                            .into_iter()
                            .filter_map(|signal| next.signal(signal))
                            .map(|signal| signal.name.clone()),
                    ),
                )]
            },
        ),
        &mut report,
    );
    compare_entries(
        "SocketAddress",
        entries(
            &current.socket_addresses,
            |socket| socket.name.clone(),
            |socket| socket_fields(current, socket),
        ),
        entries(
            &next.socket_addresses,
            |socket| socket.name.clone(),
            |socket| socket_fields(next, socket),
        ),
        &mut report,
    );
    compare_entries(
        "SoAdBundle",
        entries(
            &current.soad_bundles,
            |bundle| bundle.name.clone(),
            |bundle| bundle_fields(current, bundle),
        ),
        entries(
            &next.soad_bundles,
            |bundle| bundle.name.clone(),
            |bundle| bundle_fields(next, bundle),
        ),
        &mut report,
    );
    mark_conflicts(&mut report, current, next);
    report.rows.sort_by(|left, right| {
        left.kind
            .cmp(&right.kind)
            .then_with(|| left.name.cmp(&right.name))
    });
    report
}

fn mark_conflicts(report: &mut SupplierDiff, project: &Comm, incoming: &Comm) {
    for row in &mut report.rows {
        if row.status != SupplierDiffStatus::Changed {
            continue;
        }
        if let Some(reason) = conflict_reason(project, incoming, &row.kind, &row.name) {
            row.status = SupplierDiffStatus::Conflict;
            row.changes.push(reason);
        }
    }
    report.changed = report
        .rows
        .iter()
        .filter(|row| row.status == SupplierDiffStatus::Changed)
        .count();
    report.conflicts = report
        .rows
        .iter()
        .filter(|row| row.status == SupplierDiffStatus::Conflict)
        .count();
}

fn conflict_reason(project: &Comm, incoming: &Comm, kind: &str, name: &str) -> Option<String> {
    match kind {
        "PDU" => {
            let current = project.pdus.iter().find(|pdu| pdu.name == name)?;
            let next = incoming.pdus.iter().find(|pdu| pdu.name == name)?;
            if current.kind != next.kind {
                return Some("Conflict: changing PDU kind requires manual review.".into());
            }
            if !crate::supplier_merge::same_pdu_structure(project, incoming, current.id, next.id) {
                return Some(
                    "Conflict: container/multiplexed/secured structure changes require manual review."
                        .into(),
                );
            }
            None
        }
        "Signal" => {
            let next = incoming.signals.iter().find(|signal| signal.name == name)?;
            let mapping = incoming.isignal_pdu_mapping(next.id)?;
            let pdu = incoming.pdu(mapping.pdu)?;
            if !project.pdus.iter().any(|item| item.name == pdu.name) {
                return Some(format!(
                    "Conflict: PDU {} does not exist in the master matrix.",
                    pdu.name
                ));
            }
            if let Some(method) = next
                .compu_method
                .and_then(|id| incoming.compu_methods.iter().find(|method| method.id == id))
                && !project
                    .compu_methods
                    .iter()
                    .any(|item| item.name == method.name)
            {
                return Some(format!(
                    "Conflict: CompuMethod {} does not exist in the master matrix.",
                    method.name
                ));
            }
            None
        }
        "Frame" => {
            let next = incoming.frames.iter().find(|frame| frame.name == name)?;
            let network = incoming.network(next.network)?;
            (!project
                .networks
                .iter()
                .any(|item| item.name == network.name))
            .then(|| {
                format!(
                    "Conflict: network {} does not exist in the master matrix.",
                    network.name
                )
            })
        }
        "SignalGroup" => {
            let next = incoming.groups.iter().find(|group| group.name == name)?;
            if let Some(signal) = incoming
                .group_members(next.id)
                .into_iter()
                .filter_map(|id| incoming.signal(id))
                .find(|signal| !project.signals.iter().any(|item| item.name == signal.name))
            {
                return Some(format!(
                    "Conflict: member signal {} does not exist in the master matrix.",
                    signal.name
                ));
            }
            incoming
                .group_relation_senders(next.id)
                .into_iter()
                .filter_map(|id| incoming.ecu(id))
                .find(|ecu| !project.ecus.iter().any(|item| item.name == ecu.name))
                .map(|ecu| {
                    format!(
                        "Conflict: sender ECU {} does not exist in the master matrix.",
                        ecu.name
                    )
                })
        }
        "SocketAddress" => {
            let next = incoming
                .socket_addresses
                .iter()
                .find(|socket| socket.name == name)?;
            if let Some(network) = next.network.and_then(|id| incoming.network(id))
                && !project
                    .networks
                    .iter()
                    .any(|item| item.name == network.name)
            {
                return Some(format!(
                    "Conflict: network {} does not exist in the master matrix.",
                    network.name
                ));
            }
            if let Some(ecu) = next.ecu.and_then(|id| incoming.ecu(id))
                && !project.ecus.iter().any(|item| item.name == ecu.name)
            {
                return Some(format!(
                    "Conflict: ECU {} does not exist in the master matrix.",
                    ecu.name
                ));
            }
            None
        }
        "SoAdBundle" => {
            let next = incoming
                .soad_bundles
                .iter()
                .find(|bundle| bundle.name == name)?;
            if let Some(network) = next.network.and_then(|id| incoming.network(id))
                && !project
                    .networks
                    .iter()
                    .any(|item| item.name == network.name)
            {
                return Some(format!(
                    "Conflict: network {} does not exist in the master matrix.",
                    network.name
                ));
            }
            for id in [next.client, next.server].into_iter().flatten() {
                if let Some(socket) = incoming.socket_address(id)
                    && !project
                        .socket_addresses
                        .iter()
                        .any(|item| item.name == socket.name)
                {
                    return Some(format!(
                        "Conflict: socket {} does not exist in the master matrix.",
                        socket.name
                    ));
                }
            }
            if let Some(pdu) = next
                .pdus
                .iter()
                .filter_map(|route| incoming.pdu(route.pdu))
                .find(|pdu| !project.pdus.iter().any(|item| item.name == pdu.name))
            {
                return Some(format!(
                    "Conflict: route PDU {} does not exist in the master matrix.",
                    pdu.name
                ));
            }
            None
        }
        _ => None,
    }
}

fn frame_fields(comm: &Comm, frame: &crate::model::Frame) -> Vec<(String, String)> {
    let mut fields = vec![
        ("Network".into(), network_name(comm, Some(frame.network))),
        ("Length".into(), frame.length.to_string()),
        ("CAN ID".into(), format!("0x{:X}", frame.can_id)),
        ("Extended".into(), flag(frame.extended)),
        ("CAN FD".into(), flag(frame.can_fd)),
        ("Cycle".into(), value(frame.cycle_ms)),
        ("VLAN".into(), value(frame.vlan_id)),
        (
            "Senders".into(),
            list(
                comm.frame_senders(frame.id)
                    .into_iter()
                    .map(|ecu| ecu_name(comm, Some(ecu))),
            ),
        ),
        (
            "Receivers".into(),
            list(
                comm.frame_receivers(frame.id)
                    .into_iter()
                    .map(|ecu| ecu_name(comm, Some(ecu))),
            ),
        ),
    ];
    if let Some(flexray) = &frame.flexray {
        fields.extend([
            ("FlexRay slot".into(), flexray.slot_id.to_string()),
            ("Base cycle".into(), flexray.base_cycle.to_string()),
            (
                "Cycle repetition".into(),
                flexray.cycle_repetition.to_string(),
            ),
            (
                "FlexRay channel".into(),
                flexray.channel.label().to_string(),
            ),
            ("Payload preamble".into(), flag(flexray.payload_preamble)),
            ("Message ID".into(), value(flexray.message_id)),
        ]);
    }
    fields
}

fn pdu_fields(comm: &Comm, pdu: &crate::model::Pdu) -> Vec<(String, String)> {
    vec![
        ("Length".into(), pdu.length.to_string()),
        ("Kind".into(), format!("{:?}", pdu.kind)),
        (
            "Senders".into(),
            list(
                comm.pdu_senders(pdu.id)
                    .into_iter()
                    .map(|ecu| ecu_name(comm, Some(ecu))),
            ),
        ),
        (
            "Receivers".into(),
            list(
                comm.pdu_relation_receivers(pdu.id)
                    .into_iter()
                    .map(|ecu| ecu_name(comm, Some(ecu))),
            ),
        ),
        (
            "Contained".into(),
            list(
                comm.container_pdus(pdu.id)
                    .into_iter()
                    .map(|child| child.name.clone()),
            ),
        ),
        (
            "Multiplexed".into(),
            list(
                comm.multiplexed_parts(pdu.id)
                    .into_iter()
                    .filter_map(|part| comm.pdu(part.part))
                    .map(|child| child.name.clone()),
            ),
        ),
        (
            "Secured payload".into(),
            comm.secured_payload(pdu.id)
                .and_then(|id| comm.pdu(id))
                .map(|payload| payload.name.clone())
                .unwrap_or_else(|| "—".into()),
        ),
    ]
}

fn signal_fields(comm: &Comm, signal: &crate::model::Signal) -> Vec<(String, String)> {
    let mapping = comm.isignal_pdu_mapping(signal.id);
    vec![
        (
            "PDU".into(),
            mapping
                .and_then(|mapping| comm.pdu(mapping.pdu))
                .map(|pdu| pdu.name.clone())
                .unwrap_or_else(|| "—".into()),
        ),
        (
            "Start bit".into(),
            mapping
                .map(|mapping| mapping.start_bit.to_string())
                .unwrap_or_default(),
        ),
        ("Length".into(), signal.length.to_string()),
        ("Signed".into(), flag(signal.signed)),
        (
            "Byte order".into(),
            mapping
                .map(|mapping| mapping.byte_order.label().to_string())
                .unwrap_or_default(),
        ),
        ("Factor".into(), number(signal.factor)),
        ("Offset".into(), number(signal.offset)),
        ("Min".into(), value(signal.min)),
        ("Max".into(), value(signal.max)),
        (
            "Open min/max".into(),
            format!("{}/{}", signal.min_open, signal.max_open),
        ),
        ("Unit".into(), value(signal.unit.clone())),
        ("Init value".into(), value(signal.init_value)),
        ("Value labels".into(), signal.values.len().to_string()),
        (
            "Base type".into(),
            signal
                .base_type
                .and_then(|id| comm.base_type(id))
                .map(|base| base.name.clone())
                .unwrap_or_else(|| "—".into()),
        ),
        (
            "Compu method".into(),
            signal
                .compu_method
                .and_then(|id| comm.compu_methods.iter().find(|method| method.id == id))
                .map(|method| method.name.clone())
                .unwrap_or_else(|| "—".into()),
        ),
        (
            "Update bit".into(),
            mapping
                .and_then(|mapping| mapping.update_bit)
                .map(|bit| bit.to_string())
                .unwrap_or_else(|| "—".into()),
        ),
        (
            "System signal".into(),
            signal
                .system_signal
                .and_then(|id| comm.system_signal(id))
                .map(|system| system.name.clone())
                .unwrap_or_else(|| "—".into()),
        ),
    ]
}

fn socket_fields(comm: &Comm, socket: &crate::model::SocketAddress) -> Vec<(String, String)> {
    vec![
        ("Network".into(), network_name(comm, socket.network)),
        ("VLAN".into(), value(socket.vlan_id)),
        ("ECU".into(), ecu_name(comm, socket.ecu)),
        ("Endpoint".into(), value(socket.endpoint.clone())),
        ("IPv4".into(), value(socket.ip_address.clone())),
        ("Mask".into(), value(socket.network_mask.clone())),
        ("Source".into(), value(socket.address_source.clone())),
        ("Gateway".into(), value(socket.default_gateway.clone())),
        ("Transport".into(), socket.transport.clone()),
        ("Port".into(), value(socket.port)),
        (
            "Provided".into(),
            list(socket.provided_services.iter().cloned()),
        ),
        (
            "Consumed".into(),
            list(socket.consumed_services.iter().cloned()),
        ),
    ]
}

fn bundle_fields(comm: &Comm, bundle: &crate::model::SoAdBundle) -> Vec<(String, String)> {
    vec![
        ("Network".into(), network_name(comm, bundle.network)),
        ("VLAN".into(), value(bundle.vlan_id)),
        ("Client".into(), socket_name(comm, bundle.client)),
        ("Server".into(), socket_name(comm, bundle.server)),
        (
            "Routes".into(),
            list(bundle.pdus.iter().map(|route| {
                let pdu = comm
                    .pdu(route.pdu)
                    .map(|pdu| pdu.name.clone())
                    .unwrap_or_else(|| format!("PDU#{}", route.pdu.get()));
                let header = route
                    .header_id
                    .map(|header| format!("header {header}"))
                    .unwrap_or_else(|| "no header".into());
                let groups = if route.routing_groups.is_empty() {
                    "no groups".into()
                } else {
                    route.routing_groups.join(", ")
                };
                format!("{pdu} / {header} / {groups}")
            })),
        ),
    ]
}

fn entries<T>(
    items: &[T],
    name: impl Fn(&T) -> String,
    fields: impl Fn(&T) -> Vec<(String, String)>,
) -> BTreeMap<String, Vec<(String, String)>> {
    items
        .iter()
        .map(|item| (name(item), fields(item)))
        .collect()
}

fn compare_entries(
    kind: &str,
    current: BTreeMap<String, Vec<(String, String)>>,
    next: BTreeMap<String, Vec<(String, String)>>,
    report: &mut SupplierDiff,
) {
    let names: BTreeSet<&String> = current.keys().chain(next.keys()).collect();
    for name in names {
        match (current.get(name), next.get(name)) {
            (None, Some(_)) => {
                report.added += 1;
                report.rows.push(SupplierDiffRow {
                    kind: kind.into(),
                    name: name.clone(),
                    status: SupplierDiffStatus::Added,
                    changes: vec![],
                    fields: vec![],
                });
            }
            (Some(_), None) => {
                report.missing += 1;
                report.rows.push(SupplierDiffRow {
                    kind: kind.into(),
                    name: name.clone(),
                    status: SupplierDiffStatus::Missing,
                    changes: vec![],
                    fields: vec![],
                });
            }
            (Some(left), Some(right)) => {
                let left: BTreeMap<&str, &str> = left
                    .iter()
                    .map(|(field, value)| (field.as_str(), value.as_str()))
                    .collect();
                let right: BTreeMap<&str, &str> = right
                    .iter()
                    .map(|(field, value)| (field.as_str(), value.as_str()))
                    .collect();
                let mut changes = vec![];
                let mut fields = vec![];
                for field in left.keys().chain(right.keys()).collect::<BTreeSet<_>>() {
                    let before = left.get(field).copied().unwrap_or("—");
                    let after = right.get(field).copied().unwrap_or("—");
                    if before == after {
                        continue;
                    }
                    changes.push(format!("{field}: {before} → {after}"));
                    fields.push(SupplierField {
                        label: (*field).to_string(),
                        before: before.to_string(),
                        after: after.to_string(),
                        mergeable: field_is_mergeable(kind, field),
                    });
                }
                if changes.is_empty() {
                    report.unchanged += 1;
                } else {
                    report.changed += 1;
                    report.rows.push(SupplierDiffRow {
                        kind: kind.into(),
                        name: name.clone(),
                        status: SupplierDiffStatus::Changed,
                        changes,
                        fields,
                    });
                }
            }
            (None, None) => {}
        }
    }
}

/// Fields the merge can apply on their own. Structure, cross-object lists and
/// whole-object kinds stay whole-object: selecting them would promise a partial
/// edit the matrix editor cannot validate.
fn field_is_mergeable(kind: &str, field: &str) -> bool {
    match kind {
        "ECU" => matches!(field, "MAC"),
        "Network" => matches!(
            field,
            "Medium" | "Cluster" | "CAN FD" | "Data rate" | "VLANs" | "PHY"
        ),
        "Frame" => matches!(
            field,
            "Network"
                | "Length"
                | "CAN ID"
                | "Extended"
                | "CAN FD"
                | "Cycle"
                | "VLAN"
                | "FlexRay slot"
                | "Base cycle"
                | "Cycle repetition"
                | "FlexRay channel"
                | "Payload preamble"
                | "Message ID"
        ),
        "PDU" => matches!(field, "Length" | "Senders" | "Receivers"),
        "Signal" => matches!(
            field,
            "PDU"
                | "Start bit"
                | "Length"
                | "Signed"
                | "Byte order"
                | "Factor"
                | "Offset"
                | "Min"
                | "Max"
                | "Open min/max"
                | "Unit"
                | "Init value"
                | "Value labels"
                | "Base type"
                | "Compu method"
                | "Update bit"
                | "System signal"
        ),
        "SignalGroup" => matches!(field, "Members"),
        // SoAd objects are applied through their own editors, not MatrixEdit;
        // their rows stay whole-object.
        _ => false,
    }
}

fn network_name(comm: &Comm, id: Option<NetworkId>) -> String {
    id.and_then(|id| comm.network(id))
        .map(|network| network.name.clone())
        .unwrap_or_else(|| "—".into())
}

fn ecu_name(comm: &Comm, id: Option<EcuId>) -> String {
    id.and_then(|id| comm.ecu(id))
        .map(|ecu| ecu.name.clone())
        .unwrap_or_else(|| "—".into())
}

fn socket_name(comm: &Comm, id: Option<SocketAddressId>) -> String {
    id.and_then(|id| comm.socket_address(id))
        .map(|socket| socket.name.clone())
        .unwrap_or_else(|| "—".into())
}

fn flag(value: bool) -> String {
    if value { "yes" } else { "no" }.into()
}

fn value<T: ToString>(value: Option<T>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "—".into())
}

fn number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

fn list(values: impl IntoIterator<Item = String>) -> String {
    // Sender/receiver/service lists are sets: the master and a re-imported file
    // can order the same members differently, which must not look like a change.
    let mut values: Vec<String> = values.into_iter().collect();
    values.sort();
    if values.is_empty() {
        "—".into()
    } else {
        values.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arxml::Import;

    fn read(text: &str) -> Import {
        crate::arxml::parse_all(&[("supplier.arxml".to_string(), text.to_string())])
            .expect("parse the supplier matrix")
    }

    fn matrix(ecus: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>{ecus}</ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING>
          <SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/S</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#
        )
    }

    fn ecu(name: &str, mac: &str) -> String {
        format!(
            r#"<ECU-INSTANCE><SHORT-NAME>{name}</SHORT-NAME>
              <COMM-CONTROLLERS><ETHERNET-COMMUNICATION-CONTROLLER>
                <SHORT-NAME>{name}Eth</SHORT-NAME>
                <MAC-UNICAST-ADDRESS>{mac}</MAC-UNICAST-ADDRESS>
              </ETHERNET-COMMUNICATION-CONTROLLER></COMM-CONTROLLERS>
            </ECU-INSTANCE>"#
        )
    }

    #[test]
    fn supplier_diff_names_added_changed_and_missing_objects() {
        let current = read(&matrix(&format!(
            "{}{}",
            ecu("E1", "02:00:00:00:00:01"),
            ecu("E2", "02:00:00:00:00:02")
        )));
        let incoming = read(&matrix(&format!(
            "{}{}",
            ecu("E1", "02:00:00:00:00:0A"),
            ecu("E3", "02:00:00:00:00:03")
        )));
        let project = Project {
            comm: current.comm,
            ..Default::default()
        };
        let report = compare(&project, &incoming.comm, "supplier.arxml");
        assert_eq!((report.added, report.changed, report.missing), (1, 1, 1));
        let rows: Vec<(&str, &str, SupplierDiffStatus)> = report
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row.kind.as_str(), row.status))
            .collect();
        assert!(rows.contains(&("E1", "ECU", SupplierDiffStatus::Changed)));
        assert!(rows.contains(&("E2", "ECU", SupplierDiffStatus::Missing)));
        assert!(rows.contains(&("E3", "ECU", SupplierDiffStatus::Added)));
        let changed = report
            .rows
            .iter()
            .find(|row| row.name == "E1")
            .expect("the changed ECU");
        assert!(
            changed
                .changes
                .iter()
                .any(|change| change.contains("02:00:00:00:00:0A")),
            "{changed:?}"
        );
        let mac = changed
            .fields
            .iter()
            .find(|field| field.label == "MAC")
            .expect("the changed MAC is a field row");
        assert!(mac.mergeable, "the MAC can be merged on its own");
        assert_eq!(mac.before, "02:00:00:00:00:01");
        assert_eq!(mac.after, "02:00:00:00:00:0A");
        assert!(
            report
                .rows
                .iter()
                .all(|row| row.fields.is_empty() || row.status == SupplierDiffStatus::Changed),
            "only changed rows carry mergeable field rows"
        );
        assert!(
            report.unchanged >= 2,
            "the identical signal and PDU are unchanged"
        );
    }

    #[test]
    fn comparing_the_same_matrix_reports_no_changes() {
        let import = read(&matrix(&ecu("E1", "02:00:00:00:00:01")));
        let project = Project {
            comm: import.comm.clone(),
            ..Default::default()
        };
        let report = compare(&project, &import.comm, "supplier.arxml");
        assert_eq!((report.added, report.changed, report.missing), (0, 0, 0));
        assert!(report.rows.is_empty());
        assert!(report.unchanged > 0);
    }
}

#[cfg(test)]
mod conflict_tests {
    use super::*;
    use crate::model::{CompuMethod, CompuMethodCategory, CompuMethodId};

    fn read(text: &str) -> crate::arxml::Import {
        crate::arxml::parse_all(&[("supplier.arxml".to_string(), text.to_string())])
            .expect("parse the supplier matrix")
    }

    fn matrix() -> String {
        r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>E1</SHORT-NAME></ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING>
          <SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/S</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#
            .to_string()
    }

    #[test]
    fn an_unmappable_encoding_change_is_a_conflict_not_a_plain_change() {
        let current = read(&matrix());
        let mut incoming = read(&matrix());
        let method = CompuMethod {
            id: CompuMethodId(99),
            name: "SupplierEncoding".into(),
            category: CompuMethodCategory::Linear,
            unit: None,
            factor: 2.0,
            offset: 0.0,
            values: vec![],
        };
        incoming.comm.compu_methods.push(method.clone());
        let signal = incoming.comm.signals.first_mut().expect("signal");
        signal.compu_method = Some(method.id);
        signal.factor = 2.0;
        let project = Project {
            comm: current.comm,
            ..Default::default()
        };
        let report = compare(&project, &incoming.comm, "supplier.arxml");
        let row = report
            .rows
            .iter()
            .find(|row| row.kind == "Signal" && row.name == "S")
            .expect("the signal row");
        assert_eq!(row.status, SupplierDiffStatus::Conflict, "{row:?}");
        assert_eq!((report.changed, report.conflicts), (0, 1));
        assert!(
            row.changes
                .iter()
                .any(|change| change.contains("CompuMethod SupplierEncoding")),
            "{row:?}"
        );
    }
}
