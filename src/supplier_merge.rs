//! Apply selected changed objects from a supplier file to the master matrix.

use crate::matrix::{self, MatrixEdit, SoAdBundleEdit, SoAdRouteEdit, SoAdSocketEdit};
use crate::model::{Comm, EcuId, Key, Kind, PduId, Project};

/// One row the operator selected in the supplier diff. `fields` names the
/// subset of changed fields to take; `None` takes the object as a whole.
#[derive(Clone, Debug)]
pub struct MergeTarget {
    pub kind: String,
    pub name: String,
    pub fields: Option<Vec<String>>,
}

/// Apply selected objects (or selected fields of them). The merge is
/// all-or-nothing; references are resolved by object name, and structural PDU
/// changes are refused because they need a manual review.
pub fn apply_changes(
    project: &mut Project,
    incoming: &Comm,
    targets: &[MergeTarget],
) -> Result<usize, String> {
    if targets.is_empty() {
        return Err("Select at least one changed object.".into());
    }
    let mut trial = project.clone();
    for target in targets {
        apply_one(&mut trial, incoming, target)
            .map_err(|reason| format!("{} {}: {reason}", target.kind, target.name))?;
    }
    *project = trial;
    project.matrix_edited = true;
    project.touch();
    Ok(targets.len())
}

/// Whether a field was selected. `None` means the whole object, so every field
/// is applied except the ones the merge refuses by construction.
fn picked(fields: Option<&[String]>, label: &str) -> bool {
    fields.is_none_or(|list| list.iter().any(|field| field == label))
}

/// Reject a field request the merge cannot carry out, before touching the
/// matrix. Keeping this check next to the edit makes an API caller and the
/// dialog fail the same way.
fn ensure_known(fields: Option<&[String]>, known: &[&str]) -> Result<(), String> {
    let Some(list) = fields else {
        return Ok(());
    };
    if list.is_empty() {
        return Err("Select at least one field.".into());
    }
    if let Some(field) = list.iter().find(|field| !known.contains(&field.as_str())) {
        return Err(format!("Field {field} cannot be merged on its own."));
    }
    Ok(())
}

fn apply_one(project: &mut Project, incoming: &Comm, target: &MergeTarget) -> Result<(), String> {
    let fields = target.fields.as_deref();
    match target.kind.as_str() {
        "ECU" => apply_ecu(project, incoming, &target.name, fields),
        "Network" => apply_network(project, incoming, &target.name, fields),
        "Frame" => apply_frame(project, incoming, &target.name, fields),
        "PDU" => apply_pdu(project, incoming, &target.name, fields),
        "Signal" => apply_signal(project, incoming, &target.name, fields),
        "SignalGroup" => apply_group(project, incoming, &target.name, fields),
        "SocketAddress" => apply_socket(project, incoming, &target.name, fields),
        "SoAdBundle" => apply_bundle(project, incoming, &target.name, fields),
        other => Err(format!("{other} cannot be merged automatically.")),
    }
}

fn apply_ecu(
    project: &mut Project,
    incoming: &Comm,
    name: &str,
    fields: Option<&[String]>,
) -> Result<(), String> {
    ensure_known(fields, &["MAC"])?;
    let current = project
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == name)
        .cloned()
        .ok_or_else(|| "not in the master matrix".to_string())?;
    let next = incoming
        .ecus
        .iter()
        .find(|ecu| ecu.name == name)
        .ok_or_else(|| "not in the supplier file".to_string())?;
    matrix::apply_edit(
        project,
        Key::new(Kind::Ecu, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            ethernet_mac: picked(fields, "MAC").then(|| next.ethernet_mac.clone()),
            ..Default::default()
        },
    )
}

fn apply_network(
    project: &mut Project,
    incoming: &Comm,
    name: &str,
    fields: Option<&[String]>,
) -> Result<(), String> {
    ensure_known(
        fields,
        &["Medium", "Cluster", "CAN FD", "Data rate", "VLANs", "PHY"],
    )?;
    let current = project
        .comm
        .networks
        .iter()
        .find(|network| network.name == name)
        .cloned()
        .ok_or_else(|| "not in the master matrix".to_string())?;
    let next = incoming
        .networks
        .iter()
        .find(|network| network.name == name)
        .ok_or_else(|| "not in the supplier file".to_string())?;
    matrix::apply_edit(
        project,
        Key::new(Kind::Network, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            medium: picked(fields, "Medium").then(|| next.medium.clone()),
            cluster: picked(fields, "Cluster").then(|| next.cluster.clone()),
            can_fd: picked(fields, "CAN FD").then_some(next.can_fd),
            data_rate: picked(fields, "Data rate").then_some(next.data_rate),
            vlans: picked(fields, "VLANs").then(|| next.vlans.clone()),
            physical_layer: picked(fields, "PHY").then_some(next.physical_layer),
            ..Default::default()
        },
    )
}

fn apply_frame(
    project: &mut Project,
    incoming: &Comm,
    name: &str,
    fields: Option<&[String]>,
) -> Result<(), String> {
    ensure_known(
        fields,
        &[
            "Network",
            "Length",
            "CAN ID",
            "Extended",
            "CAN FD",
            "Cycle",
            "VLAN",
            "FlexRay slot",
            "Base cycle",
            "Cycle repetition",
            "FlexRay channel",
            "Payload preamble",
            "Message ID",
        ],
    )?;
    let current = project
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == name)
        .cloned()
        .ok_or_else(|| "not in the master matrix".to_string())?;
    let next = incoming
        .frames
        .iter()
        .find(|frame| frame.name == name)
        .ok_or_else(|| "not in the supplier file".to_string())?;
    let network = if picked(fields, "Network") {
        let network_name = incoming
            .network(next.network)
            .map(|network| network.name.clone())
            .ok_or_else(|| "supplier frame network is missing".to_string())?;
        let network = project
            .comm
            .networks
            .iter()
            .find(|network| network.name == network_name)
            .ok_or_else(|| format!("network {network_name} is not in the master matrix"))?;
        Some(network.id.get())
    } else {
        None
    };
    let flexray_labels = [
        "FlexRay slot",
        "Base cycle",
        "Cycle repetition",
        "FlexRay channel",
        "Payload preamble",
        "Message ID",
    ];
    let flexray_picked =
        fields.is_none() || flexray_labels.iter().any(|label| picked(fields, label));
    let flexray_frame = if flexray_picked {
        match &next.flexray {
            Some(next_flexray) => {
                let mut value = current.flexray.clone().unwrap_or_default();
                if picked(fields, "FlexRay slot") {
                    value.slot_id = next_flexray.slot_id;
                }
                if picked(fields, "Base cycle") {
                    value.base_cycle = next_flexray.base_cycle;
                }
                if picked(fields, "Cycle repetition") {
                    value.cycle_repetition = next_flexray.cycle_repetition;
                }
                if picked(fields, "FlexRay channel") {
                    value.channel = next_flexray.channel;
                }
                if picked(fields, "Payload preamble") {
                    value.payload_preamble = next_flexray.payload_preamble;
                }
                if picked(fields, "Message ID") {
                    value.message_id = next_flexray.message_id;
                }
                Some(value)
            }
            None if current.flexray.is_none() => None,
            None => {
                return Err("the supplier frame has no FlexRay schedule to merge.".into());
            }
        }
    } else {
        None
    };
    matrix::apply_edit(
        project,
        Key::new(Kind::Frame, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            network,
            length: picked(fields, "Length").then_some(next.length),
            can_id: picked(fields, "CAN ID").then_some(next.can_id),
            extended: picked(fields, "Extended").then_some(next.extended),
            can_fd: picked(fields, "CAN FD").then_some(next.can_fd),
            cycle_ms: picked(fields, "Cycle").then_some(next.cycle_ms),
            frame_vlan: picked(fields, "VLAN").then_some(next.vlan_id),
            flexray_frame,
            ..Default::default()
        },
    )
}

fn apply_pdu(
    project: &mut Project,
    incoming: &Comm,
    name: &str,
    fields: Option<&[String]>,
) -> Result<(), String> {
    ensure_known(fields, &["Length", "Senders", "Receivers"])?;
    let current = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == name)
        .cloned()
        .ok_or_else(|| "not in the master matrix".to_string())?;
    let next = incoming
        .pdus
        .iter()
        .find(|pdu| pdu.name == name)
        .ok_or_else(|| "not in the supplier file".to_string())?;
    if fields.is_none() {
        if current.kind != next.kind {
            return Err("changing PDU kind requires manual review".into());
        }
        if !same_pdu_structure(&project.comm, incoming, current.id, next.id) {
            return Err(
                "changing container/multiplexed/secured structure requires manual review".into(),
            );
        }
    }
    let senders = picked(fields, "Senders")
        .then(|| map_ecus(project, incoming, incoming.pdu_senders(next.id)))
        .transpose()?;
    let receivers = picked(fields, "Receivers")
        .then(|| map_ecus(project, incoming, incoming.pdu_relation_receivers(next.id)))
        .transpose()?;
    matrix::apply_edit(
        project,
        Key::new(Kind::Pdu, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            length: picked(fields, "Length").then_some(next.length),
            senders,
            receivers,
            ..Default::default()
        },
    )
}

fn apply_signal(
    project: &mut Project,
    incoming: &Comm,
    name: &str,
    fields: Option<&[String]>,
) -> Result<(), String> {
    ensure_known(
        fields,
        &[
            "PDU",
            "Start bit",
            "Length",
            "Signed",
            "Byte order",
            "Factor",
            "Offset",
            "Min",
            "Max",
            "Open min/max",
            "Unit",
            "Init value",
            "Value labels",
            "Base type",
            "Compu method",
            "Update bit",
            "System signal",
        ],
    )?;
    let current = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == name)
        .cloned()
        .ok_or_else(|| "not in the master matrix".to_string())?;
    let next = incoming
        .signals
        .iter()
        .find(|signal| signal.name == name)
        .ok_or_else(|| "not in the supplier file".to_string())?;
    let mapping = incoming
        .isignal_pdu_mapping(next.id)
        .ok_or_else(|| "has no PDU mapping in the supplier file".to_string())?;
    let current_pdu = if picked(fields, "PDU") {
        let pdu = incoming
            .pdu(mapping.pdu)
            .ok_or_else(|| "supplier PDU is missing".to_string())?;
        Some(
            project
                .comm
                .pdus
                .iter()
                .find(|item| item.name == pdu.name)
                .map(|item| item.id.get())
                .ok_or_else(|| format!("PDU {} is not in the master matrix", pdu.name))?,
        )
    } else {
        None
    };
    let base_type = if picked(fields, "Base type") {
        match next.base_type.and_then(|id| incoming.base_type(id)) {
            Some(base) => Some(
                project
                    .comm
                    .base_types
                    .iter()
                    .find(|item| item.name == base.name)
                    .map(|item| item.id.get())
                    .ok_or_else(|| {
                        format!("base type {} is not in the master matrix", base.name)
                    })?,
            ),
            None => None,
        }
    } else {
        None
    };
    let compu_method = if picked(fields, "Compu method") {
        match next
            .compu_method
            .and_then(|id| incoming.compu_methods.iter().find(|method| method.id == id))
        {
            Some(method) => Some(
                project
                    .comm
                    .compu_methods
                    .iter()
                    .find(|item| item.name == method.name)
                    .map(|item| item.id.get())
                    .ok_or_else(|| {
                        format!("CompuMethod {} is not in the master matrix", method.name)
                    })?,
            ),
            None => None,
        }
    } else {
        None
    };
    let system_signal = picked(fields, "System signal").then(|| {
        next.system_signal
            .and_then(|id| incoming.system_signal(id))
            .map(|system| system.name.clone())
    });
    matrix::apply_edit(
        project,
        Key::new(Kind::Signal, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            pdu: current_pdu,
            start_bit: picked(fields, "Start bit").then_some(mapping.start_bit),
            length: picked(fields, "Length").then_some(next.length),
            signed: picked(fields, "Signed").then_some(next.signed),
            byte_order: picked(fields, "Byte order").then_some(mapping.byte_order),
            factor: picked(fields, "Factor").then_some(next.factor),
            offset: picked(fields, "Offset").then_some(next.offset),
            min: picked(fields, "Min").then_some(next.min),
            max: picked(fields, "Max").then_some(next.max),
            min_open: picked(fields, "Open min/max").then_some(next.min_open),
            max_open: picked(fields, "Open min/max").then_some(next.max_open),
            values: picked(fields, "Value labels").then(|| next.values.clone()),
            compu_method,
            base_type: picked(fields, "Base type").then_some(base_type),
            unit: picked(fields, "Unit").then(|| next.unit.clone()),
            init_value: picked(fields, "Init value").then_some(next.init_value),
            update_bit: picked(fields, "Update bit").then_some(mapping.update_bit),
            system_signal,
            ..Default::default()
        },
    )
}

fn apply_group(
    project: &mut Project,
    incoming: &Comm,
    name: &str,
    fields: Option<&[String]>,
) -> Result<(), String> {
    ensure_known(fields, &["Members"])?;
    let current = project
        .comm
        .groups
        .iter()
        .find(|group| group.name == name)
        .cloned()
        .ok_or_else(|| "not in the master matrix".to_string())?;
    let next = incoming
        .groups
        .iter()
        .find(|group| group.name == name)
        .ok_or_else(|| "not in the supplier file".to_string())?;
    let members = if picked(fields, "Members") {
        Some(
            incoming
                .group_members(next.id)
                .into_iter()
                .map(|signal| {
                    let signal = incoming
                        .signal(signal)
                        .ok_or_else(|| "supplier group member is missing".to_string())?;
                    project
                        .comm
                        .signals
                        .iter()
                        .find(|item| item.name == signal.name)
                        .map(|item| item.id.get())
                        .ok_or_else(|| {
                            format!("signal {} is not in the master matrix", signal.name)
                        })
                })
                .collect::<Result<Vec<_>, _>>()?,
        )
    } else {
        None
    };
    let senders = if fields.is_none() {
        Some(map_ecus(
            project,
            incoming,
            incoming.group_relation_senders(next.id),
        )?)
    } else {
        None
    };
    matrix::apply_edit(
        project,
        Key::new(Kind::SignalGroup, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            signals: members,
            senders,
            ..Default::default()
        },
    )
}

fn apply_socket(
    project: &mut Project,
    incoming: &Comm,
    name: &str,
    fields: Option<&[String]>,
) -> Result<(), String> {
    if fields.is_some() {
        return Err(
            "this object is merged as a whole; field-level merge is not supported for SoAd objects."
                .into(),
        );
    }
    let current = project
        .comm
        .socket_addresses
        .iter()
        .find(|socket| socket.name == name)
        .cloned()
        .ok_or_else(|| "not in the master matrix".to_string())?;
    let next = incoming
        .socket_addresses
        .iter()
        .find(|socket| socket.name == name)
        .ok_or_else(|| "not in the supplier file".to_string())?;
    let network_name = next
        .network
        .and_then(|id| incoming.network(id))
        .map(|network| network.name.clone())
        .ok_or_else(|| "supplier socket has no network".to_string())?;
    let network = project
        .comm
        .networks
        .iter()
        .find(|item| item.name == network_name)
        .map(|item| item.id.get())
        .ok_or_else(|| format!("network {network_name} is not in the master matrix"))?;
    let ecu_name = next
        .ecu
        .and_then(|id| incoming.ecu(id))
        .map(|ecu| ecu.name.clone())
        .ok_or_else(|| "supplier socket has no ECU".to_string())?;
    let ecu = project
        .comm
        .ecus
        .iter()
        .find(|item| item.name == ecu_name)
        .map(|item| item.id.get())
        .ok_or_else(|| format!("ECU {ecu_name} is not in the master matrix"))?;
    matrix::save_socket(
        project,
        &SoAdSocketEdit {
            id: Some(current.id.get()),
            name: current.name.clone(),
            network: Some(network),
            vlan_id: next.vlan_id,
            ecu: Some(ecu),
            endpoint: next.endpoint.clone(),
            ip_address: next.ip_address.clone(),
            network_mask: next.network_mask.clone(),
            address_source: next.address_source.clone(),
            default_gateway: next.default_gateway.clone(),
            transport: next.transport.clone(),
            port: next.port,
            provided_services: next.provided_services.clone(),
            consumed_services: next.consumed_services.clone(),
        },
    )
    .map(|_| ())
}

fn apply_bundle(
    project: &mut Project,
    incoming: &Comm,
    name: &str,
    fields: Option<&[String]>,
) -> Result<(), String> {
    if fields.is_some() {
        return Err(
            "this object is merged as a whole; field-level merge is not supported for SoAd objects."
                .into(),
        );
    }
    let current = project
        .comm
        .soad_bundles
        .iter()
        .find(|bundle| bundle.name == name)
        .cloned()
        .ok_or_else(|| "not in the master matrix".to_string())?;
    let next = incoming
        .soad_bundles
        .iter()
        .find(|bundle| bundle.name == name)
        .ok_or_else(|| "not in the supplier file".to_string())?;
    let network_name = next
        .network
        .and_then(|id| incoming.network(id))
        .map(|network| network.name.clone())
        .ok_or_else(|| "supplier bundle has no network".to_string())?;
    let network = project
        .comm
        .networks
        .iter()
        .find(|item| item.name == network_name)
        .map(|item| item.id.get())
        .ok_or_else(|| format!("network {network_name} is not in the master matrix"))?;
    let client_name = next
        .client
        .and_then(|id| incoming.socket_address(id))
        .map(|socket| socket.name.clone())
        .ok_or_else(|| "supplier bundle has no client socket".to_string())?;
    let client = project
        .comm
        .socket_addresses
        .iter()
        .find(|item| item.name == client_name)
        .map(|item| item.id.get())
        .ok_or_else(|| format!("socket {client_name} is not in the master matrix"))?;
    let server_name = next
        .server
        .and_then(|id| incoming.socket_address(id))
        .map(|socket| socket.name.clone())
        .ok_or_else(|| "supplier bundle has no server socket".to_string())?;
    let server = project
        .comm
        .socket_addresses
        .iter()
        .find(|item| item.name == server_name)
        .map(|item| item.id.get())
        .ok_or_else(|| format!("socket {server_name} is not in the master matrix"))?;
    let routes = next
        .pdus
        .iter()
        .map(|route| {
            let pdu = incoming
                .pdu(route.pdu)
                .ok_or_else(|| "supplier route PDU is missing".to_string())?;
            let pdu = project
                .comm
                .pdus
                .iter()
                .find(|item| item.name == pdu.name)
                .map(|item| item.id.get())
                .ok_or_else(|| format!("PDU {} is not in the master matrix", pdu.name))?;
            Ok(SoAdRouteEdit {
                pdu,
                header_id: route.header_id,
                routing_groups: route.routing_groups.clone(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    matrix::save_bundle(
        project,
        &SoAdBundleEdit {
            id: Some(current.id.get()),
            name: current.name.clone(),
            network: Some(network),
            vlan_id: next.vlan_id,
            client: Some(client),
            server: Some(server),
            pdus: routes,
        },
    )
    .map(|_| ())
}

pub(crate) fn same_pdu_structure(
    project: &Comm,
    incoming: &Comm,
    current: PduId,
    next: PduId,
) -> bool {
    let mut current_children: Vec<String> = project
        .container_pdus(current)
        .into_iter()
        .map(|pdu| pdu.name.clone())
        .collect();
    let mut next_children: Vec<String> = incoming
        .container_pdus(next)
        .into_iter()
        .map(|pdu| pdu.name.clone())
        .collect();
    current_children.sort();
    next_children.sort();
    if current_children != next_children {
        return false;
    }
    let mut current_parts: Vec<String> = project
        .multiplexed_parts(current)
        .into_iter()
        .filter_map(|part| project.pdu(part.part))
        .map(|pdu| pdu.name.clone())
        .collect();
    let mut next_parts: Vec<String> = incoming
        .multiplexed_parts(next)
        .into_iter()
        .filter_map(|part| incoming.pdu(part.part))
        .map(|pdu| pdu.name.clone())
        .collect();
    current_parts.sort();
    next_parts.sort();
    if current_parts != next_parts {
        return false;
    }
    let current_payload = project
        .secured_payload(current)
        .and_then(|id| project.pdu(id))
        .map(|pdu| pdu.name.clone());
    let next_payload = incoming
        .secured_payload(next)
        .and_then(|id| incoming.pdu(id))
        .map(|pdu| pdu.name.clone());
    current_payload == next_payload
}

fn map_ecus(project: &Project, incoming: &Comm, ids: Vec<EcuId>) -> Result<Vec<u32>, String> {
    ids.into_iter()
        .map(|id| {
            let ecu = incoming
                .ecu(id)
                .ok_or_else(|| "supplier ECU is missing".to_string())?;
            project
                .comm
                .ecus
                .iter()
                .find(|item| item.name == ecu.name)
                .map(|item| item.id.get())
                .ok_or_else(|| format!("ECU {} is not in the master matrix", ecu.name))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ethernet_ecu(project: &Project) -> (EcuId, String) {
        let network = project
            .comm
            .networks
            .iter()
            .find(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
            .expect("the sample has an Ethernet network");
        let ecu = project
            .comm
            .ecus_of_network(network.id)
            .first()
            .copied()
            .expect("the sample has an Ethernet ECU");
        let name = project.comm.ecu(ecu).expect("ECU").name.clone();
        (ecu, name)
    }

    #[test]
    fn only_the_selected_signal_fields_are_merged() {
        let mut project = crate::mock::sample(None);
        let signal = project
            .comm
            .signals
            .iter()
            .find(|signal| signal.base_type.is_some())
            .expect("a signal with an encoding");
        let id = signal.id;
        let name = signal.name.clone();
        let factor = signal.factor;
        let offset = signal.offset;
        let mut incoming = project.comm.clone();
        {
            let next = incoming.signal_mut(id).expect("the incoming signal");
            next.factor = factor + 0.5;
            next.offset = offset + 2.0;
        }

        let applied = apply_changes(
            &mut project,
            &incoming,
            &[MergeTarget {
                kind: "Signal".into(),
                name: name.clone(),
                fields: Some(vec!["Factor".into()]),
            }],
        )
        .expect("merge one field");
        assert_eq!(applied, 1);
        let merged = project.comm.signal(id).expect("the merged signal");
        assert_eq!(merged.factor, factor + 0.5);
        assert_eq!(merged.offset, offset, "offset was not selected");

        let refused = apply_changes(
            &mut project,
            &incoming,
            &[MergeTarget {
                kind: "Signal".into(),
                name,
                fields: Some(vec!["Kind".into()]),
            }],
        );
        assert!(
            refused
                .as_ref()
                .err()
                .is_some_and(|reason| reason.contains("cannot be merged on its own")),
            "{refused:?}"
        );
    }

    #[test]
    fn a_selected_ecu_change_is_applied_and_rolls_back_as_a_whole() {
        let mut project = crate::mock::sample(None);
        let (ecu, name) = ethernet_ecu(&project);
        let mut incoming = project.comm.clone();
        incoming
            .ecu_mut(ecu)
            .expect("the incoming ECU")
            .ethernet_mac = Some("02:00:00:00:00:7A".into());

        let before = project
            .comm
            .ecu(ecu)
            .and_then(|ecu| ecu.ethernet_mac.clone());
        let failed = apply_changes(
            &mut project,
            &incoming,
            &[
                MergeTarget {
                    kind: "ECU".into(),
                    name: name.clone(),
                    fields: None,
                },
                MergeTarget {
                    kind: "ECU".into(),
                    name: "Missing".into(),
                    fields: None,
                },
            ],
        );
        assert!(failed.is_err());
        assert_eq!(
            project
                .comm
                .ecu(ecu)
                .and_then(|ecu| ecu.ethernet_mac.clone()),
            before,
            "a failed merge must not leave a partial edit"
        );

        let applied = apply_changes(
            &mut project,
            &incoming,
            &[MergeTarget {
                kind: "ECU".into(),
                name,
                fields: None,
            }],
        );
        assert_eq!(applied, Ok(1));
        assert_eq!(
            project
                .comm
                .ecu(ecu)
                .and_then(|ecu| ecu.ethernet_mac.as_deref()),
            Some("02:00:00:00:00:7A")
        );
    }
}
