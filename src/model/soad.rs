//! SocketAddress and SoAd connection-bundle consistency checks.

use super::*;
use std::collections::{HashMap, HashSet};

impl Comm {
    pub fn socket_address(&self, id: impl Into<SocketAddressId>) -> Option<&SocketAddress> {
        let id = id.into();
        self.socket_addresses.iter().find(|socket| socket.id == id)
    }

    pub fn soad_bundle(&self, id: impl Into<SoAdBundleId>) -> Option<&SoAdBundle> {
        let id = id.into();
        self.soad_bundles.iter().find(|bundle| bundle.id == id)
    }

    /// Problems that make the SoAd definition inconsistent or ambiguous. These
    /// are validation facts, not write blockers: an imported matrix may still be
    /// inspected while the operator fixes it.
    pub fn soad_diagnostics(&self) -> Vec<Diagnostic> {
        let mut issues = vec![];
        let mut names: HashMap<String, &SocketAddress> = HashMap::new();
        let mut addresses: HashMap<(Option<NetworkId>, Option<u16>, String), &SocketAddress> =
            HashMap::new();
        let mut ports: HashMap<
            (Option<NetworkId>, Option<u16>, String, String, u16),
            &SocketAddress,
        > = HashMap::new();
        for socket in &self.socket_addresses {
            let path = format!("/SoAd/SocketAddress/{}", socket.name);
            let name = socket.name.trim();
            if name.is_empty() {
                issues.push(socket_issue(
                    &path,
                    "A SocketAddress has no short name and cannot be written.",
                ));
            } else if names.insert(name.to_string(), socket).is_some() {
                issues.push(socket_issue(
                    &path,
                    format!(
                        "SocketAddress name {name} is also used by another socket; short names must be unique."
                    ),
                ));
            }

            let network = socket.network.and_then(|id| self.network(id));
            if network.is_none() {
                issues.push(socket_issue(
                    &path,
                    format!("SocketAddress {name} names no Ethernet network in the matrix."),
                ));
            }
            if let Some(network) = network {
                if let Some(vlan) = socket.vlan_id {
                    if network.vlans.is_empty() {
                        issues.push(socket_issue(
                            &path,
                            format!(
                                "SocketAddress {name} uses VLAN {vlan}, but network {} is untagged.",
                                network.name
                            ),
                        ));
                    } else if !network.vlans.contains(&vlan) {
                        issues.push(socket_issue(
                            &path,
                            format!(
                                "SocketAddress {name} uses VLAN {vlan}, which is not configured on network {}.",
                                network.name
                            ),
                        ));
                    }
                }
                match socket.ecu {
                    Some(ecu) => {
                        if self.ecu(ecu).is_none() {
                            issues.push(socket_issue(
                                &path,
                                format!(
                                    "SocketAddress {name} names an ECU that is not in the matrix."
                                ),
                            ));
                        } else if !self.networks_of_ecu(ecu).contains(&network.id) {
                            issues.push(socket_issue(
                                &path,
                                format!(
                                    "SocketAddress {name} belongs to an ECU that is not attached to network {}.",
                                    network.name
                                ),
                            ));
                        }
                    }
                    None => issues.push(socket_issue(
                        &path,
                        format!("SocketAddress {name} has no ECU connector reference."),
                    )),
                }
            }

            if let Some(ip) = socket
                .ip_address
                .as_deref()
                .map(str::trim)
                .filter(|ip| !ip.is_empty())
            {
                if !valid_ipv4(ip) {
                    issues.push(socket_issue(
                        &path,
                        format!("SocketAddress {name} has invalid IPv4 address {ip}."),
                    ));
                } else {
                    let key = (socket.network, socket.vlan_id, ip.to_string());
                    if let Some(existing) = addresses.insert(key, socket) {
                        issues.push(socket_issue(
                            &path,
                            format!(
                                "IPv4 address {ip} is also used by SocketAddress {} on the same network/VLAN.",
                                existing.name
                            ),
                        ));
                    }
                    if let Some(port) = socket.port {
                        let transport = socket.transport.to_ascii_uppercase();
                        if transport != "UDP" && transport != "TCP" {
                            issues.push(socket_issue(
                                &path,
                                format!(
                                    "SocketAddress {name} has port {port} but transport {transport} is neither UDP nor TCP."
                                ),
                            ));
                        } else {
                            let port_key = (
                                socket.network,
                                socket.vlan_id,
                                ip.to_string(),
                                transport,
                                port,
                            );
                            if let Some(existing) = ports.insert(port_key, socket) {
                                issues.push(socket_issue(
                                    &path,
                                    format!(
                                        "Port {port} on {ip} is also used by SocketAddress {} with the same transport.",
                                        existing.name
                                    ),
                                ));
                            }
                        }
                    }
                }
            } else if socket.port.is_some() {
                issues.push(socket_issue(
                    &path,
                    format!("SocketAddress {name} has a port but no IPv4 address."),
                ));
            }

            if let Some(mask) = socket
                .network_mask
                .as_deref()
                .map(str::trim)
                .filter(|mask| !mask.is_empty())
                && !valid_network_mask(mask)
            {
                issues.push(socket_issue(
                    &path,
                    format!("SocketAddress {name} has invalid network mask {mask}."),
                ));
            }
            if let Some(gateway) = socket
                .default_gateway
                .as_deref()
                .map(str::trim)
                .filter(|gateway| !gateway.is_empty())
                && !valid_ipv4(gateway)
            {
                issues.push(socket_issue(
                    &path,
                    format!("SocketAddress {name} has invalid default gateway {gateway}."),
                ));
            }
            if let Some(source) = socket
                .address_source
                .as_deref()
                .map(str::trim)
                .filter(|source| !source.is_empty())
            {
                let source = source.to_ascii_uppercase();
                if !known_address_source(&source) {
                    issues.push(socket_issue(
                        &path,
                        format!("SocketAddress {name} has unknown address source {source}."),
                    ));
                }
            }
        }

        let mut bundle_names: HashMap<String, &SoAdBundle> = HashMap::new();
        for bundle in &self.soad_bundles {
            let path = format!("/SoAd/Bundle/{}", bundle.name);
            let name = bundle.name.trim();
            if name.is_empty() {
                issues.push(bundle_issue(
                    &path,
                    "A SoAd connection bundle has no short name and cannot be written.",
                ));
            } else if let Some(existing) = bundle_names.insert(name.to_string(), bundle) {
                issues.push(bundle_issue(
                    &path,
                    format!(
                        "SoAd bundle name {name} is also used by another bundle {}; short names must be unique.",
                        existing.name
                    ),
                ));
            }

            if bundle.network.and_then(|id| self.network(id)).is_none() {
                issues.push(bundle_issue(
                    &path,
                    format!("SoAd bundle {name} names no Ethernet network in the matrix."),
                ));
            }
            let client = match bundle.client {
                Some(id) => match self.socket_address(id) {
                    Some(socket) => {
                        if socket.network != bundle.network || socket.vlan_id != bundle.vlan_id {
                            issues.push(bundle_issue(
                                &path,
                                format!(
                                    "SoAd bundle {name} uses client socket {} on a different network or VLAN.",
                                    socket.name
                                ),
                            ));
                        }
                        Some(socket)
                    }
                    None => {
                        issues.push(bundle_issue(
                            &path,
                            format!("SoAd bundle {name} references a client socket that is not in the matrix."),
                        ));
                        None
                    }
                },
                None => {
                    issues.push(bundle_issue(
                        &path,
                        format!("SoAd bundle {name} has no client socket."),
                    ));
                    None
                }
            };
            let server = match bundle.server {
                Some(id) => match self.socket_address(id) {
                    Some(socket) => {
                        if socket.network != bundle.network || socket.vlan_id != bundle.vlan_id {
                            issues.push(bundle_issue(
                                &path,
                                format!(
                                    "SoAd bundle {name} uses server socket {} on a different network or VLAN.",
                                    socket.name
                                ),
                            ));
                        }
                        Some(socket)
                    }
                    None => {
                        issues.push(bundle_issue(
                            &path,
                            format!("SoAd bundle {name} references a server socket that is not in the matrix."),
                        ));
                        None
                    }
                },
                None => {
                    issues.push(bundle_issue(
                        &path,
                        format!("SoAd bundle {name} has no server socket."),
                    ));
                    None
                }
            };
            if let (Some(client), Some(server)) = (client, server)
                && client.id == server.id
            {
                issues.push(bundle_issue(
                    &path,
                    format!("SoAd bundle {name} uses the same socket as client and server."),
                ));
            }

            if bundle.pdus.is_empty() {
                issues.push(bundle_issue(
                    &path,
                    format!("SoAd bundle {name} has no PDU routes."),
                ));
            }
            let mut seen = HashSet::new();
            for route in &bundle.pdus {
                if self.pdu(route.pdu).is_none() {
                    issues.push(bundle_issue(
                        &path,
                        format!(
                            "SoAd bundle {name} routes PDU #{} which is not in the matrix.",
                            route.pdu
                        ),
                    ));
                }
                if !seen.insert(route.pdu) {
                    issues.push(bundle_issue(
                        &path,
                        format!(
                            "SoAd bundle {name} routes PDU #{} more than once.",
                            route.pdu
                        ),
                    ));
                }
                if route
                    .routing_groups
                    .iter()
                    .any(|group| group.trim().is_empty())
                {
                    issues.push(bundle_issue(
                        &path,
                        format!("SoAd bundle {name} has an empty routing-group reference."),
                    ));
                }
            }
        }
        issues
    }
}

fn socket_issue(path: &str, message: impl Into<String>) -> Diagnostic {
    soad_issue("RXA-1153", path, message)
}

fn bundle_issue(path: &str, message: impl Into<String>) -> Diagnostic {
    soad_issue("RXA-1154", path, message)
}

fn soad_issue(code: &str, path: &str, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        code: code.into(),
        message: message.into(),
        object: None,
        arxml_path: Some(path.into()),
        source_file: None,
        suggested_action: Some(
            "Correct the SocketAddress or SoAd connection bundle, then validate again.".into(),
        ),
        phase: Phase::Validation,
        fix: None,
    }
}

pub(crate) fn valid_ipv4(value: &str) -> bool {
    value.parse::<std::net::Ipv4Addr>().is_ok()
}

pub(crate) fn valid_network_mask(value: &str) -> bool {
    let Ok(address) = value.parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    let mask = u32::from(address);
    let ones = mask.count_ones();
    let expected = match ones {
        0 => 0,
        32 => u32::MAX,
        _ => u32::MAX << (32 - ones),
    };
    mask == expected
}

pub(crate) fn known_address_source(value: &str) -> bool {
    matches!(
        value.to_ascii_uppercase().as_str(),
        "FIXED" | "DHCPV4" | "AUTO-IP" | "AUTO-IP-DOIP"
    )
}
