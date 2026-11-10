//! ASAM FIBEX 3.1.0 export for FlexRay clusters.
//!
//! Vector's CANoe and FIBEX Explorer validate FIBEX against the installed
//! `fibex4multiplatform.xsd`. The layout here follows that schema: top-level
//! CLUSTERS/CHANNELS/PDUS/FRAMES/SIGNALS collections, channel frame
//! triggerings, and codings under PROCESSING-INFORMATION.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::export::{escape, identifier};
use crate::model::{
    ByteOrder, Comm, FlexRayChannels, FlexRayCluster, Frame, NetworkId, PduId, Project, ReportKind,
    ReportLine,
};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FibexReport {
    pub stamp: String,
    pub path: Option<String>,
    pub network: String,
    pub frames: usize,
    pub pdus: usize,
    pub signals: usize,
    pub lines: Vec<ReportLine>,
}

impl FibexReport {
    pub fn blocked(&self) -> bool {
        self.lines
            .iter()
            .any(|line| line.kind == ReportKind::Blocked)
    }

    pub fn headline(&self) -> String {
        if self.blocked() {
            return "FIBEX not written: the FlexRay matrix is incomplete.".into();
        }
        format!(
            "Wrote {} frame(s), {} PDU(s) and {} signal(s) to {}",
            self.frames, self.pdus, self.signals, self.network
        )
    }
}

pub fn default_name(project: &str, network: &str) -> String {
    format!("{}_{}.xml", identifier(project), identifier(network))
}

fn id(prefix: &str, name: &str) -> String {
    let name = identifier(name);
    if name.is_empty() {
        format!("{prefix}_object")
    } else {
        format!("{prefix}_{name}")
    }
}

fn number(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn cluster_of(comm: &Comm, network: NetworkId) -> FlexRayCluster {
    comm.network(network)
        .and_then(|network| network.flexray.clone())
        .unwrap_or_default()
}

const MACROTICK_US: f64 = 5.0;

fn macrotick(value_us: u32) -> u32 {
    ((f64::from(value_us) / MACROTICK_US).round() as u32).max(1)
}

fn frame_channel(frame: &Frame, channel: FlexRayChannels) -> bool {
    frame
        .flexray
        .as_ref()
        .is_some_and(|schedule| match schedule.channel {
            FlexRayChannels::Ab => true,
            FlexRayChannels::A => channel == FlexRayChannels::A,
            FlexRayChannels::B => channel == FlexRayChannels::B,
        })
}

fn pdu_signals(comm: &Comm, pdu: PduId) -> Vec<crate::model::IsignalId> {
    comm.pdu_direct_signal_ids(pdu)
}

fn triggering_id(frame: &Frame, channel_name: &str) -> String {
    id("Triggering", &format!("{}_{channel_name}", frame.name))
}

fn controller_block(ecu_name: &str, micro_per_cycle: u32, key_slot: u16) -> String {
    format!(
        "        <fx:CONTROLLERS>\n          <fx:CONTROLLER ID=\"{}\" xsi:type=\"flexray:CONTROLLER-TYPE\">\n            <ho:SHORT-NAME>{ecu_name}_Controller</ho:SHORT-NAME>\n            <flexray:KEY-SLOT-USAGE><flexray:STARTUP-SYNC>{key_slot}</flexray:STARTUP-SYNC></flexray:KEY-SLOT-USAGE>\n            <flexray:MAX-DYNAMIC-PAYLOAD-LENGTH>127</flexray:MAX-DYNAMIC-PAYLOAD-LENGTH>\n            <flexray:CLUSTER-DRIFT-DAMPING>2</flexray:CLUSTER-DRIFT-DAMPING>\n            <flexray:DECODING-CORRECTION>48</flexray:DECODING-CORRECTION>\n            <flexray:LISTEN-TIMEOUT>401604</flexray:LISTEN-TIMEOUT>\n            <flexray:MAX-DRIFT>602</flexray:MAX-DRIFT>\n            <flexray:EXTERN-OFFSET-CORRECTION>0</flexray:EXTERN-OFFSET-CORRECTION>\n            <flexray:EXTERN-RATE-CORRECTION>0</flexray:EXTERN-RATE-CORRECTION>\n            <flexray:LATEST-TX>70</flexray:LATEST-TX>\n            <flexray:MICRO-PER-CYCLE>{micro_per_cycle}</flexray:MICRO-PER-CYCLE>\n            <flexray:OFFSET-CORRECTION-OUT>127</flexray:OFFSET-CORRECTION-OUT>\n            <flexray:RATE-CORRECTION-OUT>602</flexray:RATE-CORRECTION-OUT>\n            <flexray:SAMPLES-PER-MICROTICK>2</flexray:SAMPLES-PER-MICROTICK>\n            <flexray:DELAY-COMPENSATION-A>1</flexray:DELAY-COMPENSATION-A>\n            <flexray:DELAY-COMPENSATION-B>1</flexray:DELAY-COMPENSATION-B>\n            <flexray:WAKE-UP-PATTERN>33</flexray:WAKE-UP-PATTERN>\n            <flexray:ALLOW-HALT-DUE-TO-CLOCK>true</flexray:ALLOW-HALT-DUE-TO-CLOCK>\n            <flexray:ALLOW-PASSIVE-TO-ACTIVE>0</flexray:ALLOW-PASSIVE-TO-ACTIVE>\n            <flexray:ACCEPTED-STARTUP-RANGE>212</flexray:ACCEPTED-STARTUP-RANGE>\n            <flexray:MACRO-INITIAL-OFFSET-A>4</flexray:MACRO-INITIAL-OFFSET-A>\n            <flexray:MACRO-INITIAL-OFFSET-B>4</flexray:MACRO-INITIAL-OFFSET-B>\n            <flexray:MICRO-INITIAL-OFFSET-A>151</flexray:MICRO-INITIAL-OFFSET-A>\n            <flexray:MICRO-INITIAL-OFFSET-B>151</flexray:MICRO-INITIAL-OFFSET-B>\n            <flexray:SINGLE-SLOT-ENABLED>false</flexray:SINGLE-SLOT-ENABLED>\n            <flexray:MICROTICK>0.025</flexray:MICROTICK>\n          </fx:CONTROLLER>\n        </fx:CONTROLLERS>\n",
        escape(&id("Controller", ecu_name))
    )
}

pub fn fibex(project: &Project, requested: Option<NetworkId>) -> (String, FibexReport) {
    let comm = &project.comm;
    let network = requested
        .and_then(|id| comm.network(id).map(|network| (id, network)))
        .or_else(|| {
            comm.networks
                .iter()
                .find(|network| network.medium.eq_ignore_ascii_case("FlexRay"))
                .map(|network| (network.id, network))
        });
    let mut report = FibexReport {
        stamp: crate::stamp(),
        path: None,
        network: String::new(),
        frames: 0,
        pdus: 0,
        signals: 0,
        lines: vec![],
    };
    let Some((network_id, network)) = network else {
        report.lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-3410",
            None,
            "Network",
            "No FlexRay network is in the matrix, so no FIBEX can be written.",
        ));
        return (String::new(), report);
    };
    report.network = network.name.clone();
    let cluster = cluster_of(comm, network_id);
    let frames: Vec<Frame> = comm
        .frames
        .iter()
        .filter(|frame| frame.network == network_id)
        .cloned()
        .collect();
    // Overlapping or unreachable slots make the triggering set ambiguous, so
    // the file is not written; the matrix writer and `Problems` show the same
    // rows under the same codes.
    for issue in crate::model::flexray_schedule_issues(project) {
        if issue.network != network_id {
            continue;
        }
        report.lines.push(
            ReportLine::new(
                ReportKind::Blocked,
                issue.code,
                Some(issue.key),
                issue.subject,
                issue.reason,
            )
            .action(issue.action),
        );
    }
    if report.blocked() {
        return (String::new(), report);
    }
    if frames.is_empty() {
        report.lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3410",
            Some(crate::model::Key::new(
                crate::model::Kind::Network,
                network_id,
            )),
            format!("Network {}", network.name),
            "The FlexRay network has no frames; the FIBEX will contain the cluster only.",
        ));
    }
    let mut pdu_ids: BTreeSet<PduId> = BTreeSet::new();
    for frame in &frames {
        pdu_ids.extend(
            comm.frame_pdu_mappings
                .iter()
                .filter(|mapping| mapping.frame == frame.id)
                .map(|mapping| mapping.pdu),
        );
    }
    let pdus: Vec<_> = pdu_ids.iter().filter_map(|id| comm.pdu(*id)).collect();
    let mut signal_ids: BTreeSet<crate::model::IsignalId> = BTreeSet::new();
    for pdu in &pdus {
        signal_ids.extend(pdu_signals(comm, pdu.id));
    }
    let signals: Vec<_> = signal_ids
        .iter()
        .filter_map(|id| comm.signal(*id))
        .collect();
    report.pdus = pdus.len();
    report.signals = signals.len();
    report.frames = frames.len();

    // One coding per signal; a signal that appears in two PDUs keeps the coding
    // created for the first PDU it is seen in.
    let mut signal_codings: BTreeMap<crate::model::IsignalId, (String, String)> = BTreeMap::new();
    let mut coding_order: Vec<(String, crate::model::IsignalId)> = vec![];
    for pdu in &pdus {
        for signal_id in pdu_signals(comm, pdu.id) {
            if signal_codings.contains_key(&signal_id) {
                continue;
            }
            let Some(signal) = comm.signal(signal_id) else {
                continue;
            };
            let coding = id("Coding", &format!("{}_{}", pdu.name, signal.name));
            signal_codings.insert(signal_id, (coding.clone(), pdu.name.clone()));
            coding_order.push((coding, signal_id));
        }
    }

    let channel_ids = match cluster.channels {
        FlexRayChannels::Ab => vec![(FlexRayChannels::A, "A"), (FlexRayChannels::B, "B")],
        FlexRayChannels::A => vec![(FlexRayChannels::A, "A")],
        FlexRayChannels::B => vec![(FlexRayChannels::B, "B")],
    };
    let cluster_id = id("Cluster", &network.name);
    let static_slot_mt = macrotick(cluster.static_slot_length_us);
    let minislot_mt = macrotick(cluster.mini_slot_length_us);
    let symbol_mt = macrotick(cluster.symbol_window_us);
    let nit_mt = macrotick(cluster.nit_us);
    // ACTION-POINT-OFFSET (3) minus MINISLOT-ACTION-POINT-OFFSET (2) is the
    // one-macrotick action-point difference in FlexRay constraint 18.
    let macro_per_cycle = u32::from(cluster.static_slot_count) * static_slot_mt
        + u32::from(cluster.mini_slot_count) * minislot_mt
        + symbol_mt
        + nit_mt
        + 1;
    let cycle_us = macro_per_cycle * 5;
    let bit_us = 1_000_000.0 / f64::from(cluster.bit_rate.max(1));
    let micro_per_cycle = (f64::from(cycle_us) / 0.025).round() as u32;

    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<fx:FIBEX VERSION=\"3.1.0\" ");
    out.push_str("xmlns:fx=\"http://www.asam.net/xml/fbx\" ");
    out.push_str("xmlns:ho=\"http://www.asam.net/xml\" ");
    out.push_str("xmlns:flexray=\"http://www.asam.net/xml/fbx/flexray\" ");
    out.push_str("xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" ");
    out.push_str(
        "xsi:schemaLocation=\"http://www.asam.net/xml/fbx/all fibex4multiplatform.xsd\">\n",
    );
    out.push_str("  <fx:PROJECT ID=\"Project_Roxy\">\n");
    out.push_str("    <ho:SHORT-NAME>RoxyFlexRayProject</ho:SHORT-NAME>\n");
    out.push_str("    <ho:DESC>Generated by Roxy ARXML</ho:DESC>\n");
    out.push_str("  </fx:PROJECT>\n");
    out.push_str("  <fx:ELEMENTS>\n");

    // CLUSTERS
    out.push_str("    <fx:CLUSTERS>\n");
    out.push_str(&format!(
        "      <fx:CLUSTER ID=\"{}\" xsi:type=\"flexray:CLUSTER-TYPE\">\n        <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n        <fx:SPEED>{}</fx:SPEED>\n        <fx:IS-HIGH-LOW-BIT-ORDER>true</fx:IS-HIGH-LOW-BIT-ORDER>\n        <fx:BIT-COUNTING-POLICY>SAWTOOTH</fx:BIT-COUNTING-POLICY>\n        <fx:PROTOCOL xsi:type=\"flexray:PROTOCOL-TYPE\">FlexRay</fx:PROTOCOL>\n        <fx:PROTOCOL-VERSION>2.1</fx:PROTOCOL-VERSION>\n        <fx:CHANNEL-REFS>\n",
        escape(&cluster_id),
        escape(&network.name),
        cluster.bit_rate
    ));
    for (_, channel_name) in &channel_ids {
        let channel_id = id("Channel", &format!("{}_{channel_name}", network.name));
        let _ = writeln!(
            out,
            "          <fx:CHANNEL-REF ID-REF=\"{}\"/>",
            escape(&channel_id)
        );
    }
    out.push_str("        </fx:CHANNEL-REFS>\n");
    out.push_str("        <fx:MEDIUM>ELECTRICAL</fx:MEDIUM>\n");
    out.push_str("        <fx:MAX-FRAME-LENGTH>254</fx:MAX-FRAME-LENGTH>\n");
    let _ = writeln!(
        out,
        "        <flexray:COLD-START-ATTEMPTS>{}</flexray:COLD-START-ATTEMPTS>",
        cluster.coldstart_attempts.clamp(2, 31)
    );
    out.push_str("        <flexray:ACTION-POINT-OFFSET>3</flexray:ACTION-POINT-OFFSET>\n");
    out.push_str("        <flexray:DYNAMIC-SLOT-IDLE-PHASE>1</flexray:DYNAMIC-SLOT-IDLE-PHASE>\n");
    let _ = writeln!(
        out,
        "        <flexray:MINISLOT>{minislot_mt}</flexray:MINISLOT>"
    );
    out.push_str(
        "        <flexray:MINISLOT-ACTION-POINT-OFFSET>2</flexray:MINISLOT-ACTION-POINT-OFFSET>\n",
    );
    let _ = writeln!(out, "        <flexray:N-I-T>{nit_mt}</flexray:N-I-T>");
    out.push_str("        <flexray:SAMPLE-CLOCK-PERIOD>0.0125</flexray:SAMPLE-CLOCK-PERIOD>\n");
    let _ = writeln!(
        out,
        "        <flexray:STATIC-SLOT>{static_slot_mt}</flexray:STATIC-SLOT>"
    );
    let _ = writeln!(
        out,
        "        <flexray:SYMBOL-WINDOW>{symbol_mt}</flexray:SYMBOL-WINDOW>"
    );
    out.push_str("        <flexray:T-S-S-TRANSMITTER>9</flexray:T-S-S-TRANSMITTER>\n");
    out.push_str("        <flexray:WAKE-UP>\n");
    out.push_str("          <flexray:WAKE-UP-SYMBOL-RX-IDLE>59</flexray:WAKE-UP-SYMBOL-RX-IDLE>\n");
    out.push_str("          <flexray:WAKE-UP-SYMBOL-RX-LOW>50</flexray:WAKE-UP-SYMBOL-RX-LOW>\n");
    out.push_str(
        "          <flexray:WAKE-UP-SYMBOL-RX-WINDOW>301</flexray:WAKE-UP-SYMBOL-RX-WINDOW>\n",
    );
    out.push_str(
        "          <flexray:WAKE-UP-SYMBOL-TX-IDLE>180</flexray:WAKE-UP-SYMBOL-TX-IDLE>\n",
    );
    out.push_str("          <flexray:WAKE-UP-SYMBOL-TX-LOW>60</flexray:WAKE-UP-SYMBOL-TX-LOW>\n");
    out.push_str("        </flexray:WAKE-UP>\n");
    out.push_str("        <flexray:LISTEN-NOISE>2</flexray:LISTEN-NOISE>\n");
    let _ = writeln!(
        out,
        "        <flexray:MACRO-PER-CYCLE>{macro_per_cycle}</flexray:MACRO-PER-CYCLE>"
    );
    let _ = writeln!(
        out,
        "        <flexray:MACROTICK>{MACROTICK_US}</flexray:MACROTICK>"
    );
    out.push_str(
        "        <flexray:MAX-INITIALIZATION-ERROR>2.648</flexray:MAX-INITIALIZATION-ERROR>\n",
    );
    out.push_str("        <flexray:MAX-WITHOUT-CLOCK-CORRECTION-FATAL>2</flexray:MAX-WITHOUT-CLOCK-CORRECTION-FATAL>\n");
    out.push_str("        <flexray:MAX-WITHOUT-CLOCK-CORRECTION-PASSIVE>2</flexray:MAX-WITHOUT-CLOCK-CORRECTION-PASSIVE>\n");
    out.push_str("        <flexray:NETWORK-MANAGEMENT-VECTOR-LENGTH>0</flexray:NETWORK-MANAGEMENT-VECTOR-LENGTH>\n");
    let _ = writeln!(
        out,
        "        <flexray:NUMBER-OF-MINISLOTS>{}</flexray:NUMBER-OF-MINISLOTS>",
        cluster.mini_slot_count
    );
    let _ = writeln!(
        out,
        "        <flexray:NUMBER-OF-STATIC-SLOTS>{}</flexray:NUMBER-OF-STATIC-SLOTS>",
        cluster.static_slot_count
    );
    out.push_str(
        "        <flexray:OFFSET-CORRECTION-START>997</flexray:OFFSET-CORRECTION-START>\n",
    );
    let _ = writeln!(
        out,
        "        <flexray:PAYLOAD-LENGTH-STATIC>{}</flexray:PAYLOAD-LENGTH-STATIC>",
        cluster.payload_length_static
    );
    out.push_str("        <flexray:SYNC-NODE-MAX>15</flexray:SYNC-NODE-MAX>\n");
    out.push_str("        <flexray:CAS-RX-LOW-MAX>87</flexray:CAS-RX-LOW-MAX>\n");
    let _ = writeln!(out, "        <flexray:BIT>{}</flexray:BIT>", number(bit_us));
    let _ = writeln!(out, "        <flexray:CYCLE>{cycle_us}</flexray:CYCLE>");
    out.push_str("        <flexray:CLUSTER-DRIFT-DAMPING>2</flexray:CLUSTER-DRIFT-DAMPING>\n");
    out.push_str("      </fx:CLUSTER>\n    </fx:CLUSTERS>\n");

    // CHANNELS
    out.push_str("    <fx:CHANNELS>\n");
    for (channel, channel_name) in &channel_ids {
        let channel_id = id("Channel", &format!("{}_{channel_name}", network.name));
        out.push_str(&format!(
            "      <fx:CHANNEL ID=\"{}\" xsi:type=\"flexray:CHANNEL-TYPE\">\n        <ho:SHORT-NAME>Channel_{channel_name}</ho:SHORT-NAME>\n        <fx:FRAME-TRIGGERINGS>\n",
            escape(&channel_id)
        ));
        for frame in &frames {
            if !frame_channel(frame, *channel) {
                continue;
            }
            let Some(schedule) = &frame.flexray else {
                continue;
            };
            out.push_str(&format!(
                "          <fx:FRAME-TRIGGERING ID=\"{}\">\n            <fx:TIMINGS>\n              <fx:ABSOLUTELY-SCHEDULED-TIMING>\n                <fx:SLOT-ID>{}</fx:SLOT-ID>\n                <fx:BASE-CYCLE>{}</fx:BASE-CYCLE>\n                <fx:CYCLE-REPETITION>{}</fx:CYCLE-REPETITION>\n              </fx:ABSOLUTELY-SCHEDULED-TIMING>\n            </fx:TIMINGS>\n            <fx:FRAME-REF ID-REF=\"{}\"/>\n          </fx:FRAME-TRIGGERING>\n",
                escape(&triggering_id(frame, channel_name)),
                schedule.slot_id,
                schedule.base_cycle,
                schedule.cycle_repetition,
                escape(&id("Frame", &frame.name))
            ));
        }
        out.push_str("        </fx:FRAME-TRIGGERINGS>\n");
        let _ = writeln!(
            out,
            "        <flexray:FLEXRAY-CHANNEL-NAME>{channel_name}</flexray:FLEXRAY-CHANNEL-NAME>"
        );
        out.push_str("      </fx:CHANNEL>\n");
    }
    out.push_str("    </fx:CHANNELS>\n");

    // ECUS
    out.push_str("    <fx:ECUS>\n");
    for (ecu_index, ecu_id) in comm.ecus_of_network(network_id).into_iter().enumerate() {
        let Some(ecu) = comm.ecu(ecu_id) else {
            continue;
        };
        let ecu_name = &ecu.name;
        let key_slot = 15u16.saturating_add(ecu_index as u16) % cluster.static_slot_count.max(2);
        out.push_str(&format!(
            "      <fx:ECU ID=\"{}\">\n        <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n",
            escape(&id("ECU", ecu_name)),
            escape(ecu_name)
        ));
        out.push_str(&controller_block(ecu_name, micro_per_cycle, key_slot));
        out.push_str("        <fx:CONNECTORS>\n");
        for (channel, channel_name) in &channel_ids {
            let channel_id = id("Channel", &format!("{}_{channel_name}", network.name));
            let connector_id = id("Connector", &format!("{ecu_name}_{channel_name}"));
            let mut inputs = String::new();
            let mut outputs = String::new();
            for frame in &frames {
                if !frame_channel(frame, *channel) {
                    continue;
                }
                let senders = comm.frame_senders(frame.id);
                let receivers = comm.frame_receivers(frame.id);
                let trigger = triggering_id(frame, channel_name);
                if senders.contains(&ecu.id) {
                    let _ = writeln!(
                        outputs,
                        "              <fx:OUTPUT-PORT ID=\"{}\"><fx:FRAME-TRIGGERING-REF ID-REF=\"{}\"/><fx:COMPLETE-FRAME/></fx:OUTPUT-PORT>",
                        escape(&id(
                            "Port",
                            &format!("{ecu_name}_{channel_name}_{}", frame.name)
                        )),
                        escape(&trigger)
                    );
                } else if receivers.contains(&ecu.id) {
                    let _ = writeln!(
                        inputs,
                        "              <fx:INPUT-PORT ID=\"{}\"><fx:FRAME-TRIGGERING-REF ID-REF=\"{}\"/><fx:COMPLETE-FRAME/></fx:INPUT-PORT>",
                        escape(&id(
                            "Port",
                            &format!("{ecu_name}_{channel_name}_{}", frame.name)
                        )),
                        escape(&trigger)
                    );
                }
            }
            out.push_str(&format!(
                "          <fx:CONNECTOR ID=\"{}\" xsi:type=\"flexray:CONNECTOR-TYPE\">\n            <fx:CHANNEL-REF ID-REF=\"{}\"/>\n            <fx:CONTROLLER-REF ID-REF=\"{}\"/>\n",
                escape(&connector_id),
                escape(&channel_id),
                escape(&id("Controller", ecu_name))
            ));
            if !inputs.is_empty() {
                let _ = write!(
                    out,
                    "            <fx:INPUTS>\n{}            </fx:INPUTS>\n",
                    inputs
                );
            }
            if !outputs.is_empty() {
                let _ = write!(
                    out,
                    "            <fx:OUTPUTS>\n{}            </fx:OUTPUTS>\n",
                    outputs
                );
            }
            let wake_up = *channel == FlexRayChannels::A || cluster.channels == FlexRayChannels::B;
            let _ = writeln!(
                out,
                "            <flexray:WAKE-UP-CHANNEL>{wake_up}</flexray:WAKE-UP-CHANNEL>\n          </fx:CONNECTOR>"
            );
        }
        out.push_str("        </fx:CONNECTORS>\n      </fx:ECU>\n");
    }
    out.push_str("    </fx:ECUS>\n");

    // PDUS
    out.push_str("    <fx:PDUS>\n");
    for pdu in &pdus {
        out.push_str(&format!(
            "      <fx:PDU ID=\"{}\">\n        <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n        <fx:BYTE-LENGTH>{}</fx:BYTE-LENGTH>\n        <fx:PDU-TYPE>APPLICATION</fx:PDU-TYPE>\n",
            escape(&id("Pdu", &pdu.name)),
            escape(&pdu.name),
            pdu.length
        ));
        let signals = pdu_signals(comm, pdu.id);
        if !signals.is_empty() {
            out.push_str("        <fx:SIGNAL-INSTANCES>\n");
            for (index, signal_id) in signals.iter().enumerate() {
                let Some(signal) = comm.signal(*signal_id) else {
                    continue;
                };
                let mapping = comm.isignal_pdu_mapping(signal.id);
                let start = mapping.map(|mapping| mapping.start_bit).unwrap_or(0);
                let order = mapping
                    .map(|mapping| mapping.byte_order)
                    .unwrap_or(ByteOrder::LeastSignificantFirst);
                out.push_str(&format!(
                    "          <fx:SIGNAL-INSTANCE ID=\"{}\">\n            <fx:BIT-POSITION>{start}</fx:BIT-POSITION>\n            <fx:IS-HIGH-LOW-BYTE-ORDER>{}</fx:IS-HIGH-LOW-BYTE-ORDER>\n            <fx:SIGNAL-REF ID-REF=\"{}\"/>\n          </fx:SIGNAL-INSTANCE>\n",
                    escape(&id("SignalInstance", &format!("{}_{index}", pdu.name))),
                    order == ByteOrder::MostSignificantFirst,
                    escape(&id("Signal", &signal.name))
                ));
            }
            out.push_str("        </fx:SIGNAL-INSTANCES>\n");
        }
        out.push_str("      </fx:PDU>\n");
    }
    out.push_str("    </fx:PDUS>\n");

    // FRAMES
    out.push_str("    <fx:FRAMES>\n");
    for frame in &frames {
        out.push_str(&format!(
            "      <fx:FRAME ID=\"{}\">\n        <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n        <fx:BYTE-LENGTH>{}</fx:BYTE-LENGTH>\n        <fx:FRAME-TYPE>APPLICATION</fx:FRAME-TYPE>\n",
            escape(&id("Frame", &frame.name)),
            escape(&frame.name),
            frame.length
        ));
        let mappings: Vec<_> = comm
            .frame_pdu_mappings
            .iter()
            .filter(|mapping| mapping.frame == frame.id)
            .collect();
        if !mappings.is_empty() {
            out.push_str("        <fx:PDU-INSTANCES>\n");
            for (index, mapping) in mappings.iter().enumerate() {
                let Some(pdu) = comm.pdu(mapping.pdu) else {
                    continue;
                };
                out.push_str(&format!(
                    "          <fx:PDU-INSTANCE ID=\"{}\">\n            <fx:PDU-REF ID-REF=\"{}\"/>\n            <fx:BIT-POSITION>{}</fx:BIT-POSITION>\n            <fx:IS-HIGH-LOW-BYTE-ORDER>{}</fx:IS-HIGH-LOW-BYTE-ORDER>\n          </fx:PDU-INSTANCE>\n",
                    escape(&id("PduInstance", &format!("{}_{index}", frame.name))),
                    escape(&id("Pdu", &pdu.name)),
                    mapping.start_position,
                    mapping.byte_order == ByteOrder::MostSignificantFirst
                ));
            }
            out.push_str("        </fx:PDU-INSTANCES>\n");
        }
        out.push_str("      </fx:FRAME>\n");
    }
    out.push_str("    </fx:FRAMES>\n");

    // SIGNALS
    out.push_str("    <fx:SIGNALS>\n");
    for signal in &signals {
        let Some((coding, _)) = signal_codings.get(&signal.id) else {
            continue;
        };
        out.push_str(&format!(
            "      <fx:SIGNAL ID=\"{}\">\n        <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n        <fx:CODING-REF ID-REF=\"{}\"/>\n      </fx:SIGNAL>\n",
            escape(&id("Signal", &signal.name)),
            escape(&signal.name),
            escape(coding)
        ));
    }
    out.push_str("    </fx:SIGNALS>\n");
    out.push_str("  </fx:ELEMENTS>\n");

    // CODINGS
    out.push_str("  <fx:PROCESSING-INFORMATION>\n    <fx:CODINGS>\n");
    for (coding, signal_id) in &coding_order {
        let Some(signal) = comm.signal(*signal_id) else {
            continue;
        };
        let base = match signal.length {
            0..=8 => "A_UINT8",
            9..=16 => "A_UINT16",
            17..=32 => "A_UINT32",
            _ => "A_UINT64",
        };
        out.push_str(&format!(
            "      <fx:CODING ID=\"{}\">\n        <ho:SHORT-NAME>{}_Coding</ho:SHORT-NAME>\n        <ho:CODED-TYPE ho:BASE-DATA-TYPE=\"{base}\" CATEGORY=\"STANDARD-LENGTH-TYPE\">\n          <ho:BIT-LENGTH>{}</ho:BIT-LENGTH>\n        </ho:CODED-TYPE>\n        <ho:COMPU-METHODS>\n          <ho:COMPU-METHOD>\n            <ho:SHORT-NAME>{}_Linear</ho:SHORT-NAME>\n            <ho:CATEGORY>LINEAR</ho:CATEGORY>\n            <ho:COMPU-INTERNAL-TO-PHYS>\n              <ho:COMPU-SCALES>\n                <ho:COMPU-SCALE>\n                  <ho:COMPU-RATIONAL-COEFFS>\n                    <ho:COMPU-NUMERATOR>\n                      <ho:V>{}</ho:V>\n                      <ho:V>{}</ho:V>\n                    </ho:COMPU-NUMERATOR>\n                    <ho:COMPU-DENOMINATOR>\n                      <ho:V>1</ho:V>\n                    </ho:COMPU-DENOMINATOR>\n                  </ho:COMPU-RATIONAL-COEFFS>\n                </ho:COMPU-SCALE>\n              </ho:COMPU-SCALES>\n            </ho:COMPU-INTERNAL-TO-PHYS>\n          </ho:COMPU-METHOD>\n        </ho:COMPU-METHODS>\n      </fx:CODING>\n",
            escape(coding),
            escape(&signal.name),
            signal.length,
            escape(coding),
            number(signal.offset),
            number(signal.factor)
        ));
    }
    out.push_str("    </fx:CODINGS>\n  </fx:PROCESSING-INFORMATION>\n");
    out.push_str("</fx:FIBEX>\n");
    (out, report)
}
