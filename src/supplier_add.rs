//! Add selected new objects from a supplier file together with their dependencies.

use std::collections::HashSet;

use crate::arxml::Import;
use crate::matrix;
use crate::model::{Key, Kind, Project};

/// `append` first adds every new object; unselected additions are then removed,
/// keeping the dependency closure that the selected objects need.
pub fn apply_additions(
    project: &mut Project,
    imported: &Import,
    added: &[(String, String)],
    selected: &[(String, String)],
) -> Result<usize, String> {
    if selected.is_empty() {
        return Ok(0);
    }
    let added_set: HashSet<(String, String)> = added.iter().cloned().collect();
    for key in selected {
        if !added_set.contains(key) {
            return Err(format!("{} {} is not a new object.", key.0, key.1));
        }
    }
    crate::append::append(project, imported);
    let mut protected: HashSet<(String, String)> = selected.iter().cloned().collect();
    loop {
        let mut grew = false;
        for key in protected.clone() {
            for dependency in dependencies(project, &key.0, &key.1) {
                if added_set.contains(&dependency) && protected.insert(dependency) {
                    grew = true;
                }
            }
        }
        if !grew {
            break;
        }
    }
    for key in added {
        if !protected.contains(key) {
            delete_by_name(project, &key.0, &key.1);
        }
    }
    Ok(selected.len())
}

fn delete_by_name(project: &mut Project, kind: &str, name: &str) {
    match kind {
        "ECU" | "Network" | "Frame" | "PDU" | "Signal" | "SignalGroup" => {
            let key = match kind {
                "ECU" => project
                    .comm
                    .ecus
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Ecu, item.id.get())),
                "Network" => project
                    .comm
                    .networks
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Network, item.id.get())),
                "Frame" => project
                    .comm
                    .frames
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Frame, item.id.get())),
                "PDU" => project
                    .comm
                    .pdus
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Pdu, item.id.get())),
                "Signal" => project
                    .comm
                    .signals
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Signal, item.id.get())),
                "SignalGroup" => project
                    .comm
                    .groups
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::SignalGroup, item.id.get())),
                _ => None,
            };
            if let Some(key) = key {
                matrix::delete(project, key);
            }
        }
        "SocketAddress" => {
            if let Some(id) = project
                .comm
                .socket_addresses
                .iter()
                .find(|item| item.name == name)
                .map(|item| item.id.get())
            {
                matrix::delete_socket(project, id);
            }
        }
        "SoAdBundle" => {
            if let Some(id) = project
                .comm
                .soad_bundles
                .iter()
                .find(|item| item.name == name)
                .map(|item| item.id.get())
            {
                matrix::delete_bundle(project, id);
            }
        }
        _ => {}
    }
}

fn dependencies(project: &Project, kind: &str, name: &str) -> Vec<(String, String)> {
    let comm = &project.comm;
    let mut out: Vec<(String, String)> = vec![];
    let mut push = |kind: &str, name: String| {
        if !out
            .iter()
            .any(|(existing, value)| existing == kind && value == &name)
        {
            out.push((kind.to_string(), name));
        }
    };
    match kind {
        "ECU" => {
            if let Some(ecu) = comm.ecus.iter().find(|item| item.name == name) {
                for network in comm.networks_of_ecu(ecu.id) {
                    if let Some(network) = comm.network(network) {
                        push("Network", network.name.clone());
                    }
                }
            }
        }
        "Frame" => {
            if let Some(frame) = comm.frames.iter().find(|item| item.name == name) {
                if let Some(network) = comm.network(frame.network) {
                    push("Network", network.name.clone());
                }
                if let Some(pdu) = comm.frame_pdu_id(frame.id).and_then(|id| comm.pdu(id)) {
                    push("PDU", pdu.name.clone());
                }
                for ecu in comm
                    .frame_senders(frame.id)
                    .into_iter()
                    .chain(comm.frame_receivers(frame.id))
                {
                    if let Some(ecu) = comm.ecu(ecu) {
                        push("ECU", ecu.name.clone());
                    }
                }
            }
        }
        "PDU" => {
            if let Some(pdu) = comm.pdus.iter().find(|item| item.name == name) {
                if let Some(frame) = comm.pdu_frame(pdu.id).and_then(|id| comm.frame(id)) {
                    push("Frame", frame.name.clone());
                    if let Some(network) = comm.network(frame.network) {
                        push("Network", network.name.clone());
                    }
                }
                for child in comm.container_pdus(pdu.id) {
                    push("PDU", child.name.clone());
                }
                for part in comm.multiplexed_parts(pdu.id) {
                    if let Some(child) = comm.pdu(part.part) {
                        push("PDU", child.name.clone());
                    }
                }
                if let Some(payload) = comm.secured_payload(pdu.id).and_then(|id| comm.pdu(id)) {
                    push("PDU", payload.name.clone());
                }
                for ecu in comm
                    .pdu_senders(pdu.id)
                    .into_iter()
                    .chain(comm.pdu_relation_receivers(pdu.id))
                {
                    if let Some(ecu) = comm.ecu(ecu) {
                        push("ECU", ecu.name.clone());
                    }
                }
            }
        }
        "Signal" => {
            if let Some(signal) = comm.signals.iter().find(|item| item.name == name) {
                if let Some(pdu) = comm.pdu_of(signal.id).and_then(|id| comm.pdu(id)) {
                    push("PDU", pdu.name.clone());
                }
                for ecu in comm.signal_senders(signal.id) {
                    if let Some(ecu) = comm.ecu(ecu) {
                        push("ECU", ecu.name.clone());
                    }
                }
            }
        }
        "SignalGroup" => {
            if let Some(group) = comm.groups.iter().find(|item| item.name == name) {
                for signal in comm.group_members(group.id) {
                    if let Some(signal) = comm.signal(signal) {
                        push("Signal", signal.name.clone());
                    }
                }
                for ecu in comm.group_relation_senders(group.id) {
                    if let Some(ecu) = comm.ecu(ecu) {
                        push("ECU", ecu.name.clone());
                    }
                }
            }
        }
        "SocketAddress" => {
            if let Some(socket) = comm.socket_addresses.iter().find(|item| item.name == name) {
                if let Some(network) = socket.network.and_then(|id| comm.network(id)) {
                    push("Network", network.name.clone());
                }
                if let Some(ecu) = socket.ecu.and_then(|id| comm.ecu(id)) {
                    push("ECU", ecu.name.clone());
                }
            }
        }
        "SoAdBundle" => {
            if let Some(bundle) = comm.soad_bundles.iter().find(|item| item.name == name) {
                if let Some(network) = bundle.network.and_then(|id| comm.network(id)) {
                    push("Network", network.name.clone());
                }
                for id in [bundle.client, bundle.server].into_iter().flatten() {
                    if let Some(socket) = comm.socket_address(id) {
                        push("SocketAddress", socket.name.clone());
                    }
                }
                for route in &bundle.pdus {
                    if let Some(pdu) = comm.pdu(route.pdu) {
                        push("PDU", pdu.name.clone());
                    }
                }
            }
        }
        _ => {}
    }
    out
}
