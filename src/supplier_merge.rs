//! Apply selected changed objects from a supplier file to the master matrix.

use crate::matrix::{self, MatrixEdit, SoAdBundleEdit, SoAdRouteEdit, SoAdSocketEdit};
use crate::model::{Comm, EcuId, Key, Kind, PduId, Project};

/// Apply selected `(kind, name)` rows. The merge is all-or-nothing; references
/// are resolved by object name, and structural PDU changes are refused because
/// they need a manual review.
pub fn apply_changes(
    project: &mut Project,
    incoming: &Comm,
    selections: &[(String, String)],
) -> Result<usize, String> {
    if selections.is_empty() {
        return Err("Select at least one changed object.".into());
    }
    let mut trial = project.clone();
    for (kind, name) in selections {
        apply_one(&mut trial, incoming, kind, name)
            .map_err(|reason| format!("{kind} {name}: {reason}"))?;
    }
    *project = trial;
    project.matrix_edited = true;
    project.touch();
    Ok(selections.len())
}

fn apply_one(project: &mut Project, incoming: &Comm, kind: &str, name: &str) -> Result<(), String> {
    match kind {
        "ECU" => apply_ecu(project, incoming, name),
        "Network" => apply_network(project, incoming, name),
        "Frame" => apply_frame(project, incoming, name),
        "PDU" => apply_pdu(project, incoming, name),
        "Signal" => apply_signal(project, incoming, name),
        "SignalGroup" => apply_group(project, incoming, name),
        "SocketAddress" => apply_socket(project, incoming, name),
        "SoAdBundle" => apply_bundle(project, incoming, name),
        other => Err(format!("{other} cannot be merged automatically.")),
    }
}

fn apply_ecu(project: &mut Project, incoming: &Comm, name: &str) -> Result<(), String> {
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
            ethernet_mac: Some(next.ethernet_mac.clone()),
            ..Default::default()
        },
    )
}

fn apply_network(project: &mut Project, incoming: &Comm, name: &str) -> Result<(), String> {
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
            medium: Some(next.medium.clone()),
            cluster: Some(next.cluster.clone()),
            can_fd: Some(next.can_fd),
            data_rate: Some(next.data_rate),
            vlans: Some(next.vlans.clone()),
            physical_layer: Some(next.physical_layer),
            ..Default::default()
        },
    )
}

fn apply_frame(project: &mut Project, incoming: &Comm, name: &str) -> Result<(), String> {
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
    matrix::apply_edit(
        project,
        Key::new(Kind::Frame, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            network: Some(network.id.get()),
            length: Some(next.length),
            can_id: Some(next.can_id),
            extended: Some(next.extended),
            can_fd: Some(next.can_fd),
            cycle_ms: Some(next.cycle_ms),
            frame_vlan: Some(next.vlan_id),
            ..Default::default()
        },
    )
}

fn apply_pdu(project: &mut Project, incoming: &Comm, name: &str) -> Result<(), String> {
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
    if current.kind != next.kind {
        return Err("changing PDU kind requires manual review".into());
    }
    if !same_pdu_structure(&project.comm, incoming, current.id, next.id) {
        return Err(
            "changing container/multiplexed/secured structure requires manual review".into(),
        );
    }
    let senders = map_ecus(project, incoming, incoming.pdu_senders(next.id))?;
    let receivers = map_ecus(project, incoming, incoming.pdu_relation_receivers(next.id))?;
    matrix::apply_edit(
        project,
        Key::new(Kind::Pdu, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            length: Some(next.length),
            pdu_kind: Some(next.kind),
            senders: Some(senders),
            receivers: Some(receivers),
            ..Default::default()
        },
    )
}

fn apply_signal(project: &mut Project, incoming: &Comm, name: &str) -> Result<(), String> {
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
    let pdu = incoming
        .pdu(mapping.pdu)
        .ok_or_else(|| "supplier PDU is missing".to_string())?;
    let current_pdu = project
        .comm
        .pdus
        .iter()
        .find(|item| item.name == pdu.name)
        .map(|item| item.id.get())
        .ok_or_else(|| format!("PDU {} is not in the master matrix", pdu.name))?;
    let base_type = match next.base_type.and_then(|id| incoming.base_type(id)) {
        Some(base) => Some(
            project
                .comm
                .base_types
                .iter()
                .find(|item| item.name == base.name)
                .map(|item| item.id.get())
                .ok_or_else(|| format!("base type {} is not in the master matrix", base.name))?,
        ),
        None => None,
    };
    let compu_method = match next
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
    };
    let system_signal = next
        .system_signal
        .and_then(|id| incoming.system_signal(id))
        .map(|system| system.name.clone());
    matrix::apply_edit(
        project,
        Key::new(Kind::Signal, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            pdu: Some(current_pdu),
            start_bit: Some(mapping.start_bit),
            length: Some(next.length),
            signed: Some(next.signed),
            byte_order: Some(mapping.byte_order),
            factor: Some(next.factor),
            offset: Some(next.offset),
            min: Some(next.min),
            max: Some(next.max),
            min_open: Some(next.min_open),
            max_open: Some(next.max_open),
            values: Some(next.values.clone()),
            compu_method,
            base_type: Some(base_type),
            unit: Some(next.unit.clone()),
            init_value: Some(next.init_value),
            update_bit: Some(mapping.update_bit),
            system_signal: Some(system_signal),
            ..Default::default()
        },
    )
}

fn apply_group(project: &mut Project, incoming: &Comm, name: &str) -> Result<(), String> {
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
    let members = incoming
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
                .ok_or_else(|| format!("signal {} is not in the master matrix", signal.name))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let senders = map_ecus(project, incoming, incoming.group_relation_senders(next.id))?;
    matrix::apply_edit(
        project,
        Key::new(Kind::SignalGroup, current.id.get()),
        &MatrixEdit {
            name: Some(current.name.clone()),
            signals: Some(members),
            senders: Some(senders),
            ..Default::default()
        },
    )
}

fn apply_socket(project: &mut Project, incoming: &Comm, name: &str) -> Result<(), String> {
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

fn apply_bundle(project: &mut Project, incoming: &Comm, name: &str) -> Result<(), String> {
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
                ("ECU".into(), name.clone()),
                ("ECU".into(), "Missing".into()),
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

        let applied = apply_changes(&mut project, &incoming, &[("ECU".into(), name)]);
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
