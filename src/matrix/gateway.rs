//! Creating and editing PDU gateway routes.

use super::*;
use crate::model::{
    EcuId, GatewayRoute, GatewayRouteId, GatewaySignalMapping, IsignalId, NetworkId, PduId,
};

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct GatewayEdit {
    /// `None` creates a route; `Some(id)` replaces that route.
    pub id: Option<u32>,
    pub gateway: u32,
    pub source_network: u32,
    pub source_pdu: u32,
    pub target_network: u32,
    pub target_pdu: u32,
    #[serde(default)]
    pub signal_mappings: Vec<GatewaySignalEdit>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct GatewaySignalEdit {
    pub source: u32,
    pub target: u32,
    #[serde(default = "one")]
    pub factor: f64,
    #[serde(default)]
    pub offset: f64,
}

fn one() -> f64 {
    1.0
}

pub fn save_gateway(project: &mut Project, edit: &GatewayEdit) -> Result<u32, String> {
    let route = normalize(project, edit)?;
    let id = match edit.id {
        Some(id) => {
            let target = project
                .comm
                .gateway_routes
                .iter_mut()
                .find(|route| route.id.get() == id)
                .ok_or_else(|| "That gateway route is no longer in the matrix.".to_string())?;
            *target = GatewayRoute {
                id: GatewayRouteId(id),
                ..route
            };
            id
        }
        None => {
            let id = project
                .comm
                .gateway_routes
                .iter()
                .map(|route| route.id.get())
                .max()
                .map(|high| high + 1)
                .unwrap_or(0);
            project.comm.gateway_routes.push(GatewayRoute {
                id: GatewayRouteId(id),
                ..route
            });
            id
        }
    };
    project.matrix_edited = true;
    project.touch();
    Ok(id)
}

pub fn delete_gateway(project: &mut Project, id: u32) -> bool {
    let before = project.comm.gateway_routes.len();
    project
        .comm
        .gateway_routes
        .retain(|route| route.id.get() != id);
    if project.comm.gateway_routes.len() == before {
        return false;
    }
    project.matrix_edited = true;
    project.touch();
    true
}

fn normalize(project: &Project, edit: &GatewayEdit) -> Result<GatewayRoute, String> {
    let gateway = EcuId(edit.gateway);
    let source_network = NetworkId(edit.source_network);
    let target_network = NetworkId(edit.target_network);
    let source_pdu = PduId(edit.source_pdu);
    let target_pdu = PduId(edit.target_pdu);

    if project.comm.ecu(gateway).is_none() {
        return Err("That gateway ECU is not in the matrix.".into());
    }
    if project.comm.network(source_network).is_none() {
        return Err("That source network is not in the matrix.".into());
    }
    if project.comm.network(target_network).is_none() {
        return Err("That target network is not in the matrix.".into());
    }
    if source_network == target_network {
        return Err("Source and target network must be different.".into());
    }
    if source_pdu == target_pdu {
        return Err("Source and target PDU must be different.".into());
    }
    if project.comm.pdu(source_pdu).is_none() {
        return Err("That source PDU is not in the matrix.".into());
    }
    if project.comm.pdu(target_pdu).is_none() {
        return Err("That target PDU is not in the matrix.".into());
    }
    let networks = project.comm.networks_of_ecu(gateway);
    if !networks.contains(&source_network) {
        return Err("The gateway ECU is not attached to the source network.".into());
    }
    if !networks.contains(&target_network) {
        return Err("The gateway ECU is not attached to the target network.".into());
    }
    if !project.comm.pdu_routed_on(source_pdu, source_network) {
        return Err("The source PDU is not routed on the source network.".into());
    }
    if !project.comm.pdu_routed_on(target_pdu, target_network) {
        return Err("The target PDU is not routed on the target network.".into());
    }
    if project.comm.gateway_routes.iter().any(|route| {
        Some(route.id.get()) != edit.id
            && route.gateway == gateway
            && route.source_network == source_network
            && route.source_pdu == source_pdu
            && route.target_network == target_network
            && route.target_pdu == target_pdu
    }) {
        return Err("That gateway route already exists.".into());
    }
    let source_signals = project.comm.pdu_signal_ids(source_pdu);
    let target_signals = project.comm.pdu_signal_ids(target_pdu);
    let mut signal_mappings: Vec<GatewaySignalMapping> = vec![];
    for (index, mapping) in edit.signal_mappings.iter().enumerate() {
        let source = IsignalId(mapping.source);
        let target = IsignalId(mapping.target);
        let source_name = project
            .comm
            .signal(source)
            .map(|signal| signal.name.as_str())
            .unwrap_or("unknown");
        let target_name = project
            .comm
            .signal(target)
            .map(|signal| signal.name.as_str())
            .unwrap_or("unknown");
        if project.comm.signal(source).is_none() {
            return Err(format!(
                "Signal mapping {} names source signal #{}, which is not in the matrix.",
                index + 1,
                mapping.source
            ));
        }
        if project.comm.signal(target).is_none() {
            return Err(format!(
                "Signal mapping {} names target signal #{}, which is not in the matrix.",
                index + 1,
                mapping.target
            ));
        }
        if !source_signals.contains(&source) {
            return Err(format!(
                "Signal {source_name} is not carried by the source PDU."
            ));
        }
        if !target_signals.contains(&target) {
            return Err(format!(
                "Signal {target_name} is not carried by the target PDU."
            ));
        }
        if !mapping.factor.is_finite() || mapping.factor == 0.0 {
            return Err(format!(
                "Signal mapping {source_name} → {target_name} needs a finite, non-zero factor."
            ));
        }
        if !mapping.offset.is_finite() {
            return Err(format!(
                "Signal mapping {source_name} → {target_name} needs a finite offset."
            ));
        }
        if signal_mappings
            .iter()
            .any(|existing| existing.source == source)
        {
            return Err(format!(
                "Signal {source_name} is already mapped by this route."
            ));
        }
        if signal_mappings
            .iter()
            .any(|existing| existing.target == target)
        {
            return Err(format!(
                "Signal {target_name} already receives another source in this route."
            ));
        }
        signal_mappings.push(GatewaySignalMapping {
            source,
            target,
            factor: mapping.factor,
            offset: mapping.offset,
        });
    }

    Ok(GatewayRoute {
        id: GatewayRouteId(u32::MAX),
        gateway,
        source_network,
        source_pdu,
        target_network,
        target_pdu,
        signal_mappings,
    })
}

fn routed_on(project: &Project, pdu: PduId, network: NetworkId) -> bool {
    let mut root = pdu;
    loop {
        if let Some(parent) = project.comm.pdu_container(root) {
            root = parent;
            continue;
        }
        if let Some(parent) = project.comm.multiplexed_parent(root) {
            root = parent;
            continue;
        }
        if let Some(parent) = project.comm.secured_parent(root) {
            root = parent;
            continue;
        }
        break;
    }
    project
        .comm
        .frame_pdu_mappings
        .iter()
        .filter(|mapping| mapping.pdu == root)
        .any(|mapping| {
            project
                .comm
                .frame(mapping.frame)
                .is_some_and(|frame| frame.network == network)
        })
        || project.comm.soad_bundles.iter().any(|bundle| {
            bundle.network == Some(network) && bundle.pdus.iter().any(|route| route.pdu == root)
        })
}
