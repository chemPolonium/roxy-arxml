//! The communication skeleton: ECUs, networks, frames, PDUs and directions.

use super::*;

impl<'a> Reader<'a> {
    pub(super) fn build(&mut self) -> Comm {
        let mut comm = Comm::default();
        if self.nodes("I-SIGNAL").is_empty() {
            self.report(
                Severity::Error,
                "RXA-1100",
                "The file contains no I-SIGNAL elements, so it is not a communication matrix."
                    .into(),
                "/",
            );
            return comm;
        }

        let mut seen_ecus: HashMap<String, EcuId> = HashMap::new();
        let mut merged_ecus = 0usize;
        for (path, node) in self.nodes("ECU-INSTANCE") {
            let name = short_name(node);
            let key = name.to_ascii_lowercase();
            if let Some(&id) = seen_ecus.get(&key) {
                merged_ecus += 1;
                let ethernet_mac = self.read_ecu_mac(node, &path);
                if let Some(ecu) = comm.ecu_mut(id) {
                    if ecu.ethernet_mac.is_none() {
                        ecu.ethernet_mac = ethernet_mac;
                    }
                }
                if let Some(layer) = self.read_physical_layer(node, &path) {
                    self.ecu_physical_layers.entry(id).or_insert(layer);
                }
                if comm.description(Key::new(Kind::Ecu, id)).is_none()
                    && let Some(text) = desc(node)
                {
                    comm.set_description(Key::new(Kind::Ecu, id), Some(&text));
                }
                self.report(
                    Severity::Warning,
                    "RXA-1156",
                    format!(
                        "ECU {name} is defined more than once (the same short name appears in another package); the instances are read as one ECU."
                    ),
                    &path,
                );
                continue;
            }
            let id = EcuId(comm.ecus.len() as u32);
            let ethernet_mac = self.read_ecu_mac(node, &path);
            if let Some(layer) = self.read_physical_layer(node, &path) {
                self.ecu_physical_layers.insert(id, layer);
            }
            comm.ecus.push(Ecu {
                id,
                name: name.clone(),
                ethernet_mac,
            });
            comm.set_description(Key::new(Kind::Ecu, id), desc(node).as_deref());
            seen_ecus.insert(key, id);
        }
        let vector_saved = self
            .objects
            .keys()
            .any(|path| path.contains("VectorAutosarExplorerGeneratedObjects"));
        if vector_saved || merged_ecus > 0 {
            self.report(
                Severity::Info,
                "RXA-1158",
                format!(
                    "Vector AUTOSAR Explorer saved objects detected{}. Same-name ECUs are merged into the canonical /ECU model and physical-channel COMM-CONNECTORS decide network membership.",
                    if merged_ecus > 0 {
                        format!(" ({merged_ecus} duplicate ECU instance(s) merged)")
                    } else {
                        String::new()
                    }
                ),
                "/",
            );
        }
        for (_, node) in self.nodes("CAN-CLUSTER") {
            // Vector writes the bit rate as SPEED, some tools as BAUDRATE.
            let baud = number(node, "BAUDRATE").or_else(|| number(node, "SPEED"));
            let data_rate = number(node, "CAN-FD-BAUDRATE")
                .map(|rate| rate as u64)
                .filter(|rate| *rate > 0);
            comm.networks.push(Network {
                id: NetworkId(comm.networks.len() as u32),
                name: short_name(node),
                cluster: match baud {
                    Some(baud) => format!("CAN, {} bit/s", baud as u32),
                    None => "CAN".into(),
                },
                medium: "CAN".into(),
                can_fd: data_rate.is_some(),
                data_rate,
                vlans: vec![],
                physical_layer: None,
                flexray: None,
            });
            let id = NetworkId(comm.networks.len() as u32 - 1);
            comm.set_description(Key::new(Kind::Network, id), desc(node).as_deref());
        }
        for (path, node) in self.nodes("ETHERNET-CLUSTER") {
            let physical_layer = self.read_physical_layer(node, &path);
            // SPEED can also appear deep inside a physical channel (often in
            // Mbit/s). Only the cluster's own conditional child defines the
            // cluster rate; BAUDRATE is the bit/s spelling Vector writes.
            let speed = direct_cluster_number(node, "BAUDRATE")
                .or_else(|| direct_cluster_number(node, "SPEED"))
                .or_else(|| {
                    physical_layer
                        .and_then(|layer| layer.speed_bps())
                        .map(|speed| speed as f64)
                });
            let vlans = self.read_ethernet_vlans(node, &path);
            comm.networks.push(Network {
                id: NetworkId(comm.networks.len() as u32),
                name: short_name(node),
                cluster: match speed {
                    Some(speed) => format!("Ethernet, {} bit/s", speed as u64),
                    None => "Ethernet".into(),
                },
                medium: "Ethernet".into(),
                can_fd: false,
                data_rate: None,
                vlans,
                physical_layer,
                flexray: None,
            });
            let id = NetworkId(comm.networks.len() as u32 - 1);
            comm.set_description(Key::new(Kind::Network, id), desc(node).as_deref());
        }
        for (path, node) in self.nodes("FLEXRAY-CLUSTER") {
            let flexray = self.read_flexray_cluster(node, &path);
            comm.networks.push(Network {
                id: NetworkId(comm.networks.len() as u32),
                name: short_name(node),
                cluster: format!("FlexRay, {} bit/s", flexray.bit_rate),
                medium: "FlexRay".into(),
                can_fd: false,
                data_rate: None,
                vlans: vec![],
                physical_layer: None,
                flexray: Some(flexray),
            });
            let id = NetworkId(comm.networks.len() as u32 - 1);
            comm.set_description(Key::new(Kind::Network, id), desc(node).as_deref());
        }
        let mut frame_nodes = self.nodes("CAN-FRAME");
        frame_nodes.extend(self.nodes("ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("GENERIC-ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("USER-DEFINED-ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("IEEE-1722-TP-ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("IEEE1722-TP-ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("FLEXRAY-FRAME"));
        for (_, node) in &frame_nodes {
            let is_ethernet = Self::is_ethernet_frame(*node);
            comm.frames.push(Frame {
                id: FrameId(comm.frames.len() as u32),
                name: short_name(*node),
                can_id: 0,
                network: NetworkId::NONE,
                length: number(*node, "FRAME-LENGTH").unwrap_or_default() as u32,
                cycle_ms: None,
                extended: false,
                can_fd: false,
                ethernet: is_ethernet.then(|| Self::read_ethernet_frame(*node)),
                flexray: None,
                vlan_id: None,
            });
            let id = FrameId(comm.frames.len() as u32 - 1);
            comm.set_description(Key::new(Kind::Frame, id), desc(*node).as_deref());
        }
        self.read_secure_props(&mut comm);
        for (_, node) in self.nodes("I-SIGNAL-I-PDU") {
            comm.pdus.push(Pdu {
                id: PduId(comm.pdus.len() as u32),
                name: short_name(node),
                length: number(node, "LENGTH").unwrap_or_default() as u32,
                kind: PduKind::Signal,
                header_type: ContainerHeaderType::Short,
                selector: None,
                secured: None,
            });
            let id = PduId(comm.pdus.len() as u32 - 1);
            comm.set_description(Key::new(Kind::Pdu, id), desc(node).as_deref());
        }
        // The system description separates the logical signal from the network
        // signal. Several I-SIGNALs may name one SYSTEM-SIGNAL, which is fan-out;
        // they still belong to exactly one PDU each.
        for (path, node) in self.nodes("SYSTEM-SIGNAL") {
            let id = SystemSignalId(comm.system_signals.len() as u32);
            comm.system_signals.push(SystemSignal {
                id,
                name: short_name(node),
            });
            if desc(node)
                .is_some_and(|text| text.contains(crate::model::SYNTHETIC_SYSTEM_SIGNAL_MARKER))
            {
                self.synthetic_systems.insert(path.clone());
            }
            self.system_signal_ids.insert(path, id);
        }
        let containers = self.nodes("CONTAINER-I-PDU");
        for (_, node) in &containers {
            let header_type = match child_text(*node, "HEADER-TYPE").as_deref() {
                Some("LONG-HEADER") => ContainerHeaderType::Long,
                Some("NO-HEADER") => ContainerHeaderType::None,
                _ => ContainerHeaderType::Short,
            };
            comm.pdus.push(Pdu {
                id: PduId(comm.pdus.len() as u32),
                name: short_name(*node),
                length: number(*node, "LENGTH").unwrap_or_default() as u32,
                kind: PduKind::Container,
                header_type,
                selector: None,
                secured: None,
            });
            let id = PduId(comm.pdus.len() as u32 - 1);
            comm.set_description(Key::new(Kind::Pdu, id), desc(*node).as_deref());
        }
        let multiplexed = self.nodes("MULTIPLEXED-I-PDU");
        for (_, node) in &multiplexed {
            let byte_order = match child_text(*node, "SELECTOR-FIELD-BYTE-ORDER").as_deref() {
                Some("MOST-SIGNIFICANT-BYTE-FIRST") => ByteOrder::MostSignificantFirst,
                _ => ByteOrder::LeastSignificantFirst,
            };
            comm.pdus.push(Pdu {
                id: PduId(comm.pdus.len() as u32),
                name: short_name(*node),
                length: number(*node, "LENGTH").unwrap_or_default() as u32,
                kind: PduKind::Multiplexed,
                header_type: ContainerHeaderType::Short,
                selector: Some(SelectorField {
                    start_bit: number(*node, "SELECTOR-FIELD-START-POSITION").unwrap_or_default()
                        as u32,
                    length: number(*node, "SELECTOR-FIELD-LENGTH").unwrap_or_default() as u32,
                    byte_order,
                    signal: None,
                }),
                secured: None,
            });
            let id = PduId(comm.pdus.len() as u32 - 1);
            comm.set_description(Key::new(Kind::Pdu, id), desc(*node).as_deref());
        }

        let secured = self.nodes("SECURED-I-PDU");
        for (_, node) in &secured {
            let props = below(*node, "SECURE-COMMUNICATION-PROPS");
            let number_at = |tag: &str| {
                props
                    .and_then(|props| number(props, tag))
                    .map(|value| value as u64)
            };
            let number32 = |tag: &str| {
                props
                    .and_then(|props| number(props, tag))
                    .map(|value| value as u32)
            };
            let header = match child_text(*node, "USE-SECURED-PDU-HEADER").as_deref() {
                Some("SECURED-PDU-HEADER-08-BIT") => SecuredPduHeader::Header08,
                Some("SECURED-PDU-HEADER-16-BIT") => SecuredPduHeader::Header16,
                Some("SECURED-PDU-HEADER-32-BIT") => SecuredPduHeader::Header32,
                _ => SecuredPduHeader::NoHeader,
            };
            let authentication_props = reference(*node, "AUTHENTICATION-PROPS-REF")
                .and_then(|path| self.secure_authentication_ids.get(&path).copied());
            let freshness_props = reference(*node, "FRESHNESS-PROPS-REF")
                .and_then(|path| self.secure_freshness_ids.get(&path).copied());
            comm.pdus.push(Pdu {
                id: PduId(comm.pdus.len() as u32),
                name: short_name(*node),
                length: number(*node, "LENGTH").unwrap_or_default() as u32,
                kind: PduKind::Secured,
                header_type: ContainerHeaderType::Short,
                selector: None,
                secured: Some(SecuredPdu {
                    use_as_cryptographic_ipdu: child_text(*node, "USE-AS-CRYPTOGRAPHIC-I-PDU")
                        .is_some_and(|value| value.trim().eq_ignore_ascii_case("true")),
                    use_secured_pdu_header: header,
                    dynamic_runtime_length_handling: child_text(
                        *node,
                        "DYNAMIC-RUNTIME-LENGTH-HANDLING",
                    )
                    .is_some_and(|value| value.trim().eq_ignore_ascii_case("true")),
                    data_id: number_at("DATA-ID"),
                    freshness_value_id: number_at("FRESHNESS-VALUE-ID"),
                    secondary_freshness_value_id: number_at("SECONDARY-FRESHNESS-VALUE-ID"),
                    secured_area_offset: number32("SECURED-AREA-OFFSET"),
                    secured_area_length: number32("SECURED-AREA-LENGTH"),
                    auth_data_freshness_start_position: number32(
                        "AUTH-DATA-FRESHNESS-START-POSITION",
                    ),
                    auth_data_freshness_length: number32("AUTH-DATA-FRESHNESS-LENGTH"),
                    message_link_position: number32("MESSAGE-LINK-POSITION"),
                    message_link_length: number32("MESSAGE-LINK-LENGTH"),
                    authentication_build_attempts: number32("AUTHENTICATION-BUILD-ATTEMPTS"),
                    authentication_retries: number32("AUTHENTICATION-RETRIES"),
                    authentication_props,
                    freshness_props,
                }),
            });
            let id = PduId(comm.pdus.len() as u32 - 1);
            comm.set_description(Key::new(Kind::Pdu, id), desc(*node).as_deref());
        }

        let ecu_ids: HashMap<String, u32> = ids(&comm.ecus);
        let network_ids: HashMap<String, u32> = ids(&comm.networks);
        let frame_ids: HashMap<String, u32> = frame_nodes
            .iter()
            .enumerate()
            .map(|(index, (path, _))| (path.clone(), index as u32))
            .collect();
        let signal_pdus = self.nodes("I-SIGNAL-I-PDU");
        let mut pdu_ids: HashMap<String, u32> = signal_pdus
            .iter()
            .enumerate()
            .map(|(index, (path, _))| (path.clone(), index as u32))
            .collect();
        for (index, (path, _)) in containers.iter().enumerate() {
            pdu_ids.insert(path.clone(), (signal_pdus.len() + index) as u32);
        }
        for (index, (path, _)) in multiplexed.iter().enumerate() {
            pdu_ids.insert(
                path.clone(),
                (signal_pdus.len() + containers.len() + index) as u32,
            );
        }
        for (index, (path, _)) in secured.iter().enumerate() {
            pdu_ids.insert(
                path.clone(),
                (signal_pdus.len() + containers.len() + multiplexed.len() + index) as u32,
            );
        }

        self.read_containers(&mut comm, &pdu_ids);
        self.read_multiplexed(&mut comm, &pdu_ids);
        self.read_secured(&mut comm, &pdu_ids);
        self.read_triggerings(&mut comm, &frame_ids, &network_ids, &ecu_ids);
        // The frame→PDU link has to exist before a PDU cycle is copied onto its frame.
        self.read_frame_pdus(&mut comm, &frame_ids, &pdu_ids);
        self.validate_secured(&mut comm);
        self.read_pdu_mappings(&mut comm, &pdu_ids);
        self.read_pdu_port_directions(&mut comm, &pdu_ids);
        // PDU groups are read before SoAd so its server→client fallback only
        // fills sides the file did not already state.
        self.wire_directions(&mut comm, &pdu_ids, &ecu_ids);
        self.read_soad(&mut comm, &pdu_ids);
        self.read_base_types(&mut comm);
        self.read_compu_methods(&mut comm);
        self.read_signals(&mut comm, &pdu_ids);
        self.resolve_multiplexed_selectors(&mut comm);
        self.read_signal_ports(&mut comm);
        self.read_signal_groups(&mut comm);
        self.read_someip(&mut comm);

        let channel_members = self.read_channel_members(&network_ids, &ecu_ids);
        self.apply_channel_members(&mut comm, &channel_members);

        let ecu_networks: Vec<(EcuId, Vec<NetworkId>)> = comm
            .ecus
            .iter()
            .map(|ecu| {
                let mut networks: Vec<NetworkId> = self
                    .ecu_networks
                    .get(&ecu.id)
                    .map(|set| set.iter().copied().collect())
                    .unwrap_or_default();
                networks.sort();
                (ecu.id, networks)
            })
            .collect();
        for (ecu, networks) in ecu_networks {
            comm.replace_ecu_networks(ecu, &networks);
        }
        self.read_ecu_vlans(&mut comm, &ecu_ids, &network_ids);
        let inferred_phys: HashMap<NetworkId, crate::model::EthernetPhysicalLayer> = comm
            .networks
            .iter()
            .filter(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
            .filter_map(|network| {
                comm.ecus_of_network(network.id)
                    .iter()
                    .find_map(|ecu| self.ecu_physical_layers.get(ecu).copied())
                    .map(|layer| (network.id, layer))
            })
            .collect();
        for network in comm.networks.iter_mut() {
            if network.medium.eq_ignore_ascii_case("Ethernet") && network.physical_layer.is_none() {
                network.physical_layer = inferred_phys.get(&network.id).copied();
                if network.cluster == "Ethernet"
                    && let Some(speed) = network.physical_layer.and_then(|layer| layer.speed_bps())
                {
                    network.cluster = format!("Ethernet, {speed} bit/s");
                }
            }
        }
        let pdu_of_signal: HashMap<IsignalId, PduId> = comm
            .isignal_pdu_mappings
            .iter()
            .map(|mapping| (mapping.isignal, mapping.pdu))
            .collect();
        for group in comm.groups.clone() {
            if comm.group_relation_senders(group.id).is_empty() {
                let mut senders = vec![];
                for signal_id in comm.group_members(group.id) {
                    let Some(pdu_id) = pdu_of_signal.get(&signal_id) else {
                        continue;
                    };
                    for sender in comm.pdu_senders(*pdu_id) {
                        if !senders.contains(&sender) {
                            senders.push(sender);
                        }
                    }
                }
                comm.replace_group_senders(group.id, &senders);
            }
        }
        let pdus_by_frame: HashMap<FrameId, Vec<PduId>> =
            comm.frame_pdu_mappings
                .iter()
                .fold(HashMap::new(), |mut map, mapping| {
                    map.entry(mapping.frame)
                        .or_insert_with(Vec::new)
                        .push(mapping.pdu);
                    map
                });
        for frame in &comm.frames {
            if !comm.frame_relation_senders(frame.id).is_empty() {
                continue;
            }
            let mut senders = vec![];
            for pdu_id in pdus_by_frame.get(&frame.id).into_iter().flatten() {
                for sender in comm.pdu_senders(*pdu_id) {
                    if !senders.contains(&sender) {
                        senders.push(sender);
                    }
                }
            }
            for ecu in senders {
                let id = FrameEcuRelationId(comm.frame_ecu_relations.len() as u32);
                comm.frame_ecu_relations.push(FrameEcuRelation {
                    id,
                    frame: frame.id,
                    ecu,
                    role: RelationRole::Sender,
                });
            }
        }
        self.record_provenance(&comm);
        comm
    }

    /// AUTOSAR's `EthernetFrame` has no frame-type attribute. Keep the label
    /// for display only; a legacy tool-written `FRAME-TYPE` is still accepted.
    /// Destination MAC/VLAN belong to the connector/physical channel.
    fn is_ethernet_frame(node: Node) -> bool {
        [
            "ETHERNET-FRAME",
            "GENERIC-ETHERNET-FRAME",
            "USER-DEFINED-ETHERNET-FRAME",
            "IEEE-1722-TP-ETHERNET-FRAME",
            "IEEE1722-TP-ETHERNET-FRAME",
        ]
        .iter()
        .any(|tag| node.has_tag_name(*tag))
    }

    fn read_ethernet_frame(node: Node) -> EthernetFrame {
        let kind = if node.has_tag_name("GENERIC-ETHERNET-FRAME") {
            Some("Generic")
        } else if node.has_tag_name("USER-DEFINED-ETHERNET-FRAME") {
            Some("User defined")
        } else if node.has_tag_name("IEEE-1722-TP-ETHERNET-FRAME")
            || node.has_tag_name("IEEE1722-TP-ETHERNET-FRAME")
        {
            Some("IEEE1722")
        } else {
            None
        };
        EthernetFrame {
            frame_type: child_text(node, "FRAME-TYPE")
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .or_else(|| kind.map(str::to_string))
                .unwrap_or_else(|| "IEEE802.3".into()),
            relative_representation_time: number(node, "RELATIVE-REPRESENTATION-TIME"),
            stream_identifier: number(node, "STREAM-IDENTIFIER").map(|value| value as u64),
            sub_type: number(node, "SUB-TYPE").map(|value| value as u64),
            version: number(node, "VERSION").map(|value| value as u64),
        }
    }

    fn read_physical_layer(
        &mut self,
        node: Node,
        path: &str,
    ) -> Option<crate::model::EthernetPhysicalLayer> {
        let raw = node
            .descendants()
            .find(|child| child.has_tag_name("PHYSICAL-LAYER-TYPE"))
            .and_then(|layer| layer.text())?
            .trim();
        match crate::model::EthernetPhysicalLayer::from_xml(raw) {
            Some(layer) => Some(layer),
            None => {
                self.report(
                    Severity::Warning,
                    "RXA-1142",
                    format!(
                        "Ethernet description {} states an unknown physical layer {raw}; it is ignored.",
                        short_name(node)
                    ),
                    path,
                );
                None
            }
        }
    }

    /// The VLAN identifier of a physical channel. R23-11 aggregates a
    /// `VLAN-CONFIG`; older schemas put the identifier on a direct `VLAN` child.
    /// `None` is the untagged channel.
    fn channel_vlan_identifier(channel: Node) -> Option<f64> {
        ["VLAN-CONFIG", "VLAN"].iter().find_map(|tag| {
            channel
                .children()
                .find(|child| child.has_tag_name(*tag))
                .and_then(|config| number(config, "VLAN-IDENTIFIER"))
        })
    }

    /// Every VLAN identifier configured on the cluster's Ethernet physical
    /// channels. A cluster may carry several VLANs; frames record which one
    /// triggered them.
    fn read_ethernet_vlans(&mut self, node: Node, path: &str) -> Vec<u16> {
        let mut ids: Vec<u16> = vec![];
        for channel in node
            .descendants()
            .filter(|child| child.has_tag_name("ETHERNET-PHYSICAL-CHANNEL"))
        {
            let Some(raw) = Self::channel_vlan_identifier(channel) else {
                continue;
            };
            if !raw.is_finite() || raw.fract() != 0.0 || !(0.0..=4095.0).contains(&raw) {
                self.report(
                    Severity::Warning,
                    "RXA-1142",
                    format!(
                        "Ethernet cluster {} states VLAN identifier {raw}, which is outside 0..4095; it is ignored.",
                        short_name(node)
                    ),
                    path,
                );
                continue;
            }
            let id = raw as u16;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids.sort_unstable();
        ids
    }

    /// The VLAN configured on the physical channel that owns this triggering.
    fn triggering_vlan(node: Node) -> Option<u16> {
        let channel = node
            .ancestors()
            .find(|ancestor| ancestor.has_tag_name("ETHERNET-PHYSICAL-CHANNEL"))?;
        Self::channel_vlan_identifier(channel)
            .filter(|raw| raw.is_finite() && raw.fract() == 0.0 && (0.0..=4095.0).contains(raw))
            .map(|raw| raw as u16)
    }

    /// The network and VLAN a physical-channel reference names. `None` means the
    /// reference is not a VLAN channel this tool can model (a missing object or
    /// an untagged channel); the caller reports which case it hit.
    fn channel_vlan(&self, path: &str) -> Result<(String, u16), &'static str> {
        let channel = self
            .objects
            .get(path)
            .copied()
            .filter(|node| node.has_tag_name("ETHERNET-PHYSICAL-CHANNEL"))
            .or_else(|| {
                // Physical channels are nested inside the cluster and therefore
                // have no addressable package path in the object index. Resolve
                // the reference by its short name, preferring the cluster named
                // in the reference path.
                let wanted = path.rsplit('/').next()?;
                let mut fallback = None;
                for (_, cluster) in self.nodes("ETHERNET-CLUSTER") {
                    let cluster_named = path.split('/').any(|part| part == short_name(cluster));
                    for candidate in cluster
                        .descendants()
                        .filter(|node| node.has_tag_name("ETHERNET-PHYSICAL-CHANNEL"))
                        .filter(|node| short_name(*node) == wanted)
                    {
                        if cluster_named {
                            return Some(candidate);
                        }
                        fallback.get_or_insert(candidate);
                    }
                }
                fallback
            })
            .ok_or("the reference is not an EthernetPhysicalChannel in the files read")?;
        let cluster = channel
            .ancestors()
            .find(|ancestor| ancestor.has_tag_name("ETHERNET-CLUSTER"))
            .ok_or("the channel is not inside an Ethernet cluster")?;
        let raw = Self::channel_vlan_identifier(channel).ok_or(
            "the referenced channel is untagged, and untagged memberships are not modeled",
        )?;
        if !raw.is_finite() || raw.fract() != 0.0 || !(0.0..=4095.0).contains(&raw) {
            return Err("the referenced channel has no valid VLAN identifier");
        }
        Ok((short_name(cluster), raw as u16))
    }

    /// Read CouplingPort VLAN memberships and default VLANs. Matrices written
    /// before this tool modelled memberships have none; those keep the previous
    /// behaviour by starting with every network VLAN.
    fn read_ecu_vlans(
        &mut self,
        comm: &mut Comm,
        ecu_ids: &HashMap<String, u32>,
        network_ids: &HashMap<String, u32>,
    ) {
        let mut memberships: HashMap<(EcuId, NetworkId), Vec<u16>> = HashMap::new();
        let mut defaults: HashMap<(EcuId, NetworkId), u16> = HashMap::new();
        let mut configured_networks: HashSet<NetworkId> = HashSet::new();

        // `replace_ecu_networks` gives a fresh matrix useful defaults. An
        // explicitly written coupling port with no defaultVlan means "none", so
        // clear those defaults before applying what the file actually states.
        for relation in comm.ecu_network_relations.clone() {
            if comm
                .network(relation.network)
                .is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
            {
                comm.set_ecu_vlans(relation.ecu, relation.network, &[]);
                comm.set_default_vlan(relation.ecu, relation.network, None);
            }
        }

        for (_, ecu_node) in self.nodes("ECU-INSTANCE") {
            let Some(ecu_id) = ecu_ids.get(&short_name(ecu_node)).copied() else {
                continue;
            };
            let ecu = EcuId(ecu_id);
            for controller in ecu_node
                .descendants()
                .filter(|node| node.has_tag_name("ETHERNET-COMMUNICATION-CONTROLLER"))
            {
                for port in controller
                    .descendants()
                    .filter(|node| node.has_tag_name("COUPLING-PORT"))
                {
                    for membership in port
                        .descendants()
                        .filter(|node| node.has_tag_name("VLAN-MEMBERSHIP"))
                    {
                        for path in references(membership, "VLAN-REF") {
                            let (network_name, vlan) = match self.channel_vlan(&path) {
                                Ok(value) => value,
                                Err(reason) => {
                                    self.report(
                                        Severity::Warning,
                                        "RXA-1147",
                                        format!(
                                            "ECU {} has a VLAN membership for {path}, but {reason}; it is ignored.",
                                            short_name(ecu_node)
                                        ),
                                        &path,
                                    );
                                    continue;
                                }
                            };
                            let Some(network_id) = network_ids.get(&network_name).copied() else {
                                self.report(
                                    Severity::Warning,
                                    "RXA-1147",
                                    format!(
                                        "ECU {} is a member of VLAN {vlan} in Ethernet cluster {network_name}, which is not in the files read; the membership is ignored.",
                                        short_name(ecu_node)
                                    ),
                                    &path,
                                );
                                continue;
                            };
                            let network = NetworkId(network_id);
                            configured_networks.insert(network);
                            let vlans = memberships.entry((ecu, network)).or_default();
                            if !vlans.contains(&vlan) {
                                vlans.push(vlan);
                            }
                        }
                    }
                    if let Some(path) = reference(port, "DEFAULT-VLAN-REF") {
                        match self.channel_vlan(&path) {
                            Ok((network_name, vlan)) => {
                                if let Some(network_id) = network_ids.get(&network_name).copied() {
                                    let network = NetworkId(network_id);
                                    configured_networks.insert(network);
                                    defaults.insert((ecu, network), vlan);
                                } else {
                                    self.report(
                                        Severity::Warning,
                                        "RXA-1147",
                                        format!(
                                            "ECU {} has a default VLAN in Ethernet cluster {network_name}, which is not in the files read; it is ignored.",
                                            short_name(ecu_node)
                                        ),
                                        &path,
                                    );
                                }
                            }
                            Err(reason) => self.report(
                                Severity::Warning,
                                "RXA-1147",
                                format!(
                                    "ECU {} has a default VLAN reference {path}, but {reason}; it is ignored.",
                                    short_name(ecu_node)
                                ),
                                &path,
                            ),
                        }
                    }
                }
            }
        }

        for (ecu, network) in memberships
            .keys()
            .chain(defaults.keys())
            .copied()
            .collect::<Vec<_>>()
        {
            comm.ensure_ecu_network(ecu, network);
        }
        for ((ecu, network), vlans) in &memberships {
            comm.set_ecu_vlans(*ecu, *network, vlans);
        }
        for ((ecu, network), default) in &defaults {
            let mut vlans = comm.ecu_vlans(*ecu, *network);
            if !vlans.contains(default) {
                vlans.push(*default);
                vlans.sort_unstable();
                comm.set_ecu_vlans(*ecu, *network, &vlans);
                let network_name = comm
                    .network(*network)
                    .map(|network| network.name.as_str())
                    .unwrap_or("the network");
                let ecu_name = comm
                    .ecu(*ecu)
                    .map(|ecu| ecu.name.as_str())
                    .unwrap_or("the ECU");
                self.report(
                    Severity::Warning,
                    "RXA-1147",
                    format!(
                        "ECU {ecu_name} has default VLAN {default} on {network_name} without a matching membership; the membership was added."
                    ),
                    "/",
                );
            }
            comm.set_default_vlan(*ecu, *network, Some(*default));
        }
        for relation in comm.ecu_network_relations.clone() {
            let Some(network) = comm.network(relation.network) else {
                continue;
            };
            if !network.medium.eq_ignore_ascii_case("Ethernet")
                || configured_networks.contains(&relation.network)
                || memberships.contains_key(&(relation.ecu, relation.network))
                || defaults.contains_key(&(relation.ecu, relation.network))
            {
                continue;
            }
            let vlans = network.vlans.clone();
            comm.set_ecu_vlans(relation.ecu, relation.network, &vlans);
            comm.set_default_vlan(relation.ecu, relation.network, vlans.first().copied());
        }
    }

    fn read_ecu_mac(&mut self, node: Node, path: &str) -> Option<String> {
        let raw = node
            .descendants()
            .find(|child| child.has_tag_name("ETHERNET-COMMUNICATION-CONTROLLER"))
            .and_then(|controller| {
                controller
                    .descendants()
                    .find(|child| {
                        child.has_tag_name("MAC-UNICAST-ADDRESS")
                            || child.has_tag_name("MAC-ADDRESS")
                    })
                    .and_then(|address| address.text())
                    .map(str::trim)
                    .filter(|address| !address.is_empty())
                    .map(str::to_string)
            })?;
        match crate::model::normalize_mac(&raw) {
            Ok(mac) => Some(mac),
            Err(reason) => {
                self.report(
                    Severity::Warning,
                    "RXA-1142",
                    format!(
                        "ECU {} carries an invalid MAC address {raw}: {reason} It is ignored.",
                        short_name(node)
                    ),
                    path,
                );
                None
            }
        }
    }

    /// Build the `SW-BASE-TYPE` catalog before signals reference it. Only numeric
    /// declarations this tool can express as an interface type enter the catalog;
    /// a character array stays outside and keeps the bit-length fallback.
    fn read_base_types(&mut self, comm: &mut Comm) {
        for (path, node) in self.nodes("SW-BASE-TYPE") {
            let Some(platform) = declared_base(node) else {
                continue;
            };
            let (default_size, default_encoding) = crate::model::platform_shape(&platform);
            let size = number(node, "BASE-TYPE-SIZE")
                .map(|size| size as u32)
                .unwrap_or(default_size);
            let encoding = child_text(node, "BASE-TYPE-ENCODING")
                .unwrap_or_else(|| default_encoding.to_string());
            let id = comm.ensure_base_type(&short_name(node), size, &encoding);
            self.base_type_ids.insert(path, id);
        }
    }

    /// Reusable secure communication properties are referenced by SecuredIPdus.
    /// Keep their declared lengths and names so a matrix write can emit them again.
    fn read_secure_props(&mut self, comm: &mut Comm) {
        for (path, node) in self.nodes("SECURE-COMMUNICATION-AUTHENTICATION-PROPS") {
            let id = SecureAuthenticationPropsId(comm.secure_authentication_props.len() as u32);
            comm.secure_authentication_props
                .push(SecureAuthenticationProps {
                    id,
                    name: short_name(node),
                    auth_info_tx_length: number(node, "AUTH-INFO-TX-LENGTH")
                        .map(|value| value as u32),
                });
            self.secure_authentication_ids.insert(path, id);
        }
        for (path, node) in self.nodes("SECURE-COMMUNICATION-FRESHNESS-PROPS") {
            let id = SecureFreshnessPropsId(comm.secure_freshness_props.len() as u32);
            comm.secure_freshness_props.push(SecureFreshnessProps {
                id,
                name: short_name(node),
                freshness_value_length: number(node, "FRESHNESS-VALUE-LENGTH")
                    .map(|value| value as u32),
                freshness_value_tx_length: number(node, "FRESHNESS-VALUE-TX-LENGTH")
                    .map(|value| value as u32),
                freshness_counter_sync_attempts: number(node, "FRESHNESS-COUNTER-SYNC-ATTEMPTS")
                    .map(|value| value as u32),
                freshness_timestamp_time_period_factor: number(
                    node,
                    "FRESHNESS-TIMESTAMP-TIME-PERIOD-FACTOR",
                )
                .map(|value| value as u32),
                use_freshness_timestamp: child_text(node, "USE-FRESHNESS-TIMESTAMP")
                    .is_some_and(|value| value.trim().eq_ignore_ascii_case("true")),
            });
            self.secure_freshness_ids.insert(path, id);
        }
    }

    /// A payload reference names a PDU triggering. Some files nest that
    /// triggering without a path, so its short name is the fallback.
    fn triggering(&self, path: &str) -> Option<Node<'a, 'a>> {
        self.objects.get(path).copied().or_else(|| {
            let short = path.rsplit('/').next().unwrap_or_default();
            self.nested
                .iter()
                .copied()
                .find(|node| node.has_tag_name("PDU-TRIGGERING") && short_name(*node) == short)
        })
    }

    /// Resolve each SecuredIPdu's payload triggering to the protected PDU.
    fn read_secured(&mut self, comm: &mut Comm, pdu_ids: &HashMap<String, u32>) {
        for (path, node) in self.nodes("SECURED-I-PDU") {
            let Some(&secured_id) = pdu_ids.get(&path) else {
                continue;
            };
            if let Some(reference) = reference(node, "AUTHENTICATION-PROPS-REF")
                && !self.secure_authentication_ids.contains_key(&reference)
            {
                self.report(
                    Severity::Warning,
                    "RXA-1148",
                    format!(
                        "SecuredIPdu {} refers to authentication properties {reference}, which are not in the files read; the reference is not carried into a write.",
                        short_name(node)
                    ),
                    &path,
                );
            }
            if let Some(reference) = reference(node, "FRESHNESS-PROPS-REF")
                && !self.secure_freshness_ids.contains_key(&reference)
            {
                self.report(
                    Severity::Warning,
                    "RXA-1148",
                    format!(
                        "SecuredIPdu {} refers to freshness properties {reference}, which are not in the files read; the reference is not carried into a write.",
                        short_name(node)
                    ),
                    &path,
                );
            }
            let Some(payload_ref) = reference(node, "PAYLOAD-REF") else {
                self.report_action(
                    Severity::Error,
                    "RXA-1148",
                    format!("SecuredIPdu {} names no payload.", short_name(node)),
                    &path,
                    "Add a PAYLOAD-REF to the PDU triggering of the protected PDU.",
                );
                continue;
            };
            let payload_id = if let Some(&direct) = pdu_ids.get(&payload_ref) {
                Some(PduId(direct))
            } else if let Some(trigger) = self.triggering(&payload_ref) {
                reference(trigger, "I-PDU-REF")
                    .and_then(|target| pdu_ids.get(&target).copied())
                    .map(PduId)
            } else {
                None
            };
            let Some(payload_id) = payload_id else {
                self.report_action(
                    Severity::Error,
                    "RXA-1148",
                    format!(
                        "SecuredIPdu {} refers to payload {payload_ref}, which is not a PDU in the files read.",
                        short_name(node)
                    ),
                    &path,
                    "Add the file that defines the payload PDU and its triggering, or fix the reference.",
                );
                continue;
            };
            if payload_id == PduId(secured_id) {
                self.report(
                    Severity::Error,
                    "RXA-1148",
                    format!(
                        "SecuredIPdu {} names itself as its payload; the reference is ignored.",
                        short_name(node)
                    ),
                    &path,
                );
                continue;
            }
            let Some(payload) = comm.pdu(payload_id) else {
                continue;
            };
            if payload.kind == PduKind::Secured {
                self.report(
                    Severity::Error,
                    "RXA-1148",
                    format!(
                        "SecuredIPdu {} names another SecuredIPdu ({}) as payload; secured PDUs cannot be nested.",
                        short_name(node),
                        payload.name
                    ),
                    &path,
                );
                continue;
            }
            if let Some(other) = comm.secured_parent(payload_id).and_then(|id| comm.pdu(id)) {
                self.report(
                    Severity::Warning,
                    "RXA-1148",
                    format!(
                        "PDU {} is already the payload of {}; this second reference replaces it.",
                        payload.name, other.name
                    ),
                    &path,
                );
            }
            comm.replace_secured_payload(PduId(secured_id), Some(payload_id));
        }
    }

    /// Cross-checks that only make sense once frame mappings exist.
    fn validate_secured(&mut self, comm: &mut Comm) {
        for secured in comm
            .pdus
            .iter()
            .filter(|pdu| pdu.kind == PduKind::Secured)
            .cloned()
            .collect::<Vec<_>>()
        {
            let Some(props) = secured.secured.as_ref() else {
                continue;
            };
            let Some(payload_id) = comm.secured_payload(secured.id) else {
                continue;
            };
            let Some(payload) = comm.pdu(payload_id).cloned() else {
                continue;
            };
            if payload.length > secured.length {
                self.report(
                    Severity::Error,
                    "RXA-1148",
                    format!(
                        "SecuredIPdu {} is {} byte(s) long but its payload {} is {} byte(s) long.",
                        secured.name, secured.length, payload.name, payload.length
                    ),
                    "/",
                );
            }
            if !props.use_as_cryptographic_ipdu && comm.pdu_frame(payload_id).is_some() {
                self.report(
                    Severity::Error,
                    "RXA-1148",
                    format!(
                        "SecuredIPdu {} carries the payload {} in the same message, but that PDU is also mapped to a frame.",
                        secured.name, payload.name
                    ),
                    "/",
                );
            }
            if props.use_as_cryptographic_ipdu && comm.pdu_frame(payload_id).is_none() {
                self.report(
                    Severity::Warning,
                    "RXA-1148",
                    format!(
                        "SecuredIPdu {} uses the cryptographic form, so its payload {} is expected in a separate frame; no frame mapping was found.",
                        secured.name, payload.name
                    ),
                    "/",
                );
            }
        }
    }

    /// Resolve the signal PDUs a ContainerIPdu carries. The container references
    /// PDU triggerings; each triggering names the contained PDU, whose
    /// CONTAINED-I-PDU-PROPS carries the header ID (or offset for NO-HEADER).
    fn read_containers(&mut self, comm: &mut Comm, pdu_ids: &HashMap<String, u32>) {
        for (path, node) in self.nodes("CONTAINER-I-PDU") {
            let Some(&container_id) = pdu_ids.get(&path) else {
                continue;
            };
            let Some(container) = comm.pdu(container_id).cloned() else {
                continue;
            };
            let header_type = container.header_type;
            let header_size = u64::from(header_type.header_size());
            let mut contained: Vec<ContainedPduMapping> = vec![];
            for trigger_path in references(node, "CONTAINED-PDU-TRIGGERING-REF") {
                let Some(trigger) = self.triggering(&trigger_path) else {
                    self.report_action(
                        Severity::Error,
                        "RXA-1140",
                        format!(
                            "Container {} refers to PDU triggering {trigger_path}, which is not defined by the files read.",
                            container.name
                        ),
                        &path,
                        "Add the file that defines the triggering, or fix the reference.",
                    );
                    continue;
                };
                let Some(pdu_path) = reference(trigger, "I-PDU-REF") else {
                    self.report_action(
                        Severity::Error,
                        "RXA-1140",
                        format!(
                            "A contained PDU triggering in container {} names no I-PDU.",
                            container.name
                        ),
                        &path,
                        "Add an I-PDU-REF to the triggering.",
                    );
                    continue;
                };
                let Some(&child_id) = pdu_ids.get(&pdu_path) else {
                    self.report_action(
                        Severity::Error,
                        "RXA-1140",
                        format!(
                            "Container {} refers to {pdu_path}, which is not an I-SIGNAL-I-PDU in the files read.",
                            container.name
                        ),
                        &path,
                        "Add the file that defines the contained PDU, or fix the reference.",
                    );
                    continue;
                };
                if child_id == container_id {
                    continue;
                }
                let Some(child) = comm.pdu(child_id).cloned() else {
                    continue;
                };
                if child.kind != PduKind::Signal {
                    self.report(
                        Severity::Warning,
                        "RXA-1140",
                        format!(
                            "Container {} carries {} ({:?}); only I-SIGNAL-I-PDUs are modeled as contained PDUs, so it is skipped.",
                            container.name, child.name, child.kind
                        ),
                        &path,
                    );
                    continue;
                }
                if contained.iter().any(|mapping| mapping.pdu == child_id) {
                    continue;
                }
                let props = self
                    .objects
                    .get(&pdu_path)
                    .copied()
                    .and_then(|node| below(node, "CONTAINED-I-PDU-PROPS"))
                    .or_else(|| below(trigger, "CONTAINED-I-PDU-PROPS"));
                let header_id = match header_type {
                    ContainerHeaderType::Short => {
                        props.and_then(|props| number(props, "HEADER-ID-SHORT-HEADER"))
                    }
                    ContainerHeaderType::Long => {
                        props.and_then(|props| number(props, "HEADER-ID-LONG-HEADER"))
                    }
                    ContainerHeaderType::None => None,
                };
                let header_id = match header_id {
                    Some(id) if id > 0.0 => id as u32,
                    _ => {
                        if header_type != ContainerHeaderType::None {
                            self.report_action(
                                Severity::Error,
                                "RXA-1140",
                                format!(
                                    "Contained PDU {} in container {} states no positive header ID.",
                                    child.name, container.name
                                ),
                                &path,
                                "Add CONTAINED-I-PDU-PROPS with the header ID used by the sender.",
                            );
                        }
                        0
                    }
                };
                if header_type == ContainerHeaderType::Short && header_id > 0x00FF_FFFF {
                    self.report(
                        Severity::Error,
                        "RXA-1140",
                        format!(
                            "Header ID {header_id} of {} does not fit the 24-bit short header in container {}.",
                            child.name, container.name
                        ),
                        &path,
                    );
                    continue;
                }
                if header_type != ContainerHeaderType::None
                    && contained
                        .iter()
                        .any(|mapping| mapping.header_id == header_id)
                {
                    self.report(
                        Severity::Error,
                        "RXA-1140",
                        format!(
                            "Header ID {header_id} is used twice in container {}.",
                            container.name
                        ),
                        &path,
                    );
                    continue;
                }
                let offset = props
                    .and_then(|props| number(props, "OFFSET"))
                    .map(|offset| offset.max(0.0) as u32)
                    .unwrap_or_default();
                contained.push(ContainedPduMapping {
                    id: ContainedPduMappingId(0),
                    container: container_id.into(),
                    pdu: child_id.into(),
                    header_id,
                    offset,
                });
                comm.frame_pdu_mappings
                    .retain(|mapping| mapping.pdu != PduId(child_id));
            }

            let used: u64 = contained
                .iter()
                .filter_map(|mapping| comm.pdu(mapping.pdu))
                .map(|pdu| header_size + u64::from(pdu.length))
                .sum();
            if used > u64::from(container.length) {
                self.report_action(
                    Severity::Error,
                    "RXA-1140",
                    format!(
                        "Container {} is {} byte(s) long, but its contained PDUs and headers need {used} byte(s).",
                        container.name, container.length
                    ),
                    &path,
                    "Shorten the contained PDUs or enlarge the container.",
                );
            }
            if header_type == ContainerHeaderType::None {
                let mut ranges: Vec<(u64, u64, &str)> = contained
                    .iter()
                    .filter_map(|mapping| {
                        comm.pdu(mapping.pdu).map(|pdu| {
                            (
                                u64::from(mapping.offset),
                                u64::from(mapping.offset) + u64::from(pdu.length),
                                pdu.name.as_str(),
                            )
                        })
                    })
                    .collect();
                ranges.sort_by_key(|(start, _, _)| *start);
                for pair in ranges.windows(2) {
                    if pair[0].1 > pair[1].0 {
                        self.report(
                            Severity::Error,
                            "RXA-1140",
                            format!(
                                "Contained PDUs {} and {} overlap in container {}.",
                                pair[0].2, pair[1].2, container.name
                            ),
                            &path,
                        );
                    }
                }
                if ranges
                    .last()
                    .is_some_and(|(_, end, _)| *end > u64::from(container.length))
                {
                    self.report(
                        Severity::Error,
                        "RXA-1140",
                        format!(
                            "A contained PDU ends outside container {} ({} byte(s)).",
                            container.name, container.length
                        ),
                        &path,
                    );
                }
            }
            for mut mapping in contained {
                mapping.id = ContainedPduMappingId(comm.contained_pdu_mappings.len() as u32);
                comm.contained_pdu_mappings.push(mapping);
            }
        }
    }

    /// Resolve the static and dynamic child PDUs of each MultiplexedIPdu. The
    /// selector field lives on the parent; each child is a normal I-SIGNAL-I-PDU.
    fn read_multiplexed(&mut self, comm: &mut Comm, pdu_ids: &HashMap<String, u32>) {
        for (path, node) in self.nodes("MULTIPLEXED-I-PDU") {
            let Some(&parent_id) = pdu_ids.get(&path) else {
                continue;
            };
            let Some(selector) = comm.pdu(parent_id).and_then(|pdu| pdu.selector.clone()) else {
                continue;
            };
            if !(1..=16).contains(&selector.length) {
                self.report_action(
                    Severity::Error,
                    "RXA-1146",
                    format!(
                        "Multiplexed PDU {} has selector length {}; AUTOSAR allows 1 to 16 bits.",
                        short_name(node),
                        selector.length
                    ),
                    &path,
                    "Set SELECTOR-FIELD-LENGTH to the number of selector bits.",
                );
            }
            let mut parts = vec![];
            let mut children = HashSet::new();
            let mut codes = HashSet::new();
            for alternative in node
                .descendants()
                .filter(|child| child.has_tag_name("DYNAMIC-PART-ALTERNATIVE"))
            {
                let Some(selector_code) = number(alternative, "SELECTOR-FIELD-CODE") else {
                    self.report(
                        Severity::Error,
                        "RXA-1146",
                        format!(
                            "A dynamic part alternative in {} has no SELECTOR-FIELD-CODE.",
                            short_name(node)
                        ),
                        &path,
                    );
                    continue;
                };
                let Some(child_path) = reference(alternative, "I-PDU-REF") else {
                    self.report(
                        Severity::Error,
                        "RXA-1146",
                        format!(
                            "A dynamic part alternative in {} names no I-PDU.",
                            short_name(node)
                        ),
                        &path,
                    );
                    continue;
                };
                let Some(&child_id) = pdu_ids.get(&child_path) else {
                    self.report_action(
                        Severity::Error,
                        "RXA-1146",
                        format!(
                            "Multiplexed PDU {} refers to {child_path}, which is not a PDU in the files read.",
                            short_name(node)
                        ),
                        &path,
                        "Add the file that defines the child PDU, or fix the reference.",
                    );
                    continue;
                };
                if let Some(child) = comm.pdu(child_id)
                    && child.kind != PduKind::Signal
                {
                    self.report(
                        Severity::Error,
                        "RXA-1146",
                        format!(
                            "Dynamic part {} of {} is not an I-SIGNAL-I-PDU; only signal PDUs can be multiplexed variants.",
                            child.name,
                            short_name(node)
                        ),
                        &path,
                    );
                    continue;
                }
                if !children.insert(child_id) {
                    self.report(
                        Severity::Warning,
                        "RXA-1146",
                        format!(
                            "{} lists child PDU {} more than once; the later reference is ignored.",
                            short_name(node),
                            child_path
                        ),
                        &path,
                    );
                    continue;
                }
                let code = selector_code as u32;
                if !codes.insert(code) {
                    self.report(
                        Severity::Error,
                        "RXA-1146",
                        format!(
                            "Selector code {code} is used by more than one dynamic part of {}.",
                            short_name(node)
                        ),
                        &path,
                    );
                    continue;
                }
                let initial =
                    child_text(alternative, "INITIAL-DYNAMIC-PART").as_deref() == Some("true");
                parts.push((PduId(child_id), Some(code), initial));
            }
            for static_part in node
                .descendants()
                .filter(|child| child.has_tag_name("STATIC-PART"))
            {
                let Some(child_path) = reference(static_part, "I-PDU-REF") else {
                    self.report(
                        Severity::Error,
                        "RXA-1146",
                        format!("A static part of {} names no I-PDU.", short_name(node)),
                        &path,
                    );
                    continue;
                };
                let Some(&child_id) = pdu_ids.get(&child_path) else {
                    self.report_action(
                        Severity::Error,
                        "RXA-1146",
                        format!(
                            "Multiplexed PDU {} refers to {child_path}, which is not a PDU in the files read.",
                            short_name(node)
                        ),
                        &path,
                        "Add the file that defines the child PDU, or fix the reference.",
                    );
                    continue;
                };
                if let Some(child) = comm.pdu(child_id)
                    && child.kind != PduKind::Signal
                {
                    self.report(
                        Severity::Error,
                        "RXA-1146",
                        format!(
                            "Static part {} of {} is not an I-SIGNAL-I-PDU.",
                            child.name,
                            short_name(node)
                        ),
                        &path,
                    );
                    continue;
                }
                if !children.insert(child_id) {
                    self.report(
                        Severity::Warning,
                        "RXA-1146",
                        format!(
                            "{} lists child PDU {} more than once; the later reference is ignored.",
                            short_name(node),
                            child_path
                        ),
                        &path,
                    );
                    continue;
                }
                parts.push((PduId(child_id), None, false));
            }
            if parts.is_empty() {
                self.report(
                    Severity::Error,
                    "RXA-1146",
                    format!(
                        "Multiplexed PDU {} has no static or dynamic child PDU.",
                        short_name(node)
                    ),
                    &path,
                );
            }
            comm.replace_multiplexed_parts(PduId(parent_id), &parts);
        }
    }

    /// After signals are read, bind each selector field to the I-Signal that
    /// occupies it in a dynamic part. That signal is the one the matrix calls
    /// the multiplexer.
    fn resolve_multiplexed_selectors(&mut self, comm: &mut Comm) {
        let parents: Vec<(PduId, SelectorField)> = comm
            .pdus
            .iter()
            .filter(|pdu| pdu.kind == PduKind::Multiplexed)
            .filter_map(|pdu| pdu.selector.clone().map(|selector| (pdu.id, selector)))
            .collect();
        for (parent, mut selector) in parents {
            let mut signal = None;
            for part in comm.multiplexed_parts(parent) {
                if part.selector_code.is_none() {
                    continue;
                }
                for mapping in comm
                    .isignal_pdu_mappings
                    .iter()
                    .filter(|mapping| mapping.pdu == part.part)
                {
                    if mapping.start_bit == selector.start_bit
                        && comm
                            .signal(mapping.isignal)
                            .is_some_and(|signal| signal.length == selector.length)
                    {
                        signal = Some(mapping.isignal);
                        break;
                    }
                }
                if signal.is_some() {
                    break;
                }
            }
            if signal.is_none() {
                self.report(
                    Severity::Warning,
                    "RXA-1146",
                    format!(
                        "Multiplexed PDU {} has selector field {}..{}, but no dynamic part maps an I-Signal of that width there.",
                        comm.pdu(parent)
                            .map(|pdu| pdu.name.as_str())
                            .unwrap_or("?"),
                        selector.start_bit,
                        selector.start_bit + selector.length
                    ),
                    "/",
                );
            }
            selector.signal = signal;
            if let Some(pdu) = comm.pdu_mut(parent) {
                pdu.selector = Some(selector);
            }
        }
    }

    /// Identifier, network and the ECUs on the bus all come from the triggerings.
    fn read_triggerings(
        &mut self,
        comm: &mut Comm,
        frame_ids: &HashMap<String, u32>,
        network_ids: &HashMap<String, u32>,
        ecu_ids: &HashMap<String, u32>,
    ) {
        let mut triggerings = self.nodes("CAN-FRAME-TRIGGERING");
        triggerings.extend(self.nodes("ETHERNET-FRAME-TRIGGERING"));
        triggerings.extend(self.nodes("FLEXRAY-FRAME-TRIGGERING"));
        let mut vlan_seen = HashSet::new();
        let fd_networks: Vec<bool> = comm.networks.iter().map(|network| network.can_fd).collect();
        triggerings.extend(
            self.nested_nodes("CAN-FRAME-TRIGGERING")
                .into_iter()
                .map(|node| (String::new(), node)),
        );
        triggerings.extend(
            self.nested_nodes("ETHERNET-FRAME-TRIGGERING")
                .into_iter()
                .map(|node| (String::new(), node)),
        );
        triggerings.extend(
            self.nested_nodes("FLEXRAY-FRAME-TRIGGERING")
                .into_iter()
                .map(|node| (String::new(), node)),
        );
        for (path, node) in triggerings {
            let is_ethernet = node.has_tag_name("ETHERNET-FRAME-TRIGGERING");
            let is_flexray = node.has_tag_name("FLEXRAY-FRAME-TRIGGERING");
            let Some(frame_path) = reference(node, "FRAME-REF") else {
                continue;
            };
            let frame_id = frame_ids.get(&frame_path).copied();
            let Some(frame_id) = frame_id else {
                self.report_action(
                    Severity::Error,
                    "RXA-1101",
                    format!(
                        "Frame triggering {} refers to {frame_path}, which is not defined by the files read.",
                        short_name(node)
                    ),
                    &path,
                    &format!(
                        "Add the file that defines {frame_path} to the import, or fix that reference in the database."
                    ),
                );
                continue;
            };
            let frame = &mut comm.frames[frame_id as usize];
            let frame_name = frame.name.clone();
            let trigger_vlan = if is_ethernet {
                Reader::triggering_vlan(node)
            } else {
                None
            };
            let explicit_fd = child_text(node, "CAN-FD-FRAME-SUPPORT")
                .map(|value| value.trim().eq_ignore_ascii_case("true"));
            if !is_ethernet && !is_flexray {
                frame.can_id = number(node, "IDENTIFIER").unwrap_or_default() as u32;
                frame.extended = child_text(node, "CAN-ADDRESSING-MODE")
                    .is_some_and(|mode| mode.eq_ignore_ascii_case("EXTENDED"))
                    || frame.can_id > 0x7FF;
            }
            // A top-level triggering names its cluster in its path; a nested one
            // sits inside the CAN/ETHERNET-CLUSTER that owns it.
            let network = if path.is_empty() {
                ancestor_cluster(node).and_then(|cluster| network_ids.get(&cluster).copied())
            } else {
                Reader::cluster_of_path(&path)
                    .and_then(|cluster| network_ids.get(cluster))
                    .copied()
            };
            match network {
                Some(network) => frame.network = NetworkId(network),
                None if path.is_empty() => {}
                None => self.report(
                    Severity::Warning,
                    "RXA-1102",
                    format!(
                        "Frame {} is not triggered under any CAN-CLUSTER or ETHERNET-CLUSTER, so it has no network.",
                        frame.name
                    ),
                    &path,
                ),
            }
            if is_flexray {
                let channel = Reader::flexray_channel(node);
                let timing = below(node, "FLEXRAY-ABSOLUTELY-SCHEDULED-TIMING");
                let slot = timing
                    .and_then(|timing| number(timing, "SLOT-ID"))
                    .or_else(|| number(node, "SLOT-ID"))
                    .map(|slot| slot as u16);
                let base_cycle = timing
                    .and_then(|timing| number(timing, "BASE-CYCLE"))
                    .map(|cycle| cycle as u8)
                    .unwrap_or_default();
                // `CYCLE-REPETITION` is both the wrapper that holds BASE-CYCLE
                // and the value element inside it; only the value carries text.
                let repetition = timing
                    .and_then(|timing| {
                        timing
                            .descendants()
                            .filter(|child| child.has_tag_name("CYCLE-REPETITION"))
                            .find_map(|node| node.text().filter(|text| !text.trim().is_empty()))
                    })
                    .map(|text| Reader::cycle_repetition(text.trim()))
                    .unwrap_or(1);
                match (&mut frame.flexray, slot) {
                    // The same frame triggered on channel A and B: one FlexRay
                    // frame carries both, so the channels merge to A/B.
                    (Some(existing), _) => {
                        if existing.channel != channel {
                            existing.channel = FlexRayChannels::Ab;
                        }
                    }
                    (None, Some(slot)) => {
                        frame.flexray = Some(FlexRayFrame {
                            slot_id: slot,
                            base_cycle,
                            cycle_repetition: repetition,
                            channel,
                            ..FlexRayFrame::default()
                        });
                    }
                    (None, None) => self.report(
                        Severity::Warning,
                        "RXA-1161",
                        format!(
                            "FlexRay frame {} has no SLOT-ID in its triggering, so it is not scheduled.",
                            frame.name
                        ),
                        &path,
                    ),
                }
            }
            if !is_ethernet {
                let can_fd_network = network
                    .and_then(|id| fd_networks.get(id as usize).copied())
                    .unwrap_or(false);
                frame.can_fd = explicit_fd.unwrap_or(false) && can_fd_network
                    || can_fd_network && frame.length > 8;
            } else if vlan_seen.insert(frame_id) {
                frame.vlan_id = trigger_vlan;
            } else if frame.vlan_id != trigger_vlan && trigger_vlan.is_some() {
                self.report(
                    Severity::Warning,
                    "RXA-1143",
                    format!(
                        "Frame {frame_name} is triggered on more than one VLAN; this tool keeps VLAN {}, the first one seen.",
                        frame
                            .vlan_id
                            .map(|id| id.to_string())
                            .unwrap_or_else(|| "untagged".into())
                    ),
                    &path,
                );
            }
            for port in references(node, "FRAME-PORT-REF") {
                if let (Some(ecu), Some(network)) = (
                    Reader::ecu_of_path(&port).and_then(|ecu| ecu_ids.get(ecu)),
                    network,
                ) {
                    self.ecu_networks
                        .entry(EcuId(*ecu))
                        .or_default()
                        .insert(NetworkId(network));
                }
            }
        }
    }

    /// `I-PDU-PORT-REFS` on a PDU triggering carry the ECU and direction of
    /// the routed PDU. Ethernet matrices often have no frame ports, so this is
    /// the authoritative source for their sender/receiver relations.
    fn read_pdu_port_directions(&mut self, comm: &mut Comm, pdu_ids: &HashMap<String, u32>) {
        let mut directions: HashMap<(String, String), crate::model::RelationRole> = HashMap::new();
        for port in self.nested_nodes("I-PDU-PORT") {
            let Some(ecu) = ancestor_ecu(port) else {
                continue;
            };
            let Some(direction) = child_text(port, "COMMUNICATION-DIRECTION") else {
                continue;
            };
            let role = match direction.as_str() {
                "OUT" => crate::model::RelationRole::Sender,
                "IN" => crate::model::RelationRole::Receiver,
                _ => continue,
            };
            directions.insert((ecu, short_name(port)), role);
        }
        if directions.is_empty() {
            return;
        }
        let triggerings: Vec<Node> = self
            .nodes("PDU-TRIGGERING")
            .into_iter()
            .map(|(_, node)| node)
            .chain(self.nested_nodes("PDU-TRIGGERING"))
            .collect();
        for node in triggerings {
            let Some(pdu) = reference(node, "I-PDU-REF")
                .and_then(|path| pdu_ids.get(&path))
                .copied()
            else {
                continue;
            };
            for path in references(node, "I-PDU-PORT-REF") {
                let (Some(ecu_name), Some(port)) = (connector_ecu(&path), path.rsplit('/').next())
                else {
                    continue;
                };
                let Some(role) = directions
                    .get(&(ecu_name.to_string(), port.to_string()))
                    .copied()
                else {
                    continue;
                };
                let Some(ecu) = comm
                    .ecus
                    .iter()
                    .find(|ecu| ecu.name == ecu_name)
                    .map(|ecu| ecu.id)
                else {
                    continue;
                };
                comm.ensure_pdu_ecu(PduId(pdu), ecu, role);
            }
        }
    }

    /// SocketAddress and SoAd connection bundles with their PDU routes. The
    /// writer carries the address, port and route subset; SOME/IP service
    /// instances lose their event/SD configuration.
    fn read_soad(&mut self, comm: &mut Comm, pdu_ids: &HashMap<String, u32>) {
        // SoAd objects are nested inside an Ethernet physical channel, so they
        // are not all in the package-level `objects` index.
        let socket_nodes: Vec<Node> = self
            .nodes("SOCKET-ADDRESS")
            .into_iter()
            .map(|(_, node)| node)
            .chain(self.nested_nodes("SOCKET-ADDRESS"))
            .collect();
        let endpoint_nodes: Vec<Node> = self
            .nodes("NETWORK-ENDPOINT")
            .into_iter()
            .map(|(_, node)| node)
            .chain(self.nested_nodes("NETWORK-ENDPOINT"))
            .collect();
        let mut socket_ids: HashMap<String, SocketAddressId> = HashMap::new();
        let mut seen_sockets = HashSet::new();
        for node in socket_nodes {
            let socket_name = short_name(node);
            if !seen_sockets.insert(socket_name.clone()) {
                continue;
            }
            let id = SocketAddressId(comm.socket_addresses.len() as u32);
            let network = ancestor_cluster(node)
                .and_then(|name| comm.networks.iter().find(|network| network.name == name))
                .map(|network| network.id);
            let ecu_name = reference(node, "CONNECTOR-REF")
                .and_then(|path| connector_ecu(&path).map(str::to_string));
            let ecu = ecu_name
                .as_deref()
                .and_then(|name| comm.ecus.iter().find(|ecu| ecu.name == name))
                .map(|ecu| ecu.id);
            let endpoint = below(node, "APPLICATION-ENDPOINT").map(short_name);
            let ip_config = reference(node, "NETWORK-ENDPOINT-REF")
                .and_then(|path| path.rsplit('/').next().map(str::to_string))
                .and_then(|short| {
                    endpoint_nodes
                        .iter()
                        .copied()
                        .find(|endpoint| short_name(*endpoint) == short)
                })
                .and_then(|endpoint| below(endpoint, "IPV-4-CONFIGURATION"));
            let ip_address = ip_config.and_then(|config| child_text(config, "IPV-4-ADDRESS"));
            let network_mask = ip_config.and_then(|config| child_text(config, "NETWORK-MASK"));
            let address_source = ip_config
                .and_then(|config| child_text(config, "IPV-4-ADDRESS-SOURCE"))
                .map(|source| source.to_ascii_uppercase());
            let default_gateway =
                ip_config.and_then(|config| child_text(config, "DEFAULT-GATEWAY"));
            let transport = if node.descendants().any(|child| child.has_tag_name("TCP-TP")) {
                "TCP"
            } else if node.descendants().any(|child| child.has_tag_name("UDP-TP")) {
                "UDP"
            } else {
                "—"
            };
            let port = node
                .descendants()
                .find(|child| {
                    child.has_tag_name("UDP-TP-PORT") || child.has_tag_name("TCP-TP-PORT")
                })
                .and_then(|port| number(port, "PORT-NUMBER"))
                .and_then(|port| u16::try_from(port as u32).ok());
            let provided_services = node
                .descendants()
                .filter(|child| child.has_tag_name("PROVIDED-SERVICE-INSTANCE"))
                .map(short_name)
                .collect();
            let consumed_services = node
                .descendants()
                .filter(|child| child.has_tag_name("CONSUMED-SERVICE-INSTANCE"))
                .map(short_name)
                .collect();
            if let (Some(ecu), Some(network)) = (ecu, network) {
                self.ecu_networks.entry(ecu).or_default().insert(network);
            }
            comm.socket_addresses.push(SocketAddress {
                id,
                name: socket_name.clone(),
                network,
                vlan_id: Self::triggering_vlan(node),
                ecu,
                endpoint,
                ip_address,
                network_mask,
                address_source,
                default_gateway,
                transport: transport.into(),
                port,
                provided_services,
                consumed_services,
            });
            socket_ids.insert(socket_name, id);
        }

        let bundle_nodes: Vec<Node> = self
            .nodes("SOCKET-CONNECTION-BUNDLE")
            .into_iter()
            .map(|(_, node)| node)
            .chain(self.nested_nodes("SOCKET-CONNECTION-BUNDLE"))
            .collect();
        let mut seen_bundles = HashSet::new();
        for node in bundle_nodes {
            let bundle_name = short_name(node);
            if !seen_bundles.insert(bundle_name.clone()) {
                continue;
            }
            let id = SoAdBundleId(comm.soad_bundles.len() as u32);
            let network = ancestor_cluster(node)
                .and_then(|name| comm.networks.iter().find(|network| network.name == name))
                .map(|network| network.id);
            let client = reference(node, "CLIENT-PORT-REF")
                .and_then(|path| path.rsplit('/').next().map(str::to_string))
                .and_then(|short| socket_ids.get(&short).copied());
            let server = reference(node, "SERVER-PORT-REF")
                .and_then(|path| path.rsplit('/').next().map(str::to_string))
                .and_then(|short| socket_ids.get(&short).copied());
            let mut pdus = vec![];
            for identifier in node
                .descendants()
                .filter(|child| child.has_tag_name("SOCKET-CONNECTION-IPDU-IDENTIFIER"))
            {
                let Some(trigger) = reference(identifier, "PDU-TRIGGERING-REF")
                    .and_then(|path| self.triggering(&path))
                else {
                    continue;
                };
                let Some(pdu) =
                    reference(trigger, "I-PDU-REF").and_then(|path| pdu_ids.get(&path).copied())
                else {
                    continue;
                };
                pdus.push(SoAdPduRoute {
                    pdu: PduId(pdu),
                    header_id: number(identifier, "HEADER-ID").map(|value| value as u64),
                    routing_groups: references(identifier, "ROUTING-GROUP-REF"),
                });
            }
            // A PDU route without I-PDU-PORT-REFS still names its endpoints
            // through the bundle. The common SOME/IP case is server→client.
            let client_ecu = client.and_then(|id| {
                comm.socket_addresses
                    .iter()
                    .find(|socket| socket.id == id)
                    .and_then(|socket| socket.ecu)
            });
            let server_ecu = server.and_then(|id| {
                comm.socket_addresses
                    .iter()
                    .find(|socket| socket.id == id)
                    .and_then(|socket| socket.ecu)
            });
            if let (Some(server_ecu), Some(client_ecu)) = (server_ecu, client_ecu)
                && server_ecu != client_ecu
            {
                let mut assumed = 0;
                for route in &pdus {
                    let mut missing = false;
                    if comm.pdu_relation_senders(route.pdu).is_empty() {
                        comm.ensure_pdu_ecu(
                            route.pdu,
                            server_ecu,
                            crate::model::RelationRole::Sender,
                        );
                        missing = true;
                    }
                    if comm.pdu_relation_receivers(route.pdu).is_empty() {
                        comm.ensure_pdu_ecu(
                            route.pdu,
                            client_ecu,
                            crate::model::RelationRole::Receiver,
                        );
                        missing = true;
                    }
                    if missing {
                        assumed += 1;
                    }
                }
                if assumed > 0 {
                    self.report(
                        Severity::Info,
                        "RXA-1152",
                        format!(
                            "SoAd bundle {bundle_name} routes {assumed} PDU(s) without a complete I-PDU-PORT direction; they are placed server→client from the socket roles."
                        ),
                        "/",
                    );
                }
            }
            comm.soad_bundles.push(SoAdBundle {
                id,
                name: bundle_name,
                network,
                vlan_id: Self::triggering_vlan(node),
                client,
                server,
                pdus,
            });
        }
        if !comm.socket_addresses.is_empty() || !comm.soad_bundles.is_empty() {
            self.report(
                Severity::Info,
                "RXA-1150",
                format!(
                    "Read {} SocketAddress and {} SoAd connection bundle(s); Save Matrix writes the address, port and PDU route subset.",
                    comm.socket_addresses.len(),
                    comm.soad_bundles.len()
                ),
                "/",
            );
        }
    }

    /// SOME/IP service instance deployments. The writer emits the numeric IDs,
    /// versions, event groups and methods this reads; external files that use
    /// the same tags keep their values.
    fn read_someip(&mut self, comm: &mut Comm) {
        let nodes: Vec<Node> = self
            .nodes("SOMEIP-SERVICE-INSTANCE-DEPLOYMENT")
            .into_iter()
            .map(|(_, node)| node)
            .chain(self.nested_nodes("SOMEIP-SERVICE-INSTANCE-DEPLOYMENT"))
            .collect();
        let mut seen = HashSet::new();
        for node in nodes {
            let name = short_name(node);
            if !seen.insert(name.clone()) {
                continue;
            }
            let id = SomeIpServiceId(comm.someip_services.len() as u32);
            let network = ancestor_cluster(node)
                .or_else(|| {
                    reference(node, "NETWORK-REF")
                        .and_then(|path| path.rsplit('/').next().map(str::to_string))
                })
                .and_then(|name| comm.networks.iter().find(|network| network.name == name))
                .map(|network| network.id);
            let provider = reference(node, "PROVIDED-BY-ECU-REF")
                .or_else(|| reference(node, "PROVIDER-ECU-REF"))
                .and_then(|path| path.rsplit('/').next().map(str::to_string))
                .and_then(|name| comm.ecus.iter().find(|ecu| ecu.name == name))
                .map(|ecu| ecu.id);
            let version = below(node, "SERVICE-VERSION");
            let major_version = number(node, "MAJOR-VERSION")
                .or_else(|| version.and_then(|node| number(node, "MAJOR-VERSION")))
                .unwrap_or(1.0) as u8;
            let minor_version = number(node, "MINOR-VERSION")
                .or_else(|| version.and_then(|node| number(node, "MINOR-VERSION")))
                .unwrap_or(0.0) as u32;
            let signal_for = |node: Node| {
                reference(node, "I-SIGNAL-REF")
                    .or_else(|| reference(node, "SIGNAL-REF"))
                    .and_then(|path| path.rsplit('/').next().map(str::to_string))
                    .and_then(|name| comm.signals.iter().find(|signal| signal.name == name))
                    .map(|signal| signal.id)
            };
            let event_groups = node
                .descendants()
                .filter(|child| child.has_tag_name("SOMEIP-EVENT-GROUP"))
                .filter_map(|group| {
                    let events = group
                        .descendants()
                        .filter(|child| child.has_tag_name("SOMEIP-EVENT-DEPLOYMENT"))
                        .filter_map(|event| {
                            Some(SomeIpEvent {
                                id: number(event, "EVENT-ID")
                                    .or_else(|| number(event, "FIELD-ID"))?
                                    as u16,
                                name: short_name(event),
                                signal: signal_for(event),
                            })
                        })
                        .collect::<Vec<_>>();
                    Some(SomeIpEventGroup {
                        id: number(group, "EVENT-GROUP-ID")
                            .or_else(|| number(group, "ID"))
                            .unwrap_or_default() as u16,
                        name: short_name(group),
                        events,
                    })
                })
                .collect::<Vec<_>>();
            let methods = node
                .descendants()
                .filter(|child| child.has_tag_name("SOMEIP-METHOD-DEPLOYMENT"))
                .filter_map(|method| {
                    let arguments = method
                        .descendants()
                        .filter(|child| {
                            child.has_tag_name("SOMEIP-METHOD-ARGUMENT")
                                || child.has_tag_name("ARGUMENT-DATA-PROTOTYPE")
                        })
                        .map(|argument| {
                            let direction = match child_text(argument, "DIRECTION").as_deref() {
                                Some("OUT") => SomeIpArgumentDirection::Out,
                                Some("INOUT") => SomeIpArgumentDirection::InOut,
                                _ => SomeIpArgumentDirection::In,
                            };
                            SomeIpArgument {
                                name: short_name(argument),
                                signal: signal_for(argument),
                                direction,
                            }
                        })
                        .collect::<Vec<_>>();
                    Some(SomeIpMethod {
                        id: number(method, "METHOD-ID").unwrap_or_default() as u16,
                        name: short_name(method),
                        arguments,
                    })
                })
                .collect::<Vec<_>>();
            let fields = node
                .descendants()
                .filter(|child| child.has_tag_name("SOMEIP-FIELD-DEPLOYMENT"))
                .map(|field| SomeIpField {
                    id: number(field, "FIELD-ID").unwrap_or_default() as u16,
                    name: short_name(field),
                    signal: signal_for(field),
                    getter_id: number(field, "GETTER-ID").map(|id| id as u16),
                    setter_id: number(field, "SETTER-ID").map(|id| id as u16),
                    notifier_id: number(field, "NOTIFIER-ID").map(|id| id as u16),
                })
                .collect::<Vec<_>>();
            let consumers = node
                .descendants()
                .filter(|child| child.has_tag_name("SOMEIP-CONSUMER"))
                .filter_map(|consumer| {
                    let ecu = reference(consumer, "ECU-REF")
                        .and_then(|path| path.rsplit('/').next().map(str::to_string))
                        .and_then(|name| comm.ecus.iter().find(|ecu| ecu.name == name))
                        .map(|ecu| ecu.id)?;
                    let socket = reference(consumer, "SOCKET-REF")
                        .and_then(|path| path.rsplit('/').next().map(str::to_string))
                        .and_then(|name| {
                            comm.socket_addresses
                                .iter()
                                .find(|socket| socket.name == name)
                        })
                        .map(|socket| socket.id);
                    let event_groups = references(consumer, "EVENT-GROUP-ID")
                        .into_iter()
                        .filter_map(|id| id.parse().ok())
                        .collect();
                    Some(SomeIpConsumer {
                        ecu,
                        socket,
                        event_groups,
                    })
                })
                .collect::<Vec<_>>();
            let sd = below(node, "SOMEIP-SD-CONFIG")
                .map(|config| SomeIpSdConfig {
                    multicast_address: child_text(config, "MULTICAST-ADDRESS"),
                    multicast_port: number(config, "MULTICAST-PORT").map(|port| port as u16),
                    ttl: number(config, "TTL").map(|ttl| ttl as u32),
                    initial_delay_min: number(config, "INITIAL-DELAY-MIN")
                        .map(|value| value as u32),
                    initial_delay_max: number(config, "INITIAL-DELAY-MAX")
                        .map(|value| value as u32),
                    repetition_base: number(config, "REPETITION-BASE").map(|value| value as u32),
                    repetition_max: number(config, "REPETITION-MAX").map(|value| value as u32),
                    cyclic_offer_delay: number(config, "CYCLIC-OFFER-DELAY")
                        .map(|value| value as u32),
                })
                .unwrap_or_default();
            comm.someip_services.push(SomeIpService {
                id,
                name,
                network,
                provider,
                service_id: number(node, "SERVICE-IDENTIFIER")
                    .or_else(|| number(node, "SERVICE-ID"))
                    .unwrap_or_default() as u16,
                instance_id: number(node, "INSTANCE-IDENTIFIER")
                    .or_else(|| number(node, "INSTANCE-ID"))
                    .or_else(|| number(node, "SERVICE-INSTANCE-ID"))
                    .unwrap_or_default() as u16,
                major_version,
                minor_version,
                event_groups,
                methods,
                fields,
                consumers,
                sd,
            });
        }
    }

    /// Signal position and byte order belong to the PDU's mapping, not the signal.
    fn read_pdu_mappings(&mut self, comm: &mut Comm, pdu_ids: &HashMap<String, u32>) {
        // Some matrices put the cycle on the PDU-TRIGGERING rather than inside the PDU.
        let mut cycles: HashMap<String, f64> = HashMap::new();
        for node in self.nested_nodes("PDU-TRIGGERING") {
            let Some(pdu_path) = reference(node, "I-PDU-REF") else {
                continue;
            };
            if let Some(cycle) = number(node, "TIME-PERIOD") {
                cycles.insert(pdu_path, cycle);
            }
        }
        let pdus = self.nodes("I-SIGNAL-I-PDU");
        for (path, pdu) in pdus {
            let Some(id) = pdu_ids.get(&path).copied() else {
                continue;
            };
            if let Some(cycle) = number(pdu, "TIME-PERIOD").or_else(|| cycles.get(&path).copied()) {
                if let Some(frame) = comm
                    .frame_pdu_mappings
                    .iter()
                    .find(|mapping| mapping.pdu == id)
                    .map(|mapping| mapping.frame)
                {
                    comm.frames[frame.index()].cycle_ms = Some((cycle * 1000.0).round() as u32);
                }
            }
            for mapping in pdu
                .descendants()
                .filter(|child| child.has_tag_name("I-SIGNAL-TO-I-PDU-MAPPING"))
            {
                let Some(signal_path) = reference(mapping, "I-SIGNAL-REF") else {
                    continue;
                };
                if let Some(first) = self.mappings.get(&signal_path) {
                    let current = PduId(id);
                    let parent = comm.multiplexed_parent(current);
                    let selector_duplicate = parent.is_some()
                        && comm.multiplexed_parent(first.pdu) == parent
                        && comm
                            .pdu(parent.unwrap_or(PduId::NONE))
                            .and_then(|pdu| pdu.selector.as_ref())
                            .is_some_and(|selector| {
                                first.start_bit == selector.start_bit
                                    && number(mapping, "START-POSITION").is_some_and(|position| {
                                        position as u32 == selector.start_bit
                                    })
                            });
                    if selector_duplicate {
                        continue;
                    }
                    self.report_action(
                        Severity::Warning,
                        "RXA-1110",
                        format!(
                            "Signal {signal_path} is mapped more than once; the first mapping is kept."
                        ),
                        &path,
                        "Leave the signal mapped in one PDU; the later mapping is not read.",
                    );
                    continue;
                }
                self.mappings.insert(
                    signal_path,
                    Mapping {
                        pdu: PduId(id),
                        start_bit: number(mapping, "START-POSITION").unwrap_or_default() as u32,
                        big_endian: child_text(mapping, "PACKING-BYTE-ORDER").as_deref()
                            == Some("MOST-SIGNIFICANT-BYTE-FIRST"),
                        update_bit: number(mapping, "UPDATE-INDICATION-BIT-POSITION")
                            .map(|position| position as u32),
                    },
                );
            }
        }
        for tag in ["SECURED-I-PDU", "CONTAINER-I-PDU", "MULTIPLEXED-I-PDU"] {
            for (path, pdu) in self.nodes(tag) {
                let Some(id) = pdu_ids.get(&path).copied() else {
                    continue;
                };
                if let Some(cycle) =
                    number(pdu, "TIME-PERIOD").or_else(|| cycles.get(&path).copied())
                    && let Some(frame) = comm
                        .frame_pdu_mappings
                        .iter()
                        .find(|mapping| mapping.pdu == id)
                        .map(|mapping| mapping.frame)
                {
                    comm.frames[frame.index()].cycle_ms = Some((cycle * 1000.0).round() as u32);
                }
            }
        }
    }

    fn read_frame_pdus(
        &mut self,
        comm: &mut Comm,
        frame_ids: &HashMap<String, u32>,
        pdu_ids: &HashMap<String, u32>,
    ) {
        let mut frame_nodes = self.nodes("CAN-FRAME");
        frame_nodes.extend(self.nodes("ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("GENERIC-ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("USER-DEFINED-ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("IEEE-1722-TP-ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("IEEE1722-TP-ETHERNET-FRAME"));
        frame_nodes.extend(self.nodes("FLEXRAY-FRAME"));
        for (path, frame) in frame_nodes {
            let mapping_node = below(frame, "PDU-TO-FRAME-MAPPING");
            let pdu_path = mapping_node
                .and_then(|mapping| reference(mapping, "PDU-REF"))
                .or_else(|| {
                    // Some Ethernet descriptions use the generic PDU triggering.
                    frame
                        .descendants()
                        .find(|node| node.has_tag_name("PDU-TRIGGERING"))
                        .and_then(|trigger| reference(trigger, "I-PDU-REF"))
                });
            let mut start_position = mapping_node
                .and_then(|mapping| number(mapping, "START-POSITION"))
                .unwrap_or_default() as u32;
            let byte_order = mapping_node
                .and_then(|mapping| child_text(mapping, "PACKING-BYTE-ORDER"))
                .map(|order| {
                    if order == "MOST-SIGNIFICANT-BYTE-FIRST" {
                        ByteOrder::MostSignificantFirst
                    } else {
                        ByteOrder::LeastSignificantFirst
                    }
                })
                .unwrap_or(ByteOrder::LeastSignificantFirst);
            let frame_id = frame_ids.get(&path).copied().unwrap_or_default();
            match pdu_path.as_deref().and_then(|pdu| pdu_ids.get(pdu)) {
                Some(pdu_id) => {
                    let contained = comm.contained_mapping(*pdu_id).is_some();
                    let pdu = comm.pdu(*pdu_id).cloned();
                    if contained {
                        self.report(
                            Severity::Error,
                            "RXA-1140",
                            format!(
                                "PDU {} is contained in a container and cannot also be mapped directly to frame {}.",
                                pdu.as_ref().map(|pdu| pdu.name.as_str()).unwrap_or("?"),
                                short_name(frame)
                            ),
                            &path,
                        );
                        continue;
                    }
                    if comm.multiplexed_parent(*pdu_id).is_some() {
                        self.report(
                            Severity::Error,
                            "RXA-1146",
                            format!(
                                "PDU {} is a static or dynamic part of a multiplexed PDU and cannot also be mapped directly to frame {}.",
                                pdu.as_ref().map(|pdu| pdu.name.as_str()).unwrap_or("?"),
                                short_name(frame)
                            ),
                            &path,
                        );
                        continue;
                    }
                    if pdu.as_ref().is_some_and(|pdu| pdu.kind == PduKind::Container)
                        && !comm.frames[frame_id as usize].can_fd
                    {
                        self.report(
                            Severity::Error,
                            "RXA-1140",
                            format!(
                                "Container {} is mapped to frame {}, which is not a CAN FD frame.",
                                pdu.as_ref().map(|pdu| pdu.name.as_str()).unwrap_or("?"),
                                short_name(frame)
                            ),
                            &path,
                        );
                    }
                    if start_position % 8 != 0 {
                        self.report(
                            Severity::Warning,
                            "RXA-1145",
                            format!(
                                "Frame {} places its PDU at bit {start_position}, which is not byte aligned; the mapping is read at bit 0.",
                                short_name(frame)
                            ),
                            &path,
                        );
                        start_position = 0;
                    }
                    if let Some(pdu) = pdu.as_ref()
                        && u64::from(start_position / 8) + u64::from(pdu.length)
                            > u64::from(comm.frames[frame_id as usize].length)
                    {
                        self.report(
                            Severity::Warning,
                            "RXA-1145",
                            format!(
                                "PDU {} at bit {} does not fit the {} byte(s) of frame {}; the mapping is read at bit 0.",
                                pdu.name,
                                start_position,
                                comm.frames[frame_id as usize].length,
                                short_name(frame)
                            ),
                            &path,
                        );
                        start_position = 0;
                    }
                    let mapping_id = FramePduMappingId(comm.frame_pdu_mappings.len() as u32);
                    comm.frame_pdu_mappings.push(FramePduMapping {
                        id: mapping_id,
                        frame: FrameId(frame_id),
                        pdu: PduId(*pdu_id),
                        start_position,
                        byte_order,
                    });
                }
                None if comm.frames[frame_id as usize].ethernet.is_some() => self.report_action(
                    Severity::Info,
                    "RXA-1141",
                    format!(
                        "Ethernet frame {} has no PDU mapping, so its signals are not attached to the frame; PDU exchange is read from SocketAddress/SoAd routes when the source provides them.",
                        short_name(frame)
                    ),
                    &path,
                    "The frame stays visible for reference; define Ethernet PDU exchange through SocketAddress/SoAd routes when the matrix uses them.",
                ),
                None => self.report_action(
                    Severity::Warning,
                    "RXA-1103",
                    format!(
                        "Frame {} maps no PDU that the files read define, so it carries no signals.",
                        short_name(frame)
                    ),
                    &path,
                    "Check this frame's PDU reference in the database; the frame stays listed but contributes no signals.",
                ),
            }
        }
    }

    /// Senders and receivers come from the ECU's PDU groups, which state a
    /// direction and list the PDUs the ECU communicates.
    fn wire_directions(
        &mut self,
        comm: &mut Comm,
        pdu_ids: &HashMap<String, u32>,
        ecu_ids: &HashMap<String, u32>,
    ) {
        let ecus = self.nodes("ECU-INSTANCE");
        for (_, ecu) in ecus {
            let name = short_name(ecu);
            let Some(ecu_id) = ecu_ids.get(&name).copied() else {
                continue;
            };
            let ecu_id = EcuId(ecu_id);
            let groups = references(ecu, "ASSOCIATED-COM-I-PDU-GROUP-REF");
            for group_path in groups {
                let group = self.objects.get(&group_path).copied();
                let Some(group) = group else {
                    self.report_action(
                        Severity::Error,
                        "RXA-1101",
                        format!(
                            "ECU {name} refers to PDU group {group_path}, which is not defined by the files read."
                        ),
                        &group_path,
                        &format!(
                            "Add the file that defines {group_path} to the import, or remove that group reference from the ECU."
                        ),
                    );
                    continue;
                };
                let direction = child_text(group, "COMMUNICATION-DIRECTION").unwrap_or_default();
                let pdus = references(group, "I-SIGNAL-I-PDU-REF");
                for pdu_path in pdus {
                    let pdu = pdu_ids.get(&pdu_path).copied();
                    let Some(pdu) = pdu else {
                        self.report_action(
                            Severity::Error,
                            "RXA-1101",
                            format!(
                                "PDU group {group_path} refers to {pdu_path}, which is not defined by the files read."
                            ),
                            &pdu_path,
                            &format!(
                                "Add the file that defines {pdu_path} to the import, or remove it from the PDU group."
                            ),
                        );
                        continue;
                    };
                    match direction.as_str() {
                        "OUT" => comm.ensure_pdu_ecu(
                            PduId(pdu),
                            ecu_id,
                            crate::model::RelationRole::Sender,
                        ),
                        "IN" => comm.ensure_pdu_ecu(
                            PduId(pdu),
                            ecu_id,
                            crate::model::RelationRole::Receiver,
                        ),
                        other => self.report(
                            Severity::Warning,
                            "RXA-1104",
                            format!(
                                "PDU group {group_path} has COMMUNICATION-DIRECTION {other}, which is neither IN nor OUT."
                            ),
                            &group_path,
                        ),
                    }
                }
            }
        }
    }
}

/// A rate stated directly by the Ethernet cluster's conditional child. Nested
/// `SPEED` values under physical channels belong to a link, not to the cluster.
fn direct_cluster_number(node: Node<'_, '_>, tag: &str) -> Option<f64> {
    let conditional = node
        .descendants()
        .find(|child| child.has_tag_name("ETHERNET-CLUSTER-CONDITIONAL"))
        .unwrap_or(node);
    child_text(conditional, tag).and_then(|text| text.trim().parse::<f64>().ok())
}

/// `/Vector/ECUs/ADAS/...` and `/ECU/E1/...` both name the ECU after the
/// `ECU`/`ECUs` package segment.
impl<'a> Reader<'a> {
    /// The FlexRay cluster timing. AUTOSAR states the cycle in seconds and the
    /// durations in microseconds; the model keeps microseconds throughout.
    fn read_flexray_cluster(&mut self, node: Node<'a, 'a>, path: &str) -> FlexRayCluster {
        let mut cluster = FlexRayCluster::default();
        // BAUDRATE is bit/s; SPEED is the kbit/s spelling some tools write. A
        // `SPEED` nested in a physical channel belongs to the link, not here.
        let conditional = node
            .children()
            .find(|child| child.has_tag_name("FLEXRAY-CLUSTER-VARIANTS"))
            .and_then(|variants| {
                variants
                    .children()
                    .find(|child| child.has_tag_name("FLEXRAY-CLUSTER-CONDITIONAL"))
            })
            .unwrap_or(node);
        let direct = |tag: &str| {
            child_text(conditional, tag).and_then(|text| text.trim().parse::<f64>().ok())
        };
        if let Some(baud) = direct("BAUDRATE") {
            cluster.bit_rate = baud as u32;
        } else if let Some(speed) = direct("SPEED") {
            cluster.bit_rate = (speed * 1000.0) as u32;
        }
        // `CYCLE` is gdCycle in seconds; MACRO-PER-CYCLE x MACROTICK-DURATION is
        // the same value and is what older descriptions state.
        if let Some(cycle) = direct("CYCLE") {
            cluster.cycle_length_us = (cycle * 1_000_000.0).round() as u32;
        } else if let (Some(macros), Some(macrotick)) =
            (direct("MACRO-PER-CYCLE"), direct("MACROTICK-DURATION"))
        {
            cluster.cycle_length_us = (macros * macrotick * 1_000_000.0).round() as u32;
        }
        // AUTOSAR states every FlexRay duration in macroticks, not microseconds.
        // MACROTICK-DURATION is the length of one macrotick in seconds.
        let macrotick_us = direct("MACROTICK-DURATION")
            .filter(|duration| *duration > 0.0)
            .map(|duration| duration * 1_000_000.0)
            .unwrap_or(1.0);
        let micros = |macroticks: f64| (macroticks * macrotick_us).round() as u32;
        if let Some(count) = direct("NUMBER-OF-STATIC-SLOTS") {
            cluster.static_slot_count = count as u16;
        }
        if let Some(duration) = direct("STATIC-SLOT-DURATION") {
            cluster.static_slot_length_us = micros(duration);
        }
        if let Some(count) = direct("NUMBER-OF-MINISLOTS") {
            cluster.mini_slot_count = count as u16;
        }
        if let Some(duration) = direct("MINISLOT-DURATION") {
            cluster.mini_slot_length_us = micros(duration);
        }
        if let Some(window) = direct("SYMBOL-WINDOW") {
            cluster.symbol_window_us = micros(window);
        }
        if let Some(nit) = direct("NETWORK-IDLE-TIME") {
            cluster.nit_us = micros(nit);
        }
        if let Some(payload) = direct("PAYLOAD-LENGTH-STATIC") {
            cluster.payload_length_static = payload.round() as u8;
        }
        if let Some(attempts) = direct("COLD-START-ATTEMPTS") {
            cluster.coldstart_attempts = attempts.round() as u8;
        }
        if let Some(max) = direct("CYCLE-COUNT-MAX") {
            cluster.cycle_count_max = max.round() as u8;
        }
        let mut has_a = false;
        let mut has_b = false;
        for channel in node
            .descendants()
            .filter(|child| child.has_tag_name("FLEXRAY-PHYSICAL-CHANNEL"))
        {
            match child_text(channel, "CHANNEL-NAME").as_deref() {
                Some(name) if name.ends_with("-B") => has_b = true,
                Some(name) if name.ends_with("-A") => has_a = true,
                _ => {
                    // Vector names the channels `FlexrayChannelA`/`B`; fall back
                    // to the short name so such descriptions are not lost.
                    let short = short_name(channel);
                    if short.to_ascii_lowercase().ends_with('b') {
                        has_b = true;
                    } else {
                        has_a = true;
                    }
                }
            }
        }
        cluster.channels = match (has_a, has_b) {
            (true, true) => FlexRayChannels::Ab,
            (false, true) => FlexRayChannels::B,
            (true, false) => FlexRayChannels::A,
            // No physical channel at all: keep the A/B default.
            (false, false) => cluster.channels,
        };
        if cluster.cycle_length_us == 0 {
            self.report(
                Severity::Warning,
                "RXA-1160",
                format!(
                    "FlexRay cluster {} states no cycle length (CYCLE).",
                    short_name(node)
                ),
                path,
            );
            cluster.cycle_length_us = FlexRayCluster::default().cycle_length_us;
        }
        cluster
    }

    /// The channel a FlexRay frame triggering sits on, from the physical
    /// channel that owns it. Descriptions without physical channels carry both.
    fn flexray_channel(node: Node<'a, 'a>) -> FlexRayChannels {
        let Some(channel) = node
            .ancestors()
            .find(|ancestor| ancestor.has_tag_name("FLEXRAY-PHYSICAL-CHANNEL"))
        else {
            return FlexRayChannels::Ab;
        };
        match child_text(channel, "CHANNEL-NAME").as_deref() {
            Some(name) if name.ends_with("-B") => FlexRayChannels::B,
            Some(name) if name.ends_with("-A") => FlexRayChannels::A,
            _ => {
                // Vector names the channels `FlexrayChannelA`/`B`.
                if short_name(channel).to_ascii_lowercase().ends_with('b') {
                    FlexRayChannels::B
                } else {
                    FlexRayChannels::A
                }
            }
        }
    }

    /// `CYCLE-REPETITION-2` and `2` both mean a repetition of two cycles.
    fn cycle_repetition(text: &str) -> u8 {
        text.rsplit('-')
            .next()
            .and_then(|part| part.trim().parse::<u8>().ok())
            .filter(|value| value.is_power_of_two() && *value <= 64)
            .unwrap_or(1)
    }

    /// ECUs explicitly attached to each network through a physical channel's
    /// `COMM-CONNECTORS`. A channel that lists connectors is authoritative:
    /// stale frame/signal port references to ECUs that are no longer attached
    /// are ignored instead of keeping a ghost ECU on that network.
    fn read_channel_members(
        &self,
        network_ids: &HashMap<String, u32>,
        ecu_ids: &HashMap<String, u32>,
    ) -> HashMap<u32, HashSet<EcuId>> {
        let mut members: HashMap<u32, HashSet<EcuId>> = HashMap::new();
        for tag in ["CAN-CLUSTER", "ETHERNET-CLUSTER", "FLEXRAY-CLUSTER"] {
            for (_, cluster_node) in self.nodes(tag) {
                let Some(&network) = network_ids.get(&short_name(cluster_node)) else {
                    continue;
                };
                for connector in references(cluster_node, "COMMUNICATION-CONNECTOR-REF") {
                    let Some(ecu) = connector_ecu(&connector).and_then(|name| ecu_ids.get(name))
                    else {
                        continue;
                    };
                    members.entry(network).or_default().insert(EcuId(*ecu));
                }
            }
        }
        members
    }

    /// Drop ports and relations that the channel membership no longer allows,
    /// then add the membership as the ECU's network set. Files without
    /// `COMM-CONNECTORS` keep the frame-port fallback.
    fn apply_channel_members(&mut self, comm: &mut Comm, members: &HashMap<u32, HashSet<EcuId>>) {
        for (network, attached) in members {
            if attached.is_empty() {
                continue;
            }
            let network_id = NetworkId(*network);
            let pdus: HashSet<PduId> = comm
                .frames
                .iter()
                .filter(|frame| frame.network == network_id)
                .flat_map(|frame| frame_pdus(comm, frame.id))
                .collect();
            let mut removed = 0usize;
            comm.pdu_ecu_relations.retain(|relation| {
                if pdus.contains(&relation.pdu) && !attached.contains(&relation.ecu) {
                    removed += 1;
                    false
                } else {
                    true
                }
            });
            if removed > 0 {
                self.report(
                    Severity::Info,
                    "RXA-1157",
                    format!(
                        "{} ECU relation(s) on network {} came from frame/signal ports of an ECU that the channel's COMM-CONNECTORS do not list; they are ignored.",
                        removed,
                        comm.network(network_id)
                            .map(|network| network.name.as_str())
                            .unwrap_or("?")
                    ),
                    "/",
                );
            }
            for ecu in attached {
                let networks = self.ecu_networks.entry(*ecu).or_default();
                // Channel membership adds a network for an ECU that has no
                // frame ports at all. An ECU with existing ports keeps the
                // networks those ports stated; a signal-group sender can be
                // listed on a channel without being a node of that bus.
                if networks.is_empty() {
                    networks.insert(network_id);
                }
            }
        }
        for (ecu, networks) in &mut self.ecu_networks {
            networks.retain(|network| {
                members
                    .get(&network.get())
                    .is_none_or(|attached| attached.is_empty() || attached.contains(ecu))
            });
        }
    }
}

/// Every PDU carried by a frame, including container children, multiplexed
/// parts and a secured payload.
fn frame_pdus(comm: &Comm, frame: crate::model::FrameId) -> Vec<PduId> {
    let Some(root) = comm.frame_pdu_id(frame) else {
        return vec![];
    };
    let mut out = vec![root];
    if let Some(pdu) = comm.pdu(root) {
        if pdu.kind == PduKind::Container {
            out.extend(
                comm.container_mappings(root)
                    .into_iter()
                    .map(|mapping| mapping.pdu),
            );
        } else if pdu.kind == PduKind::Multiplexed {
            out.extend(
                comm.multiplexed_parts(root)
                    .into_iter()
                    .map(|part| part.part),
            );
        } else if pdu.kind == PduKind::Secured
            && let Some(payload) = comm.secured_payload(root)
        {
            out.push(payload);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn connector_ecu(path: &str) -> Option<&str> {
    let parts: Vec<&str> = path.split('/').collect();
    let index = parts
        .iter()
        .position(|part| *part == "ECU" || *part == "ECUs" || *part == "ECU_INSTANCES")?;
    parts
        .get(index + 1)
        .copied()
        .filter(|name| !name.is_empty())
}
