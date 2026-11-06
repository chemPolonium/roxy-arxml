//! ASAM FIBEX 3.1.1 export for FlexRay clusters.
//!
//! CANoe's classic FlexRay database is FIBEX, not DBC. The writer emits the
//! static segment, cycle-multiplexed frame triggerings, PDUs, signals, codings
//! and controllers. Dynamic-segment frames are reported instead of being
//! silently written as static slots.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::export::{escape, identifier};
use crate::model::{
    ByteOrder, Comm, FlexRayChannels, FlexRayCluster, Frame, FrameId, NetworkId, PduId, Project,
    ReportKind, ReportLine,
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
    format!("{}_{}.fibex", identifier(project), identifier(network))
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

/// Microseconds per macro tick used for the FIBEX cluster parameters. A 5 µs
/// macro tick keeps the common 5 ms / 10 Mbit/s layout exact.
const MACROTICK_US: f64 = 5.0;

fn macrotick(value_us: u32) -> u32 {
    ((f64::from(value_us) / MACROTICK_US).round() as u32).max(1)
}

fn frame_channel(frame: &Frame, channel: FlexRayChannels) -> bool {
    frame
        .flexray
        .as_ref()
        .map(|schedule| match schedule.channel {
            FlexRayChannels::Ab => true,
            FlexRayChannels::A => channel == FlexRayChannels::A,
            FlexRayChannels::B => channel == FlexRayChannels::B,
        })
        .unwrap_or(false)
}

fn frame_pdus(comm: &Comm, frame: FrameId) -> Vec<PduId> {
    comm.frame_pdu_mappings
        .iter()
        .filter(|mapping| mapping.frame == frame)
        .map(|mapping| mapping.pdu)
        .collect()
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
        pdu_ids.extend(frame_pdus(comm, frame.id));
    }
    let pdus: Vec<_> = pdu_ids.iter().filter_map(|id| comm.pdu(*id)).collect();
    let mut signal_ids: BTreeSet<crate::model::IsignalId> = BTreeSet::new();
    for pdu in &pdus {
        signal_ids.extend(comm.pdu_direct_signal_ids(pdu.id));
    }
    let signals: Vec<_> = signal_ids
        .iter()
        .filter_map(|id| comm.signal(*id))
        .collect();
    report.pdus = pdus.len();
    report.signals = signals.len();
    report.frames = frames.len();

    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<fx:FIBEX VERSION=\"3.1.1\" ");
    out.push_str("xmlns:fx=\"http://www.asam.net/xml/fbx\" ");
    out.push_str("xmlns:ho=\"http://www.asam.net/xml\" ");
    out.push_str("xmlns:fr=\"http://www.asam.net/xml/fbx/flexray\" ");
    out.push_str("xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" ");
    out.push_str("xsi:schemaLocation=\"http://www.asam.net/xml/fbx fibex.xsd\">\n");
    out.push_str("  <fx:PROJECT ID=\"PROJ_roxy\">\n");
    out.push_str("    <ho:SHORT-NAME>RoxyFibexProject</ho:SHORT-NAME>\n");
    out.push_str("    <fx:DESC>Generated by Roxy ARXML</fx:DESC>\n");
    out.push_str("    <fx:CONTROLLERS>\n");
    for ecu in comm.ecus_of_network(network_id) {
        if let Some(ecu) = comm.ecu(ecu) {
            out.push_str(&format!(
                "      <ho:CONTROLLER ID=\"{}\">\n        <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n      </ho:CONTROLLER>\n",
                escape(&id("ECU", &ecu.name)),
                escape(&ecu.name)
            ));
        }
    }
    out.push_str("    </fx:CONTROLLERS>\n");
    out.push_str("    <fx:FEATURES>\n      <fx:PROTOCOLS>\n        <fx:PROTOCOL>FRING</fx:PROTOCOL>\n      </fx:PROTOCOLS>\n    </fx:FEATURES>\n");
    out.push_str("  </fx:PROJECT>\n  <fx:ELEMENTS>\n");

    // CLUSTER
    let cluster_id = id("CLUSTER", &network.name);
    out.push_str(&format!(
        "    <fx:CLUSTER ID=\"{}\">\n      <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n",
        escape(&cluster_id),
        escape(&network.name)
    ));
    out.push_str("      <fx:PROTOCOL VERSION=\"2005\">FRING</fx:PROTOCOL>\n");
    out.push_str(&format!(
        "      <fx:SPEED>{}</fx:SPEED>\n",
        cluster.bit_rate / 1000
    ));
    out.push_str(&format!(
        "      <fx:COMMUNICATION-PATTERN>\n        <fx:CYCLE>MULTIPLIED</fx:CYCLE>\n        <fx:CYCLE-TIME-ms>{}</fx:CYCLE-TIME-ms>\n      </fx:COMMUNICATION-PATTERN>\n",
        number(f64::from(cluster.cycle_length_us) / 1000.0)
    ));
    out.push_str(&format!(
        "      <fx:COLDSTART-ATTEMPTS>{}</fx:COLDSTART-ATTEMPTS>\n",
        cluster.coldstart_attempts
    ));
    out.push_str("      <fx:ACTION-POINT-OFFSET>3</fx:ACTION-POINT-OFFSET>\n");
    out.push_str("      <fx:MINISLOT-ACTION-POINT-OFFSET>2</fx:MINISLOT-ACTION-POINT-OFFSET>\n");
    out.push_str("      <fx:DYNAMIC-SLOT-IDLE-PHASE>0</fx:DYNAMIC-SLOT-IDLE-PHASE>\n");
    out.push_str(&format!(
        "      <fx:MACROTICK-DURATION>{}</fx:MACROTICK-DURATION>\n",
        number(MACROTICK_US / 1000.0)
    ));
    out.push_str(&format!(
        "      <fr:MACRO-PER-CYCLE>{}</fr:MACRO-PER-CYCLE>\n",
        ((f64::from(cluster.cycle_length_us) / MACROTICK_US).round() as u32).max(1)
    ));
    out.push_str("      <fx:MINOR-VERSION>3</fx:MINOR-VERSION>\n");
    out.push_str(&format!(
        "      <fx:NETWORK-IDLE-TIME>{}</fx:NETWORK-IDLE-TIME>\n",
        macrotick(cluster.nit_us)
    ));
    out.push_str(&format!(
        "      <fx:NUMBER-OF-MINISLOTS>{}</fx:NUMBER-OF-MINISLOTS>\n",
        cluster.mini_slot_count
    ));
    out.push_str(&format!(
        "      <fx:NUMBER-OF-STATIC-SLOTS>{}</fx:NUMBER-OF-STATIC-SLOTS>\n",
        cluster.static_slot_count
    ));
    out.push_str(&format!(
        "      <fx:MINISLOT-DURATION>{}</fx:MINISLOT-DURATION>\n",
        macrotick(cluster.mini_slot_length_us)
    ));
    out.push_str(&format!(
        "      <fx:STATIC-SLOT-DURATION>{}</fx:STATIC-SLOT-DURATION>\n",
        macrotick(cluster.static_slot_length_us)
    ));
    out.push_str(&format!(
        "      <fx:SYMBOL-WINDOW>{}</fx:SYMBOL-WINDOW>\n",
        macrotick(cluster.symbol_window_us)
    ));
    out.push_str("      <fx:SYMBOL-WINDOW-IDLE-PHASE>0</fx:SYMBOL-WINDOW-IDLE-PHASE>\n");
    out.push_str("      <fx:OFFSET-CORRECTION-START>0</fx:OFFSET-CORRECTION-START>\n");
    out.push_str("      <fx:CHANNELS>\n");

    let channels = match cluster.channels {
        FlexRayChannels::Ab => vec![FlexRayChannels::A, FlexRayChannels::B],
        channel => vec![channel],
    };
    for channel in channels {
        let channel_name = if channel == FlexRayChannels::A {
            "A"
        } else {
            "B"
        };
        let channel_id = id("CHANNEL", &format!("{}_{channel_name}", network.name));
        out.push_str(&format!(
            "        <fx:CHANNEL ID=\"{}\">\n          <ho:SHORT-NAME>Channel{channel_name}</ho:SHORT-NAME>\n          <fx:STATIC-PART>\n            <fx:SLOTS>\n",
            escape(&channel_id)
        ));
        let mut slots: BTreeMap<u16, Vec<&Frame>> = BTreeMap::new();
        for frame in &frames {
            let Some(schedule) = &frame.flexray else {
                continue;
            };
            if schedule.slot_id <= cluster.static_slot_count && frame_channel(frame, channel) {
                slots.entry(schedule.slot_id).or_default().push(frame);
            }
        }
        for (slot_id, slot_frames) in slots {
            out.push_str(&format!(
                "              <fx:SLOT ID=\"{}\">\n                <ho:SHORT-NAME>StaticSlot{slot_id}</ho:SHORT-NAME>\n                <fx:SLOT-ID>{slot_id}</fx:SLOT-ID>\n                <fx:FRAME-TRIGGERINGS>\n",
                escape(&id(&channel_id, &format!("Slot{slot_id}")))
            ));
            for frame in slot_frames {
                let Some(schedule) = &frame.flexray else {
                    continue;
                };
                out.push_str(&format!(
                    "                  <fx:FRAME-TRIGGERING ID=\"{}\">\n                    <fx:TIMINGS>\n                      <fx:CYCLE-REPETITION>{}</fx:CYCLE-REPETITION>\n                      <fx:BASE-CYCLE>{}</fx:BASE-CYCLE>\n                    </fx:TIMINGS>\n                    <fx:FRAME-REF REF-TYPE=\"fx:FRAME-TYPE\" ID-REF=\"{}\"/>\n                  </fx:FRAME-TRIGGERING>\n",
                    escape(&id("FT", &format!("{}_{channel_name}", frame.name))),
                    schedule.cycle_repetition,
                    schedule.base_cycle,
                    escape(&id("FRAME", &frame.name))
                ));
            }
            out.push_str("                </fx:FRAME-TRIGGERINGS>\n              </fx:SLOT>\n");
        }
        out.push_str("            </fx:SLOTS>\n          </fx:STATIC-PART>\n");
        let dynamic_frames: Vec<&Frame> = frames
            .iter()
            .filter(|frame| {
                frame
                    .flexray
                    .as_ref()
                    .is_some_and(|schedule| schedule.slot_id > cluster.static_slot_count)
                    && frame_channel(frame, channel)
            })
            .collect();
        if !dynamic_frames.is_empty() {
            out.push_str("          <fx:FRAME-TRIGGERINGS>\n");
            for frame in dynamic_frames {
                let Some(schedule) = &frame.flexray else {
                    continue;
                };
                out.push_str(&format!(
                    "            <fx:FRAME-TRIGGERING ID=\"{}\">\n              <fx:TIMINGS>\n                <fx:ABSOLUTELY-SCHEDULED-TIMING>\n                  <fx:SLOT-ID>{}</fx:SLOT-ID>\n                  <fx:BASE-CYCLE>{}</fx:BASE-CYCLE>\n                  <fx:CYCLE-REPETITION>{}</fx:CYCLE-REPETITION>\n                </fx:ABSOLUTELY-SCHEDULED-TIMING>\n              </fx:TIMINGS>\n              <fx:FRAME-REF REF-TYPE=\"fx:FRAME-TYPE\" ID-REF=\"{}\"/>\n            </fx:FRAME-TRIGGERING>\n",
                    escape(&id("FT", &format!("{}_{channel_name}_Dynamic", frame.name))),
                    schedule.slot_id,
                    schedule.base_cycle,
                    schedule.cycle_repetition,
                    escape(&id("FRAME", &frame.name))
                ));
            }
            out.push_str("          </fx:FRAME-TRIGGERINGS>\n");
        }
        out.push_str("        </fx:CHANNEL>\n");
    }
    out.push_str("      </fx:CHANNELS>\n    </fx:CLUSTER>\n");

    // CODING / SIGNAL
    let mut codings = HashSet::new();
    for pdu in &pdus {
        for signal_id in comm.pdu_direct_signal_ids(pdu.id) {
            let Some(signal) = comm.signal(signal_id) else {
                continue;
            };
            let coding_id = id("CODING", &format!("{}_{}", pdu.name, signal.name));
            if !codings.insert(coding_id.clone()) {
                continue;
            }
            let unit_block = signal
                .unit
                .as_deref()
                .filter(|unit| !unit.trim().is_empty())
                .map(|unit| {
                    format!(
                        "<ho:FUNCTION-CHANNEL>\n              <ho:UNIT>\n                <ho:DISPLAY-NAME>{}</ho:DISPLAY-NAME>\n              </ho:UNIT>\n            </ho:FUNCTION-CHANNEL>\n",
                        escape(unit)
                    )
                })
                .unwrap_or_default();
            out.push_str(&format!(
                "    <ho:CODING ID=\"{}\">\n      <ho:SHORT-NAME>{}_Coding</ho:SHORT-NAME>\n      <ho:CODED-TYPE>\n        <ho:BIT-LENGTH>{}</ho:BIT-LENGTH>\n        <ho:SIGN-CONVENTION>{}</ho:SIGN-CONVENTION>\n      </ho:CODED-TYPE>\n      <ho:COMPU-METHOD>\n        <ho:SCALES>\n          <ho:SCALE>\n            <ho:LOWER-LIMIT>{}</ho:LOWER-LIMIT>\n            <ho:UPPER-LIMIT>{}</ho:UPPER-LIMIT>\n            <ho:COMPU>\n              <ho:COMPU-RATIONAL-COEFFS>\n                <ho:COMPU-NUMERATOR>\n                  <ho:V>{}</ho:V>\n                  <ho:V>{}</ho:V>\n                </ho:COMPU-NUMERATOR>\n                <ho:COMPU-DENOMINATOR>\n                  <ho:V>1</ho:V>\n                </ho:COMPU-DENOMINATOR>\n              </ho:COMPU-RATIONAL-COEFFS>\n            </ho:COMPU>\n            {}          </ho:SCALE>\n",
                escape(&coding_id),
                escape(&signal.name),
                signal.length,
                if signal.signed { "TWOS-COMPLEMENT" } else { "UNSIGNED" },
                number(signal.min.unwrap_or(0.0)),
                number(signal.max.unwrap_or(0.0)),
                number(signal.offset),
                number(signal.factor),
                unit_block
            ));
            for (value, label) in &signal.values {
                out.push_str(&format!(
                    "          <ho:SCALE>\n            <ho:LOWER-LIMIT>{value}</ho:LOWER-LIMIT>\n            <ho:UPPER-LIMIT>{value}</ho:UPPER-LIMIT>\n            <ho:COMPU>\n              <ho:COMPU-CONST>\n                <ho:VT>{}</ho:VT>\n              </ho:COMPU-CONST>\n            </ho:COMPU>\n          </ho:SCALE>\n",
                    escape(label)
                ));
            }
            out.push_str("        </ho:SCALES>\n        <ho:COMPU-DEFAULT-VALUE>0</ho:COMPU-DEFAULT-VALUE>\n      </ho:COMPU-METHOD>\n    </ho:CODING>\n");
        }
    }
    for pdu in &pdus {
        for signal_id in comm.pdu_direct_signal_ids(pdu.id) {
            let Some(signal) = comm.signal(signal_id) else {
                continue;
            };
            out.push_str(&format!(
                "    <ho:SIGNAL ID=\"{}\">\n      <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n      <ho:CODING-REF REF-TYPE=\"ho:CODING-TYPE\" ID-REF=\"{}\"/>\n    </ho:SIGNAL>\n",
                escape(&id("SIGNAL", &signal.name)),
                escape(&signal.name),
                escape(&id("CODING", &format!("{}_{}", pdu.name, signal.name)))
            ));
        }
    }

    // PDU
    for pdu in &pdus {
        let dynamic = frames.iter().any(|frame| {
            frame_pdus(comm, frame.id).contains(&pdu.id)
                && frame
                    .flexray
                    .as_ref()
                    .is_some_and(|schedule| schedule.slot_id > cluster.static_slot_count)
        });
        out.push_str(&format!(
            "    <fx:PDU ID=\"{}\">\n      <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n      <fx:PDU-TYPE>{}</fx:PDU-TYPE>\n      <fx:PDU-LENGTH>{}</fx:PDU-LENGTH>\n",
            escape(&id("PDU", &pdu.name)),
            escape(&pdu.name),
            if dynamic { "DYNAMIC-PDU" } else { "STATIC-PDU" },
            pdu.length
        ));
        let signal_ids = comm.pdu_direct_signal_ids(pdu.id);
        if !signal_ids.is_empty() {
            out.push_str("      <fx:SIGNAL-INSTANCES>\n");
            for signal_id in signal_ids {
                let Some(signal) = comm.signal(signal_id) else {
                    continue;
                };
                let mapping = comm.isignal_pdu_mapping(signal.id);
                let start = mapping.map(|mapping| mapping.start_bit).unwrap_or(0);
                let order = mapping
                    .map(|mapping| mapping.byte_order)
                    .unwrap_or(ByteOrder::LeastSignificantFirst);
                out.push_str(&format!(
                    "        <fx:SIGNAL-INSTANCE ID=\"{}\">\n          <fx:SIGNAL-REF REF-TYPE=\"ho:SIGNAL-TYPE\" ID-REF=\"{}\"/>\n          <fx:START-BIT-POSITION>{start}</fx:START-BIT-POSITION>\n          <fx:IS-HIGH-LOW-BYTE-ORDER>{}</fx:IS-HIGH-LOW-BYTE-ORDER>\n        </fx:SIGNAL-INSTANCE>\n",
                    escape(&id("SIGINST", &format!("{}_{}", pdu.name, signal.name))),
                    escape(&id("SIGNAL", &signal.name)),
                    order == ByteOrder::MostSignificantFirst
                ));
            }
            out.push_str("      </fx:SIGNAL-INSTANCES>\n");
        }
        out.push_str("    </fx:PDU>\n");
    }

    // FRAME
    for frame in &frames {
        let Some(schedule) = &frame.flexray else {
            continue;
        };
        out.push_str(&format!(
            "    <fx:FRAME ID=\"{}\">\n      <ho:SHORT-NAME>{}</ho:SHORT-NAME>\n      <fx:FRAME-LENGTH>{}</fx:FRAME-LENGTH>\n      <fx:PAYLOAD-PREAMBLE>{}</fx:PAYLOAD-PREAMBLE>\n",
            escape(&id("FRAME", &frame.name)),
            escape(&frame.name),
            frame.length,
            schedule.payload_preamble
        ));
        let mappings: Vec<_> = comm
            .frame_pdu_mappings
            .iter()
            .filter(|mapping| mapping.frame == frame.id)
            .collect();
        if !mappings.is_empty() {
            out.push_str("      <fx:PDU-MAPPINGS>\n");
            for mapping in mappings {
                let Some(pdu) = comm.pdu(mapping.pdu) else {
                    continue;
                };
                out.push_str(&format!(
                    "        <fx:PDU-MAPPING ID=\"{}\">\n          <fx:PDU-REF REF-TYPE=\"fx:PDU-TYPE\" ID-REF=\"{}\"/>\n          <fx:START-BIT-POSITION>{}</fx:START-BIT-POSITION>\n          <fx:IS-HIGH-LOW-BYTE-ORDER>{}</fx:IS-HIGH-LOW-BYTE-ORDER>\n        </fx:PDU-MAPPING>\n",
                    escape(&id("PDUMAP", &format!("{}_{}", frame.name, pdu.name))),
                    escape(&id("PDU", &pdu.name)),
                    mapping.start_position,
                    mapping.byte_order == ByteOrder::MostSignificantFirst
                ));
            }
            out.push_str("      </fx:PDU-MAPPINGS>\n");
        }
        out.push_str("    </fx:FRAME>\n");
    }
    out.push_str("  </fx:ELEMENTS>\n</fx:FIBEX>\n");
    (out, report)
}
