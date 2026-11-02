//! Creating and editing SocketAddress and SoAd connection bundles.

use super::*;
use crate::model::soad::{known_address_source, valid_ipv4, valid_network_mask};
use crate::model::{
    EcuId, NetworkId, SoAdBundle, SoAdBundleId, SoAdPduRoute, SocketAddress, SocketAddressId,
};

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SoAdSocketEdit {
    /// `None` creates a socket; `Some(id)` replaces that socket.
    pub id: Option<u32>,
    pub name: String,
    pub network: Option<u32>,
    pub vlan_id: Option<u16>,
    pub ecu: Option<u32>,
    pub endpoint: Option<String>,
    pub ip_address: Option<String>,
    pub network_mask: Option<String>,
    pub address_source: Option<String>,
    pub default_gateway: Option<String>,
    #[serde(default = "default_transport")]
    pub transport: String,
    pub port: Option<u16>,
    #[serde(default)]
    pub provided_services: Vec<String>,
    #[serde(default)]
    pub consumed_services: Vec<String>,
}

fn default_transport() -> String {
    "UDP".into()
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SoAdRouteEdit {
    pub pdu: u32,
    #[serde(default)]
    pub header_id: Option<u64>,
    #[serde(default)]
    pub routing_groups: Vec<String>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SoAdBundleEdit {
    /// `None` creates a bundle; `Some(id)` replaces that bundle.
    pub id: Option<u32>,
    pub name: String,
    pub network: Option<u32>,
    pub vlan_id: Option<u16>,
    pub client: Option<u32>,
    pub server: Option<u32>,
    #[serde(default)]
    pub pdus: Vec<SoAdRouteEdit>,
}

pub fn save_socket(project: &mut Project, edit: &SoAdSocketEdit) -> Result<u32, String> {
    let socket = normalize_socket(project, edit)?;
    let id = match edit.id {
        Some(id) => {
            let target = project
                .comm
                .socket_addresses
                .iter_mut()
                .find(|socket| socket.id.get() == id)
                .ok_or_else(|| "That SocketAddress is no longer in the matrix.".to_string())?;
            *target = SocketAddress {
                id: SocketAddressId(id),
                ..socket
            };
            id
        }
        None => {
            let id = project
                .comm
                .socket_addresses
                .iter()
                .map(|socket| socket.id.get())
                .max()
                .map(|high| high + 1)
                .unwrap_or(0);
            project.comm.socket_addresses.push(SocketAddress {
                id: SocketAddressId(id),
                ..socket
            });
            id
        }
    };
    project.matrix_edited = true;
    project.touch();
    Ok(id)
}

pub fn delete_socket(project: &mut Project, id: u32) -> bool {
    let before = project.comm.socket_addresses.len();
    project
        .comm
        .socket_addresses
        .retain(|socket| socket.id.get() != id);
    if project.comm.socket_addresses.len() == before {
        return false;
    }
    for bundle in &mut project.comm.soad_bundles {
        if bundle.client.is_some_and(|client| client.get() == id) {
            bundle.client = None;
        }
        if bundle.server.is_some_and(|server| server.get() == id) {
            bundle.server = None;
        }
    }
    project.matrix_edited = true;
    project.touch();
    true
}

pub fn save_bundle(project: &mut Project, edit: &SoAdBundleEdit) -> Result<u32, String> {
    let bundle = normalize_bundle(project, edit)?;
    let id = match edit.id {
        Some(id) => {
            let target = project
                .comm
                .soad_bundles
                .iter_mut()
                .find(|bundle| bundle.id.get() == id)
                .ok_or_else(|| "That SoAd bundle is no longer in the matrix.".to_string())?;
            *target = SoAdBundle {
                id: SoAdBundleId(id),
                ..bundle
            };
            id
        }
        None => {
            let id = project
                .comm
                .soad_bundles
                .iter()
                .map(|bundle| bundle.id.get())
                .max()
                .map(|high| high + 1)
                .unwrap_or(0);
            project.comm.soad_bundles.push(SoAdBundle {
                id: SoAdBundleId(id),
                ..bundle
            });
            id
        }
    };
    project.matrix_edited = true;
    project.touch();
    Ok(id)
}

pub fn delete_bundle(project: &mut Project, id: u32) -> bool {
    let before = project.comm.soad_bundles.len();
    project
        .comm
        .soad_bundles
        .retain(|bundle| bundle.id.get() != id);
    if project.comm.soad_bundles.len() == before {
        return false;
    }
    project.matrix_edited = true;
    project.touch();
    true
}

pub fn rename_routing_group(project: &mut Project, from: &str, to: &str) -> Result<usize, String> {
    let from = from.trim();
    let to = to.trim();
    if from.is_empty() {
        return Err("A routing-group reference has no short name.".into());
    }
    if to.is_empty() {
        return Err("A routing group needs a name.".into());
    }
    if !crate::export::identifier_ok(to) {
        return Err(format!(
            "{to} is not a valid ARXML short name; use letters and digits."
        ));
    }
    if from.eq_ignore_ascii_case(to) {
        return Ok(0);
    }
    let conflict = project.comm.soad_bundles.iter().any(|bundle| {
        bundle.pdus.iter().any(|route| {
            route.routing_groups.iter().any(|group| {
                let name = group_short(group);
                name.eq_ignore_ascii_case(to) && !name.eq_ignore_ascii_case(from)
            })
        })
    });
    if conflict {
        return Err(format!("{to} is already used by another routing group."));
    }
    let mut changed = 0;
    for bundle in &mut project.comm.soad_bundles {
        for route in &mut bundle.pdus {
            for group in &mut route.routing_groups {
                if group_short(group).eq_ignore_ascii_case(from) {
                    *group = replace_short(group, to);
                    changed += 1;
                }
            }
        }
    }
    if changed == 0 {
        return Err(format!("No SoAd route uses routing group {from}."));
    }
    project.matrix_edited = true;
    project.touch();
    Ok(changed)
}

pub fn delete_routing_group(project: &mut Project, name: &str) -> Result<usize, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A routing-group reference has no short name.".into());
    }
    let mut changed = 0;
    for bundle in &mut project.comm.soad_bundles {
        for route in &mut bundle.pdus {
            let before = route.routing_groups.len();
            route
                .routing_groups
                .retain(|group| !group_short(group).eq_ignore_ascii_case(name));
            changed += before - route.routing_groups.len();
        }
    }
    if changed == 0 {
        return Err(format!("No SoAd route uses routing group {name}."));
    }
    project.matrix_edited = true;
    project.touch();
    Ok(changed)
}

fn group_short(reference: &str) -> &str {
    reference.rsplit('/').next().unwrap_or(reference).trim()
}

fn replace_short(reference: &str, name: &str) -> String {
    match reference.rsplit_once('/') {
        Some((prefix, _)) if !prefix.is_empty() => format!("{prefix}/{name}"),
        _ => name.to_string(),
    }
}

fn normalize_socket(project: &Project, edit: &SoAdSocketEdit) -> Result<SocketAddress, String> {
    let name = edit.name.trim().to_string();
    if name.is_empty() {
        return Err("A SocketAddress needs a name.".into());
    }
    if project
        .comm
        .socket_addresses
        .iter()
        .any(|socket| Some(socket.id.get()) != edit.id && socket.name.eq_ignore_ascii_case(&name))
    {
        return Err(format!("{name} is already used by another SocketAddress."));
    }

    let network_id = edit
        .network
        .map(NetworkId)
        .ok_or_else(|| "A SocketAddress needs an Ethernet network.".to_string())?;
    let network = project
        .comm
        .network(network_id)
        .ok_or_else(|| "That network is not in the matrix.".to_string())?;
    if !network.medium.eq_ignore_ascii_case("Ethernet") {
        return Err(format!(
            "{} is not an Ethernet network, so it cannot carry a SocketAddress.",
            network.name
        ));
    }
    if let Some(vlan) = edit.vlan_id
        && !network.vlans.contains(&vlan)
    {
        return Err(format!(
            "VLAN {vlan} is not configured on network {}.",
            network.name
        ));
    }

    let ecu = edit
        .ecu
        .map(EcuId)
        .ok_or_else(|| "A SocketAddress needs an ECU.".to_string())?;
    if project.comm.ecu(ecu).is_none() {
        return Err("That ECU is not in the matrix.".into());
    }
    if !project.comm.networks_of_ecu(ecu).contains(&network_id) {
        return Err(format!(
            "The ECU is not attached to {}, so it cannot own this SocketAddress.",
            network.name
        ));
    }

    let ip_address = clean(edit.ip_address.as_deref());
    if let Some(ip) = &ip_address
        && !valid_ipv4(ip)
    {
        return Err(format!("{ip} is not a valid IPv4 address."));
    }
    let network_mask = clean(edit.network_mask.as_deref());
    if let Some(mask) = &network_mask
        && !valid_network_mask(mask)
    {
        return Err(format!("{mask} is not a valid IPv4 network mask."));
    }
    let default_gateway = clean(edit.default_gateway.as_deref());
    if let Some(gateway) = &default_gateway
        && !valid_ipv4(gateway)
    {
        return Err(format!("{gateway} is not a valid IPv4 gateway."));
    }
    let address_source =
        clean(edit.address_source.as_deref()).map(|source| source.to_ascii_uppercase());
    if let Some(source) = &address_source
        && !known_address_source(source)
    {
        return Err(format!("{source} is not a known IPv4 address source."));
    }

    let transport = edit.transport.trim().to_ascii_uppercase();
    let transport = if transport.is_empty() {
        "—".to_string()
    } else {
        transport
    };
    if transport != "UDP" && transport != "TCP" && transport != "—" {
        return Err("Socket transport is UDP, TCP or unstated.".into());
    }
    if edit.port.is_some() && transport != "UDP" && transport != "TCP" {
        return Err("A port needs UDP or TCP transport.".into());
    }
    if edit.port.is_some() && ip_address.is_none() {
        return Err("A socket with a port needs an IPv4 address.".into());
    }

    for other in &project.comm.socket_addresses {
        if Some(other.id.get()) == edit.id || other.network != Some(network_id) {
            continue;
        }
        if other.vlan_id != edit.vlan_id {
            continue;
        }
        if let Some(ip) = &ip_address {
            let same_address = other.ip_address.as_deref() == Some(ip.as_str());
            if same_address {
                return Err(format!(
                    "IPv4 address {ip} is already used by SocketAddress {} on this network/VLAN.",
                    other.name
                ));
            }
        }
    }

    Ok(SocketAddress {
        id: SocketAddressId(u32::MAX),
        name,
        network: Some(network_id),
        vlan_id: edit.vlan_id,
        ecu: Some(ecu),
        endpoint: clean(edit.endpoint.as_deref()),
        ip_address,
        network_mask,
        address_source,
        default_gateway,
        transport,
        port: edit.port,
        provided_services: normalize_services(&edit.provided_services),
        consumed_services: normalize_services(&edit.consumed_services),
    })
}

fn normalize_bundle(project: &Project, edit: &SoAdBundleEdit) -> Result<SoAdBundle, String> {
    let name = edit.name.trim().to_string();
    if name.is_empty() {
        return Err("A SoAd bundle needs a name.".into());
    }
    if project
        .comm
        .soad_bundles
        .iter()
        .any(|bundle| Some(bundle.id.get()) != edit.id && bundle.name.eq_ignore_ascii_case(&name))
    {
        return Err(format!("{name} is already used by another SoAd bundle."));
    }

    let network_id = edit
        .network
        .map(NetworkId)
        .ok_or_else(|| "A SoAd bundle needs an Ethernet network.".to_string())?;
    let network = project
        .comm
        .network(network_id)
        .ok_or_else(|| "That network is not in the matrix.".to_string())?;
    if !network.medium.eq_ignore_ascii_case("Ethernet") {
        return Err(format!(
            "{} is not an Ethernet network, so it cannot carry a SoAd bundle.",
            network.name
        ));
    }

    let client = edit
        .client
        .map(SocketAddressId)
        .ok_or_else(|| "A SoAd bundle needs a client socket.".to_string())?;
    let server = edit
        .server
        .map(SocketAddressId)
        .ok_or_else(|| "A SoAd bundle needs a server socket.".to_string())?;
    if client == server {
        return Err("A SoAd bundle needs different client and server sockets.".into());
    }
    for (role, id) in [("client", client), ("server", server)] {
        let socket = project
            .comm
            .socket_address(id)
            .ok_or_else(|| format!("The {role} SocketAddress is not in the matrix."))?;
        if socket.network != Some(network_id) || socket.vlan_id != edit.vlan_id {
            return Err(format!(
                "The {role} SocketAddress {} is on a different network or VLAN.",
                socket.name
            ));
        }
    }

    if edit.pdus.is_empty() {
        return Err("A SoAd bundle needs at least one PDU route.".into());
    }
    let mut seen = std::collections::HashSet::new();
    let mut pdus = vec![];
    for route in &edit.pdus {
        if project.comm.pdu(route.pdu).is_none() {
            return Err(format!("PDU #{} is not in the matrix.", route.pdu));
        }
        if !seen.insert(route.pdu) {
            return Err(format!("PDU #{} is routed more than once.", route.pdu));
        }
        let mut groups = vec![];
        for group in &route.routing_groups {
            let group = group.trim().to_string();
            if group.is_empty() {
                return Err("A routing-group reference cannot be empty.".into());
            }
            if !groups.iter().any(|existing| existing == &group) {
                groups.push(group);
            }
        }
        pdus.push(SoAdPduRoute {
            pdu: PduId(route.pdu),
            header_id: route.header_id,
            routing_groups: groups,
        });
    }

    Ok(SoAdBundle {
        id: SoAdBundleId(u32::MAX),
        name,
        network: Some(network_id),
        vlan_id: edit.vlan_id,
        client: Some(client),
        server: Some(server),
        pdus,
    })
}

fn clean(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn normalize_services(values: &[String]) -> Vec<String> {
    let mut services = vec![];
    for service in values {
        let service = service.trim().to_string();
        if !service.is_empty() && !services.iter().any(|existing| existing == &service) {
            services.push(service);
        }
    }
    services
}
