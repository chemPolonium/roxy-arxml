//! The writer itself: validation, naming, and the packages for clusters, PDUs,
//! frames, ECUs, base types and groups.

use super::*;

/// A signal PDU's group routing. A contained signal PDU inherits the routing
/// of its container, because a container itself is not a member of an
/// I-SIGNAL-I-PDU group.
fn routed_senders(comm: &Comm, pdu: &Pdu) -> Vec<EcuId> {
    if pdu.kind == PduKind::Container || pdu.kind == PduKind::Secured {
        return vec![];
    }
    if pdu.kind == PduKind::Multiplexed {
        let mut senders = comm.pdu_relation_senders(pdu.id);
        senders.sort_unstable();
        senders.dedup();
        return senders;
    }
    let mut senders = vec![];
    let mut cursor = Some(pdu.id);
    while let Some(id) = cursor {
        senders.extend(comm.pdu_relation_senders(id));
        cursor = comm
            .pdu_container(id)
            .or_else(|| comm.multiplexed_parent(id))
            .or_else(|| comm.secured_parent(id));
    }
    senders.sort_unstable();
    senders.dedup();
    senders
}

fn routed_receivers(comm: &Comm, pdu: &Pdu) -> Vec<EcuId> {
    if pdu.kind == PduKind::Container || pdu.kind == PduKind::Secured {
        return vec![];
    }
    if pdu.kind == PduKind::Multiplexed {
        let mut receivers = comm.pdu_relation_receivers(pdu.id);
        receivers.sort_unstable();
        receivers.dedup();
        return receivers;
    }
    let mut receivers = vec![];
    let mut cursor = Some(pdu.id);
    while let Some(id) = cursor {
        receivers.extend(comm.pdu_relation_receivers(id));
        cursor = comm
            .pdu_container(id)
            .or_else(|| comm.multiplexed_parent(id))
            .or_else(|| comm.secured_parent(id));
    }
    receivers.sort_unstable();
    receivers.dedup();
    receivers
}

/// The ARXML object tag a PDU reference names.
fn pdu_tag(pdu: &Pdu) -> &'static str {
    match pdu.kind {
        PduKind::Signal => "I-SIGNAL-I-PDU",
        PduKind::Container => "CONTAINER-I-PDU",
        PduKind::Multiplexed => "MULTIPLEXED-I-PDU",
        PduKind::Secured => "SECURED-I-PDU",
    }
}

impl<'a> MatrixWriter<'a> {
    pub(super) fn new(project: &'a Project) -> Self {
        Self {
            project,
            comm: &project.comm,
            tree: Tree::default(),
            lines: vec![],
            blocked: false,
            written_groups: 0,
            used_bases: BTreeSet::new(),
            base_names: Names::default(),
            base_short: HashMap::new(),
            units: BTreeMap::new(),
            unit_names: Names::default(),
            pdu_names: Names::default(),
            frame_names: Names::default(),
            ecu_names: Names::default(),
            network_names: Names::default(),
            group_names: Names::default(),
            compu_names: Names::default(),
            compu_paths: HashMap::new(),
            system_names: Names::default(),
            system_short: HashMap::new(),
            pdu_group_names: Names::default(),
            signal_names: HashMap::new(),
            trigger_names: HashMap::new(),
            port_names: HashMap::new(),
            pdu_short: HashMap::new(),
            pdu_paths: HashMap::new(),
            pdu_trigger_short: HashMap::new(),
            pdu_trigger_paths: HashMap::new(),
            secured_trigger_short: HashMap::new(),
            secured_trigger_paths: HashMap::new(),
            secure_names: Names::default(),
            secure_auth_short: HashMap::new(),
            secure_auth_paths: HashMap::new(),
            secure_fresh_short: HashMap::new(),
            secure_fresh_paths: HashMap::new(),
            signal_short: HashMap::new(),
            signal_paths: HashMap::new(),
            signal_trigger_paths: HashMap::new(),
            group_trigger_paths: HashMap::new(),
            system_paths: HashMap::new(),
            signal_pdu: HashMap::new(),
            signal_start: HashMap::new(),
            signal_order: HashMap::new(),
            signal_update: HashMap::new(),
            frame_pdu: HashMap::new(),
            frame_start: HashMap::new(),
            frame_order: HashMap::new(),
            frame_short: HashMap::new(),
            frame_paths: HashMap::new(),
            trigger_short: HashMap::new(),
            group_short: HashMap::new(),
            ecu_short: HashMap::new(),
            ecu_paths: HashMap::new(),
            network_short: HashMap::new(),
            ecu_ports: HashMap::new(),
            ecu_groups: HashMap::new(),
            socket_names: Names::default(),
            socket_short: HashMap::new(),
            socket_paths: HashMap::new(),
            socket_endpoint_short: HashMap::new(),
            network_endpoint_names: Names::default(),
            network_endpoint_short: HashMap::new(),
            network_endpoint_paths: HashMap::new(),
            bundle_names: Names::default(),
            bundle_short: HashMap::new(),
            bundle_paths: HashMap::new(),
            soad_trigger_names: Names::default(),
            soad_trigger_short: HashMap::new(),
            soad_trigger_paths: HashMap::new(),
            routing_group_names: Names::default(),
            routing_group_paths: BTreeMap::new(),
            pdu_ports: BTreeMap::new(),
            signal_ports: BTreeMap::new(),
        }
    }

    pub(super) fn run(&mut self) {
        self.validate();
        if self.blocked {
            return;
        }
        self.prepare_names();
        self.write_clusters();
        self.write_system();
        self.write_routing_groups();
        self.write_someip_note();
        self.write_soad_notes();
        self.write_pdu_groups();
        self.write_pdus();
        self.write_secure_props();
        self.write_frames();
        self.write_ecus();
        self.write_signals();
        self.write_base_types();
        self.write_signal_groups();
        self.write_notes();
        self.lines.insert(0, self.summary_line());
    }

    // -- validation and names -------------------------------------------------

    fn validate(&mut self) {
        if self.comm.signals.is_empty() {
            self.block(
                None,
                "Written matrix",
                "The matrix has no signals, so there is nothing to write.",
            );
            return;
        }
        let mut mapped_signals = HashSet::new();
        for mapping in &self.comm.isignal_pdu_mappings {
            if !mapped_signals.insert(mapping.isignal) {
                self.block(
                    Some(Key::new(Kind::Signal, mapping.isignal)),
                    "Written signals",
                    "An I-Signal has more than one ISignalToIPduMapping.",
                );
            }
        }
        let mut mapped_frames = HashSet::new();
        for mapping in &self.comm.frame_pdu_mappings {
            if !mapped_frames.insert(mapping.frame) {
                let flexray = self
                    .comm
                    .frame(mapping.frame)
                    .and_then(|frame| self.comm.network(frame.network))
                    .is_some_and(|network| network.medium.eq_ignore_ascii_case("FlexRay"));
                if !flexray {
                    self.block(
                        Some(Key::new(Kind::Frame, mapping.frame)),
                        "Written frames",
                        "A frame has more than one PDU-to-frame mapping; CAN and LIN allow one PDU per frame.",
                    );
                }
            }
        }
        for signal in &self.comm.signals {
            if signal
                .system_signal
                .is_some_and(|id| self.comm.system_signal(id).is_none())
            {
                self.block(
                    Some(Key::new(Kind::Signal, signal.id)),
                    &format!("Signal {}", signal.name),
                    "It references a SYSTEM-SIGNAL that is not in the matrix.",
                );
            }
            let Some(mapping) = self.comm.isignal_pdu_mapping(signal.id) else {
                self.block(
                    Some(Key::new(Kind::Signal, signal.id)),
                    &format!("Signal {}", signal.name),
                    "It is not mapped into a PDU, so its position has nowhere to go.",
                );
                continue;
            };
            if self.comm.pdu(mapping.pdu).is_none() {
                self.block(
                    Some(Key::new(Kind::Signal, signal.id)),
                    &format!("Signal {}", signal.name),
                    format!(
                        "It names PDU #{}, which the matrix does not contain; its position has nowhere to go.",
                        mapping.pdu
                    ),
                );
            }
            if let Some(bit) = mapping.update_bit {
                if let Some(pdu) = self.comm.pdu(mapping.pdu) {
                    let overlapping = self
                        .comm
                        .isignal_pdu_mappings
                        .iter()
                        .filter(|other| other.pdu == mapping.pdu)
                        .any(|other| {
                            self.comm.signal(other.isignal).is_some_and(|signal| {
                                u64::from(bit) >= u64::from(other.start_bit)
                                    && u64::from(bit)
                                        < u64::from(other.start_bit) + u64::from(signal.length)
                            })
                        });
                    if u64::from(bit) >= u64::from(pdu.length) * 8 || overlapping {
                        self.block(
                            Some(Key::new(Kind::Signal, signal.id)),
                            &format!("Signal {}", signal.name),
                            format!(
                                "Its update bit {bit} is outside PDU {} or overlaps a signal.",
                                pdu.name
                            ),
                        );
                    }
                }
            }
            if let Some(id) = signal.base_type {
                match self.comm.base_type(id) {
                    None => self.block(
                        Some(Key::new(Kind::Signal, signal.id)),
                        &format!("Signal {}", signal.name),
                        "It refers to a base type that is no longer in the catalog.",
                    ),
                    Some(base) if base.size < signal.length => self.block(
                        Some(Key::new(Kind::Signal, signal.id)),
                        &format!("Signal {}", signal.name),
                        format!(
                            "It is {} bit(s) long, but base type {} is only {} bit(s).",
                            signal.length, base.name, base.size
                        ),
                    ),
                    Some(base) if base.platform_name().is_none() => self.block(
                        Some(Key::new(Kind::Signal, signal.id)),
                        &format!("Signal {}", signal.name),
                        format!(
                            "Base type {} ({} bit, {}) cannot be expressed as a platform type.",
                            base.name, base.size, base.encoding
                        ),
                    ),
                    Some(_) => {}
                }
            }
        }
        for pdu in &self.comm.pdus {
            for id in self.comm.pdu_direct_signal_ids(pdu.id) {
                if self.comm.signal(id).is_none() {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("PDU {}", pdu.name),
                        format!("It lists signal #{id}, which no longer exists in the matrix."),
                    );
                }
            }
            for relation in self
                .comm
                .pdu_ecu_relations
                .iter()
                .filter(|relation| relation.pdu == pdu.id)
            {
                if self.comm.ecu(relation.ecu).is_none() {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("PDU {}", pdu.name),
                        "A sender or receiver is not an ECU in the matrix.",
                    );
                }
            }
            if let Some(frame) = self.comm.pdu_frame(pdu.id)
                && self.comm.frame(frame).is_none()
            {
                self.block(
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("PDU {}", pdu.name),
                    format!("It names frame #{frame}, which no longer exists in the matrix."),
                );
            }
        }
        for network in &self.comm.networks {
            if network.physical_layer.is_some() && !network.medium.eq_ignore_ascii_case("Ethernet")
            {
                self.block(
                    Some(Key::new(Kind::Network, network.id)),
                    &format!("Network {}", network.name),
                    "A physical layer can only be set on an Ethernet network.",
                );
            }
            if !network.medium.eq_ignore_ascii_case("Ethernet") && !network.vlans.is_empty() {
                self.block(
                    Some(Key::new(Kind::Network, network.id)),
                    &format!("Network {}", network.name),
                    "VLAN identifiers can only be set on an Ethernet network.",
                );
            }
            let mut seen_vlans = HashSet::new();
            for vlan in &network.vlans {
                if *vlan > 4095 {
                    self.block(
                        Some(Key::new(Kind::Network, network.id)),
                        &format!("Network {}", network.name),
                        "A VLAN identifier must be between 0 and 4095.",
                    );
                }
                if !seen_vlans.insert(*vlan) {
                    self.block(
                        Some(Key::new(Kind::Network, network.id)),
                        &format!("Network {}", network.name),
                        format!("VLAN {vlan} is configured more than once."),
                    );
                }
            }
        }
        let mut macs: HashMap<String, EcuId> = HashMap::new();
        for ecu in &self.comm.ecus {
            let on_ethernet = self.comm.networks_of_ecu(ecu.id).iter().any(|id| {
                self.comm
                    .network(*id)
                    .is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
            });
            match &ecu.ethernet_mac {
                Some(mac) => {
                    if !on_ethernet {
                        self.block(
                            Some(Key::new(Kind::Ecu, ecu.id)),
                            &format!("ECU {}", ecu.name),
                            "It has an Ethernet MAC but is not on an Ethernet network.",
                        );
                    }
                    match crate::model::normalize_mac(mac) {
                        Ok(normalized) => {
                            if let Some(other) = macs.insert(normalized.clone(), ecu.id) {
                                self.block(
                                    Some(Key::new(Kind::Ecu, ecu.id)),
                                    &format!("ECU {}", ecu.name),
                                    format!(
                                        "Ethernet MAC {normalized} is also used by ECU #{}.",
                                        other
                                    ),
                                );
                            }
                        }
                        Err(reason) => self.block(
                            Some(Key::new(Kind::Ecu, ecu.id)),
                            &format!("ECU {}", ecu.name),
                            format!("It carries an invalid Ethernet MAC {mac}: {reason}"),
                        ),
                    }
                }
                None if on_ethernet => {
                    self.lines.push(
                        ReportLine::new(
                            ReportKind::NeedsReview,
                            "RXA-3312",
                            Some(Key::new(Kind::Ecu, ecu.id)),
                            format!("ECU {}", ecu.name),
                            "It is on an Ethernet network but has no MAC address; the written Ethernet controller has none.",
                        )
                        .action("Edit the ECU and set its Ethernet MAC address."),
                    );
                }
                None => {}
            }
        }
        for relation in &self.comm.ecu_network_relations {
            let ecu_name = self
                .comm
                .ecu(relation.ecu)
                .map(|ecu| ecu.name.as_str())
                .unwrap_or("ECU");
            let Some(network) = self.comm.network(relation.network) else {
                self.block_with_code(
                    "RXA-3313",
                    Some(Key::new(Kind::Ecu, relation.ecu)),
                    &format!("ECU {ecu_name}"),
                    "It is attached to a network that is not in the matrix.",
                );
                continue;
            };
            let memberships: Vec<&crate::model::EcuVlanMembership> = self
                .comm
                .ecu_vlan_memberships
                .iter()
                .filter(|membership| {
                    membership.ecu == relation.ecu && membership.network == relation.network
                })
                .collect();
            if !network.medium.eq_ignore_ascii_case("Ethernet") {
                if !memberships.is_empty() || relation.default_vlan.is_some() {
                    self.block_with_code(
                        "RXA-3313",
                        Some(Key::new(Kind::Ecu, relation.ecu)),
                        &format!("ECU {ecu_name}"),
                        format!(
                            "It has VLAN memberships on {}, which is not an Ethernet network.",
                            network.name
                        ),
                    );
                }
                continue;
            }
            let mut seen = vec![];
            for membership in memberships {
                if !network.vlans.contains(&membership.vlan) {
                    self.block_with_code(
                        "RXA-3313",
                        Some(Key::new(Kind::Ecu, relation.ecu)),
                        &format!("ECU {ecu_name}"),
                        format!(
                            "It is a member of VLAN {}, which network {} does not configure.",
                            membership.vlan, network.name
                        ),
                    );
                }
                if seen.contains(&membership.vlan) {
                    self.block_with_code(
                        "RXA-3313",
                        Some(Key::new(Kind::Ecu, relation.ecu)),
                        &format!("ECU {ecu_name}"),
                        format!(
                            "VLAN {} is listed more than once in its memberships on {}.",
                            membership.vlan, network.name
                        ),
                    );
                }
                seen.push(membership.vlan);
            }
            if let Some(default) = relation.default_vlan
                && !seen.contains(&default)
            {
                self.block_with_code(
                    "RXA-3313",
                    Some(Key::new(Kind::Ecu, relation.ecu)),
                    &format!("ECU {ecu_name}"),
                    format!(
                        "Its default VLAN {default} is not one of its memberships on {}.",
                        network.name
                    ),
                );
            }
        }
        for frame in &self.comm.frames {
            if let Some(mapping) = self.comm.frame_pdu_mapping(frame.id) {
                if self.comm.pdu(mapping.pdu).is_none() {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "It carries a PDU that is no longer in the matrix.",
                    );
                }
                if mapping.start_position % 8 != 0 {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "Its PDU mapping is not byte aligned.",
                    );
                }
                if let Some(pdu) = self.comm.pdu(mapping.pdu)
                    && u64::from(mapping.start_position / 8) + u64::from(pdu.length)
                        > u64::from(frame.length)
                {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        format!(
                            "Its PDU {} at byte {} does not fit the {} byte(s) frame.",
                            pdu.name,
                            mapping.start_position / 8,
                            frame.length
                        ),
                    );
                }
            }
            if self.comm.network(frame.network).is_none() {
                self.block(
                    Some(Key::new(Kind::Frame, frame.id)),
                    &format!("Frame {}", frame.name),
                    "Its network is not in the matrix, so the frame has no cluster to sit under.",
                );
            } else if let Some(ethernet) = &frame.ethernet {
                if let Some(vlan) = frame.vlan_id
                    && !self
                        .comm
                        .network(frame.network)
                        .is_some_and(|network| network.vlans.contains(&vlan))
                {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        format!(
                            "It is triggered on VLAN {vlan}, which its network does not configure."
                        ),
                    );
                } else if let Some(vlan) = frame.vlan_id
                    && let Some(network) = self.comm.network(frame.network)
                {
                    let on_network = self.comm.ecus_of_network(network.id);
                    let mut involved = self.comm.frame_senders(frame.id);
                    involved.extend(self.comm.frame_receivers(frame.id));
                    involved.sort_unstable();
                    involved.dedup();
                    for ecu in involved.into_iter().filter(|ecu| on_network.contains(ecu)) {
                        if !self.comm.ecu_vlans(ecu, network.id).contains(&vlan) {
                            let ecu_name = self
                                .comm
                                .ecu(ecu)
                                .map(|ecu| ecu.name.as_str())
                                .unwrap_or("an ECU");
                            self.block_with_code(
                                "RXA-3313",
                                Some(Key::new(Kind::Frame, frame.id)),
                                &format!("Frame {}", frame.name),
                                format!(
                                    "ECU {ecu_name} sends or receives it on VLAN {vlan} but is not a member of that VLAN on {}.",
                                    network.name
                                ),
                            );
                        }
                    }
                }
                if frame.can_fd {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "An Ethernet frame cannot use CAN FD.",
                    );
                }
                let kind = ethernet.frame_type.trim();
                if matches!(kind, "Generic" | "User defined" | "IEEE1722")
                    && self.comm.frame_pdu_id(frame.id).is_some()
                {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "A frame-type-based Ethernet frame cannot also carry an I-SIGNAL-I-PDU.",
                    );
                }
                if kind == "IEEE1722" && !ethernet.has_ieee1722_attributes() {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "An IEEE 1722 frame needs relative presentation time, stream identifier, sub-type and version.",
                    );
                }
            } else if let Some(network) = self.comm.network(frame.network)
                && network.medium.eq_ignore_ascii_case("FlexRay")
            {
                let cluster = network.flexray.clone().unwrap_or_default();
                match &frame.flexray {
                    None => self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "A FlexRay frame needs a slot and cycle schedule.",
                    ),
                    Some(schedule) => {
                        if frame.length == 0 || frame.length > 254 || frame.length % 2 != 0 {
                            self.block(
                                Some(Key::new(Kind::Frame, frame.id)),
                                &format!("Frame {}", frame.name),
                                "A FlexRay frame is an even number of bytes from 2 to 254.",
                            );
                        } else if schedule.slot_id <= cluster.static_slot_count
                            && frame.length != u32::from(cluster.payload_length_static) * 2
                        {
                            self.block(
                                Some(Key::new(Kind::Frame, frame.id)),
                                &format!("Frame {}", frame.name),
                                "A static FlexRay frame must use the cluster's static payload length.",
                            );
                        }
                    }
                }
            } else if let Some(network) = self.comm.network(frame.network) {
                if frame.vlan_id.is_some() {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "A CAN frame cannot be assigned to a VLAN.",
                    );
                }
                if frame.can_fd && !network.can_fd {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "It uses CAN FD but its network does not support CAN FD.",
                    );
                } else if frame.can_fd && frame.length > 64 {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "A CAN FD frame is limited to 64 bytes.",
                    );
                } else if !frame.can_fd && frame.length > 8 {
                    self.block(
                        Some(Key::new(Kind::Frame, frame.id)),
                        &format!("Frame {}", frame.name),
                        "A classic CAN frame is limited to 8 bytes; mark it as a CAN FD frame.",
                    );
                }
            }
        }
        for group in &self.comm.groups {
            for id in self.comm.group_members(group.id) {
                if self.comm.signal(id).is_none() {
                    self.block(
                        Some(Key::new(Kind::SignalGroup, group.id)),
                        &format!("Signal group {}", group.name),
                        format!("It lists signal #{id}, which no longer exists in the matrix."),
                    );
                }
            }
        }
        self.validate_containers();
        self.validate_multiplexed();
        self.validate_secured();
        self.validate_flexray_schedule();
    }

    /// Scheduling is cross-frame, so it lives beside the other structural
    /// checks: a file whose FlexRay triggerings overlap cannot be imported
    /// consistently, and the same rows appear in the `Problems` list.
    fn validate_flexray_schedule(&mut self) {
        for issue in crate::model::flexray_schedule_issues(self.project) {
            self.block_with_code(issue.code, Some(issue.key), &issue.subject, issue.reason);
        }
    }

    fn validate_multiplexed(&mut self) {
        for pdu in self.comm.pdus.clone() {
            if pdu.kind == PduKind::Multiplexed {
                let Some(selector) = &pdu.selector else {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Multiplexed PDU {}", pdu.name),
                        "It has no selector field.",
                    );
                    continue;
                };
                if !(1..=16).contains(&selector.length) {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Multiplexed PDU {}", pdu.name),
                        format!(
                            "Its selector field is {} bit(s) long; AUTOSAR allows 1 to 16.",
                            selector.length
                        ),
                    );
                }
                if u64::from(selector.start_bit) + u64::from(selector.length)
                    > u64::from(pdu.length) * 8
                {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Multiplexed PDU {}", pdu.name),
                        "Its selector field does not fit the PDU length.",
                    );
                }
                let parts: Vec<_> = self
                    .comm
                    .multiplexed_parts(pdu.id)
                    .into_iter()
                    .cloned()
                    .collect();
                let dynamic: Vec<_> = parts
                    .iter()
                    .filter(|part| part.selector_code.is_some())
                    .collect();
                if dynamic.is_empty() {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Multiplexed PDU {}", pdu.name),
                        "It has no dynamic part.",
                    );
                }
                let mut codes = HashSet::new();
                for part in &parts {
                    if let Some(code) = part.selector_code
                        && !codes.insert(code)
                    {
                        self.block(
                            Some(Key::new(Kind::Pdu, pdu.id)),
                            &format!("Multiplexed PDU {}", pdu.name),
                            format!("Selector code {code} is used more than once."),
                        );
                    }
                    let Some(child) = self.comm.pdu(part.part) else {
                        self.block(
                            Some(Key::new(Kind::Pdu, pdu.id)),
                            &format!("Multiplexed PDU {}", pdu.name),
                            "A part PDU is no longer in the matrix.",
                        );
                        continue;
                    };
                    if child.kind != PduKind::Signal {
                        self.block(
                            Some(Key::new(Kind::Pdu, pdu.id)),
                            &format!("Multiplexed PDU {}", pdu.name),
                            format!("Part {} is not an I-SIGNAL-I-PDU.", child.name),
                        );
                    }
                    if child.length > pdu.length {
                        self.block(
                            Some(Key::new(Kind::Pdu, pdu.id)),
                            &format!("Multiplexed PDU {}", pdu.name),
                            format!(
                                "Part {} is {} byte(s) long, but the multiplexed PDU is only {}.",
                                child.name, child.length, pdu.length
                            ),
                        );
                    }
                    if self.comm.pdu_frame(child.id).is_some() {
                        self.block(
                            Some(Key::new(Kind::Pdu, pdu.id)),
                            &format!("Multiplexed PDU {}", pdu.name),
                            format!("Part {} is also mapped to a frame.", child.name),
                        );
                    }
                    if self.comm.contained_mapping(child.id).is_some() {
                        self.block(
                            Some(Key::new(Kind::Pdu, pdu.id)),
                            &format!("Multiplexed PDU {}", pdu.name),
                            format!("Part {} is also contained in a container.", child.name),
                        );
                    }
                    if part.selector_code.is_some() {
                        let selector_range = u64::from(selector.start_bit)
                            ..u64::from(selector.start_bit) + u64::from(selector.length);
                        for mapping in self
                            .comm
                            .isignal_pdu_mappings
                            .iter()
                            .filter(|mapping| mapping.pdu == child.id)
                        {
                            if Some(mapping.isignal) == selector.signal {
                                continue;
                            }
                            if let Some(signal) = self.comm.signal(mapping.isignal) {
                                let range = u64::from(mapping.start_bit)
                                    ..u64::from(mapping.start_bit) + u64::from(signal.length);
                                if range.start < selector_range.end
                                    && selector_range.start < range.end
                                {
                                    self.block(
                                        Some(Key::new(Kind::Pdu, pdu.id)),
                                        &format!("Multiplexed PDU {}", pdu.name),
                                        format!(
                                            "Signal {} in part {} overlaps the selector field.",
                                            signal.name, child.name
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
                let selector_mapped = selector.signal.is_some_and(|signal| {
                    self.comm
                        .signal(signal)
                        .is_some_and(|signal| signal.length == selector.length)
                        && dynamic.iter().any(|part| {
                            self.comm.isignal_pdu_mappings.iter().any(|mapping| {
                                mapping.pdu == part.part
                                    && mapping.isignal == signal
                                    && mapping.start_bit == selector.start_bit
                            })
                        })
                });
                if !selector_mapped {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Multiplexed PDU {}", pdu.name),
                        "No dynamic part maps a selector signal at the selector field.",
                    );
                }
            }
            if self.comm.multiplexed_parent(pdu.id).is_some() {
                if pdu.kind != PduKind::Signal {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("PDU {}", pdu.name),
                        "A multiplexed part must stay an I-SIGNAL-I-PDU.",
                    );
                }
                if self.comm.pdu_frame(pdu.id).is_some() {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("PDU {}", pdu.name),
                        "It is part of a multiplexed PDU and cannot also be mapped to a frame.",
                    );
                }
            }
        }
    }

    fn validate_secured(&mut self) {
        for pdu in self.comm.pdus.clone() {
            if pdu.kind != PduKind::Secured {
                continue;
            }
            if self.comm.secured_parent(pdu.id).is_some() {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    "A SecuredIPdu cannot itself be the payload of another SecuredIPdu.",
                );
            }
            let Some(props) = pdu.secured.as_ref() else {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    "It has no secure communication properties.",
                );
                continue;
            };
            if self.comm.pdu_container(pdu.id).is_some()
                || self.comm.multiplexed_parent(pdu.id).is_some()
            {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    "A SecuredIPdu cannot be contained in a container or multiplexed PDU.",
                );
            }
            if !self.comm.pdu_direct_signal_ids(pdu.id).is_empty() {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    "It maps signals directly; the protected signals belong to its payload PDU.",
                );
            }
            let Some(payload_id) = self.comm.secured_payload(pdu.id) else {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    "It names no payload PDU.",
                );
                continue;
            };
            let Some(payload) = self.comm.pdu(payload_id) else {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    "Its payload PDU is no longer in the matrix.",
                );
                continue;
            };
            if payload.kind == PduKind::Secured {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    "Its payload is another SecuredIPdu; secured PDUs cannot be nested.",
                );
            }
            if payload.length > pdu.length {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    format!(
                        "It is {} byte(s) long but its payload {} is {} byte(s) long.",
                        pdu.length, payload.name, payload.length
                    ),
                );
            }
            let payload_frame = self.comm.pdu_frame(payload_id);
            if !props.use_as_cryptographic_ipdu && payload_frame.is_some() {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    "It carries the payload in the same message, but that payload is also mapped to a frame.",
                );
            }
            if props.use_as_cryptographic_ipdu && payload_frame.is_none() {
                self.block_with_code(
                    "RXA-3314",
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Secured PDU {}", pdu.name),
                    "It uses the cryptographic form, so its payload must be mapped to its own frame.",
                );
            }
            if !props.use_as_cryptographic_ipdu {
                let authenticator = props
                    .authentication_props
                    .and_then(|id| self.comm.secure_authentication(id))
                    .and_then(|props| props.auth_info_tx_length)
                    .unwrap_or(0);
                let needed = u64::from(payload.length) + u64::from(authenticator);
                if u64::from(pdu.length) < needed {
                    self.block_with_code(
                        "RXA-3314",
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Secured PDU {}", pdu.name),
                        format!(
                            "It must be at least {needed} byte(s): payload {} plus {authenticator} byte(s) of authentication information.",
                            payload.name
                        ),
                    );
                }
            }
        }
    }

    fn validate_containers(&mut self) {
        for pdu in self.comm.pdus.clone() {
            if self.comm.pdu_container(pdu.id).is_some() && self.comm.pdu_frame(pdu.id).is_some() {
                self.block(
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("PDU {}", pdu.name),
                    "It is contained in a ContainerIPdu and cannot also be mapped to a frame.",
                );
            }
            if pdu.kind != PduKind::Container {
                continue;
            }
            if let Some(frame) = self
                .comm
                .pdu_frame(pdu.id)
                .and_then(|id| self.comm.frame(id))
                && !frame.can_fd
            {
                self.block(
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Container {}", pdu.name),
                    "It is mapped to a frame that is not CAN FD.",
                );
            }
            let header_size = u64::from(pdu.header_type.header_size());
            let mut used = 0u64;
            let mut header_ids = HashSet::new();
            let mut ranges: Vec<(u64, u64, &str)> = vec![];
            let mappings: Vec<ContainedPduMapping> = self
                .comm
                .container_mappings(pdu.id)
                .into_iter()
                .cloned()
                .collect();
            for mapping in &mappings {
                let Some(child) = self.comm.pdu(mapping.pdu) else {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Container {}", pdu.name),
                        format!(
                            "It contains PDU #{}, which is not in the matrix.",
                            mapping.pdu
                        ),
                    );
                    continue;
                };
                if child.kind != PduKind::Signal {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Container {}", pdu.name),
                        format!("It contains {}, which is not a signal PDU.", child.name),
                    );
                    continue;
                }
                if self.comm.pdu_container(child.id) != Some(pdu.id) {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Container {}", pdu.name),
                        format!("{} does not name it as its container.", child.name),
                    );
                }
                if self.comm.pdu_frame(child.id).is_some() {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Container {}", pdu.name),
                        format!("{} is also mapped to a frame.", child.name),
                    );
                }
                match pdu.header_type {
                    ContainerHeaderType::Short => {
                        if mapping.header_id == 0 || mapping.header_id > 0x00FF_FFFF {
                            self.block(
                                Some(Key::new(Kind::Pdu, pdu.id)),
                                &format!("Container {}", pdu.name),
                                format!(
                                    "Header ID {} of {} does not fit the 24-bit short header.",
                                    mapping.header_id, child.name
                                ),
                            );
                        }
                    }
                    ContainerHeaderType::Long => {
                        if mapping.header_id == 0 {
                            self.block(
                                Some(Key::new(Kind::Pdu, pdu.id)),
                                &format!("Container {}", pdu.name),
                                format!("{} has no positive long header ID.", child.name),
                            );
                        }
                    }
                    ContainerHeaderType::None => {
                        ranges.push((
                            u64::from(mapping.offset),
                            u64::from(mapping.offset) + u64::from(child.length),
                            child.name.as_str(),
                        ));
                    }
                }
                if pdu.header_type != ContainerHeaderType::None
                    && !header_ids.insert(mapping.header_id)
                {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Container {}", pdu.name),
                        format!("Header ID {} is used more than once.", mapping.header_id),
                    );
                }
                used += header_size + u64::from(child.length);
            }
            if used > u64::from(pdu.length) {
                self.block(
                    Some(Key::new(Kind::Pdu, pdu.id)),
                    &format!("Container {}", pdu.name),
                    format!(
                        "It is {} byte(s) long, but its contained PDUs and headers need {used} byte(s).",
                        pdu.length
                    ),
                );
            }
            if pdu.header_type == ContainerHeaderType::None {
                ranges.sort_by_key(|(start, _, _)| *start);
                for pair in ranges.windows(2) {
                    if pair[0].1 > pair[1].0 {
                        self.block(
                            Some(Key::new(Kind::Pdu, pdu.id)),
                            &format!("Container {}", pdu.name),
                            format!("Contained PDUs {} and {} overlap.", pair[0].2, pair[1].2),
                        );
                    }
                }
                if ranges
                    .last()
                    .is_some_and(|(_, end, _)| *end > u64::from(pdu.length))
                {
                    self.block(
                        Some(Key::new(Kind::Pdu, pdu.id)),
                        &format!("Container {}", pdu.name),
                        "A contained PDU ends outside the container length.",
                    );
                }
            }
        }
    }

    fn prepare_names(&mut self) {
        for mapping in self.comm.isignal_pdu_mappings.clone() {
            self.signal_pdu.insert(mapping.isignal, mapping.pdu);
            self.signal_start.insert(mapping.isignal, mapping.start_bit);
            self.signal_order
                .insert(mapping.isignal, mapping.byte_order);
            self.signal_update
                .insert(mapping.isignal, mapping.update_bit);
        }
        for mapping in self.comm.frame_pdu_mappings.clone() {
            self.frame_pdu.insert(mapping.frame, mapping.pdu);
            self.frame_start
                .insert(mapping.frame, mapping.start_position);
            self.frame_order.insert(mapping.frame, mapping.byte_order);
        }
        for system in self.comm.system_signals.clone() {
            let short = self
                .system_names
                .unique(&system.name, &system.id.to_string());
            self.system_short.insert(system.id, short);
        }
        for pdu in self.comm.pdus.clone() {
            let key = Key::new(Kind::Pdu, pdu.id);
            let short = self.pdu_names.unique(&pdu.name, &pdu.id.to_string());
            self.note_rename(key, "PDU", &pdu.name, &short);
            self.pdu_paths
                .insert(pdu.id, format!("/Matrix/Pdus/{short}"));
            self.pdu_short.insert(pdu.id, short);
        }
        for container in self.comm.pdus.clone() {
            if container.kind != PduKind::Container {
                continue;
            }
            let Some(container_short) = self.pdu_short.get(&container.id).cloned() else {
                continue;
            };
            let mappings: Vec<ContainedPduMapping> = self
                .comm
                .container_mappings(container.id)
                .into_iter()
                .cloned()
                .collect();
            for mapping in &mappings {
                let Some(child_short) = self.pdu_short.get(&mapping.pdu).cloned() else {
                    continue;
                };
                self.pdu_trigger_short
                    .insert(mapping.pdu, child_short.clone());
                self.pdu_trigger_paths.insert(
                    mapping.pdu,
                    format!("/Matrix/PduTriggerings/{container_short}/{child_short}"),
                );
            }
        }
        for secured in self.comm.pdus.clone() {
            if secured.kind != PduKind::Secured {
                continue;
            }
            let (Some(secured_short), Some(payload_id)) = (
                self.pdu_short.get(&secured.id).cloned(),
                self.comm.secured_payload(secured.id),
            ) else {
                continue;
            };
            let Some(payload_short) = self.pdu_short.get(&payload_id).cloned() else {
                continue;
            };
            self.secured_trigger_short
                .insert(secured.id, payload_short.clone());
            self.secured_trigger_paths.insert(
                secured.id,
                format!("/Matrix/PduTriggerings/{secured_short}/{payload_short}"),
            );
        }
        for props in self.comm.secure_authentication_props.clone() {
            let short = self.secure_names.unique(&props.name, &props.id.to_string());
            self.secure_auth_short.insert(props.id, short.clone());
            self.secure_auth_paths.insert(
                props.id,
                format!("/Matrix/SecureCommunication/SecOCPropsSet/{short}"),
            );
        }
        for props in self.comm.secure_freshness_props.clone() {
            let short = self.secure_names.unique(&props.name, &props.id.to_string());
            self.secure_fresh_short.insert(props.id, short.clone());
            self.secure_fresh_paths.insert(
                props.id,
                format!("/Matrix/SecureCommunication/SecOCPropsSet/{short}"),
            );
        }
        for frame in self.comm.frames.clone() {
            let key = Key::new(Kind::Frame, frame.id);
            let short = self.frame_names.unique(&frame.name, &frame.id.to_string());
            self.note_rename(key, "Frame", &frame.name, &short);
            self.frame_paths
                .insert(frame.id, format!("/Matrix/Frames/{short}"));
            self.frame_short.insert(frame.id, short);
        }
        for ecu in self.comm.ecus.clone() {
            let key = Key::new(Kind::Ecu, ecu.id);
            let short = self.ecu_names.unique(&ecu.name, &ecu.id.to_string());
            self.note_rename(key, "ECU", &ecu.name, &short);
            self.ecu_paths.insert(ecu.id, format!("/ECU/{short}"));
            self.ecu_short.insert(ecu.id, short);
        }
        for network in self.comm.networks.clone() {
            let key = Key::new(Kind::Network, network.id);
            let short = self
                .network_names
                .unique(&network.name, &network.id.to_string());
            self.note_rename(key, "Network", &network.name, &short);
            self.network_short.insert(network.id, short);
        }
        for socket in self.comm.socket_addresses.clone() {
            let short = self
                .socket_names
                .unique(&socket.name, &socket.id.to_string());
            let endpoint = socket
                .endpoint
                .clone()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| format!("{short}Aep"));
            self.socket_endpoint_short.insert(socket.id, endpoint);
            self.socket_short.insert(socket.id, short.clone());
            let Some(network) = socket.network.and_then(|id| self.comm.network(id)) else {
                continue;
            };
            let network_short = self.network_short[&network.id].clone();
            let channel = ethernet_channel_short(
                &network_short,
                socket.vlan_id,
                network.vlans.first().copied(),
            );
            self.socket_paths.insert(
                socket.id,
                format!("/Cluster/{network_short}/{channel}/{short}"),
            );
            if socket
                .ip_address
                .as_deref()
                .is_some_and(|address| !address.trim().is_empty())
            {
                let endpoint = self
                    .network_endpoint_names
                    .unique(&format!("{short}NetworkEndpoint"), &socket.id.to_string());
                self.network_endpoint_paths.insert(
                    socket.id,
                    format!("/Cluster/{network_short}/{channel}/{endpoint}"),
                );
                self.network_endpoint_short.insert(socket.id, endpoint);
            }
        }
        for bundle in self.comm.soad_bundles.clone() {
            let short = self
                .bundle_names
                .unique(&bundle.name, &bundle.id.to_string());
            self.bundle_short.insert(bundle.id, short.clone());
            let network = bundle.network.and_then(|id| self.comm.network(id));
            if let Some(network) = network {
                let network_short = self.network_short[&network.id].clone();
                let channel = ethernet_channel_short(
                    &network_short,
                    bundle.vlan_id,
                    network.vlans.first().copied(),
                );
                self.bundle_paths.insert(
                    bundle.id,
                    format!("/Cluster/{network_short}/{channel}/{short}"),
                );
            }
            for route in &bundle.pdus {
                if self.soad_trigger_short.contains_key(&route.pdu) {
                    continue;
                }
                let Some(pdu_short) = self.pdu_short.get(&route.pdu).cloned() else {
                    continue;
                };
                let trigger = self.soad_trigger_names.unique(
                    &format!("{pdu_short}SoAdTriggering"),
                    &route.pdu.to_string(),
                );
                let path = network
                    .map(|network| {
                        let network_short = &self.network_short[&network.id];
                        let channel = ethernet_channel_short(
                            network_short,
                            bundle.vlan_id,
                            network.vlans.first().copied(),
                        );
                        format!("/Cluster/{network_short}/{channel}/{trigger}")
                    })
                    .unwrap_or_else(|| format!("/Cluster/{trigger}"));
                self.soad_trigger_paths.insert(route.pdu, path);
                self.soad_trigger_short.insert(route.pdu, trigger);
            }
        }
        for bundle in self.comm.soad_bundles.clone() {
            for route in &bundle.pdus {
                for group in &route.routing_groups {
                    let group = group.trim();
                    if group.is_empty() || self.routing_group_paths.contains_key(group) {
                        continue;
                    }
                    let wanted = group.rsplit('/').next().unwrap_or(group);
                    let short = self.routing_group_names.unique(wanted, group);
                    self.routing_group_paths
                        .insert(group.to_string(), format!("/Matrix/RoutingGroups/{short}"));
                }
            }
        }
        for signal in self.comm.signals.clone() {
            let Some(pdu_id) = self.signal_pdu.get(&signal.id).copied() else {
                continue;
            };
            let Some(pdu_short) = self.pdu_short.get(&pdu_id).cloned() else {
                continue;
            };
            let key = Key::new(Kind::Signal, signal.id);
            let names = self.signal_names.entry(pdu_id).or_default();
            let short = names.unique(&signal.name, &signal.id.to_string());
            self.note_rename(key, "Signal", &signal.name, &short);
            let signal_path = format!("/Matrix/Signals/{pdu_short}/{short}");
            let system_path = signal
                .system_signal
                .and_then(|id| self.system_short.get(&id))
                .map(|short| format!("/Matrix/SystemSignals/{short}"))
                .unwrap_or_else(|| format!("/Matrix/SystemSignals/{pdu_short}/{short}"));
            self.signal_paths.insert(signal.id, signal_path);
            self.system_paths.insert(signal.id, system_path);
            self.signal_short.insert(signal.id, short);
        }
        let mut base_keys = BTreeSet::new();
        for signal in &self.comm.signals {
            base_keys.insert(base_key(self.comm, signal));
        }
        for key in base_keys {
            let (wanted, hint) = match &key {
                BaseKey::Catalog(id) => self
                    .comm
                    .base_type(*id)
                    .map(|base| (base.name.clone(), id.to_string()))
                    .unwrap_or_else(|| (format!("base{id}"), id.to_string())),
                BaseKey::Platform(name) => (name.clone(), name.clone()),
            };
            let short = if identifier_ok(&wanted) && self.base_names.reserve(&wanted) {
                wanted
            } else {
                self.base_names.unique(&wanted, &hint)
            };
            self.base_short.insert(key.clone(), short);
            self.used_bases.insert(key);
        }
        for group in self.comm.groups.clone() {
            let key = Key::new(Kind::SignalGroup, group.id);
            let short = self.group_names.unique(&group.name, &group.id.to_string());
            self.note_rename(key, "Signal group", &group.name, &short);
            self.group_short.insert(group.id, short);
        }
        for frame in self.comm.frames.clone() {
            let short = self.frame_short[&frame.id].clone();
            let wanted = format!("{short}Triggering");
            let names = self
                .trigger_names
                .entry(frame.network)
                .or_insert_with(Names::default);
            let trigger = names.unique(&wanted, &frame.id.to_string());
            self.trigger_short.insert(frame.id, trigger);
        }
        let mut routed_ids: Vec<PduId> = self
            .comm
            .soad_bundles
            .iter()
            .flat_map(|bundle| bundle.pdus.iter().map(|route| route.pdu))
            .collect();
        routed_ids.sort_unstable();
        routed_ids.dedup();
        let soad_pdus: Vec<(PduId, String, Vec<EcuId>, Vec<EcuId>)> = routed_ids
            .into_iter()
            .filter_map(|id| {
                Some((
                    id,
                    self.pdu_short.get(&id)?.clone(),
                    self.comm.pdu_senders(id),
                    self.comm.pdu_receivers(id),
                ))
            })
            .collect();
        let ethernet_ecus: HashSet<EcuId> = self
            .comm
            .ecus
            .iter()
            .filter(|ecu| {
                self.comm.networks_of_ecu(ecu.id).iter().any(|id| {
                    self.comm
                        .network(*id)
                        .is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
                }) || self
                    .comm
                    .socket_addresses
                    .iter()
                    .any(|socket| socket.ecu == Some(ecu.id))
            })
            .map(|ecu| ecu.id)
            .collect();
        for ecu in self.comm.ecus.clone() {
            let mut ports = vec![];
            let ecu_networks = self.comm.networks_of_ecu(ecu.id);
            for frame in self
                .comm
                .frames
                .iter()
                .filter(|frame| ecu_networks.contains(&frame.network))
            {
                let short = self.frame_short[&frame.id].clone();
                let names = self.port_names.entry(ecu.id).or_insert_with(Names::default);
                let port = names.unique(&format!("{short}Port"), &frame.id.to_string());
                ports.push((frame.id, port));
            }
            self.ecu_ports.insert(ecu.id, ports);
            let mut pdu_ports = vec![];
            if ethernet_ecus.contains(&ecu.id) {
                for (pdu, short, senders, receivers) in &soad_pdus {
                    if senders.contains(&ecu.id) {
                        let names = self.port_names.entry(ecu.id).or_insert_with(Names::default);
                        let port = names.unique(&format!("{short}Out"), &pdu.to_string());
                        pdu_ports.push((*pdu, port, true, true));
                    }
                    if receivers.contains(&ecu.id) {
                        let names = self.port_names.entry(ecu.id).or_insert_with(Names::default);
                        let port = names.unique(&format!("{short}In"), &pdu.to_string());
                        pdu_ports.push((*pdu, port, false, true));
                    }
                }
            }
            for frame in self
                .comm
                .frames
                .iter()
                .filter(|frame| ecu_networks.contains(&frame.network))
            {
                let Some(pdu) = self.frame_pdu.get(&frame.id).copied() else {
                    continue;
                };
                let Some(short) = self.pdu_short.get(&pdu).cloned() else {
                    continue;
                };
                let ethernet = self
                    .comm
                    .network(frame.network)
                    .is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"));
                let senders = self.comm.pdu_senders(pdu);
                if senders.contains(&ecu.id)
                    && !pdu_ports
                        .iter()
                        .any(|(id, _, sender, _)| *id == pdu && *sender)
                {
                    let names = self.port_names.entry(ecu.id).or_insert_with(Names::default);
                    let port = names.unique(&format!("{short}Out"), &pdu.to_string());
                    pdu_ports.push((pdu, port, true, ethernet));
                }
                let receivers = self.comm.pdu_receivers(pdu);
                if receivers.contains(&ecu.id)
                    && !pdu_ports
                        .iter()
                        .any(|(id, _, sender, _)| *id == pdu && !*sender)
                {
                    let names = self.port_names.entry(ecu.id).or_insert_with(Names::default);
                    let port = names.unique(&format!("{short}In"), &pdu.to_string());
                    pdu_ports.push((pdu, port, false, ethernet));
                }
            }
            self.pdu_ports.insert(ecu.id, pdu_ports);
            let mut signal_ports = vec![];
            for signal in &self.comm.signals {
                let Some(frame) = self.signal_frame(signal.id) else {
                    continue;
                };
                let Some(frame) = self.comm.frame(frame) else {
                    continue;
                };
                if !ecu_networks.contains(&frame.network) {
                    continue;
                }
                let Some(short) = self.signal_short.get(&signal.id).cloned() else {
                    continue;
                };
                let ethernet = self
                    .comm
                    .network(frame.network)
                    .is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"));
                if self.comm.signal_senders(signal.id).contains(&ecu.id) {
                    let names = self.port_names.entry(ecu.id).or_insert_with(Names::default);
                    let port = names.unique(&format!("{short}Out"), &signal.id.to_string());
                    signal_ports.push((signal.id, port, true, ethernet));
                }
                if self.comm.signal_receivers(signal.id).contains(&ecu.id) {
                    let names = self.port_names.entry(ecu.id).or_insert_with(Names::default);
                    let port = names.unique(&format!("{short}In"), &signal.id.to_string());
                    signal_ports.push((signal.id, port, false, ethernet));
                }
            }
            self.signal_ports.insert(ecu.id, signal_ports);
        }
        for ecu in self.comm.ecus.clone() {
            let sent = self.comm.pdus.iter().any(|pdu| {
                pdu.kind != PduKind::Container
                    && pdu.kind != PduKind::Secured
                    && routed_senders(self.comm, pdu).contains(&ecu.id)
            });
            let received = self.comm.pdus.iter().any(|pdu| {
                pdu.kind != PduKind::Container
                    && pdu.kind != PduKind::Secured
                    && routed_receivers(self.comm, pdu).contains(&ecu.id)
            });
            let tx = sent.then(|| {
                self.pdu_group_names.unique(
                    &format!("{}Tx", self.ecu_short[&ecu.id]),
                    &ecu.id.to_string(),
                )
            });
            let rx = received.then(|| {
                self.pdu_group_names.unique(
                    &format!("{}Rx", self.ecu_short[&ecu.id]),
                    &ecu.id.to_string(),
                )
            });
            self.ecu_groups.insert(ecu.id, (tx, rx));
        }
    }

    fn note_rename(&mut self, key: Key, label: &str, original: &str, written: &str) {
        if original == written {
            return;
        }
        let reason = if written == identifier(original) {
            format!(
                "Written as {written}: ARXML names must start with a letter and use only letters and digits."
            )
        } else {
            format!(
                "Written as {written}: another object in the same ARXML package already uses {original}."
            )
        };
        self.lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3301",
            Some(key),
            format!("{label} {original}"),
            reason,
        ));
    }

    // -- objects --------------------------------------------------------------

    fn write_clusters(&mut self) {
        for network in self.comm.networks.clone() {
            let short = self.network_short[&network.id].clone();
            let ethernet = network.medium.eq_ignore_ascii_case("Ethernet");
            let flexray = network.medium.eq_ignore_ascii_case("FlexRay");
            let description = self
                .comm
                .description(Key::new(Kind::Network, network.id))
                .map(|text| description_xml(text, "  "))
                .unwrap_or_default();
            if flexray {
                let xml = self.flexray_cluster(&network, &short, &description);
                self.tree.push(&["Matrix", "Clusters"], xml);
                continue;
            }
            let mut cluster = if ethernet {
                format!(
                    "<ETHERNET-CLUSTER>\n  <SHORT-NAME>{short}</SHORT-NAME>\n{description}  <ETHERNET-CLUSTER-VARIANTS>\n    <ETHERNET-CLUSTER-CONDITIONAL>\n"
                )
            } else {
                format!(
                    "<CAN-CLUSTER>\n  <SHORT-NAME>{short}</SHORT-NAME>\n{description}  <CAN-CLUSTER-VARIANTS>\n    <CAN-CLUSTER-CONDITIONAL>\n"
                )
            };
            let has_frames = self
                .comm
                .frames
                .iter()
                .any(|frame| frame.network == network.id);
            if ethernet {
                let mut by_vlan: BTreeMap<Option<u16>, Vec<Frame>> = BTreeMap::new();
                for frame in self
                    .comm
                    .frames
                    .iter()
                    .filter(|frame| frame.network == network.id)
                {
                    by_vlan
                        .entry(frame.vlan_id)
                        .or_default()
                        .push(frame.clone());
                }
                let mut channels: BTreeSet<Option<u16>> =
                    network.vlans.iter().copied().map(Some).collect();
                channels.extend(by_vlan.keys().copied());
                channels.extend(
                    self.comm
                        .socket_addresses
                        .iter()
                        .filter(|socket| socket.network == Some(network.id))
                        .map(|socket| socket.vlan_id),
                );
                channels.extend(
                    self.comm
                        .soad_bundles
                        .iter()
                        .filter(|bundle| bundle.network == Some(network.id))
                        .map(|bundle| bundle.vlan_id),
                );
                if !channels.is_empty() {
                    let primary = network.vlans.first().copied();
                    cluster.push_str("      <PHYSICAL-CHANNELS>\n");
                    for vlan in channels {
                        let channel = ethernet_channel_short(&short, vlan, primary);
                        cluster.push_str("        <ETHERNET-PHYSICAL-CHANNEL>\n");
                        let _ = writeln!(cluster, "          <SHORT-NAME>{channel}</SHORT-NAME>");
                        let connectors = self.channel_connectors(&network, vlan);
                        if !connectors.is_empty() {
                            cluster.push_str("          <COMM-CONNECTORS>\n");
                            for ecu in connectors {
                                let ecu_short = &self.ecu_short[&ecu];
                                let _ = writeln!(
                                    cluster,
                                    "            <COMMUNICATION-CONNECTOR-REF-CONDITIONAL>\n              <COMMUNICATION-CONNECTOR-REF DEST=\"ETHERNET-COMMUNICATION-CONNECTOR\">/ECU/{ecu_short}/{ecu_short}EthernetConnector</COMMUNICATION-CONNECTOR-REF>\n            </COMMUNICATION-CONNECTOR-REF-CONDITIONAL>"
                                );
                            }
                            cluster.push_str("          </COMM-CONNECTORS>\n");
                        }
                        let frames = by_vlan.get(&vlan).cloned().unwrap_or_default();
                        let signal_triggerings = self.channel_signal_triggerings(&network, vlan);
                        let frame_triggerings = self.channel_pdu_triggerings(&network, vlan);
                        if !frames.is_empty() {
                            cluster.push_str("          <FRAME-TRIGGERINGS>\n");
                            for frame in &frames {
                                cluster
                                    .push_str(&indent_lines(&self.triggering_xml(frame, None), 12));
                            }
                            cluster.push_str("          </FRAME-TRIGGERINGS>\n");
                        }
                        if !signal_triggerings.is_empty() {
                            cluster.push_str(&indent_lines(&signal_triggerings, 10));
                        }
                        cluster.push_str(&indent_lines(
                            &self.channel_soad_xml(&network, vlan, frame_triggerings),
                            10,
                        ));
                        if let Some(vlan) = vlan {
                            let _ = write!(
                                cluster,
                                "          <VLAN>\n            <SHORT-NAME>{channel}Vlan</SHORT-NAME>\n            <VLAN-IDENTIFIER>{vlan}</VLAN-IDENTIFIER>\n          </VLAN>\n"
                            );
                        }
                        cluster.push_str("        </ETHERNET-PHYSICAL-CHANNEL>\n");
                    }
                    cluster.push_str("      </PHYSICAL-CHANNELS>\n");
                }
            } else if has_frames {
                cluster.push_str("      <PHYSICAL-CHANNELS>\n        <CAN-PHYSICAL-CHANNEL>\n");
                let _ = writeln!(cluster, "          <SHORT-NAME>{short}Channel</SHORT-NAME>");
                let connectors = self.channel_connectors(&network, None);
                if !connectors.is_empty() {
                    cluster.push_str("          <COMM-CONNECTORS>\n");
                    for ecu in connectors {
                        let ecu_short = &self.ecu_short[&ecu];
                        let _ = writeln!(
                            cluster,
                            "            <COMMUNICATION-CONNECTOR-REF-CONDITIONAL>\n              <COMMUNICATION-CONNECTOR-REF DEST=\"CAN-COMMUNICATION-CONNECTOR\">/ECU/{ecu_short}/{ecu_short}Connector</COMMUNICATION-CONNECTOR-REF>\n            </COMMUNICATION-CONNECTOR-REF-CONDITIONAL>"
                        );
                    }
                    cluster.push_str("          </COMM-CONNECTORS>\n");
                }
                let signal_triggerings = self.channel_signal_triggerings(&network, None);
                let pdu_triggerings = self.channel_pdu_triggerings(&network, None);
                let triggerings: Vec<String> = self
                    .comm
                    .frames
                    .iter()
                    .filter(|frame| frame.network == network.id)
                    .map(|frame| self.triggering_xml(frame, None))
                    .collect();
                cluster.push_str("          <FRAME-TRIGGERINGS>\n");
                for triggering in &triggerings {
                    cluster.push_str(&indent_lines(triggering, 12));
                }
                cluster.push_str("          </FRAME-TRIGGERINGS>\n");
                if !signal_triggerings.is_empty() {
                    cluster.push_str(&indent_lines(&signal_triggerings, 10));
                }
                if !pdu_triggerings.is_empty() {
                    cluster.push_str("          <PDU-TRIGGERINGS>\n");
                    for item in &pdu_triggerings {
                        cluster.push_str(&indent_lines(item, 12));
                    }
                    cluster.push_str("          </PDU-TRIGGERINGS>\n");
                }
                cluster.push_str("        </CAN-PHYSICAL-CHANNEL>\n      </PHYSICAL-CHANNELS>\n");
            }
            if ethernet {
                if ethernet_physical_layer(&network).is_none()
                    && !matches!(network.cluster.as_str(), "Ethernet" | "")
                {
                    self.lines.push(ReportLine::new(
                        ReportKind::Note,
                        "RXA-3308",
                        Some(Key::new(Kind::Network, network.id)),
                        format!("Network {}", network.name),
                        format!(
                            "Its cluster text {} cannot be mapped to an AUTOSAR PHY, so no link speed is written on the coupling ports.",
                            network.cluster
                        ),
                    ));
                }
                cluster.push_str(
                    "    </ETHERNET-CLUSTER-CONDITIONAL>\n  </ETHERNET-CLUSTER-VARIANTS>\n</ETHERNET-CLUSTER>",
                );
            } else {
                if let Some(baud) = baud_of(&network.cluster) {
                    let _ = writeln!(cluster, "      <SPEED>{baud}</SPEED>");
                } else if !matches!(network.cluster.as_str(), "CAN" | "") {
                    self.lines.push(ReportLine::new(
                        ReportKind::Note,
                        "RXA-3308",
                        Some(Key::new(Kind::Network, network.id)),
                        format!("Network {}", network.name),
                        format!(
                            "Its cluster text {} is not carried over; the written cluster states CAN without a bit rate.",
                            network.cluster
                        ),
                    ));
                }
                if network.can_fd {
                    match network.data_rate {
                        Some(rate) => {
                            let _ = writeln!(cluster, "      <CAN-FD-BAUDRATE>{rate}</CAN-FD-BAUDRATE>");
                        }
                        None => self.lines.push(ReportLine::new(
                            ReportKind::Note,
                            "RXA-3309",
                            Some(Key::new(Kind::Network, network.id)),
                            format!("Network {}", network.name),
                            "CAN FD is enabled but no data-phase bit rate is stated; the written cluster keeps only the nominal rate.".to_string(),
                        )),
                    }
                }
                cluster.push_str(
                    "    </CAN-CLUSTER-CONDITIONAL>\n  </CAN-CLUSTER-VARIANTS>\n</CAN-CLUSTER>",
                );
            }
            self.tree.push(&["Cluster"], cluster);
        }
    }

    /// Ethernet connectors that belong to one physical channel. A connector
    /// with no VLAN information is kept on every channel, matching the legacy
    /// behaviour of the cluster writer.
    fn channel_connectors(&self, network: &Network, vlan: Option<u16>) -> Vec<EcuId> {
        let ethernet = network.medium.eq_ignore_ascii_case("Ethernet");
        let mut ecus = vec![];
        for ecu in &self.comm.ecus {
            let mut attached =
                self.comm.networks_of_ecu(ecu.id).contains(&network.id)
                    || self.comm.socket_addresses.iter().any(|socket| {
                        socket.ecu == Some(ecu.id) && socket.network == Some(network.id)
                    });
            if !ethernet && !attached {
                // A signal sender override can place an ECU on a CAN frame
                // without a frame port of its own; the PDU relation still makes
                // it a member of that bus and must be written as a connector.
                attached = self
                    .comm
                    .frames
                    .iter()
                    .filter(|frame| frame.network == network.id)
                    .filter_map(|frame| self.comm.frame_pdu_id(frame.id))
                    .any(|pdu| {
                        self.comm.pdu_senders(pdu).contains(&ecu.id)
                            || self.comm.pdu_receivers(pdu).contains(&ecu.id)
                    });
            }
            if !attached {
                continue;
            }
            let memberships = self.comm.ecu_vlans(ecu.id, network.id);
            let default = self.comm.default_vlan(ecu.id, network.id);
            let unspecified = memberships.is_empty() && default.is_none();
            let socket_here = self.comm.socket_addresses.iter().any(|socket| {
                socket.ecu == Some(ecu.id)
                    && socket.network == Some(network.id)
                    && socket.vlan_id == vlan
            });
            let frame_here = self
                .comm
                .frames
                .iter()
                .filter(|frame| frame.network == network.id && frame.vlan_id == vlan)
                .any(|frame| {
                    self.comm.frame_senders(frame.id).contains(&ecu.id)
                        || self.comm.frame_receivers(frame.id).contains(&ecu.id)
                });
            let member = unspecified
                || socket_here
                || frame_here
                || match vlan {
                    Some(vlan) => memberships.contains(&vlan) || default == Some(vlan),
                    None => false,
                };
            if member {
                ecus.push(ecu.id);
            }
        }
        ecus.sort_unstable();
        ecus
    }

    /// The SoAd objects owned by one Ethernet physical channel, at zero
    /// indentation. PDU triggerings come first because the connection bundles
    /// reference them.
    /// PDU triggerings that live in one physical channel. Every frame-carried
    /// PDU gets one for its timing, and container children / SecOC payloads get
    /// the triggering their parent references. The paths are stored before the
    /// PDU bodies are written.
    /// One `I-SIGNAL-TRIGGERING` per signal carried on this channel. Tools such
    /// as Vector AUTOSAR Explorer build their channel and ECU signal views from
    /// these triggerings, not from the I-SIGNAL package alone.
    fn flexray_cluster(&mut self, network: &Network, short: &str, description: &str) -> String {
        let cluster = network.flexray.clone().unwrap_or_default();
        let channels: Vec<&str> = match cluster.channels {
            crate::model::FlexRayChannels::Ab => vec!["A", "B"],
            crate::model::FlexRayChannels::A => vec!["A"],
            crate::model::FlexRayChannels::B => vec!["B"],
        };
        let mut channels_xml = String::new();
        for channel in &channels {
            let mut channel_xml = format!(
                "        <FLEXRAY-PHYSICAL-CHANNEL>\n          <SHORT-NAME>{short}Channel{channel}</SHORT-NAME>\n"
            );
            let ecus = self.comm.ecus_of_network(network.id);
            if !ecus.is_empty() {
                channel_xml.push_str("          <COMM-CONNECTORS>\n");
                for ecu in ecus {
                    let Some(ecu) = self.comm.ecu(ecu) else {
                        continue;
                    };
                    let Some(ecu_short) = self.ecu_short.get(&ecu.id) else {
                        continue;
                    };
                    let connector = if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
                        format!("{ecu_short}FlexRayConnector{channel}")
                    } else {
                        format!("{ecu_short}FlexRayConnector")
                    };
                    let _ = writeln!(
                        channel_xml,
                        "            <COMMUNICATION-CONNECTOR-REF-CONDITIONAL>\n              <COMMUNICATION-CONNECTOR-REF DEST=\"FLEXRAY-COMMUNICATION-CONNECTOR\">/ECU/{ecu_short}/{connector}</COMMUNICATION-CONNECTOR-REF>\n            </COMMUNICATION-CONNECTOR-REF-CONDITIONAL>"
                    );
                }
                channel_xml.push_str("          </COMM-CONNECTORS>\n");
            }
            let channel_short = format!("{short}Channel{channel}");
            let cluster_path = if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
                "/Matrix/Clusters"
            } else {
                "/Cluster"
            };
            let mut channel_pdus = BTreeSet::new();
            let mut channel_signals = BTreeSet::new();
            for frame in self
                .comm
                .frames
                .iter()
                .filter(|frame| frame.network == network.id)
            {
                let on_channel =
                    frame
                        .flexray
                        .as_ref()
                        .is_some_and(|schedule| match schedule.channel {
                            crate::model::FlexRayChannels::Ab => true,
                            crate::model::FlexRayChannels::A => *channel == "A",
                            crate::model::FlexRayChannels::B => *channel == "B",
                        });
                if !on_channel {
                    continue;
                }
                for mapping in self
                    .comm
                    .frame_pdu_mappings
                    .iter()
                    .filter(|mapping| mapping.frame == frame.id)
                {
                    channel_pdus.insert(mapping.pdu);
                    channel_signals.extend(self.comm.pdu_direct_signal_ids(mapping.pdu));
                }
            }
            let mut signal_triggerings = String::new();
            for signal_id in &channel_signals {
                let Some(signal_short) = self.signal_short.get(signal_id) else {
                    continue;
                };
                let Some(signal_path) = self.signal_paths.get(signal_id) else {
                    continue;
                };
                let trigger = format!("{signal_short}SignalTriggering");
                let path = format!(
                    "{cluster_path}/{}/{channel_short}/{}",
                    escape(short),
                    escape(&trigger)
                );
                self.signal_trigger_paths.insert(*signal_id, path.clone());
                let mut port_refs = String::new();
                for (ecu_id, ports) in &self.signal_ports {
                    for (id, port, _, on_ethernet) in ports {
                        if *id != *signal_id || *on_ethernet {
                            continue;
                        }
                        let Some(ecu_short) = self.ecu_short.get(ecu_id) else {
                            continue;
                        };
                        let connector =
                            if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
                                format!("{ecu_short}FlexRayConnector{channel}")
                            } else {
                                format!("{ecu_short}FlexRayConnector")
                            };
                        let _ = writeln!(
                            port_refs,
                            "            <I-SIGNAL-PORT-REF DEST=\"I-SIGNAL-PORT\">/ECU/{ecu_short}/{connector}/{port}</I-SIGNAL-PORT-REF>"
                        );
                    }
                }
                let _ = write!(
                    signal_triggerings,
                    "            <I-SIGNAL-TRIGGERING>\n              <SHORT-NAME>{}</SHORT-NAME>\n",
                    escape(&trigger)
                );
                if !port_refs.is_empty() {
                    signal_triggerings.push_str("              <I-SIGNAL-PORT-REFS>\n");
                    signal_triggerings.push_str(&port_refs);
                    signal_triggerings.push_str("              </I-SIGNAL-PORT-REFS>\n");
                }
                let _ = write!(
                    signal_triggerings,
                    "              <I-SIGNAL-REF DEST=\"I-SIGNAL\">{}</I-SIGNAL-REF>\n            </I-SIGNAL-TRIGGERING>\n",
                    escape(signal_path)
                );
            }
            let mut pdu_triggerings = String::new();
            if !channel_pdus.is_empty() {
                pdu_triggerings.push_str("          <PDU-TRIGGERINGS>\n");
                for pdu_id in channel_pdus {
                    let Some(pdu) = self.comm.pdu(pdu_id) else {
                        continue;
                    };
                    let Some(pdu_short) = self.pdu_short.get(&pdu_id) else {
                        continue;
                    };
                    let trigger = format!("{pdu_short}PduTriggering");
                    let path = format!(
                        "{cluster_path}/{}/{channel_short}/{}",
                        escape(short),
                        escape(&trigger)
                    );
                    self.pdu_trigger_paths.insert(pdu_id, path.clone());
                    let _ = write!(
                        pdu_triggerings,
                        "            <PDU-TRIGGERING>\n              <SHORT-NAME>{}</SHORT-NAME>\n",
                        escape(&trigger)
                    );
                    let mut pdu_port_refs = String::new();
                    for (ecu_id, ports) in &self.pdu_ports {
                        for (id, port, _, on_ethernet) in ports {
                            if *id != pdu_id || *on_ethernet {
                                continue;
                            }
                            let Some(ecu_short) = self.ecu_short.get(ecu_id) else {
                                continue;
                            };
                            let connector =
                                if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
                                    format!("{ecu_short}FlexRayConnector{channel}")
                                } else {
                                    format!("{ecu_short}FlexRayConnector")
                                };
                            let _ = writeln!(
                                pdu_port_refs,
                                "              <I-PDU-PORT-REF DEST=\"I-PDU-PORT\">/ECU/{ecu_short}/{connector}/{port}</I-PDU-PORT-REF>"
                            );
                        }
                    }
                    if !pdu_port_refs.is_empty() {
                        pdu_triggerings.push_str("              <I-PDU-PORT-REFS>\n");
                        pdu_triggerings.push_str(&pdu_port_refs);
                        pdu_triggerings.push_str("              </I-PDU-PORT-REFS>\n");
                    }
                    let _ = write!(
                        pdu_triggerings,
                        "              <I-PDU-REF DEST=\"{}\">{}</I-PDU-REF>\n",
                        pdu_tag(pdu),
                        escape(&self.pdu_paths[&pdu_id])
                    );
                    let signal_refs: Vec<String> = self
                        .comm
                        .pdu_direct_signal_ids(pdu_id)
                        .into_iter()
                        .filter_map(|signal| self.signal_trigger_paths.get(&signal).cloned())
                        .map(|path| {
                            format!(
                                "              <I-SIGNAL-TRIGGERING-REF-CONDITIONAL><I-SIGNAL-TRIGGERING-REF DEST=\"I-SIGNAL-TRIGGERING\">{}</I-SIGNAL-TRIGGERING-REF></I-SIGNAL-TRIGGERING-REF-CONDITIONAL>\n",
                                escape(&path)
                            )
                        })
                        .collect();
                    if !signal_refs.is_empty() {
                        pdu_triggerings.push_str("              <I-SIGNAL-TRIGGERINGS>\n");
                        for reference in signal_refs {
                            pdu_triggerings.push_str(&reference);
                        }
                        pdu_triggerings.push_str("              </I-SIGNAL-TRIGGERINGS>\n");
                    }
                    pdu_triggerings.push_str("            </PDU-TRIGGERING>\n");
                }
                pdu_triggerings.push_str("          </PDU-TRIGGERINGS>\n");
            }
            channel_xml.push_str("          <FRAME-TRIGGERINGS>\n");
            for frame in self
                .comm
                .frames
                .iter()
                .filter(|frame| frame.network == network.id)
            {
                let frame_channel = frame
                    .flexray
                    .as_ref()
                    .map(|frame| frame.channel)
                    .unwrap_or(crate::model::FlexRayChannels::Ab);
                let on_channel = match frame_channel {
                    crate::model::FlexRayChannels::Ab => true,
                    crate::model::FlexRayChannels::A => *channel == "A",
                    crate::model::FlexRayChannels::B => *channel == "B",
                };
                if !on_channel {
                    continue;
                }
                channel_xml.push_str(&indent_lines(
                    &self.triggering_xml(frame, Some(channel)),
                    12,
                ));
            }
            channel_xml.push_str("          </FRAME-TRIGGERINGS>\n");
            if !signal_triggerings.is_empty() {
                channel_xml.push_str("          <I-SIGNAL-TRIGGERINGS>\n");
                channel_xml.push_str(&signal_triggerings);
                channel_xml.push_str("          </I-SIGNAL-TRIGGERINGS>\n");
            }
            channel_xml.push_str(&pdu_triggerings);
            let _ = writeln!(
                channel_xml,
                "          <CHANNEL-NAME>CHANNEL-{channel}</CHANNEL-NAME>"
            );
            channel_xml.push_str("        </FLEXRAY-PHYSICAL-CHANNEL>\n");
            channels_xml.push_str(&channel_xml);
        }
        if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
            let static_slot_mt =
                ((f64::from(cluster.static_slot_length_us) / 5.0).round() as u32).max(1);
            let minislot_mt =
                ((f64::from(cluster.mini_slot_length_us) / 5.0).round() as u32).max(1);
            let symbol_mt = ((f64::from(cluster.symbol_window_us) / 5.0).round() as u32).max(1);
            let nit_mt = ((f64::from(cluster.nit_us) / 5.0).round() as u32).max(1);
            let macro_per_cycle = u32::from(cluster.static_slot_count) * static_slot_mt
                + u32::from(cluster.mini_slot_count) * minislot_mt
                + symbol_mt
                + nit_mt
                + 1;
            let xml = format!(
                "<FLEXRAY-CLUSTER>\n  <SHORT-NAME>{short}</SHORT-NAME>\n{description}  <FLEXRAY-CLUSTER-VARIANTS>\n    <FLEXRAY-CLUSTER-CONDITIONAL>\n      <BAUDRATE>{}</BAUDRATE>\n      <PHYSICAL-CHANNELS>\n{channels_xml}      </PHYSICAL-CHANNELS>\n      <PROTOCOL-NAME>Flexray</PROTOCOL-NAME>\n      <SPEED>{}</SPEED>\n      <ACTION-POINT-OFFSET>9</ACTION-POINT-OFFSET>\n      <BIT>{}</BIT>\n      <CAS-RX-LOW-MAX>79</CAS-RX-LOW-MAX>\n      <COLD-START-ATTEMPTS>{}</COLD-START-ATTEMPTS>\n      <CYCLE>{}</CYCLE>\n      <CYCLE-COUNT-MAX>{}</CYCLE-COUNT-MAX>\n      <DETECT-NIT-ERROR>true</DETECT-NIT-ERROR>\n      <DYNAMIC-SLOT-IDLE-PHASE>1</DYNAMIC-SLOT-IDLE-PHASE>\n      <IGNORE-AFTER-TX>7</IGNORE-AFTER-TX>\n      <LISTEN-NOISE>2</LISTEN-NOISE>\n      <MACRO-PER-CYCLE>{macro_per_cycle}</MACRO-PER-CYCLE>\n      <MACROTICK-DURATION>5E-06</MACROTICK-DURATION>\n      <MAX-WITHOUT-CLOCK-CORRECTION-FATAL>14</MAX-WITHOUT-CLOCK-CORRECTION-FATAL>\n      <MAX-WITHOUT-CLOCK-CORRECTION-PASSIVE>10</MAX-WITHOUT-CLOCK-CORRECTION-PASSIVE>\n      <MINISLOT-ACTION-POINT-OFFSET>2</MINISLOT-ACTION-POINT-OFFSET>\n      <MINISLOT-DURATION>{minislot_mt}</MINISLOT-DURATION>\n      <NETWORK-IDLE-TIME>{nit_mt}</NETWORK-IDLE-TIME>\n      <NETWORK-MANAGEMENT-VECTOR-LENGTH>0</NETWORK-MANAGEMENT-VECTOR-LENGTH>\n      <NUMBER-OF-MINISLOTS>{}</NUMBER-OF-MINISLOTS>\n      <NUMBER-OF-STATIC-SLOTS>{}</NUMBER-OF-STATIC-SLOTS>\n      <OFFSET-CORRECTION-START>{}</OFFSET-CORRECTION-START>\n      <PAYLOAD-LENGTH-STATIC>{}</PAYLOAD-LENGTH-STATIC>\n      <SAFETY-MARGIN>1</SAFETY-MARGIN>\n      <SAMPLE-CLOCK-PERIOD>1.25E-08</SAMPLE-CLOCK-PERIOD>\n      <STATIC-SLOT-DURATION>{static_slot_mt}</STATIC-SLOT-DURATION>\n      <SYMBOL-WINDOW>{symbol_mt}</SYMBOL-WINDOW>\n      <SYMBOL-WINDOW-ACTION-POINT-OFFSET>0</SYMBOL-WINDOW-ACTION-POINT-OFFSET>\n      <SYNC-FRAME-ID-COUNT-MAX>8</SYNC-FRAME-ID-COUNT-MAX>\n      <TRANCEIVER-STANDBY-DELAY>0</TRANCEIVER-STANDBY-DELAY>\n      <TRANSMISSION-START-SEQUENCE-DURATION>9</TRANSMISSION-START-SEQUENCE-DURATION>\n      <WAKEUP-RX-IDLE>59</WAKEUP-RX-IDLE>\n      <WAKEUP-RX-LOW>55</WAKEUP-RX-LOW>\n      <WAKEUP-RX-WINDOW>301</WAKEUP-RX-WINDOW>\n      <WAKEUP-TX-ACTIVE>60</WAKEUP-TX-ACTIVE>\n      <WAKEUP-TX-IDLE>180</WAKEUP-TX-IDLE>\n    </FLEXRAY-CLUSTER-CONDITIONAL>\n  </FLEXRAY-CLUSTER-VARIANTS>\n</FLEXRAY-CLUSTER>",
                cluster.bit_rate,
                cluster.bit_rate / 1000,
                1.0 / f64::from(cluster.bit_rate.max(1)),
                cluster.coldstart_attempts,
                f64::from(cluster.cycle_length_us) / 1_000_000.0,
                cluster.cycle_count_max,
                cluster.mini_slot_count,
                cluster.static_slot_count,
                macro_per_cycle.saturating_sub(4),
                cluster.payload_length_static
            );
            return xml;
        }
        let mut xml = format!(
            "<FLEXRAY-CLUSTER>\n  <SHORT-NAME>{short}</SHORT-NAME>\n{description}  <FLEXRAY-CLUSTER-VARIANTS>\n    <FLEXRAY-CLUSTER-CONDITIONAL>\n      <BAUDRATE>{}</BAUDRATE>\n      <PHYSICAL-CHANNELS>\n{channels_xml}      </PHYSICAL-CHANNELS>\n      <PROTOCOL-NAME>FlexRay</PROTOCOL-NAME>\n      <PROTOCOL-VERSION>2.1</PROTOCOL-VERSION>\n",
            cluster.bit_rate
        );
        let _ = writeln!(
            xml,
            "      <COLD-START-ATTEMPTS>{}</COLD-START-ATTEMPTS>",
            cluster.coldstart_attempts
        );
        let _ = writeln!(
            xml,
            "      <CYCLE>{}</CYCLE>",
            number(f64::from(cluster.cycle_length_us) / 1_000_000.0)
        );
        let _ = writeln!(
            xml,
            "      <CYCLE-COUNT-MAX>{}</CYCLE-COUNT-MAX>",
            cluster.cycle_count_max
        );
        let _ = writeln!(
            xml,
            "      <MINISLOT-DURATION>{}</MINISLOT-DURATION>",
            number(f64::from(cluster.mini_slot_length_us) / 1_000_000.0)
        );
        let _ = writeln!(
            xml,
            "      <NETWORK-IDLE-TIME>{}</NETWORK-IDLE-TIME>",
            number(f64::from(cluster.nit_us) / 1_000_000.0)
        );
        let _ = writeln!(
            xml,
            "      <NUMBER-OF-MINISLOTS>{}</NUMBER-OF-MINISLOTS>",
            cluster.mini_slot_count
        );
        let _ = writeln!(
            xml,
            "      <NUMBER-OF-STATIC-SLOTS>{}</NUMBER-OF-STATIC-SLOTS>",
            cluster.static_slot_count
        );
        let _ = writeln!(
            xml,
            "      <PAYLOAD-LENGTH-STATIC>{}</PAYLOAD-LENGTH-STATIC>",
            cluster.payload_length_static
        );
        let _ = writeln!(
            xml,
            "      <STATIC-SLOT-DURATION>{}</STATIC-SLOT-DURATION>",
            number(f64::from(cluster.static_slot_length_us) / 1_000_000.0)
        );
        let _ = writeln!(
            xml,
            "      <SYMBOL-WINDOW>{}</SYMBOL-WINDOW>",
            number(f64::from(cluster.symbol_window_us) / 1_000_000.0)
        );
        xml.push_str(
            "    </FLEXRAY-CLUSTER-CONDITIONAL>\n  </FLEXRAY-CLUSTER-VARIANTS>\n</FLEXRAY-CLUSTER>",
        );
        xml
    }

    fn channel_signal_triggerings(&mut self, network: &Network, vlan: Option<u16>) -> String {
        let network_short = self.network_short[&network.id].clone();
        let ethernet = network.medium.eq_ignore_ascii_case("Ethernet");
        let channel = if ethernet {
            ethernet_channel_short(&network_short, vlan, network.vlans.first().copied())
        } else {
            format!("{network_short}Channel")
        };
        let mut names = Names::default();
        let mut items = String::new();
        self.signal_trigger_paths.clear();
        self.group_trigger_paths.clear();
        for signal in &self.comm.signals {
            let Some(frame) = self.signal_frame(signal.id) else {
                continue;
            };
            let Some(frame) = self.comm.frame(frame) else {
                continue;
            };
            if frame.network != network.id || (ethernet && frame.vlan_id != vlan) {
                continue;
            }
            let (Some(short), Some(path)) = (
                self.signal_short.get(&signal.id).cloned(),
                self.signal_paths.get(&signal.id).cloned(),
            ) else {
                continue;
            };
            let trigger = names.unique(&format!("{short}SignalTriggering"), &signal.id.to_string());
            self.signal_trigger_paths.insert(
                signal.id,
                format!(
                    "/Cluster/{}/{channel}/{}",
                    escape(&network_short),
                    escape(&trigger)
                ),
            );
            let mut item = format!(
                "<I-SIGNAL-TRIGGERING>\n  <SHORT-NAME>{}</SHORT-NAME>\n",
                escape(&trigger)
            );
            let port_refs = self.signal_port_refs(signal.id, ethernet);
            if !port_refs.is_empty() {
                item.push_str("  <I-SIGNAL-PORT-REFS>\n");
                for port in port_refs {
                    let _ = writeln!(item, "    {port}");
                }
                item.push_str("  </I-SIGNAL-PORT-REFS>\n");
            }
            let _ = write!(
                item,
                "  <I-SIGNAL-REF DEST=\"I-SIGNAL\">{}</I-SIGNAL-REF>\n</I-SIGNAL-TRIGGERING>\n",
                escape(&path)
            );
            items.push_str(&item);
        }
        // A group is triggered as a group. Vector looks for an
        // I-SIGNAL-TRIGGERING that names the group and carries its ports.
        for group in &self.comm.groups {
            let Some(short) = self.group_short.get(&group.id).cloned() else {
                continue;
            };
            let mut by_pdu: BTreeMap<PduId, Vec<IsignalId>> = BTreeMap::new();
            for signal in self.comm.group_members(group.id) {
                if let Some(pdu) = self.comm.pdu_of(signal) {
                    by_pdu.entry(pdu).or_default().push(signal);
                }
            }
            for (pdu, signals) in by_pdu {
                let Some(pdu_short) = self.pdu_short.get(&pdu).cloned() else {
                    continue;
                };
                let Some(frame) = signals
                    .first()
                    .and_then(|signal| self.signal_frame(*signal))
                else {
                    continue;
                };
                let Some(frame) = self.comm.frame(frame) else {
                    continue;
                };
                if frame.network != network.id || (ethernet && frame.vlan_id != vlan) {
                    continue;
                }
                let mut ports = BTreeSet::new();
                for signal in signals {
                    ports.extend(self.signal_port_refs(signal, ethernet));
                }
                let trigger = names.unique(
                    &format!("{short}SignalGroupTriggering"),
                    &format!("{}_{}", group.id, pdu.get()),
                );
                self.group_trigger_paths.insert(
                    (group.id, pdu),
                    format!(
                        "/Cluster/{}/{channel}/{}",
                        escape(&network_short),
                        escape(&trigger)
                    ),
                );
                let mut item = format!(
                    "<I-SIGNAL-TRIGGERING>\n  <SHORT-NAME>{}</SHORT-NAME>\n  <I-SIGNAL-GROUP-REF DEST=\"I-SIGNAL-GROUP\">/Matrix/SignalGroups/{}/{}</I-SIGNAL-GROUP-REF>\n",
                    escape(&trigger),
                    escape(&pdu_short),
                    escape(&short)
                );
                if !ports.is_empty() {
                    item.push_str("  <I-SIGNAL-PORT-REFS>\n");
                    for port in ports {
                        let _ = writeln!(item, "    {port}");
                    }
                    item.push_str("  </I-SIGNAL-PORT-REFS>\n");
                }
                item.push_str("</I-SIGNAL-TRIGGERING>\n");
                items.push_str(&item);
            }
        }
        if items.is_empty() {
            String::new()
        } else {
            format!("<I-SIGNAL-TRIGGERINGS>\n{items}</I-SIGNAL-TRIGGERINGS>")
        }
    }

    /// The frame that carries a signal, following its PDU through container,
    /// multiplexed and secured parents.
    fn signal_frame(&self, signal: crate::model::IsignalId) -> Option<crate::model::FrameId> {
        let mut pdu = self.comm.pdu_of(signal)?;
        loop {
            let next = self
                .comm
                .pdu_container(pdu)
                .or_else(|| self.comm.multiplexed_parent(pdu))
                .or_else(|| self.comm.secured_parent(pdu));
            match next {
                Some(parent) if parent != pdu => pdu = parent,
                _ => break,
            }
        }
        self.comm
            .frames
            .iter()
            .find(|frame| self.comm.frame_pdu_id(frame.id) == Some(pdu))
            .map(|frame| frame.id)
    }

    fn channel_pdu_triggerings(&mut self, network: &Network, vlan: Option<u16>) -> Vec<String> {
        let network_short = self.network_short[&network.id].clone();
        let ethernet = network.medium.eq_ignore_ascii_case("Ethernet");
        let channel = if ethernet {
            ethernet_channel_short(&network_short, vlan, network.vlans.first().copied())
        } else {
            format!("{network_short}Channel")
        };
        let frames: Vec<crate::model::Frame> = self
            .comm
            .frames
            .iter()
            .filter(|frame| frame.network == network.id)
            .filter(|frame| !ethernet || frame.vlan_id == vlan)
            .cloned()
            .collect();
        let mut items = vec![];
        for frame in frames {
            let Some(root) = self.comm.frame_pdu_id(frame.id) else {
                continue;
            };
            let (Some(root_short), Some(root_pdu)) = (
                self.pdu_short.get(&root).cloned(),
                self.comm.pdu(root).cloned(),
            ) else {
                continue;
            };
            let root_trigger = format!("{root_short}PduTriggering");
            let root_path = format!(
                "/Cluster/{}/{channel}/{}",
                escape(&network_short),
                escape(&root_trigger)
            );
            self.pdu_trigger_short.insert(root, root_trigger.clone());
            self.pdu_trigger_paths.insert(root, root_path.clone());
            if root_pdu.kind != PduKind::Signal && frame.cycle_ms.is_some() {
                self.lines.push(ReportLine::new(
                    ReportKind::Note,
                    "RXA-3321",
                    Some(Key::new(Kind::Frame, frame.id)),
                    format!("Frame {}", frame.name),
                    "Its cycle stays in the project but is not written: AUTOSAR defines I-PDU-TIMING-SPECIFICATIONS only on ISignalIPdu, and this frame carries another PDU kind.".to_string(),
                ));
            }
            let mut trigger = format!(
                "<PDU-TRIGGERING>\n  <SHORT-NAME>{}</SHORT-NAME>\n",
                escape(&root_trigger)
            );
            let port_refs = self.pdu_port_refs(root, ethernet);
            if !port_refs.is_empty() {
                trigger.push_str("  <I-PDU-PORT-REFS>\n");
                for port in port_refs {
                    let _ = writeln!(trigger, "    {port}");
                }
                trigger.push_str("  </I-PDU-PORT-REFS>\n");
            }
            let _ = write!(
                trigger,
                "  <I-PDU-REF DEST=\"{}\">{}</I-PDU-REF>\n{}</PDU-TRIGGERING>",
                pdu_tag(&root_pdu),
                escape(&self.pdu_paths[&root]),
                self.pdu_signal_triggering_refs(root)
            );
            items.push(trigger);
            if root_pdu.kind == PduKind::Container {
                for mapping in self.comm.container_mappings(root).into_iter().cloned() {
                    let Some(child_short) = self.pdu_short.get(&mapping.pdu).cloned() else {
                        continue;
                    };
                    let child_path = format!(
                        "/Cluster/{}/{channel}/{}",
                        escape(&network_short),
                        escape(&child_short)
                    );
                    self.pdu_trigger_short
                        .insert(mapping.pdu, child_short.clone());
                    self.pdu_trigger_paths.insert(mapping.pdu, child_path);
                    items.push(format!(
                        "<PDU-TRIGGERING>\n  <SHORT-NAME>{}</SHORT-NAME>\n  <I-PDU-REF DEST=\"I-SIGNAL-I-PDU\">{}</I-PDU-REF>\n{}</PDU-TRIGGERING>",
                        escape(&child_short),
                        escape(&self.pdu_paths[&mapping.pdu]),
                        self.pdu_signal_triggering_refs(mapping.pdu)
                    ));
                }
            }
            if root_pdu.kind == PduKind::Secured
                && let Some(payload) = self.comm.secured_payload(root)
            {
                let Some(payload_short) = self.pdu_short.get(&payload).cloned() else {
                    continue;
                };
                let payload_path = format!(
                    "/Cluster/{}/{channel}/{}",
                    escape(&network_short),
                    escape(&payload_short)
                );
                self.secured_trigger_short
                    .insert(root, payload_short.clone());
                self.secured_trigger_paths.insert(root, payload_path);
                let Some(payload_pdu) = self.comm.pdu(payload) else {
                    continue;
                };
                items.push(format!(
                    "<PDU-TRIGGERING>\n  <SHORT-NAME>{}</SHORT-NAME>\n  <I-PDU-REF DEST=\"{}\">{}</I-PDU-REF>\n{}</PDU-TRIGGERING>",
                    escape(&payload_short),
                    pdu_tag(payload_pdu),
                    escape(&self.pdu_paths[&payload]),
                    self.pdu_signal_triggering_refs(payload)
                ));
            }
        }
        items
    }

    /// A PDU-TRIGGERING names the signal triggerings mapped into its PDU.
    /// Older Vector editors resolve a signal's channel and edit context through
    /// this reverse reference; without it the signal views work but editing
    /// cannot find the mapped triggering.
    fn pdu_signal_triggering_refs(&self, pdu: PduId) -> String {
        let mut refs = String::new();
        for signal in &self.comm.signals {
            if self.comm.pdu_of(signal.id) != Some(pdu) {
                continue;
            }
            let Some(path) = self.signal_trigger_paths.get(&signal.id) else {
                continue;
            };
            let _ = writeln!(
                refs,
                "    <I-SIGNAL-TRIGGERING-REF-CONDITIONAL><I-SIGNAL-TRIGGERING-REF DEST=\"I-SIGNAL-TRIGGERING\">{}</I-SIGNAL-TRIGGERING-REF></I-SIGNAL-TRIGGERING-REF-CONDITIONAL>",
                escape(path)
            );
        }
        for group in &self.comm.groups {
            let Some(path) = self.group_trigger_paths.get(&(group.id, pdu)) else {
                continue;
            };
            let _ = writeln!(
                refs,
                "    <I-SIGNAL-TRIGGERING-REF-CONDITIONAL><I-SIGNAL-TRIGGERING-REF DEST=\"I-SIGNAL-TRIGGERING\">{}</I-SIGNAL-TRIGGERING-REF></I-SIGNAL-TRIGGERING-REF-CONDITIONAL>",
                escape(path)
            );
        }
        if refs.is_empty() {
            String::new()
        } else {
            format!("  <I-SIGNAL-TRIGGERINGS>\n{refs}  </I-SIGNAL-TRIGGERINGS>\n")
        }
    }

    fn signal_port_refs(&self, signal: IsignalId, ethernet: bool) -> Vec<String> {
        let connector = if ethernet {
            "EthernetConnector"
        } else {
            "Connector"
        };
        let mut refs = vec![];
        for (ecu, ports) in &self.signal_ports {
            let short = &self.ecu_short[ecu];
            for (id, port, _, on_ethernet) in ports {
                if *id == signal && *on_ethernet == ethernet {
                    refs.push(format!(
                        "<I-SIGNAL-PORT-REF DEST=\"I-SIGNAL-PORT\">/ECU/{short}/{short}{connector}/{port}</I-SIGNAL-PORT-REF>"
                    ));
                }
            }
        }
        refs
    }

    fn pdu_port_refs(&self, pdu: PduId, ethernet: bool) -> Vec<String> {
        let connector = if ethernet {
            "EthernetConnector"
        } else {
            "Connector"
        };
        let mut refs = vec![];
        for (ecu, ports) in &self.pdu_ports {
            let short = &self.ecu_short[ecu];
            for (id, port, _, on_ethernet) in ports {
                if *id == pdu && *on_ethernet == ethernet {
                    refs.push(format!(
                        "<I-PDU-PORT-REF DEST=\"I-PDU-PORT\">/ECU/{short}/{short}{connector}/{port}</I-PDU-PORT-REF>"
                    ));
                }
            }
        }
        refs
    }

    fn channel_soad_xml(
        &mut self,
        network: &Network,
        vlan: Option<u16>,
        frame_triggerings: Vec<String>,
    ) -> String {
        let sockets: Vec<crate::model::SocketAddress> = self
            .comm
            .socket_addresses
            .iter()
            .filter(|socket| socket.network == Some(network.id) && socket.vlan_id == vlan)
            .cloned()
            .collect();
        let bundles: Vec<SoAdBundle> = self
            .comm
            .soad_bundles
            .iter()
            .filter(|bundle| bundle.network == Some(network.id) && bundle.vlan_id == vlan)
            .cloned()
            .collect();
        if sockets.is_empty() && bundles.is_empty() && frame_triggerings.is_empty() {
            return String::new();
        }

        let mut routed: Vec<PduId> = bundles
            .iter()
            .flat_map(|bundle| bundle.pdus.iter().map(|route| route.pdu))
            .collect();
        routed.sort_unstable();
        routed.dedup();
        let mut pdus = frame_triggerings;
        for id in routed {
            let (Some(short), Some(path)) = (
                self.soad_trigger_short.get(&id).cloned(),
                self.pdu_paths.get(&id).cloned(),
            ) else {
                continue;
            };
            let Some(pdu) = self.comm.pdu(id) else {
                continue;
            };
            let tag = pdu_tag(pdu);
            let mut port_refs = vec![];
            for (ecu, ports) in &self.pdu_ports {
                let attached = self.comm.networks_of_ecu(*ecu).contains(&network.id)
                    || self.comm.socket_addresses.iter().any(|socket| {
                        socket.ecu == Some(*ecu) && socket.network == Some(network.id)
                    });
                if !attached {
                    continue;
                }
                for (pdu_id, port, _, ethernet_port) in ports {
                    if *pdu_id != id || !*ethernet_port {
                        continue;
                    }
                    let ecu_short = &self.ecu_short[ecu];
                    port_refs.push(format!(
                        "<I-PDU-PORT-REF DEST=\"I-PDU-PORT\">/ECU/{ecu_short}/{ecu_short}EthernetConnector/{port}</I-PDU-PORT-REF>"
                    ));
                }
            }
            let mut item = format!("<PDU-TRIGGERING>\n  <SHORT-NAME>{short}</SHORT-NAME>");
            if !port_refs.is_empty() {
                item.push_str("\n  <I-PDU-PORT-REFS>\n");
                for port in port_refs {
                    let _ = writeln!(item, "    {port}");
                }
                item.push_str("  </I-PDU-PORT-REFS>");
            }
            let _ = write!(
                item,
                "\n  <I-PDU-REF DEST=\"{tag}\">{path}</I-PDU-REF>\n</PDU-TRIGGERING>"
            );
            pdus.push(item);
        }

        let mut endpoints = vec![];
        for socket in &sockets {
            let Some(short) = self.network_endpoint_short.get(&socket.id).cloned() else {
                continue;
            };
            let Some(address) = socket
                .ip_address
                .as_deref()
                .map(str::trim)
                .filter(|address| !address.is_empty())
            else {
                continue;
            };
            let mut xml = format!(
                "<NETWORK-ENDPOINT>\n  <SHORT-NAME>{short}</SHORT-NAME>\n  <NETWORK-ENDPOINT-ADDRESSES>\n    <IPV-4-CONFIGURATION>\n"
            );
            if let Some(gateway) = socket
                .default_gateway
                .as_deref()
                .map(str::trim)
                .filter(|gateway| !gateway.is_empty())
            {
                let _ = writeln!(
                    xml,
                    "      <DEFAULT-GATEWAY>{}</DEFAULT-GATEWAY>",
                    escape(gateway)
                );
            }
            let _ = writeln!(
                xml,
                "      <IPV-4-ADDRESS>{}</IPV-4-ADDRESS>",
                escape(address)
            );
            if let Some(source) = socket
                .address_source
                .as_deref()
                .map(str::trim)
                .filter(|source| !source.is_empty())
            {
                let _ = writeln!(
                    xml,
                    "      <IPV-4-ADDRESS-SOURCE>{}</IPV-4-ADDRESS-SOURCE>",
                    escape(source)
                );
            }
            if let Some(mask) = socket
                .network_mask
                .as_deref()
                .map(str::trim)
                .filter(|mask| !mask.is_empty())
            {
                let _ = writeln!(xml, "      <NETWORK-MASK>{}</NETWORK-MASK>", escape(mask));
            }
            xml.push_str(
                "    </IPV-4-CONFIGURATION>\n  </NETWORK-ENDPOINT-ADDRESSES>\n</NETWORK-ENDPOINT>",
            );
            endpoints.push(xml);
        }

        let mut socket_xml = vec![];
        for socket in &sockets {
            let Some(short) = self.socket_short.get(&socket.id).cloned() else {
                continue;
            };
            let endpoint = self
                .socket_endpoint_short
                .get(&socket.id)
                .cloned()
                .unwrap_or_else(|| format!("{short}Aep"));
            let mut xml = format!(
                "<SOCKET-ADDRESS>\n  <SHORT-NAME>{short}</SHORT-NAME>\n  <APPLICATION-ENDPOINT>\n    <SHORT-NAME>{}</SHORT-NAME>\n",
                escape(&endpoint)
            );
            if let Some(path) = self.network_endpoint_paths.get(&socket.id) {
                let _ = writeln!(
                    xml,
                    "    <NETWORK-ENDPOINT-REF DEST=\"NETWORK-ENDPOINT\">{path}</NETWORK-ENDPOINT-REF>"
                );
            }
            if let Some(port) = socket.port {
                let tag = if socket.transport.eq_ignore_ascii_case("TCP") {
                    Some(("TCP-TP", "TCP-TP-PORT"))
                } else if socket.transport.eq_ignore_ascii_case("UDP") {
                    Some(("UDP-TP", "UDP-TP-PORT"))
                } else {
                    None
                };
                if let Some((tp, port_tag)) = tag {
                    let _ = write!(
                        xml,
                        "    <TP-CONFIGURATION>\n      <{tp}>\n        <{port_tag}>\n          <PORT-NUMBER>{port}</PORT-NUMBER>\n        </{port_tag}>\n      </{tp}>\n    </TP-CONFIGURATION>\n"
                    );
                }
            }
            xml.push_str("  </APPLICATION-ENDPOINT>\n");
            if let Some(ecu) = socket.ecu.and_then(|id| self.comm.ecu(id))
                && let Some(ecu_short) = self.ecu_short.get(&ecu.id)
            {
                let _ = writeln!(
                    xml,
                    "  <CONNECTOR-REF DEST=\"ETHERNET-COMMUNICATION-CONNECTOR\">/ECU/{ecu_short}/{ecu_short}EthernetConnector</CONNECTOR-REF>"
                );
            }
            xml.push_str("</SOCKET-ADDRESS>");
            socket_xml.push(xml);
        }

        let mut bundle_xml = vec![];
        for bundle in &bundles {
            let Some(short) = self.bundle_short.get(&bundle.id).cloned() else {
                continue;
            };
            let mut xml =
                format!("<SOCKET-CONNECTION-BUNDLE>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
            if let Some(client) = bundle.client.and_then(|id| self.socket_paths.get(&id)) {
                let _ = write!(
                    xml,
                    "  <BUNDLED-CONNECTIONS>\n    <SOCKET-CONNECTION>\n      <CLIENT-PORT-REF DEST=\"SOCKET-ADDRESS\">{client}</CLIENT-PORT-REF>\n    </SOCKET-CONNECTION>\n  </BUNDLED-CONNECTIONS>\n"
                );
            }
            let mut routes = vec![];
            let mut missing = 0;
            for route in &bundle.pdus {
                let Some(path) = self.soad_trigger_paths.get(&route.pdu).cloned() else {
                    missing += 1;
                    continue;
                };
                let mut item = String::from("<SOCKET-CONNECTION-IPDU-IDENTIFIER>\n");
                if let Some(header) = route.header_id {
                    let _ = writeln!(item, "  <HEADER-ID>{header}</HEADER-ID>");
                }
                let _ = writeln!(
                    item,
                    "  <PDU-TRIGGERING-REF DEST=\"PDU-TRIGGERING\">{path}</PDU-TRIGGERING-REF>"
                );
                let groups: Vec<&str> = route
                    .routing_groups
                    .iter()
                    .map(|group| {
                        self.routing_group_paths
                            .get(group)
                            .map(String::as_str)
                            .unwrap_or(group)
                    })
                    .filter(|group| !group.trim().is_empty())
                    .collect();
                if !groups.is_empty() {
                    item.push_str("  <ROUTING-GROUP-REFS>\n");
                    for group in groups {
                        let _ = writeln!(
                            item,
                            "    <ROUTING-GROUP-REF DEST=\"SO-AD-ROUTING-GROUP\">{}</ROUTING-GROUP-REF>",
                            escape(group)
                        );
                    }
                    item.push_str("  </ROUTING-GROUP-REFS>\n");
                }
                item.push_str("</SOCKET-CONNECTION-IPDU-IDENTIFIER>");
                routes.push(item);
            }
            if !routes.is_empty() {
                xml.push_str("  <PDUS>\n");
                for route in routes {
                    xml.push_str(&indent_lines(&route, 4));
                }
                xml.push_str("  </PDUS>\n");
            }
            if missing > 0 {
                self.lines.push(ReportLine::new(
                    ReportKind::Note,
                    "RXA-3317",
                    None,
                    format!("SoAd bundle {}", bundle.name),
                    format!(
                        "{missing} PDU route(s) name a PDU the matrix does not contain; they are not written."
                    ),
                ));
            }
            if let Some(server) = bundle.server.and_then(|id| self.socket_paths.get(&id)) {
                let _ = writeln!(
                    xml,
                    "  <SERVER-PORT-REF DEST=\"SOCKET-ADDRESS\">{server}</SERVER-PORT-REF>"
                );
            }
            xml.push_str("</SOCKET-CONNECTION-BUNDLE>");
            bundle_xml.push(xml);
        }

        let mut xml = String::new();
        if !pdus.is_empty() {
            xml.push_str("<PDU-TRIGGERINGS>\n");
            for pdu in pdus {
                xml.push_str(&indent_lines(&pdu, 2));
            }
            xml.push_str("</PDU-TRIGGERINGS>\n");
        }
        if !endpoints.is_empty() {
            xml.push_str("<NETWORK-ENDPOINTS>\n");
            for endpoint in endpoints {
                xml.push_str(&indent_lines(&endpoint, 2));
            }
            xml.push_str("</NETWORK-ENDPOINTS>\n");
        }
        if !bundle_xml.is_empty() || !socket_xml.is_empty() {
            xml.push_str("<SO-AD-CONFIG>\n");
            if !bundle_xml.is_empty() {
                xml.push_str("  <CONNECTION-BUNDLES>\n");
                for bundle in bundle_xml {
                    xml.push_str(&indent_lines(&bundle, 4));
                }
                xml.push_str("  </CONNECTION-BUNDLES>\n");
            }
            if !socket_xml.is_empty() {
                xml.push_str("  <SOCKET-ADDRESSS>\n");
                for socket in socket_xml {
                    xml.push_str(&indent_lines(&socket, 4));
                }
                xml.push_str("  </SOCKET-ADDRESSS>\n");
            }
            xml.push_str("</SO-AD-CONFIG>\n");
        }
        xml
    }

    /// What the SoAd writeback covers and what it leaves to the source file.
    fn write_soad_notes(&mut self) {
        if self.comm.socket_addresses.is_empty() && self.comm.soad_bundles.is_empty() {
            return;
        }
        let unplaced = self
            .comm
            .socket_addresses
            .iter()
            .filter(|socket| {
                socket
                    .network
                    .is_none_or(|id| self.comm.network(id).is_none())
            })
            .count()
            + self
                .comm
                .soad_bundles
                .iter()
                .filter(|bundle| {
                    bundle
                        .network
                        .is_none_or(|id| self.comm.network(id).is_none())
                })
                .count();
        if unplaced > 0 {
            self.lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-3316",
                None,
                "SocketAddress/SoAd",
                format!(
                    "{unplaced} SocketAddress/SoAd object(s) name no Ethernet network the matrix contains; they are not written."
                ),
            ));
        }
        self.lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3315",
            None,
            "SocketAddress/SoAd",
            "Save Matrix writes SocketAddress IPv4 configuration, UDP/TCP ports, connection bundles, PDU routes, routing groups and Ethernet port references; SOME/IP service instances, identifiers, event groups and SD timing are not carried.".to_string(),
        ));
        if !self.routing_group_paths.is_empty() {
            self.lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-3318",
                None,
                "SoAd routing groups",
                "Routing group definitions are written by short name; their EVENT-GROUP-CONTROL-TYPE is not modeled.".to_string(),
            ));
        }
        if !self.comm.gateway_routes.is_empty() {
            self.lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-3319",
                None,
                "Gateway routes",
                format!(
                    "{} gateway route(s) are kept in the project; R23-11 SystemTemplate has no portable gateway-route element, so the matrix file does not carry them. Export the route table as CSV from the Gateways page.",
                    self.comm.gateway_routes.len()
                ),
            ));
        }
    }

    /// R23-11 SystemTemplate has no portable SOME/IP service instance element,
    /// so the matrix file does not invent one. The project, CSV and
    /// Client-Server interface export still carry the service.
    fn write_someip_note(&mut self) {
        if self.comm.someip_services.is_empty() {
            return;
        }
        self.lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3320",
            None,
            "SOME/IP services",
            "Service instances, IDs, versions, event groups and methods stay in the project, CSV and Client-Server interface export; R23-11 SystemTemplate has no portable SOME/IP service instance element, so the matrix ARXML does not carry them.".to_string(),
        ));
    }

    /// Routing groups referenced by SoAd routes are defined locally so the
    /// written file does not carry references to objects it does not contain.
    /// The System element lists the Fibex objects that make up the system.
    /// Older Vector editors use this list as their editable object collection.
    fn write_system(&mut self) {
        let mut refs = String::new();
        for network in &self.comm.networks {
            let short = &self.network_short[&network.id];
            let dest = if network.medium.eq_ignore_ascii_case("Ethernet") {
                "ETHERNET-CLUSTER"
            } else if network.medium.eq_ignore_ascii_case("FlexRay") {
                "FLEXRAY-CLUSTER"
            } else {
                "CAN-CLUSTER"
            };
            let cluster_pkg = if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
                "/Matrix/Clusters"
            } else {
                "/Cluster"
            };
            let _ = write!(
                refs,
                "    <FIBEX-ELEMENT-REF-CONDITIONAL><FIBEX-ELEMENT-REF DEST=\"{dest}\">{cluster_pkg}/{}</FIBEX-ELEMENT-REF></FIBEX-ELEMENT-REF-CONDITIONAL>\n",
                escape(short)
            );
        }
        for ecu in &self.comm.ecus {
            let Some(path) = self.ecu_paths.get(&ecu.id) else {
                continue;
            };
            let _ = write!(
                refs,
                "    <FIBEX-ELEMENT-REF-CONDITIONAL><FIBEX-ELEMENT-REF DEST=\"ECU-INSTANCE\">{}</FIBEX-ELEMENT-REF></FIBEX-ELEMENT-REF-CONDITIONAL>\n",
                escape(path)
            );
        }
        for frame in &self.comm.frames {
            let Some(path) = self.frame_paths.get(&frame.id) else {
                continue;
            };
            let flexray = frame.flexray.is_some()
                || self
                    .comm
                    .network(frame.network)
                    .is_some_and(|network| network.medium.eq_ignore_ascii_case("FlexRay"));
            let dest = if flexray {
                "FLEXRAY-FRAME"
            } else {
                frame
                    .ethernet
                    .as_ref()
                    .map(|ethernet| ethernet.kind_tag())
                    .unwrap_or("CAN-FRAME")
            };
            let _ = write!(
                refs,
                "    <FIBEX-ELEMENT-REF-CONDITIONAL><FIBEX-ELEMENT-REF DEST=\"{dest}\">{}</FIBEX-ELEMENT-REF></FIBEX-ELEMENT-REF-CONDITIONAL>\n",
                escape(path)
            );
        }
        for pdu in &self.comm.pdus {
            let Some(path) = self.pdu_paths.get(&pdu.id) else {
                continue;
            };
            let _ = write!(
                refs,
                "    <FIBEX-ELEMENT-REF-CONDITIONAL><FIBEX-ELEMENT-REF DEST=\"{}\">{}</FIBEX-ELEMENT-REF></FIBEX-ELEMENT-REF-CONDITIONAL>\n",
                pdu_tag(pdu),
                escape(path)
            );
        }
        for signal in &self.comm.signals {
            let Some(path) = self.signal_paths.get(&signal.id) else {
                continue;
            };
            let _ = write!(
                refs,
                "    <FIBEX-ELEMENT-REF-CONDITIONAL><FIBEX-ELEMENT-REF DEST=\"I-SIGNAL\">{}</FIBEX-ELEMENT-REF></FIBEX-ELEMENT-REF-CONDITIONAL>\n",
                escape(path)
            );
        }
        for group in &self.comm.groups {
            let Some(short) = self.group_short.get(&group.id) else {
                continue;
            };
            let mut pdus = BTreeSet::new();
            for signal in self.comm.group_members(group.id) {
                if let Some(pdu) = self.comm.pdu_of(signal) {
                    pdus.insert(pdu);
                }
            }
            for pdu in pdus {
                let Some(pdu_short) = self.pdu_short.get(&pdu) else {
                    continue;
                };
                let _ = write!(
                    refs,
                    "    <FIBEX-ELEMENT-REF-CONDITIONAL><FIBEX-ELEMENT-REF DEST=\"I-SIGNAL-GROUP\">/Matrix/SignalGroups/{}/{}</FIBEX-ELEMENT-REF></FIBEX-ELEMENT-REF-CONDITIONAL>\n",
                    escape(pdu_short),
                    escape(short)
                );
            }
        }
        for ecu in &self.comm.ecus {
            let (tx, rx) = &self.ecu_groups[&ecu.id];
            for name in [tx, rx].into_iter().flatten() {
                let _ = write!(
                    refs,
                    "    <FIBEX-ELEMENT-REF-CONDITIONAL><FIBEX-ELEMENT-REF DEST=\"I-SIGNAL-I-PDU-GROUP\">/Matrix/PduGroups/{}</FIBEX-ELEMENT-REF></FIBEX-ELEMENT-REF-CONDITIONAL>\n",
                    escape(name)
                );
            }
        }
        let xml = format!(
            "<SYSTEM>\n  <SHORT-NAME>System</SHORT-NAME>\n  <FIBEX-ELEMENTS>\n{refs}  </FIBEX-ELEMENTS>\n</SYSTEM>"
        );
        self.tree.push(&["System"], xml);
    }

    fn write_routing_groups(&mut self) {
        for path in self.routing_group_paths.values() {
            let Some(short) = path.rsplit('/').next() else {
                continue;
            };
            let xml = format!(
                "<SO-AD-ROUTING-GROUP>\n  <SHORT-NAME>{short}</SHORT-NAME>\n</SO-AD-ROUTING-GROUP>"
            );
            self.tree.push(&["Matrix", "RoutingGroups"], xml);
        }
    }

    /// One frame triggering, at zero indentation; the cluster indents it into place.
    fn triggering_xml(&self, frame: &crate::model::Frame, channel: Option<&str>) -> String {
        let field = match channel {
            Some(channel) => format!("{}{channel}", self.trigger_short[&frame.id]),
            None => self.trigger_short[&frame.id].clone(),
        };
        let frame_path = &self.frame_paths[&frame.id];
        let ethernet = frame.ethernet.is_some()
            || self
                .comm
                .network(frame.network)
                .is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"));
        let flexray = frame.flexray.is_some()
            || self
                .comm
                .network(frame.network)
                .is_some_and(|network| network.medium.eq_ignore_ascii_case("FlexRay"));
        let mut xml = if flexray {
            format!("<FLEXRAY-FRAME-TRIGGERING>\n  <SHORT-NAME>{field}</SHORT-NAME>\n")
        } else if ethernet {
            format!("<ETHERNET-FRAME-TRIGGERING>\n  <SHORT-NAME>{field}</SHORT-NAME>\n")
        } else {
            format!("<CAN-FRAME-TRIGGERING>\n  <SHORT-NAME>{field}</SHORT-NAME>\n")
        };
        let mut ports = vec![];
        for ecu in &self.comm.ecus {
            if let Some(list) = self.ecu_ports.get(&ecu.id)
                && let Some((_, port)) = list.iter().find(|(id, _)| *id == frame.id)
            {
                let ecu_short = &self.ecu_short[&ecu.id];
                let connector = if ethernet {
                    "EthernetConnector".to_string()
                } else if flexray {
                    if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
                        format!("FlexRayConnector{}", channel.unwrap_or("A"))
                    } else {
                        "FlexRayConnector".to_string()
                    }
                } else {
                    "Connector".to_string()
                };
                ports.push(format!(
                    "  <FRAME-PORT-REF DEST=\"FRAME-PORT\">/ECU/{ecu_short}/{ecu_short}{connector}/{port}</FRAME-PORT-REF>"
                ));
            }
        }
        if !ports.is_empty() {
            xml.push_str("  <FRAME-PORT-REFS>\n");
            for port in ports {
                let _ = writeln!(xml, "{port}");
            }
            xml.push_str("  </FRAME-PORT-REFS>\n");
        }
        let pdu_trigger_refs = if flexray {
            let mut refs = String::new();
            for mapping in self
                .comm
                .frame_pdu_mappings
                .iter()
                .filter(|mapping| mapping.frame == frame.id)
            {
                if let Some(path) = self.pdu_trigger_paths.get(&mapping.pdu) {
                    let _ = writeln!(
                        refs,
                        "    <PDU-TRIGGERING-REF-CONDITIONAL><PDU-TRIGGERING-REF DEST=\"PDU-TRIGGERING\">{}</PDU-TRIGGERING-REF></PDU-TRIGGERING-REF-CONDITIONAL>",
                        escape(path)
                    );
                }
            }
            if refs.is_empty() {
                String::new()
            } else {
                format!("  <PDU-TRIGGERINGS>\n{refs}  </PDU-TRIGGERINGS>\n")
            }
        } else {
            self.comm
                .frame_pdu_id(frame.id)
                .and_then(|pdu| self.pdu_trigger_paths.get(&pdu))
                .map(|path| {
                    format!(
                        "  <PDU-TRIGGERINGS>\n    <PDU-TRIGGERING-REF-CONDITIONAL>\n      <PDU-TRIGGERING-REF DEST=\"PDU-TRIGGERING\">{}</PDU-TRIGGERING-REF>\n    </PDU-TRIGGERING-REF-CONDITIONAL>\n  </PDU-TRIGGERINGS>\n",
                        escape(path)
                    )
                })
                .unwrap_or_default()
        };
        if flexray {
            let flexray_frame = frame.flexray.clone().unwrap_or_default();
            let repetition = if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
                format!("CYCLE-REPETITION-{}", flexray_frame.cycle_repetition)
            } else {
                flexray_frame.cycle_repetition.to_string()
            };
            let _ = write!(
                xml,
                "  <FRAME-REF DEST=\"FLEXRAY-FRAME\">{frame_path}</FRAME-REF>\n{pdu_trigger_refs}  <ABSOLUTELY-SCHEDULED-TIMINGS>\n    <FLEXRAY-ABSOLUTELY-SCHEDULED-TIMING>\n      <COMMUNICATION-CYCLE>\n        <CYCLE-REPETITION>\n          <BASE-CYCLE>{}</BASE-CYCLE>\n          <CYCLE-REPETITION>{repetition}</CYCLE-REPETITION>\n        </CYCLE-REPETITION>\n      </COMMUNICATION-CYCLE>\n      <SLOT-ID>{}</SLOT-ID>\n    </FLEXRAY-ABSOLUTELY-SCHEDULED-TIMING>\n  </ABSOLUTELY-SCHEDULED-TIMINGS>\n",
                flexray_frame.base_cycle, flexray_frame.slot_id,
            );
            if let Some(message_id) = flexray_frame.message_id {
                let _ = writeln!(xml, "  <MESSAGE-ID>{message_id}</MESSAGE-ID>");
            }
            xml.push_str("  <ALLOW-DYNAMIC-L-SDU-LENGTH>true</ALLOW-DYNAMIC-L-SDU-LENGTH>\n");
            let _ = writeln!(
                xml,
                "  <PAYLOAD-PREAMBLE-INDICATOR>{}</PAYLOAD-PREAMBLE-INDICATOR>",
                flexray_frame.payload_preamble
            );
            xml.push_str("</FLEXRAY-FRAME-TRIGGERING>");
        } else if ethernet {
            let dest = frame
                .ethernet
                .as_ref()
                .map(|ethernet| ethernet.kind_tag())
                .unwrap_or("ETHERNET-FRAME");
            let _ = write!(
                xml,
                "  <FRAME-REF DEST=\"{dest}\">{frame_path}</FRAME-REF>\n{pdu_trigger_refs}</ETHERNET-FRAME-TRIGGERING>"
            );
        } else {
            let _ = write!(
                xml,
                "  <FRAME-REF DEST=\"CAN-FRAME\">{frame_path}</FRAME-REF>\n{pdu_trigger_refs}  <CAN-ADDRESSING-MODE>{}</CAN-ADDRESSING-MODE>\n",
                if frame.extended || frame.can_id > 0x7FF {
                    "EXTENDED"
                } else {
                    "STANDARD"
                },
            );
            if self
                .comm
                .network(frame.network)
                .is_some_and(|network| network.can_fd)
            {
                let _ = writeln!(
                    xml,
                    "  <CAN-FD-FRAME-SUPPORT>{}</CAN-FD-FRAME-SUPPORT>",
                    frame.can_fd
                );
            }
            let _ = writeln!(xml, "  <IDENTIFIER>{}</IDENTIFIER>", frame.can_id);
            xml.push_str("</CAN-FRAME-TRIGGERING>");
        }
        xml
    }

    /// The cyclic timing of the frame that carries this signal PDU.
    /// AUTOSAR only allows I-PDU-TIMING-SPECIFICATIONS on ISignalIPdu, so
    /// container, multiplexed and secured PDUs carry no timing.
    fn pdu_timing_xml(&self, pdu_id: PduId) -> String {
        let Some(cycle) = self
            .comm
            .frames
            .iter()
            .find(|frame| self.frame_pdu.get(&frame.id) == Some(&pdu_id))
            .and_then(|frame| frame.cycle_ms)
        else {
            return String::new();
        };
        let seconds = number(cycle as f64 / 1000.0);
        format!(
            "  <I-PDU-TIMING-SPECIFICATIONS>\n    <I-PDU-TIMING>\n      <TRANSMISSION-MODE-DECLARATION>\n        <TRANSMISSION-MODE-TRUE-TIMING>\n          <CYCLIC-TIMING>\n            <TIME-OFFSET>\n              <VALUE>0</VALUE>\n            </TIME-OFFSET>\n            <TIME-PERIOD>\n              <VALUE>{seconds}</VALUE>\n            </TIME-PERIOD>\n          </CYCLIC-TIMING>\n        </TRANSMISSION-MODE-TRUE-TIMING>\n      </TRANSMISSION-MODE-DECLARATION>\n    </I-PDU-TIMING>\n  </I-PDU-TIMING-SPECIFICATIONS>\n"
        )
    }

    fn write_pdus(&mut self) {
        for pdu in self.comm.pdus.clone() {
            let short = self.pdu_short[&pdu.id].clone();
            if pdu.kind == PduKind::Container {
                let mut xml = format!("<CONTAINER-I-PDU>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
                if let Some(text) = self.comm.description(Key::new(Kind::Pdu, pdu.id)) {
                    xml.push_str(&description_xml(text, "  "));
                }
                let _ = writeln!(xml, "  <LENGTH>{}</LENGTH>", pdu.length);
                let contained = self.comm.container_mappings(pdu.id);
                if !contained.is_empty() {
                    xml.push_str("  <CONTAINED-PDU-TRIGGERING-REFS>\n");
                    for mapping in &contained {
                        if let Some(path) = self.pdu_trigger_paths.get(&mapping.pdu) {
                            let _ = writeln!(
                                xml,
                                "    <CONTAINED-PDU-TRIGGERING-REF DEST=\"PDU-TRIGGERING\">{path}</CONTAINED-PDU-TRIGGERING-REF>"
                            );
                        }
                    }
                    xml.push_str("  </CONTAINED-PDU-TRIGGERING-REFS>\n");
                }
                let header = match pdu.header_type {
                    ContainerHeaderType::Short => "SHORT-HEADER",
                    ContainerHeaderType::Long => "LONG-HEADER",
                    ContainerHeaderType::None => "NO-HEADER",
                };
                let _ = writeln!(xml, "  <HEADER-TYPE>{header}</HEADER-TYPE>");
                xml.push_str(
                    "  <RX-ACCEPT-CONTAINED-I-PDU>ACCEPT-CONFIGURED</RX-ACCEPT-CONTAINED-I-PDU>\n",
                );
                xml.push_str("</CONTAINER-I-PDU>");
                self.tree.push(&["Matrix", "Pdus"], xml);
                continue;
            }
            if pdu.kind == PduKind::Multiplexed {
                let mut xml = format!("<MULTIPLEXED-I-PDU>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
                if let Some(text) = self.comm.description(Key::new(Kind::Pdu, pdu.id)) {
                    xml.push_str(&description_xml(text, "  "));
                }
                let _ = writeln!(xml, "  <LENGTH>{}</LENGTH>", pdu.length);
                let parts: Vec<_> = self
                    .comm
                    .multiplexed_parts(pdu.id)
                    .into_iter()
                    .cloned()
                    .collect();
                let dynamic: Vec<_> = parts
                    .iter()
                    .filter(|part| part.selector_code.is_some())
                    .collect();
                if !dynamic.is_empty() {
                    xml.push_str("  <DYNAMIC-PARTS>\n    <DYNAMIC-PART>\n      <DYNAMIC-PART-ALTERNATIVES>\n");
                    for part in dynamic {
                        let Some(path) = self.pdu_paths.get(&part.part) else {
                            continue;
                        };
                        let _ = write!(
                            xml,
                            "        <DYNAMIC-PART-ALTERNATIVE>\n          <I-PDU-REF DEST=\"I-SIGNAL-I-PDU\">{path}</I-PDU-REF>\n          <INITIAL-DYNAMIC-PART>{}</INITIAL-DYNAMIC-PART>\n          <SELECTOR-FIELD-CODE>{}</SELECTOR-FIELD-CODE>\n        </DYNAMIC-PART-ALTERNATIVE>\n",
                            part.initial,
                            part.selector_code.unwrap_or_default()
                        );
                    }
                    xml.push_str("      </DYNAMIC-PART-ALTERNATIVES>\n    </DYNAMIC-PART>\n  </DYNAMIC-PARTS>\n");
                }
                if let Some(selector) = &pdu.selector {
                    let _ = write!(
                        xml,
                        "  <SELECTOR-FIELD-BYTE-ORDER>{}</SELECTOR-FIELD-BYTE-ORDER>\n  <SELECTOR-FIELD-LENGTH>{}</SELECTOR-FIELD-LENGTH>\n  <SELECTOR-FIELD-START-POSITION>{}</SELECTOR-FIELD-START-POSITION>\n",
                        match selector.byte_order {
                            ByteOrder::MostSignificantFirst => "MOST-SIGNIFICANT-BYTE-FIRST",
                            ByteOrder::LeastSignificantFirst => "MOST-SIGNIFICANT-BYTE-LAST",
                        },
                        selector.length,
                        selector.start_bit
                    );
                }
                let static_parts: Vec<_> = parts
                    .iter()
                    .filter(|part| part.selector_code.is_none())
                    .collect();
                if !static_parts.is_empty() {
                    xml.push_str("  <STATIC-PARTS>\n");
                    for part in static_parts {
                        let Some(path) = self.pdu_paths.get(&part.part) else {
                            continue;
                        };
                        let _ = write!(
                            xml,
                            "    <STATIC-PART>\n      <I-PDU-REF DEST=\"I-SIGNAL-I-PDU\">{path}</I-PDU-REF>\n    </STATIC-PART>\n"
                        );
                    }
                    xml.push_str("  </STATIC-PARTS>\n");
                }
                xml.push_str("</MULTIPLEXED-I-PDU>");
                self.tree.push(&["Matrix", "Pdus"], xml);
                continue;
            }
            if pdu.kind == PduKind::Secured {
                let mut xml = format!("<SECURED-I-PDU>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
                if let Some(text) = self.comm.description(Key::new(Kind::Pdu, pdu.id)) {
                    xml.push_str(&description_xml(text, "  "));
                }
                let _ = writeln!(xml, "  <LENGTH>{}</LENGTH>", pdu.length);
                let props = pdu.secured.clone().unwrap_or_default();
                if let Some(path) = props
                    .authentication_props
                    .and_then(|id| self.secure_auth_paths.get(&id).cloned())
                {
                    let _ = writeln!(
                        xml,
                        "  <AUTHENTICATION-PROPS-REF DEST=\"SECURE-COMMUNICATION-AUTHENTICATION-PROPS\">{path}</AUTHENTICATION-PROPS-REF>"
                    );
                }
                if props.dynamic_runtime_length_handling {
                    xml.push_str(
                        "  <DYNAMIC-RUNTIME-LENGTH-HANDLING>true</DYNAMIC-RUNTIME-LENGTH-HANDLING>\n",
                    );
                }
                if let Some(path) = props
                    .freshness_props
                    .and_then(|id| self.secure_fresh_paths.get(&id).cloned())
                {
                    let _ = writeln!(
                        xml,
                        "  <FRESHNESS-PROPS-REF DEST=\"SECURE-COMMUNICATION-FRESHNESS-PROPS\">{path}</FRESHNESS-PROPS-REF>"
                    );
                }
                if let Some(path) = self.secured_trigger_paths.get(&pdu.id) {
                    let _ = writeln!(
                        xml,
                        "  <PAYLOAD-REF DEST=\"PDU-TRIGGERING\">{path}</PAYLOAD-REF>"
                    );
                }
                let mut secure_props = String::new();
                let fields: [(&str, Option<u64>); 11] = [
                    (
                        "AUTH-DATA-FRESHNESS-LENGTH",
                        props.auth_data_freshness_length.map(u64::from),
                    ),
                    (
                        "AUTH-DATA-FRESHNESS-START-POSITION",
                        props.auth_data_freshness_start_position.map(u64::from),
                    ),
                    (
                        "AUTHENTICATION-BUILD-ATTEMPTS",
                        props.authentication_build_attempts.map(u64::from),
                    ),
                    (
                        "AUTHENTICATION-RETRIES",
                        props.authentication_retries.map(u64::from),
                    ),
                    ("DATA-ID", props.data_id),
                    ("FRESHNESS-VALUE-ID", props.freshness_value_id),
                    (
                        "MESSAGE-LINK-LENGTH",
                        props.message_link_length.map(u64::from),
                    ),
                    (
                        "MESSAGE-LINK-POSITION",
                        props.message_link_position.map(u64::from),
                    ),
                    (
                        "SECONDARY-FRESHNESS-VALUE-ID",
                        props.secondary_freshness_value_id,
                    ),
                    (
                        "SECURED-AREA-LENGTH",
                        props.secured_area_length.map(u64::from),
                    ),
                    (
                        "SECURED-AREA-OFFSET",
                        props.secured_area_offset.map(u64::from),
                    ),
                ];
                for (tag, value) in fields {
                    if let Some(value) = value {
                        let _ = writeln!(secure_props, "    <{tag}>{value}</{tag}>");
                    }
                }
                if secure_props.is_empty() {
                    xml.push_str(
                        "  <SECURE-COMMUNICATION-PROPS>\n  </SECURE-COMMUNICATION-PROPS>\n",
                    );
                } else {
                    let _ = write!(
                        xml,
                        "  <SECURE-COMMUNICATION-PROPS>\n{secure_props}  </SECURE-COMMUNICATION-PROPS>\n"
                    );
                }
                let _ = writeln!(
                    xml,
                    "  <USE-AS-CRYPTOGRAPHIC-I-PDU>{}</USE-AS-CRYPTOGRAPHIC-I-PDU>",
                    props.use_as_cryptographic_ipdu
                );
                let header = match props.use_secured_pdu_header {
                    crate::model::SecuredPduHeader::NoHeader => "NO-HEADER",
                    crate::model::SecuredPduHeader::Header08 => "SECURED-PDU-HEADER-08-BIT",
                    crate::model::SecuredPduHeader::Header16 => "SECURED-PDU-HEADER-16-BIT",
                    crate::model::SecuredPduHeader::Header32 => "SECURED-PDU-HEADER-32-BIT",
                };
                let _ = writeln!(
                    xml,
                    "  <USE-SECURED-PDU-HEADER>{header}</USE-SECURED-PDU-HEADER>"
                );
                xml.push_str("</SECURED-I-PDU>");
                self.tree.push(&["Matrix", "Pdus"], xml);
                continue;
            }
            let mut xml = format!("<I-SIGNAL-I-PDU>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
            if let Some(text) = self.comm.description(Key::new(Kind::Pdu, pdu.id)) {
                xml.push_str(&description_xml(text, "  "));
            }
            let _ = writeln!(xml, "  <LENGTH>{}</LENGTH>", pdu.length);
            if let Some(mapping) = self.comm.contained_mapping(pdu.id).cloned()
                && let Some(container) = self.comm.pdu(mapping.container)
            {
                const PROPS_OPEN: &str = "  <CONTAINED-I-PDU-PROPS>\n    <COLLECTION-SEMANTICS>LAST-IS-BEST</COLLECTION-SEMANTICS>\n";
                match container.header_type {
                    ContainerHeaderType::Short => {
                        let _ = write!(
                            xml,
                            "{PROPS_OPEN}    <HEADER-ID-SHORT-HEADER>{}</HEADER-ID-SHORT-HEADER>\n  </CONTAINED-I-PDU-PROPS>\n",
                            mapping.header_id
                        );
                    }
                    ContainerHeaderType::Long => {
                        let _ = write!(
                            xml,
                            "{PROPS_OPEN}    <HEADER-ID-LONG-HEADER>{}</HEADER-ID-LONG-HEADER>\n  </CONTAINED-I-PDU-PROPS>\n",
                            mapping.header_id
                        );
                    }
                    ContainerHeaderType::None => {
                        let _ = write!(
                            xml,
                            "{PROPS_OPEN}    <OFFSET>{}</OFFSET>\n  </CONTAINED-I-PDU-PROPS>\n",
                            mapping.offset
                        );
                    }
                }
            }
            let timing = self.pdu_timing_xml(pdu.id);
            if !timing.is_empty() {
                xml.push_str(&timing);
            }
            let signals = self.comm.pdu_direct_signal_ids(pdu.id);
            let mut mappings_xml = String::new();
            for id in &signals {
                if self.comm.signal(*id).is_none() {
                    continue;
                }
                let signal_short = &self.signal_short[id];
                let signal_path = &self.signal_paths[id];
                let byte_order = self
                    .signal_order
                    .get(id)
                    .copied()
                    .unwrap_or(ByteOrder::LeastSignificantFirst);
                let start_bit = self.signal_start.get(id).copied().unwrap_or(0);
                let update = self
                    .signal_update
                    .get(id)
                    .copied()
                    .flatten()
                    .map(|bit| {
                        format!(
                            "      <UPDATE-INDICATION-BIT-POSITION>{bit}</UPDATE-INDICATION-BIT-POSITION>\n"
                        )
                    })
                    .unwrap_or_default();
                let _ = write!(
                    mappings_xml,
                    "    <I-SIGNAL-TO-I-PDU-MAPPING>\n      <SHORT-NAME>{signal_short}</SHORT-NAME>\n      <I-SIGNAL-REF DEST=\"I-SIGNAL\">{signal_path}</I-SIGNAL-REF>\n      <PACKING-BYTE-ORDER>{}</PACKING-BYTE-ORDER>\n      <START-POSITION>{start_bit}</START-POSITION>\n{update}    </I-SIGNAL-TO-I-PDU-MAPPING>\n",
                    match byte_order {
                        ByteOrder::MostSignificantFirst => "MOST-SIGNIFICANT-BYTE-FIRST",
                        ByteOrder::LeastSignificantFirst => "MOST-SIGNIFICANT-BYTE-LAST",
                    },
                );
            }
            for group in &self.comm.groups {
                if !self
                    .comm
                    .group_members(group.id)
                    .iter()
                    .any(|signal| self.comm.pdu_of(*signal) == Some(pdu.id))
                {
                    continue;
                }
                let (Some(group_short), Some(pdu_short)) =
                    (self.group_short.get(&group.id), self.pdu_short.get(&pdu.id))
                else {
                    continue;
                };
                let _ = write!(
                    mappings_xml,
                    "    <I-SIGNAL-TO-I-PDU-MAPPING>\n      <SHORT-NAME>{group_short}GroupMapping</SHORT-NAME>\n      <I-SIGNAL-GROUP-REF DEST=\"I-SIGNAL-GROUP\">/Matrix/SignalGroups/{pdu_short}/{group_short}</I-SIGNAL-GROUP-REF>\n    </I-SIGNAL-TO-I-PDU-MAPPING>\n"
                );
            }
            // AUTOSAR states the selector signal in every dynamic part. The
            // model keeps one mapping; the writer repeats it into the other
            // variants so readers can identify the selector from each layout.
            if let Some(parent_id) = self.comm.multiplexed_parent(pdu.id)
                && self
                    .comm
                    .multiplexed_parts(parent_id)
                    .iter()
                    .any(|part| part.part == pdu.id && part.selector_code.is_some())
                && let Some(selector) = self
                    .comm
                    .pdu(parent_id)
                    .and_then(|parent| parent.selector.clone())
                && let Some(signal_id) = selector.signal
                && !signals.contains(&signal_id)
                && self.comm.signal(signal_id).is_some()
            {
                let signal_short = &self.signal_short[&signal_id];
                let signal_path = &self.signal_paths[&signal_id];
                let _ = write!(
                    mappings_xml,
                    "    <I-SIGNAL-TO-I-PDU-MAPPING>\n      <SHORT-NAME>{signal_short}</SHORT-NAME>\n      <I-SIGNAL-REF DEST=\"I-SIGNAL\">{signal_path}</I-SIGNAL-REF>\n      <PACKING-BYTE-ORDER>{}</PACKING-BYTE-ORDER>\n      <START-POSITION>{}</START-POSITION>\n    </I-SIGNAL-TO-I-PDU-MAPPING>\n",
                    match selector.byte_order {
                        ByteOrder::MostSignificantFirst => "MOST-SIGNIFICANT-BYTE-FIRST",
                        ByteOrder::LeastSignificantFirst => "MOST-SIGNIFICANT-BYTE-LAST",
                    },
                    selector.start_bit
                );
            }
            if !mappings_xml.is_empty() {
                xml.push_str("  <I-SIGNAL-TO-PDU-MAPPINGS>\n");
                xml.push_str(&mappings_xml);
                xml.push_str("  </I-SIGNAL-TO-PDU-MAPPINGS>\n");
            }
            xml.push_str("</I-SIGNAL-I-PDU>");
            self.tree.push(&["Matrix", "Pdus"], xml);
        }
    }

    fn write_secure_props(&mut self) {
        let mut used_auth = BTreeSet::new();
        let mut used_fresh = BTreeSet::new();
        for pdu in self
            .comm
            .pdus
            .iter()
            .filter(|pdu| pdu.kind == PduKind::Secured)
        {
            if let Some(props) = &pdu.secured {
                if let Some(id) = props.authentication_props {
                    used_auth.insert(id);
                }
                if let Some(id) = props.freshness_props {
                    used_fresh.insert(id);
                }
            }
        }
        if used_auth.is_empty() && used_fresh.is_empty() {
            return;
        }
        let mut auth_xml = String::new();
        for id in used_auth {
            let Some(props) = self.comm.secure_authentication(id) else {
                continue;
            };
            let Some(short) = self.secure_auth_short.get(&id).cloned() else {
                continue;
            };
            let _ = write!(
                auth_xml,
                "<SECURE-COMMUNICATION-AUTHENTICATION-PROPS>\n  <SHORT-NAME>{short}</SHORT-NAME>\n"
            );
            if let Some(length) = props.auth_info_tx_length {
                let _ = writeln!(
                    auth_xml,
                    "  <AUTH-INFO-TX-LENGTH>{length}</AUTH-INFO-TX-LENGTH>"
                );
            }
            auth_xml.push_str("</SECURE-COMMUNICATION-AUTHENTICATION-PROPS>\n");
        }
        let mut fresh_xml = String::new();
        for id in used_fresh {
            let Some(props) = self.comm.secure_freshness(id) else {
                continue;
            };
            let Some(short) = self.secure_fresh_short.get(&id).cloned() else {
                continue;
            };
            let _ = write!(
                fresh_xml,
                "<SECURE-COMMUNICATION-FRESHNESS-PROPS>\n  <SHORT-NAME>{short}</SHORT-NAME>\n"
            );
            if let Some(value) = props.freshness_counter_sync_attempts {
                let _ = writeln!(
                    fresh_xml,
                    "  <FRESHNESS-COUNTER-SYNC-ATTEMPTS>{value}</FRESHNESS-COUNTER-SYNC-ATTEMPTS>"
                );
            }
            if let Some(value) = props.freshness_timestamp_time_period_factor {
                let _ = writeln!(
                    fresh_xml,
                    "  <FRESHNESS-TIMESTAMP-TIME-PERIOD-FACTOR>{value}</FRESHNESS-TIMESTAMP-TIME-PERIOD-FACTOR>"
                );
            }
            if let Some(value) = props.freshness_value_length {
                let _ = writeln!(
                    fresh_xml,
                    "  <FRESHNESS-VALUE-LENGTH>{value}</FRESHNESS-VALUE-LENGTH>"
                );
            }
            if let Some(value) = props.freshness_value_tx_length {
                let _ = writeln!(
                    fresh_xml,
                    "  <FRESHNESS-VALUE-TX-LENGTH>{value}</FRESHNESS-VALUE-TX-LENGTH>"
                );
            }
            if props.use_freshness_timestamp {
                fresh_xml.push_str("  <USE-FRESHNESS-TIMESTAMP>true</USE-FRESHNESS-TIMESTAMP>\n");
            }
            fresh_xml.push_str("</SECURE-COMMUNICATION-FRESHNESS-PROPS>\n");
        }
        let mut xml = String::from(
            "<SECURE-COMMUNICATION-PROPS-SET>\n  <SHORT-NAME>SecOCPropsSet</SHORT-NAME>\n",
        );
        if !auth_xml.is_empty() {
            xml.push_str("  <AUTHENTICATION-PROPSS>\n");
            xml.push_str(&indent_lines(&auth_xml, 4));
            xml.push_str("  </AUTHENTICATION-PROPSS>\n");
        }
        if !fresh_xml.is_empty() {
            xml.push_str("  <FRESHNESS-PROPSS>\n");
            xml.push_str(&indent_lines(&fresh_xml, 4));
            xml.push_str("  </FRESHNESS-PROPSS>\n");
        }
        xml.push_str("</SECURE-COMMUNICATION-PROPS-SET>");
        self.tree.push(&["Matrix", "SecureCommunication"], xml);
    }

    fn write_frames(&mut self) {
        for frame in self.comm.frames.clone() {
            let short = self.frame_short[&frame.id].clone();
            let ethernet = frame.ethernet.is_some()
                || self
                    .comm
                    .network(frame.network)
                    .is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"));
            let flexray = frame.flexray.is_some()
                || self
                    .comm
                    .network(frame.network)
                    .is_some_and(|network| network.medium.eq_ignore_ascii_case("FlexRay"));
            let tag = if flexray {
                "FLEXRAY-FRAME"
            } else if ethernet {
                frame
                    .ethernet
                    .as_ref()
                    .map(|ethernet| ethernet.kind_tag())
                    .unwrap_or("ETHERNET-FRAME")
            } else {
                "CAN-FRAME"
            };
            let mut xml = format!("<{tag}>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
            if let Some(text) = self.comm.description(Key::new(Kind::Frame, frame.id)) {
                xml.push_str(&description_xml(text, "  "));
            }
            let _ = writeln!(xml, "  <FRAME-LENGTH>{}</FRAME-LENGTH>", frame.length);
            let mappings: Vec<&crate::model::FramePduMapping> = self
                .comm
                .frame_pdu_mappings
                .iter()
                .filter(|mapping| mapping.frame == frame.id)
                .collect();
            if (tag == "CAN-FRAME" || tag == "ETHERNET-FRAME" || tag == "FLEXRAY-FRAME")
                && !mappings.is_empty()
            {
                xml.push_str("  <PDU-TO-FRAME-MAPPINGS>\n");
                for mapping in mappings {
                    let Some(pdu_path) = self.pdu_paths.get(&mapping.pdu) else {
                        continue;
                    };
                    let pdu_short = &self.pdu_short[&mapping.pdu];
                    let dest = self
                        .comm
                        .pdu(mapping.pdu)
                        .map(pdu_tag)
                        .unwrap_or("I-SIGNAL-I-PDU");
                    let _ = write!(
                        xml,
                        "    <PDU-TO-FRAME-MAPPING>\n      <SHORT-NAME>{pdu_short}</SHORT-NAME>\n      <PACKING-BYTE-ORDER>{}</PACKING-BYTE-ORDER>\n      <PDU-REF DEST=\"{dest}\">{pdu_path}</PDU-REF>\n      <START-POSITION>{}</START-POSITION>\n    </PDU-TO-FRAME-MAPPING>\n",
                        match mapping.byte_order {
                            ByteOrder::MostSignificantFirst => "MOST-SIGNIFICANT-BYTE-FIRST",
                            ByteOrder::LeastSignificantFirst => "MOST-SIGNIFICANT-BYTE-LAST",
                        },
                        mapping.start_position
                    );
                }
                xml.push_str("  </PDU-TO-FRAME-MAPPINGS>\n");
            } else if tag == "CAN-FRAME" || tag == "ETHERNET-FRAME" || tag == "FLEXRAY-FRAME" {
                self.lines.push(
                    ReportLine::new(
                        ReportKind::NeedsReview,
                        "RXA-3306",
                        Some(Key::new(Kind::Frame, frame.id)),
                        format!("Frame {}", frame.name),
                        "It carries no PDU, so the written frame has no signal mapping.",
                    )
                    .action("Edit the frame and assign the PDU it should carry, then write again."),
                );
            }
            if tag == "IEEE-1722-TP-ETHERNET-FRAME"
                && let Some(ethernet) = &frame.ethernet
            {
                if let Some(time) = ethernet.relative_representation_time {
                    let _ = writeln!(
                        xml,
                        "  <RELATIVE-REPRESENTATION-TIME>{}</RELATIVE-REPRESENTATION-TIME>",
                        number(time)
                    );
                }
                if let Some(stream) = ethernet.stream_identifier {
                    let _ = writeln!(xml, "  <STREAM-IDENTIFIER>{stream}</STREAM-IDENTIFIER>");
                }
                if let Some(sub_type) = ethernet.sub_type {
                    let _ = writeln!(xml, "  <SUB-TYPE>{sub_type}</SUB-TYPE>");
                }
                if let Some(version) = ethernet.version {
                    let _ = writeln!(xml, "  <VERSION>{version}</VERSION>");
                }
            }
            let _ = writeln!(xml, "</{tag}>");
            self.tree.push(&["Matrix", "Frames"], xml);
        }
    }

    fn write_ecus(&mut self) {
        for ecu in self.comm.ecus.clone() {
            let short = self.ecu_short[&ecu.id].clone();
            let (tx, rx) = &self.ecu_groups[&ecu.id];
            let mut ecu_networks = self.comm.networks_of_ecu(ecu.id);
            for socket in self
                .comm
                .socket_addresses
                .iter()
                .filter(|socket| socket.ecu == Some(ecu.id))
            {
                if let Some(network) = socket.network
                    && !ecu_networks.contains(&network)
                {
                    ecu_networks.push(network);
                }
            }
            let ethernet_networks: Vec<(crate::model::Network, String)> = ecu_networks
                .iter()
                .filter_map(|id| {
                    let network = self.comm.network(*id)?;
                    if !network.medium.eq_ignore_ascii_case("Ethernet") {
                        return None;
                    }
                    let short = self.network_short.get(id)?.clone();
                    Some((network.clone(), short))
                })
                .collect();
            let has_ethernet = !ethernet_networks.is_empty();
            let has_flexray = ecu_networks.iter().any(|id| {
                self.comm
                    .network(*id)
                    .is_some_and(|network| network.medium.eq_ignore_ascii_case("FlexRay"))
            });
            let has_can = ecu_networks.iter().any(|id| {
                self.comm.network(*id).is_some_and(|network| {
                    !network.medium.eq_ignore_ascii_case("Ethernet")
                        && !network.medium.eq_ignore_ascii_case("FlexRay")
                })
            }) || (ecu_networks.is_empty() && !has_ethernet && !has_flexray);
            let ports: Vec<(FrameId, String)> =
                self.ecu_ports.get(&ecu.id).cloned().unwrap_or_default();
            let ethernet_ports: Vec<_> = ports
                .iter()
                .filter(|(frame_id, _)| {
                    self.comm.frame(*frame_id).is_some_and(|frame| {
                        frame.ethernet.is_some()
                            || self.comm.network(frame.network).is_some_and(|network| {
                                network.medium.eq_ignore_ascii_case("Ethernet")
                            })
                    })
                })
                .cloned()
                .collect();
            let flexray_ports: Vec<_> = ports
                .iter()
                .filter(|(frame_id, _)| {
                    self.comm.frame(*frame_id).is_some_and(|frame| {
                        frame.flexray.is_some()
                            || self.comm.network(frame.network).is_some_and(|network| {
                                network.medium.eq_ignore_ascii_case("FlexRay")
                            })
                    })
                })
                .cloned()
                .collect();
            let can_ports: Vec<_> = ports
                .iter()
                .filter(|(frame_id, _)| {
                    !ethernet_ports.iter().any(|(id, _)| id == frame_id)
                        && !flexray_ports.iter().any(|(id, _)| id == frame_id)
                })
                .cloned()
                .collect();

            let mut xml = format!("<ECU-INSTANCE>\n  <SHORT-NAME>{short}</SHORT-NAME>\n");
            if let Some(text) = self.comm.description(Key::new(Kind::Ecu, ecu.id)) {
                xml.push_str(&description_xml(text, "  "));
            }
            if tx.is_some() || rx.is_some() {
                let tx_members = tx.is_some() && !self.pdu_group_members(ecu.id, "OUT").is_empty();
                let rx_members = rx.is_some() && !self.pdu_group_members(ecu.id, "IN").is_empty();
                if tx_members || rx_members {
                    xml.push_str("  <ASSOCIATED-COM-I-PDU-GROUP-REFS>\n");
                    for (name, present) in [(&tx, tx_members), (&rx, rx_members)] {
                        if !present {
                            continue;
                        }
                        let Some(name) = name else {
                            continue;
                        };
                        let _ = writeln!(
                            xml,
                            "    <ASSOCIATED-COM-I-PDU-GROUP-REF DEST=\"I-SIGNAL-I-PDU-GROUP\">/Matrix/PduGroups/{name}</ASSOCIATED-COM-I-PDU-GROUP-REF>"
                        );
                    }
                    xml.push_str("  </ASSOCIATED-COM-I-PDU-GROUP-REFS>\n");
                }
            }
            xml.push_str("  <COMM-CONTROLLERS>\n");
            if has_can {
                let _ = write!(
                    xml,
                    "    <CAN-COMMUNICATION-CONTROLLER>\n      <SHORT-NAME>{short}Controller</SHORT-NAME>\n      <CAN-COMMUNICATION-CONTROLLER-VARIANTS>\n        <CAN-COMMUNICATION-CONTROLLER-CONDITIONAL>\n          <CAN-CONTROLLER-ATTRIBUTES>\n            <CAN-CONTROLLER-CONFIGURATION/>\n          </CAN-CONTROLLER-ATTRIBUTES>\n        </CAN-COMMUNICATION-CONTROLLER-CONDITIONAL>\n      </CAN-COMMUNICATION-CONTROLLER-VARIANTS>\n    </CAN-COMMUNICATION-CONTROLLER>\n"
                );
            }
            if has_ethernet {
                let _ = write!(
                    xml,
                    "    <ETHERNET-COMMUNICATION-CONTROLLER>\n      <SHORT-NAME>{short}EthernetController</SHORT-NAME>\n      <ETHERNET-COMMUNICATION-CONTROLLER-VARIANTS>\n        <ETHERNET-COMMUNICATION-CONTROLLER-CONDITIONAL>\n"
                );
                let mut coupling_ports = String::new();
                for (network, network_short) in &ethernet_networks {
                    let layer = ethernet_physical_layer(network);
                    if layer.is_none() && network.vlans.is_empty() {
                        continue;
                    }
                    let port = format!("{short}{network_short}Port");
                    let _ = writeln!(
                        coupling_ports,
                        "        <COUPLING-PORT>\n          <SHORT-NAME>{port}</SHORT-NAME>"
                    );
                    let primary = network.vlans.first().copied();
                    if let Some(vlan) = self.comm.default_vlan(ecu.id, network.id) {
                        let channel = ethernet_channel_short(network_short, Some(vlan), primary);
                        let _ = writeln!(
                            coupling_ports,
                            "          <DEFAULT-VLAN-REF DEST=\"ETHERNET-PHYSICAL-CHANNEL\">/Cluster/{network_short}/{channel}</DEFAULT-VLAN-REF>"
                        );
                    }
                    if let Some(layer) = layer {
                        let _ = writeln!(
                            coupling_ports,
                            "          <PHYSICAL-LAYER-TYPE>{}</PHYSICAL-LAYER-TYPE>",
                            layer.xml_name()
                        );
                    }
                    let memberships = self.comm.ecu_vlans(ecu.id, network.id);
                    if !memberships.is_empty() {
                        coupling_ports.push_str("          <VLAN-MEMBERSHIPS>\n");
                        for vlan in memberships {
                            let channel =
                                ethernet_channel_short(network_short, Some(vlan), primary);
                            let _ = writeln!(
                                coupling_ports,
                                "            <VLAN-MEMBERSHIP>\n              <DEFAULT-PRIORITY>0</DEFAULT-PRIORITY>\n              <VLAN-REF DEST=\"ETHERNET-PHYSICAL-CHANNEL\">/Cluster/{network_short}/{channel}</VLAN-REF>\n            </VLAN-MEMBERSHIP>"
                            );
                        }
                        coupling_ports.push_str("          </VLAN-MEMBERSHIPS>\n");
                    }
                    coupling_ports.push_str("        </COUPLING-PORT>\n");
                }
                if !coupling_ports.is_empty() {
                    xml.push_str("          <COUPLING-PORTS>\n");
                    xml.push_str(&indent_lines(&coupling_ports, 4));
                    xml.push_str("          </COUPLING-PORTS>\n");
                }
                if let Some(mac) = &ecu.ethernet_mac {
                    let mac = crate::model::normalize_mac(mac).unwrap_or_else(|_| mac.clone());
                    let _ = writeln!(
                        xml,
                        "          <MAC-UNICAST-ADDRESS>{mac}</MAC-UNICAST-ADDRESS>"
                    );
                }
                xml.push_str("        </ETHERNET-COMMUNICATION-CONTROLLER-CONDITIONAL>\n      </ETHERNET-COMMUNICATION-CONTROLLER-VARIANTS>\n    </ETHERNET-COMMUNICATION-CONTROLLER>\n");
            }
            if has_flexray {
                if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
                    let _ = write!(
                        xml,
                        "    <FLEXRAY-COMMUNICATION-CONTROLLER>\n      <SHORT-NAME>{short}FlexRayController</SHORT-NAME>\n      <FLEXRAY-COMMUNICATION-CONTROLLER-VARIANTS>\n        <FLEXRAY-COMMUNICATION-CONTROLLER-CONDITIONAL>\n          <ACCEPTED-STARTUP-RANGE>212</ACCEPTED-STARTUP-RANGE>\n          <ALLOW-HALT-DUE-TO-CLOCK>true</ALLOW-HALT-DUE-TO-CLOCK>\n          <ALLOW-PASSIVE-TO-ACTIVE>0</ALLOW-PASSIVE-TO-ACTIVE>\n          <CLUSTER-DRIFT-DAMPING>2</CLUSTER-DRIFT-DAMPING>\n          <DECODING-CORRECTION>48</DECODING-CORRECTION>\n          <DELAY-COMPENSATION-A>1</DELAY-COMPENSATION-A>\n          <DELAY-COMPENSATION-B>1</DELAY-COMPENSATION-B>\n          <EXTERN-OFFSET-CORRECTION>0</EXTERN-OFFSET-CORRECTION>\n          <EXTERN-RATE-CORRECTION>0</EXTERN-RATE-CORRECTION>\n          <KEY-SLOT-ID>1</KEY-SLOT-ID>\n          <KEY-SLOT-ONLY-ENABLED>true</KEY-SLOT-ONLY-ENABLED>\n          <KEY-SLOT-USED-FOR-START-UP>false</KEY-SLOT-USED-FOR-START-UP>\n          <KEY-SLOT-USED-FOR-SYNC>false</KEY-SLOT-USED-FOR-SYNC>\n          <LATEST-TX>124</LATEST-TX>\n          <LISTEN-TIMEOUT>401202</LISTEN-TIMEOUT>\n          <MACRO-INITIAL-OFFSET-A>11</MACRO-INITIAL-OFFSET-A>\n          <MACRO-INITIAL-OFFSET-B>11</MACRO-INITIAL-OFFSET-B>\n          <MAXIMUM-DYNAMIC-PAYLOAD-LENGTH>16</MAXIMUM-DYNAMIC-PAYLOAD-LENGTH>\n          <MICRO-INITIAL-OFFSET-A>31</MICRO-INITIAL-OFFSET-A>\n          <MICRO-INITIAL-OFFSET-B>31</MICRO-INITIAL-OFFSET-B>\n          <MICRO-PER-CYCLE>200000</MICRO-PER-CYCLE>\n          <MICROTICK-DURATION>2.5E-08</MICROTICK-DURATION>\n          <OFFSET-CORRECTION-OUT>361</OFFSET-CORRECTION-OUT>\n          <RATE-CORRECTION-OUT>601</RATE-CORRECTION-OUT>\n          <SAMPLES-PER-MICROTICK>2</SAMPLES-PER-MICROTICK>\n          <WAKE-UP-PATTERN>33</WAKE-UP-PATTERN>\n        </FLEXRAY-COMMUNICATION-CONTROLLER-CONDITIONAL>\n      </FLEXRAY-COMMUNICATION-CONTROLLER-VARIANTS>\n    </FLEXRAY-COMMUNICATION-CONTROLLER>\n"
                    );
                } else {
                    let _ = write!(
                        xml,
                        "    <FLEXRAY-COMMUNICATION-CONTROLLER>\n      <SHORT-NAME>{short}FlexRayController</SHORT-NAME>\n      <FLEXRAY-COMMUNICATION-CONTROLLER-VARIANTS>\n        <FLEXRAY-COMMUNICATION-CONTROLLER-CONDITIONAL/>\n      </FLEXRAY-COMMUNICATION-CONTROLLER-VARIANTS>\n    </FLEXRAY-COMMUNICATION-CONTROLLER>\n"
                    );
                }
            }
            xml.push_str("  </COMM-CONTROLLERS>\n  <CONNECTORS>\n");
            if has_can {
                let _ = write!(
                    xml,
                    "    <CAN-COMMUNICATION-CONNECTOR>\n      <SHORT-NAME>{short}Connector</SHORT-NAME>\n      <COMM-CONTROLLER-REF DEST=\"CAN-COMMUNICATION-CONTROLLER\">/ECU/{short}/{short}Controller</COMM-CONTROLLER-REF>\n"
                );
                self.write_ports(&mut xml, &can_ports, &ecu, false);
                xml.push_str("    </CAN-COMMUNICATION-CONNECTOR>\n");
            }
            if has_ethernet {
                let _ = write!(
                    xml,
                    "    <ETHERNET-COMMUNICATION-CONNECTOR>\n      <SHORT-NAME>{short}EthernetConnector</SHORT-NAME>\n      <COMM-CONTROLLER-REF DEST=\"ETHERNET-COMMUNICATION-CONTROLLER\">/ECU/{short}/{short}EthernetController</COMM-CONTROLLER-REF>\n"
                );
                self.write_ports(&mut xml, &ethernet_ports, &ecu, true);
                xml.push_str("    </ETHERNET-COMMUNICATION-CONNECTOR>\n");
            }
            if has_flexray {
                if self.project.schema == crate::model::SchemaVersion::R4_3_1 {
                    if let Some(network) = ecu_networks.iter().find_map(|id| {
                        self.comm
                            .network(*id)
                            .filter(|network| network.medium.eq_ignore_ascii_case("FlexRay"))
                    }) {
                        self.write_flexray_431_connectors(&mut xml, &ecu, network);
                    }
                } else {
                    let _ = write!(
                        xml,
                        "    <FLEXRAY-COMMUNICATION-CONNECTOR>\n      <SHORT-NAME>{short}FlexRayConnector</SHORT-NAME>\n      <COMM-CONTROLLER-REF DEST=\"FLEXRAY-COMMUNICATION-CONTROLLER\">/ECU/{short}/{short}FlexRayController</COMM-CONTROLLER-REF>\n"
                    );
                    self.write_frame_ports(&mut xml, &flexray_ports, &ecu);
                    xml.push_str("    </FLEXRAY-COMMUNICATION-CONNECTOR>\n");
                }
            }
            xml.push_str("  </CONNECTORS>\n</ECU-INSTANCE>");
            self.tree.push(&["ECU"], xml);
        }
    }

    fn write_flexray_431_connectors(
        &self,
        xml: &mut String,
        ecu: &crate::model::Ecu,
        network: &Network,
    ) {
        let short = &self.ecu_short[&ecu.id];
        let Some(cluster) = &network.flexray else {
            return;
        };
        let channels = match cluster.channels {
            crate::model::FlexRayChannels::Ab => vec!["A", "B"],
            crate::model::FlexRayChannels::A => vec!["A"],
            crate::model::FlexRayChannels::B => vec!["B"],
        };
        for channel in channels {
            let connector = format!("{short}FlexRayConnector{channel}");
            let _ = write!(
                xml,
                "    <FLEXRAY-COMMUNICATION-CONNECTOR>\n      <SHORT-NAME>{connector}</SHORT-NAME>\n      <COMM-CONTROLLER-REF DEST=\"FLEXRAY-COMMUNICATION-CONTROLLER\">/ECU/{short}/{short}FlexRayController</COMM-CONTROLLER-REF>\n      <ECU-COMM-PORT-INSTANCES>\n"
            );
            let mut written = BTreeSet::new();
            for frame in self
                .comm
                .frames
                .iter()
                .filter(|frame| frame.network == network.id)
            {
                let on_channel =
                    frame
                        .flexray
                        .as_ref()
                        .is_some_and(|schedule| match schedule.channel {
                            crate::model::FlexRayChannels::Ab => true,
                            crate::model::FlexRayChannels::A => channel == "A",
                            crate::model::FlexRayChannels::B => channel == "B",
                        });
                if !on_channel {
                    continue;
                }
                let sender = self.comm.frame_senders(frame.id).contains(&ecu.id);
                let receiver = self.comm.frame_receivers(frame.id).contains(&ecu.id);
                if !sender && !receiver {
                    continue;
                }
                if let Some((_, port)) = self
                    .ecu_ports
                    .get(&ecu.id)
                    .and_then(|list| list.iter().find(|(id, _)| *id == frame.id))
                    && written.insert(port.clone())
                {
                    let _ = write!(
                        xml,
                        "        <FRAME-PORT>\n          <SHORT-NAME>{port}</SHORT-NAME>\n          <COMMUNICATION-DIRECTION>{}</COMMUNICATION-DIRECTION>\n        </FRAME-PORT>\n",
                        if sender { "OUT" } else { "IN" }
                    );
                }
                for mapping in self
                    .comm
                    .frame_pdu_mappings
                    .iter()
                    .filter(|mapping| mapping.frame == frame.id)
                {
                    if let Some((_, port, pdu_sender, _)) = self
                        .pdu_ports
                        .get(&ecu.id)
                        .and_then(|list| list.iter().find(|(id, _, _, _)| *id == mapping.pdu))
                        && written.insert(port.clone())
                    {
                        let _ = write!(
                            xml,
                            "        <I-PDU-PORT>\n          <SHORT-NAME>{port}</SHORT-NAME>\n          <COMMUNICATION-DIRECTION>{}</COMMUNICATION-DIRECTION>\n        </I-PDU-PORT>\n",
                            if *pdu_sender { "OUT" } else { "IN" }
                        );
                    }
                    for signal in self.comm.pdu_direct_signal_ids(mapping.pdu) {
                        if let Some((_, port, signal_sender, _)) = self
                            .signal_ports
                            .get(&ecu.id)
                            .and_then(|list| list.iter().find(|(id, _, _, _)| *id == signal))
                            && written.insert(port.clone())
                        {
                            let _ = write!(
                                xml,
                                "        <I-SIGNAL-PORT>\n          <SHORT-NAME>{port}</SHORT-NAME>\n          <COMMUNICATION-DIRECTION>{}</COMMUNICATION-DIRECTION>\n        </I-SIGNAL-PORT>\n",
                                if *signal_sender { "OUT" } else { "IN" }
                            );
                        }
                    }
                }
            }
            xml.push_str(
                "      </ECU-COMM-PORT-INSTANCES>\n    </FLEXRAY-COMMUNICATION-CONNECTOR>\n",
            );
        }
    }

    fn write_frame_ports(
        &self,
        xml: &mut String,
        ports: &[(FrameId, String)],
        ecu: &crate::model::Ecu,
    ) {
        if ports.is_empty() {
            return;
        }
        xml.push_str("      <ECU-COMM-PORT-INSTANCES>\n");
        for (frame_id, port) in ports {
            let direction = self.comm.frame_senders(*frame_id).contains(&ecu.id);
            let _ = write!(
                xml,
                "        <FRAME-PORT>\n          <SHORT-NAME>{port}</SHORT-NAME>\n          <COMMUNICATION-DIRECTION>{}</COMMUNICATION-DIRECTION>\n        </FRAME-PORT>\n",
                if direction { "OUT" } else { "IN" }
            );
        }
        xml.push_str("      </ECU-COMM-PORT-INSTANCES>\n");
    }

    fn write_ports(
        &self,
        xml: &mut String,
        ports: &[(FrameId, String)],
        ecu: &crate::model::Ecu,
        ethernet: bool,
    ) {
        let pdu_ports: Vec<&(PduId, String, bool, bool)> = self
            .pdu_ports
            .get(&ecu.id)
            .map(|ports| {
                ports
                    .iter()
                    .filter(|(_, _, _, on_ethernet)| *on_ethernet == ethernet)
                    .collect()
            })
            .unwrap_or_default();
        let signal_ports: Vec<&(IsignalId, String, bool, bool)> = self
            .signal_ports
            .get(&ecu.id)
            .map(|ports| {
                ports
                    .iter()
                    .filter(|(_, _, _, on_ethernet)| *on_ethernet == ethernet)
                    .collect()
            })
            .unwrap_or_default();
        if ports.is_empty() && pdu_ports.is_empty() && signal_ports.is_empty() {
            return;
        }
        xml.push_str("      <ECU-COMM-PORT-INSTANCES>\n");
        for (frame_id, port) in ports {
            let direction = self
                .frame_pdu
                .get(frame_id)
                .is_some_and(|pdu| self.comm.pdu_senders(*pdu).contains(&ecu.id));
            let _ = write!(
                xml,
                "        <FRAME-PORT>\n          <SHORT-NAME>{port}</SHORT-NAME>\n          <COMMUNICATION-DIRECTION>{}</COMMUNICATION-DIRECTION>\n        </FRAME-PORT>\n",
                if direction { "OUT" } else { "IN" }
            );
        }
        for (_, port, sender, _) in pdu_ports {
            let _ = write!(
                xml,
                "        <I-PDU-PORT>\n          <SHORT-NAME>{port}</SHORT-NAME>\n          <COMMUNICATION-DIRECTION>{}</COMMUNICATION-DIRECTION>\n        </I-PDU-PORT>\n",
                if *sender { "OUT" } else { "IN" }
            );
        }
        for (_, port, sender, _) in signal_ports {
            let _ = write!(
                xml,
                "        <I-SIGNAL-PORT>\n          <SHORT-NAME>{port}</SHORT-NAME>\n          <COMMUNICATION-DIRECTION>{}</COMMUNICATION-DIRECTION>\n        </I-SIGNAL-PORT>\n",
                if *sender { "OUT" } else { "IN" }
            );
        }
        xml.push_str("      </ECU-COMM-PORT-INSTANCES>\n");
    }

    /// One ECU's direction of one PDU group. AUTOSAR only accepts ISignalIPdus
    /// in I-SIGNAL-I-PDU-GROUP, so roots of another kind stay out.
    fn pdu_group_members(&self, ecu: crate::model::EcuId, direction: &str) -> Vec<PduId> {
        let mut pdus: Vec<PduId> = self
            .comm
            .pdus
            .iter()
            .filter(|pdu| {
                pdu.kind == PduKind::Signal
                    && self.comm.multiplexed_parent(pdu.id).is_none()
                    && match direction {
                        "OUT" => routed_senders(self.comm, pdu).contains(&ecu),
                        _ => routed_receivers(self.comm, pdu).contains(&ecu),
                    }
            })
            .map(|pdu| pdu.id)
            .collect();
        pdus.sort();
        pdus
    }

    fn write_pdu_groups(&mut self) {
        if self.comm.pdus.iter().any(|pdu| pdu.kind != PduKind::Signal) {
            self.lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-3322",
                None,
                "PDU groups",
                "Only ISignalIPdus are listed in I-SIGNAL-I-PDU-GROUP; container, multiplexed and secured PDUs are carried by their frames and connectors.".to_string(),
            ));
        }
        for ecu in self.comm.ecus.clone() {
            let (tx, rx) = self.ecu_groups[&ecu.id].clone();
            for (name, direction) in [(tx, "OUT"), (rx, "IN")] {
                let Some(name) = name else {
                    continue;
                };
                let pdus = self.pdu_group_members(ecu.id, direction);
                if pdus.is_empty() {
                    continue;
                }
                let mut xml = format!(
                    "<I-SIGNAL-I-PDU-GROUP>\n  <SHORT-NAME>{name}</SHORT-NAME>\n  <COMMUNICATION-DIRECTION>{direction}</COMMUNICATION-DIRECTION>\n  <I-SIGNAL-I-PDUS>\n"
                );
                for id in pdus {
                    let Some(path) = self.pdu_paths.get(&id) else {
                        continue;
                    };
                    let _ = write!(
                        xml,
                        "    <I-SIGNAL-I-PDU-REF-CONDITIONAL>\n      <I-SIGNAL-I-PDU-REF DEST=\"I-SIGNAL-I-PDU\">{path}</I-SIGNAL-I-PDU-REF>\n    </I-SIGNAL-I-PDU-REF-CONDITIONAL>\n"
                    );
                }
                xml.push_str("  </I-SIGNAL-I-PDUS>\n</I-SIGNAL-I-PDU-GROUP>");
                self.tree.push(&["Matrix", "PduGroups"], xml);
            }
        }
    }

    fn summary_line(&self) -> ReportLine {
        ReportLine::new(
            ReportKind::Created,
            "RXA-3300",
            None,
            format!("Matrix {}", self.project.name),
            "Written as a new System Description; the imported matrix files were not modified."
                .to_string(),
        )
    }

    fn block(&mut self, key: Option<Key>, subject: &str, reason: impl Into<String>) {
        self.block_with_code("RXA-3302", key, subject, reason);
    }

    fn block_with_code(
        &mut self,
        code: &str,
        key: Option<Key>,
        subject: &str,
        reason: impl Into<String>,
    ) {
        self.blocked = true;
        self.lines.push(
            ReportLine::new(ReportKind::Blocked, code, key, subject, reason)
                .action("Fix this object in the matrix, then write the file again."),
        );
    }

    // -- text -----------------------------------------------------------------

    pub(super) fn render(&self) -> String {
        let mut out = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!--Written by Roxy ARXML from the project's in-memory matrix; a new file, not a patch of the source. -->\n\
             <AUTOSAR xmlns=\"http://autosar.org/schema/r4.0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://autosar.org/schema/r4.0 {}\">\n  <AR-PACKAGES>\n",
            self.project.schema.file()
        );
        for (name, tree) in &self.tree.children {
            render_package(name, tree, 2, &mut out);
        }
        out.push_str("  </AR-PACKAGES>\n</AUTOSAR>\n");
        out
    }
}
