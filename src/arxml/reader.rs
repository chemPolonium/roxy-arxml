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

        for (_, node) in self.nodes("ECU-INSTANCE") {
            comm.ecus.push(Ecu {
                id: comm.ecus.len() as u32,
                name: short_name(node),
                networks: vec![],
            });
        }
        for (_, node) in self.nodes("CAN-CLUSTER") {
            // Vector writes the bit rate as SPEED, some tools as BAUDRATE.
            let baud = number(node, "BAUDRATE").or_else(|| number(node, "SPEED"));
            let data_rate = number(node, "CAN-FD-BAUDRATE")
                .map(|rate| rate as u64)
                .filter(|rate| *rate > 0);
            comm.networks.push(Network {
                id: comm.networks.len() as u32,
                name: short_name(node),
                cluster: match baud {
                    Some(baud) => format!("CAN, {} bit/s", baud as u32),
                    None => "CAN".into(),
                },
                medium: "CAN".into(),
                can_fd: data_rate.is_some(),
                data_rate,
                ecus: vec![],
            });
        }
        for (_, node) in self.nodes("ETHERNET-CLUSTER") {
            let speed = number(node, "SPEED").or_else(|| number(node, "BAUDRATE"));
            comm.networks.push(Network {
                id: comm.networks.len() as u32,
                name: short_name(node),
                cluster: match speed {
                    Some(speed) => format!("Ethernet, {} bit/s", speed as u64),
                    None => "Ethernet".into(),
                },
                medium: "Ethernet".into(),
                can_fd: false,
                data_rate: None,
                ecus: vec![],
            });
        }
        let mut frame_nodes = self.nodes("CAN-FRAME");
        frame_nodes.extend(self.nodes("ETHERNET-FRAME"));
        for (_, node) in &frame_nodes {
            let is_ethernet = node.has_tag_name("ETHERNET-FRAME");
            comm.frames.push(Frame {
                id: comm.frames.len() as u32,
                name: short_name(*node),
                can_id: 0,
                network: 0,
                pdu: u32::MAX,
                length: number(*node, "FRAME-LENGTH").unwrap_or_default() as u32,
                cycle_ms: None,
                extended: false,
                ethernet: is_ethernet.then(|| Self::read_ethernet_frame(*node)),
                senders: vec![],
            });
        }
        for (_, node) in self.nodes("I-SIGNAL-I-PDU") {
            comm.pdus.push(Pdu {
                id: comm.pdus.len() as u32,
                name: short_name(node),
                length: number(node, "LENGTH").unwrap_or_default() as u32,
                frame: None,
                sender: u32::MAX,
                senders: vec![],
                receivers: vec![],
                signals: vec![],
            });
        }

        let ecu_ids: HashMap<String, u32> = ids(&comm.ecus);
        let network_ids: HashMap<String, u32> = ids(&comm.networks);
        let frame_ids: HashMap<String, u32> = frame_nodes
            .iter()
            .enumerate()
            .map(|(index, (path, _))| (path.clone(), index as u32))
            .collect();
        let pdu_ids: HashMap<String, u32> = self
            .nodes("I-SIGNAL-I-PDU")
            .into_iter()
            .enumerate()
            .map(|(index, (path, _))| (path, index as u32))
            .collect();

        self.read_triggerings(&mut comm, &frame_ids, &network_ids, &ecu_ids);
        // The frame→PDU link has to exist before a PDU cycle is copied onto its frame.
        self.read_frame_pdus(&mut comm, &frame_ids, &pdu_ids);
        self.read_pdu_mappings(&mut comm, &pdu_ids);
        self.wire_directions(&mut comm, &pdu_ids, &ecu_ids);
        self.read_signals(&mut comm, &pdu_ids);
        self.read_signal_ports(&mut comm);
        self.read_signal_groups(&mut comm);

        for pdu in comm.pdus.iter_mut() {
            pdu.signals.sort();
            pdu.receivers.sort();
        }
        for ecu in comm.ecus.iter_mut() {
            let mut networks: Vec<u32> = self
                .ecu_networks
                .get(&ecu.id)
                .map(|set| set.iter().copied().collect())
                .unwrap_or_default();
            networks.sort();
            ecu.networks = networks;
        }
        for network in comm.networks.iter_mut() {
            network.ecus = comm
                .ecus
                .iter()
                .filter(|ecu| ecu.networks.contains(&network.id))
                .map(|ecu| ecu.id)
                .collect();
        }
        let grouped: std::collections::HashSet<u32> = comm
            .groups
            .iter()
            .flat_map(|group| group.signals.iter().copied())
            .collect();
        for signal in &mut comm.signals {
            if !grouped.contains(&signal.id) && signal.senders.is_empty() {
                if let Some(pdu) = comm.pdus.iter().find(|pdu| pdu.id == signal.pdu) {
                    signal.senders = pdu.senders.clone();
                }
            }
        }
        for group in &mut comm.groups {
            if group.senders.is_empty() {
                let mut senders = vec![];
                for signal_id in &group.signals {
                    let Some(signal) = comm.signals.iter().find(|signal| signal.id == *signal_id)
                    else {
                        continue;
                    };
                    let Some(pdu) = comm.pdus.iter().find(|pdu| pdu.id == signal.pdu) else {
                        continue;
                    };
                    for sender in &pdu.senders {
                        if !senders.contains(sender) {
                            senders.push(*sender);
                        }
                    }
                }
                group.senders = senders;
            }
        }
        for frame in comm.frames.iter_mut() {
            for pdu in comm.pdus.iter().filter(|pdu| pdu.frame == Some(frame.id)) {
                for sender in &pdu.senders {
                    if !frame.senders.contains(sender) {
                        frame.senders.push(*sender);
                    }
                }
            }
        }
        self.record_provenance(&comm);
        comm
    }

    /// Read the optional Ethernet frame type. AUTOSAR puts the type on the
    /// frame; destination MAC/VLAN belong to the connector/physical channel,
    /// not to the frame itself.
    fn read_ethernet_frame(node: Node) -> EthernetFrame {
        EthernetFrame {
            frame_type: child_text(node, "FRAME-TYPE")
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| "IEEE802.3".into()),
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
        for (path, node) in triggerings {
            let is_ethernet = node.has_tag_name("ETHERNET-FRAME-TRIGGERING");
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
            if !is_ethernet {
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
                Some(network) => frame.network = network,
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
            for port in references(node, "FRAME-PORT-REF") {
                if let (Some(ecu), Some(network)) = (
                    Reader::ecu_of_path(&port).and_then(|ecu| ecu_ids.get(ecu)),
                    network,
                ) {
                    self.ecu_networks.entry(*ecu).or_default().insert(network);
                }
            }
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
                if let Some(frame) = comm.frames.iter().position(|frame| frame.pdu == id) {
                    comm.frames[frame].cycle_ms = Some((cycle * 1000.0).round() as u32);
                }
            }
            for mapping in pdu
                .descendants()
                .filter(|child| child.has_tag_name("I-SIGNAL-TO-I-PDU-MAPPING"))
            {
                let Some(signal_path) = reference(mapping, "I-SIGNAL-REF") else {
                    continue;
                };
                if self.mappings.contains_key(&signal_path) {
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
                        pdu: id,
                        start_bit: number(mapping, "START-POSITION").unwrap_or_default() as u32,
                        big_endian: child_text(mapping, "PACKING-BYTE-ORDER").as_deref()
                            == Some("MOST-SIGNIFICANT-BYTE-FIRST"),
                    },
                );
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
        for (path, frame) in frame_nodes {
            let pdu_path = below(frame, "PDU-TO-FRAME-MAPPING")
                .and_then(|mapping| reference(mapping, "PDU-REF"))
                .or_else(|| {
                    // Some Ethernet descriptions use the generic PDU triggering.
                    frame
                        .descendants()
                        .find(|node| node.has_tag_name("PDU-TRIGGERING"))
                        .and_then(|trigger| reference(trigger, "I-PDU-REF"))
                });
            let frame_id = frame_ids.get(&path).copied().unwrap_or_default();
            match pdu_path.as_deref().and_then(|pdu| pdu_ids.get(pdu)) {
                Some(pdu_id) => {
                    comm.pdus[*pdu_id as usize].frame = Some(frame_id);
                    comm.frames[frame_id as usize].pdu = *pdu_id;
                }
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
                        "OUT" => {
                            let pdu = &mut comm.pdus[pdu as usize];
                            if pdu.sender == u32::MAX {
                                pdu.sender = ecu_id;
                            }
                            if !pdu.senders.contains(&ecu_id) {
                                pdu.senders.push(ecu_id);
                            }
                        }
                        "IN" if !comm.pdus[pdu as usize].receivers.contains(&ecu_id) => {
                            comm.pdus[pdu as usize].receivers.push(ecu_id)
                        }
                        "IN" => {}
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
