//! Gateway route consistency checks.

use super::*;

impl Comm {
    /// The object that actually travels on a frame or SoAd route: a contained,
    /// multiplexed or secured PDU is carried by its outermost parent.
    pub fn pdu_root(&self, pdu: PduId) -> PduId {
        let mut root = pdu;
        loop {
            if let Some(parent) = self.pdu_container(root) {
                root = parent;
                continue;
            }
            if let Some(parent) = self.multiplexed_parent(root) {
                root = parent;
                continue;
            }
            if let Some(parent) = self.secured_parent(root) {
                root = parent;
                continue;
            }
            return root;
        }
    }

    /// True when the PDU, or the container/multiplexed/secured root that carries
    /// it, reaches `network` through a frame or a SoAd bundle.
    pub fn pdu_routed_on(&self, pdu: PduId, network: NetworkId) -> bool {
        let root = self.pdu_root(pdu);
        self.frame_pdu_mappings
            .iter()
            .filter(|mapping| mapping.pdu == root)
            .any(|mapping| {
                self.frame(mapping.frame)
                    .is_some_and(|frame| frame.network == network)
            })
            || self.soad_bundles.iter().any(|bundle| {
                bundle.network == Some(network) && bundle.pdus.iter().any(|route| route.pdu == root)
            })
    }

    /// The cycle time of the frame that carries this PDU on `network`, if a CAN
    /// frame carries it. A PDU that only travels through SoAd has no cycle.
    pub fn frame_cycle_on(&self, pdu: PduId, network: NetworkId) -> Option<u32> {
        let root = self.pdu_root(pdu);
        self.frame_pdu_mappings
            .iter()
            .filter(|mapping| mapping.pdu == root)
            .filter_map(|mapping| self.frame(mapping.frame))
            .find(|frame| frame.network == network)
            .and_then(|frame| frame.cycle_ms)
    }

    /// Problems that make a gateway route unroutable. These are validation facts,
    /// not write blockers: an imported matrix may still be inspected while the
    /// operator repairs the route.
    pub fn gateway_diagnostics(&self) -> Vec<Diagnostic> {
        let mut issues = vec![];
        for route in &self.gateway_routes {
            let path = format!("/Gateway/GatewayRoute/{}", route.id.get());
            let gateway = self.ecu(route.gateway).map(|ecu| ecu.name.as_str());
            let source = self
                .network(route.source_network)
                .map(|network| network.name.as_str());
            let target = self
                .network(route.target_network)
                .map(|network| network.name.as_str());
            let (Some(gateway), Some(source), Some(target)) = (gateway, source, target) else {
                issues.push(route_issue(
                    &path,
                    "A gateway route names an ECU or network that is no longer in the matrix.",
                ));
                continue;
            };
            let networks = self.networks_of_ecu(route.gateway);
            if !networks.contains(&route.source_network)
                || !networks.contains(&route.target_network)
            {
                issues.push(route_issue(
                    &path,
                    format!("Gateway {gateway} does not connect both {source} and {target}."),
                ));
            }
            if self.pdu(route.source_pdu).is_none() || self.pdu(route.target_pdu).is_none() {
                issues.push(route_issue(
                    &path,
                    "A gateway route names a PDU that is no longer in the matrix.",
                ));
                continue;
            }
            if !self.pdu_routed_on(route.source_pdu, route.source_network) {
                issues.push(route_issue(
                    &path,
                    format!("Source PDU of gateway {gateway} is not routed on {source}."),
                ));
            }
            if !self.pdu_routed_on(route.target_pdu, route.target_network) {
                issues.push(route_issue(
                    &path,
                    format!("Target PDU of gateway {gateway} is not routed on {target}."),
                ));
            }
            let source_signals = self.pdu_signal_ids(route.source_pdu);
            let target_signals = self.pdu_signal_ids(route.target_pdu);
            for mapping in &route.signal_mappings {
                let source_signal = self.signal(mapping.source);
                let target_signal = self.signal(mapping.target);
                if source_signal.is_none()
                    || target_signal.is_none()
                    || !source_signals.contains(&mapping.source)
                    || !target_signals.contains(&mapping.target)
                {
                    issues.push(route_issue(
                        &path,
                        "A gateway signal mapping names a signal that is not carried by its source or target PDU.",
                    ));
                    continue;
                }
                if !mapping.factor.is_finite() || mapping.factor == 0.0 {
                    issues.push(route_issue(
                        &path,
                        "A gateway signal mapping has a zero or non-finite factor.",
                    ));
                }
                if !mapping.offset.is_finite() {
                    issues.push(route_issue(
                        &path,
                        "A gateway signal mapping has a non-finite offset.",
                    ));
                }
            }
            if let (Some(source_cycle), Some(target_cycle)) = (
                self.frame_cycle_on(route.source_pdu, route.source_network),
                self.frame_cycle_on(route.target_pdu, route.target_network),
            ) && target_cycle > source_cycle
            {
                let source_pdu = self
                    .pdu(route.source_pdu)
                    .map(|pdu| pdu.name.as_str())
                    .unwrap_or("source PDU");
                let target_pdu = self
                    .pdu(route.target_pdu)
                    .map(|pdu| pdu.name.as_str())
                    .unwrap_or("target PDU");
                issues.push(route_issue(
                    &path,
                    format!(
                        "Gateway {gateway} receives {source_pdu} every {source_cycle} ms but sends {target_pdu} every {target_cycle} ms on {target}; messages arriving faster than the target frame are dropped."
                    ),
                ));
            }
        }
        issues
    }
}

fn route_issue(path: &str, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        code: "RXA-1155".into(),
        message: message.into(),
        object: None,
        arxml_path: Some(path.into()),
        source_file: None,
        suggested_action: Some(
            "Correct the gateway route or the network membership, then validate again.".into(),
        ),
        phase: Phase::Validation,
        fix: None,
    }
}
