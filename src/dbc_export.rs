//! Writing one CAN network as a Vector DBC database.
//!
//! DBC has no PDU layer: a message is a frame and its signals. The writer keeps
//! the AUTOSAR start positions unchanged (DBC and AUTOSAR number Motorola from
//! the most significant bit and Intel from the least significant), carries
//! factor/offset, physical limits, units, value tables, comments, sender and
//! cycle time, and reports the objects DBC cannot represent instead of
//! flattening them into something that looks valid.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;

use crate::model::{
    ByteOrder, ContainerHeaderType, Frame, IsignalId, Key, Kind, NetworkId, PduId, PduKind,
    Project, ReportKind, ReportLine, Signal,
};

#[derive(Clone, Debug, serde::Serialize)]
pub struct DbcReport {
    pub stamp: String,
    /// Path the text was written to, when it was written.
    pub path: Option<String>,
    pub network: String,
    pub frames: usize,
    pub signals: usize,
    pub lines: Vec<ReportLine>,
}

impl DbcReport {
    pub fn headline(&self) -> String {
        if self.blocked() {
            let count = self
                .lines
                .iter()
                .filter(|line| line.kind == ReportKind::Blocked)
                .count();
            return format!("DBC not written: {count} blocking problem(s).");
        }
        format!(
            "Wrote {} frame(s) and {} signal(s) from {}",
            self.frames, self.signals, self.network
        )
    }

    pub fn blocked(&self) -> bool {
        self.lines
            .iter()
            .any(|line| line.kind == ReportKind::Blocked)
    }
}

pub fn default_name(project: &str, network: &str) -> String {
    format!("{}_{}.dbc", identifier(project), identifier(network))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mux {
    None,
    Selector,
    Value(u32),
}

struct SignalOut {
    source: IsignalId,
    name: String,
    mux: Mux,
    start_bit: u32,
    length: u32,
    byte_order: ByteOrder,
    signed: bool,
    factor: f64,
    offset: f64,
    min: Option<f64>,
    max: Option<f64>,
    unit: String,
    receivers: Vec<String>,
    values: Vec<(i64, String)>,
    comment: Option<String>,
    init_value: Option<f64>,
    float_kind: Option<u8>,
}

struct FrameOut {
    id: u32,
    name: String,
    length: u32,
    sender: String,
    extended: bool,
    can_fd: bool,
    cycle_ms: Option<u32>,
    comment: Option<String>,
    signals: Vec<SignalOut>,
}

/// Write the requested network, or the first CAN network when none is named.
pub fn dbc(project: &Project, requested: Option<NetworkId>) -> (String, DbcReport) {
    let mut report = DbcReport {
        stamp: crate::stamp(),
        path: None,
        network: String::new(),
        frames: 0,
        signals: 0,
        lines: vec![],
    };
    let network = requested
        .and_then(|id| project.comm.network(id))
        .or_else(|| {
            project
                .comm
                .networks
                .iter()
                .find(|network| is_can(network.medium.as_str()))
        });
    let Some(network) = network else {
        report.lines.push(
            ReportLine::new(
                ReportKind::Blocked,
                "RXA-3400",
                None,
                "DBC export".to_string(),
                "The project has no CAN network; a DBC file describes one CAN or CAN FD network.",
            )
            .action("Import a CAN matrix, or choose a CAN network."),
        );
        return (String::new(), report);
    };
    report.network = network.name.clone();
    if !is_can(network.medium.as_str()) {
        report.lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-3400",
            Some(Key::new(Kind::Network, network.id)),
            format!("Network {}", network.name),
            format!(
                "{} uses {}, which DBC cannot describe. Choose a CAN or CAN FD network.",
                network.name, network.medium
            ),
        ));
        return (String::new(), report);
    }

    let mut frames: Vec<&Frame> = project
        .comm
        .frames
        .iter()
        .filter(|frame| frame.network == network.id)
        .collect();
    frames.sort_by_key(|frame| frame.can_id);
    if frames.is_empty() {
        report.lines.push(ReportLine::new(
            ReportKind::NeedsReview,
            "RXA-3401",
            Some(Key::new(Kind::Network, network.id)),
            format!("Network {}", network.name),
            "The network has no frames; the DBC will contain only the node list.",
        ));
    }

    let mut output = vec![];
    let mut nodes: BTreeSet<String> = project
        .comm
        .ecus_of_network(network.id)
        .into_iter()
        .filter_map(|id| project.comm.ecu(id))
        .map(|ecu| identifier(&ecu.name))
        .collect();
    let mut used_frame_names: BTreeSet<String> = BTreeSet::new();
    for frame in frames {
        let Some(frame_out) = frame_output(project, frame, &mut report, &mut used_frame_names)
        else {
            continue;
        };
        nodes.insert(frame_out.sender.clone());
        for signal in &frame_out.signals {
            nodes.extend(signal.receivers.iter().cloned());
        }
        report.frames += 1;
        report.signals += frame_out.signals.len();
        output.push(frame_out);
    }
    if report.blocked() {
        return (String::new(), report);
    }

    let mut text = String::new();
    let _ = writeln!(text, "VERSION \"Roxy ARXML\"");
    let _ = writeln!(text, "NS_ :");
    for section in [
        "NS_DESC_",
        "CM_",
        "BA_DEF_",
        "BA_",
        "VAL_",
        "SIG_GROUP_",
        "SIG_VALTYPE_",
    ] {
        let _ = writeln!(text, "    {section}");
    }
    let _ = writeln!(text, "BS_:");
    let _ = writeln!(
        text,
        "BU_: {}",
        if nodes.is_empty() {
            "Vector__XXX".to_string()
        } else {
            nodes.into_iter().collect::<Vec<_>>().join(" ")
        }
    );
    text.push('\n');

    for frame in &output {
        let id = if frame.extended {
            frame.id | 0x8000_0000
        } else {
            frame.id
        };
        let _ = writeln!(
            text,
            "BO_ {} {}: {} {}",
            id, frame.name, frame.length, frame.sender
        );
        for signal in &frame.signals {
            let mux = match signal.mux {
                Mux::None => String::new(),
                Mux::Selector => " M".to_string(),
                Mux::Value(code) => format!(" m{code}"),
            };
            let order = if signal.byte_order == ByteOrder::LeastSignificantFirst {
                '1'
            } else {
                '0'
            };
            let sign = if signal.signed { '-' } else { '+' };
            let factor = number(signal.factor);
            let offset = number(signal.offset);
            let (min, max) = match (signal.min, signal.max) {
                (Some(min), Some(max)) if min <= max => (number(min), number(max)),
                _ => ("0".into(), "0".into()),
            };
            let receivers = if signal.receivers.is_empty() {
                "Vector__XXX".to_string()
            } else {
                signal.receivers.join(",")
            };
            let _ = writeln!(
                text,
                " SG_ {}{} : {}|{}@{}{} ({},{}) [{}|{}] \"{}\" {}",
                signal.name,
                mux,
                signal.start_bit,
                signal.length,
                order,
                sign,
                factor,
                offset,
                min,
                max,
                escape(&signal.unit),
                receivers
            );
        }
        text.push('\n');
    }

    let _ = writeln!(text, "BA_DEF_ \"BusType\" STRING ;");
    let _ = writeln!(text, "BA_DEF_ BO_ \"GenMsgCycleTime\" INT 0 65535;");
    let _ = writeln!(
        text,
        "BA_DEF_ BO_ \"VFrameFormat\" ENUM \"StandardCAN\",\"ExtendedCAN\",\"reserved\",\"J1939PG\",\"reserved\",\"reserved\",\"reserved\",\"reserved\",\"reserved\",\"reserved\",\"reserved\",\"reserved\",\"reserved\",\"reserved\",\"StandardCAN_FD\",\"ExtendedCAN_FD\";"
    );
    let _ = writeln!(text, "BA_DEF_ SG_ \"GenSigStartValue\" FLOAT -1E+10 1E+10;");
    let _ = writeln!(text, "BA_ \"BusType\" \"CAN\";");
    for frame in &output {
        let id = if frame.extended {
            frame.id | 0x8000_0000
        } else {
            frame.id
        };
        let format = match (frame.extended, frame.can_fd) {
            (false, false) => 0,
            (true, false) => 1,
            (false, true) => 14,
            (true, true) => 15,
        };
        let _ = writeln!(text, "BA_ \"VFrameFormat\" BO_ {} {};", id, format);
        if let Some(cycle) = frame.cycle_ms {
            let _ = writeln!(text, "BA_ \"GenMsgCycleTime\" BO_ {} {};", id, cycle);
        }
        for signal in &frame.signals {
            if let Some(init) = signal.init_value {
                let _ = writeln!(
                    text,
                    "BA_ \"GenSigStartValue\" SG_ {} {} {};",
                    id,
                    signal.name,
                    number(init)
                );
            }
        }
    }

    for frame in &output {
        let id = if frame.extended {
            frame.id | 0x8000_0000
        } else {
            frame.id
        };
        if let Some(comment) = &frame.comment {
            let _ = writeln!(text, "CM_ BO_ {} \"{}\";", id, escape(comment));
        }
        for signal in &frame.signals {
            if let Some(comment) = &signal.comment {
                let _ = writeln!(
                    text,
                    "CM_ SG_ {} {} \"{}\";",
                    id,
                    signal.name,
                    escape(comment)
                );
            }
            if !signal.values.is_empty() {
                let _ = write!(text, "VAL_ {} {}", id, signal.name);
                for (value, label) in &signal.values {
                    let _ = write!(text, " {} \"{}\"", value, escape(label));
                }
                let _ = writeln!(text, ";");
            }
            if let Some(kind) = signal.float_kind {
                let _ = writeln!(text, "SIG_VALTYPE_ {} {} : {};", id, signal.name, kind);
            }
        }
    }

    for frame in &output {
        let id = if frame.extended {
            frame.id | 0x8000_0000
        } else {
            frame.id
        };
        for group in &project.comm.groups {
            let members = project.comm.group_members(group.id);
            if members.is_empty() {
                continue;
            }
            let mut names = vec![];
            for member in &members {
                let Some(signal) = frame.signals.iter().find(|signal| signal.source == *member)
                else {
                    names.clear();
                    break;
                };
                names.push(signal.name.clone());
            }
            if names.len() == members.len() {
                let _ = writeln!(
                    text,
                    "SIG_GROUP_ {} {} 1 : {};",
                    id,
                    identifier(&group.name),
                    names.join(" ")
                );
            }
        }
    }

    let _ = writeln!(text, "CM_ \"Generated by Roxy ARXML\"");
    report.lines.insert(
        0,
        ReportLine::new(
            ReportKind::Created,
            "RXA-3400",
            Some(Key::new(Kind::Network, network.id)),
            format!("Network {}", network.name),
            format!(
                "Wrote {} frame(s) and {} signal(s); DBC carries the communication matrix, not the generated interface model.",
                report.frames, report.signals
            ),
        ),
    );
    (text, report)
}

fn frame_output(
    project: &Project,
    frame: &Frame,
    report: &mut DbcReport,
    used_frame_names: &mut BTreeSet<String>,
) -> Option<FrameOut> {
    let frame_key = Key::new(Kind::Frame, frame.id);
    let Some(pdu_id) = project.comm.frame_pdu_id(frame.id) else {
        report.lines.push(ReportLine::new(
            ReportKind::NeedsReview,
            "RXA-3408",
            Some(frame_key),
            format!("Frame {}", frame.name),
            "The frame has no PDU; it was written as an empty DBC message.",
        ));
        return Some(FrameOut {
            id: frame.can_id,
            name: unique_name(&frame.name, used_frame_names),
            length: frame.length,
            sender: "Vector__XXX".into(),
            extended: frame.extended,
            can_fd: frame.can_fd,
            cycle_ms: frame.cycle_ms,
            comment: project.comm.description(frame_key).map(str::to_string),
            signals: vec![],
        });
    };
    let Some(pdu) = project.comm.pdu(pdu_id) else {
        report.lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-3402",
            Some(frame_key),
            format!("Frame {}", frame.name),
            format!("PDU #{pdu_id} does not exist, so the message cannot be written."),
        ));
        return None;
    };
    if pdu.kind == PduKind::Container && pdu.header_type != ContainerHeaderType::None {
        report.lines.push(
                ReportLine::new(
                    ReportKind::Blocked,
                    "RXA-3402",
                    Some(frame_key),
                    format!("Frame {}", frame.name),
                    format!(
                        "It carries ContainerIPdu {} with a {} header; DBC has no container or header layer, so the contained PDUs cannot be placed at stable offsets.",
                        pdu.name,
                        match pdu.header_type {
                            ContainerHeaderType::Short => "short",
                            ContainerHeaderType::Long => "long",
                            ContainerHeaderType::None => "no",
                        }
                    ),
                )
                .action("Export this network as ARXML, or use a no-header container with fixed offsets."),
            );
        return None;
    }

    let frame_senders = project.comm.frame_relation_senders(frame.id);
    let senders = if frame_senders.is_empty() {
        project.comm.pdu_senders(pdu.id)
    } else {
        frame_senders
    };
    let sender = senders
        .first()
        .and_then(|id| project.comm.ecu(*id))
        .map(|ecu| identifier(&ecu.name))
        .unwrap_or_else(|| "Vector__XXX".into());
    if senders.len() > 1 {
        report.lines.push(
                ReportLine::new(
                    ReportKind::NeedsReview,
                    "RXA-3403",
                    Some(frame_key),
                    format!("Frame {}", frame.name),
                    format!(
                        "{} ECUs send this frame; DBC allows one transmitter per message, so {} was written. Signal-level sender overrides cannot be represented.",
                        senders.len(),
                        sender
                    ),
                )
                .action("Split the frame by sender, or accept the frame-level transmitter in the DBC."),
            );
    }
    let receivers: Vec<String> = project
        .comm
        .pdu_receivers(pdu.id)
        .into_iter()
        .filter_map(|id| project.comm.ecu(id))
        .map(|ecu| identifier(&ecu.name))
        .filter(|name| *name != sender)
        .collect();
    let mut signals = vec![];
    let mut seen = HashSet::new();
    let mut used_signal_names = BTreeSet::new();
    match pdu.kind {
        PduKind::Signal => collect_signals(
            project,
            pdu.id,
            Mux::None,
            &receivers,
            0,
            &mut seen,
            &mut used_signal_names,
            &mut signals,
            report,
        ),
        PduKind::Multiplexed => {
            if let Some(selector) = pdu.selector.as_ref().and_then(|selector| selector.signal) {
                collect_one(
                    project,
                    selector,
                    Mux::Selector,
                    &receivers,
                    0,
                    &mut seen,
                    &mut used_signal_names,
                    &mut signals,
                    report,
                );
            }
            for part in project.comm.multiplexed_parts(pdu.id) {
                let mux = part.selector_code.map(Mux::Value).unwrap_or(Mux::None);
                collect_signals(
                    project,
                    part.part,
                    mux,
                    &receivers,
                    0,
                    &mut seen,
                    &mut used_signal_names,
                    &mut signals,
                    report,
                );
            }
        }
        PduKind::Secured => {
            let cryptographic = pdu
                .secured
                .as_ref()
                .is_some_and(|secured| secured.use_as_cryptographic_ipdu);
            report.lines.push(
                    ReportLine::new(
                        ReportKind::NeedsReview,
                        "RXA-3404",
                        Some(frame_key),
                        format!("Frame {}", frame.name),
                        if cryptographic {
                            "SecOC protection is not represented in DBC; the secured frame carries the authenticator only."
                        } else {
                            "SecOC protection is not represented in DBC; the payload's application signals are written without the authenticator and freshness fields."
                        },
                    )
                    .action("Use ARXML when SecOC structure matters; use DBC only for the application signals."),
                );
            if !cryptographic
                && let Some(payload) = project.comm.secured_payload(pdu.id)
                && project
                    .comm
                    .pdu(payload)
                    .is_some_and(|payload| payload.kind == PduKind::Signal)
            {
                collect_signals(
                    project,
                    payload,
                    Mux::None,
                    &receivers,
                    0,
                    &mut seen,
                    &mut used_signal_names,
                    &mut signals,
                    report,
                );
            }
        }
        PduKind::Container => {
            report.lines.push(
                    ReportLine::new(
                        ReportKind::Note,
                        "RXA-3407",
                        Some(frame_key),
                        format!("Frame {}", frame.name),
                        format!(
                            "ContainerIPdu {} has no header; its contained PDUs are flattened at their explicit offsets. DBC has no container boundary."
                        , pdu.name),
                    )
                    .action("Keep the ARXML when container boundaries matter for a gateway or receiver."),
                );
            for mapping in project.comm.container_mappings(pdu.id) {
                let Some(child) = project.comm.pdu(mapping.pdu) else {
                    report.lines.push(ReportLine::new(
                        ReportKind::Blocked,
                        "RXA-3402",
                        Some(frame_key),
                        format!("Frame {}", frame.name),
                        format!(
                            "Contained PDU #{} does not exist, so the container cannot be written.",
                            mapping.pdu
                        ),
                    ));
                    return None;
                };
                if child.kind != PduKind::Signal {
                    report.lines.push(
                            ReportLine::new(
                                ReportKind::Blocked,
                                "RXA-3402",
                                Some(frame_key),
                                format!("Frame {}", frame.name),
                                format!(
                                    "Contained PDU {} is not a signal PDU; DBC can only flatten signal PDUs.",
                                    child.name
                                ),
                            ),
                        );
                    return None;
                }
                collect_signals(
                    project,
                    child.id,
                    Mux::None,
                    &receivers,
                    mapping.offset.saturating_mul(8),
                    &mut seen,
                    &mut used_signal_names,
                    &mut signals,
                    report,
                );
            }
        }
    }
    if signals.is_empty() {
        report.lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3405",
            Some(frame_key),
            format!("Frame {}", frame.name),
            "The message has no application signals in this DBC.",
        ));
    }
    Some(FrameOut {
        id: frame.can_id,
        name: unique_name(&frame.name, used_frame_names),
        length: frame.length,
        sender,
        extended: frame.extended,
        can_fd: frame.can_fd,
        cycle_ms: frame.cycle_ms,
        comment: project.comm.description(frame_key).map(str::to_string),
        signals,
    })
}

fn collect_signals(
    project: &Project,
    pdu_id: PduId,
    mux: Mux,
    receivers: &[String],
    base_bits: u32,
    seen: &mut HashSet<IsignalId>,
    used_names: &mut BTreeSet<String>,
    out: &mut Vec<SignalOut>,
    report: &mut DbcReport,
) {
    for signal_id in project.comm.pdu_direct_signal_ids(pdu_id) {
        collect_one(
            project, signal_id, mux, receivers, base_bits, seen, used_names, out, report,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_one(
    project: &Project,
    signal_id: IsignalId,
    mux: Mux,
    receivers: &[String],
    base_bits: u32,
    seen: &mut HashSet<IsignalId>,
    used_names: &mut BTreeSet<String>,
    out: &mut Vec<SignalOut>,
    report: &mut DbcReport,
) {
    if !seen.insert(signal_id) {
        return;
    }
    let Some(signal) = project.comm.signal(signal_id) else {
        return;
    };
    let Some(mapping) = project.comm.isignal_pdu_mapping(signal_id) else {
        report.lines.push(ReportLine::new(
            ReportKind::NeedsReview,
            "RXA-3408",
            Some(Key::new(Kind::Signal, signal_id)),
            format!("Signal {}", signal.name),
            "The signal has no PDU mapping, so it was left out of the DBC.",
        ));
        return;
    };
    if let Some(other) = signal_sender_override(project, signal) {
        report.lines.push(
            ReportLine::new(
                ReportKind::Note,
                "RXA-3406",
                Some(Key::new(Kind::Signal, signal_id)),
                format!("Signal {}", signal.name),
                format!(
                    "Its sender override is not representable in DBC; the frame transmitter {} is used.",
                    other
                ),
            ),
        );
    }
    let name = unique_name(&signal.name, used_names);
    let float_kind = signal
        .base_type
        .and_then(|id| project.comm.base_type(id))
        .and_then(|base| base.platform_name())
        .and_then(|name| match name.as_str() {
            "float32" => Some(1),
            "float64" => Some(2),
            _ => None,
        });
    out.push(SignalOut {
        source: signal_id,
        name,
        mux,
        start_bit: mapping.start_bit.saturating_add(base_bits),
        length: signal.length,
        byte_order: mapping.byte_order,
        signed: signal.signed,
        factor: signal.factor,
        offset: signal.offset,
        min: signal.min,
        max: signal.max,
        unit: signal.unit.clone().unwrap_or_default(),
        receivers: receivers.to_vec(),
        values: signal.values.clone(),
        comment: project
            .comm
            .description(Key::new(Kind::Signal, signal_id))
            .map(str::to_string),
        init_value: signal.init_value,
        float_kind,
    });
}

fn signal_sender_override(project: &Project, signal: &Signal) -> Option<String> {
    let overrides = project.comm.signal_relation_senders(signal.id);
    if overrides.is_empty() {
        return None;
    }
    let names: Vec<String> = overrides
        .into_iter()
        .filter_map(|id| project.comm.ecu(id))
        .map(|ecu| ecu.name.clone())
        .collect();
    (!names.is_empty()).then(|| names.join(", "))
}

fn is_can(medium: &str) -> bool {
    medium.eq_ignore_ascii_case("CAN")
}

fn unique_name(raw: &str, used: &mut BTreeSet<String>) -> String {
    let base = identifier(raw);
    let mut name = base.clone();
    let mut suffix = 2;
    while !used.insert(name.clone()) {
        name = format!("{base}_{suffix}");
        suffix += 1;
    }
    name
}

fn identifier(raw: &str) -> String {
    let mut out = String::new();
    for (index, ch) in raw.chars().enumerate() {
        let valid = ch.is_ascii_alphanumeric() || ch == '_';
        if valid && !(index == 0 && ch.is_ascii_digit()) {
            out.push(ch);
        } else if valid {
            out.push('_');
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() { "Object".into() } else { out }
}

fn number(value: f64) -> String {
    if !value.is_finite() {
        return "0".into();
    }
    let rounded: f64 = format!("{value:.14e}").parse().unwrap_or(value);
    if (rounded - rounded.round()).abs() < f64::EPSILON && rounded.abs() < 1e15 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dbc_import, mock, model};

    fn project() -> (model::Project, NetworkId) {
        let project = mock::sample(None);
        let network = project
            .comm
            .networks
            .iter()
            .find(|network| is_can(network.medium.as_str()))
            .expect("the sample has a CAN network")
            .id;
        (project, network)
    }

    #[test]
    fn a_sample_can_network_round_trips_through_the_dbc_importer() {
        let (project, network) = project();
        let (text, report) = dbc(&project, Some(network));
        assert!(!report.blocked(), "{}", report.headline());
        assert!(!text.is_empty());
        assert!(report.frames > 0);
        assert!(report.signals > 0);
        let imported = dbc_import::parse_text("roundtrip.dbc", &text).expect("read back");
        assert_eq!(imported.comm.frames.len(), report.frames);
        assert_eq!(imported.comm.signals.len(), report.signals);
        let original = project
            .comm
            .signal(
                project
                    .comm
                    .signals
                    .iter()
                    .find(|signal| signal.name == "EngineSpeed")
                    .expect("EngineSpeed")
                    .id,
            )
            .expect("signal");
        let read = imported
            .comm
            .signals
            .iter()
            .find(|signal| signal.name == "EngineSpeed")
            .expect("EngineSpeed after roundtrip");
        assert_eq!(read.length, original.length);
        assert_eq!(read.factor, original.factor);
        assert_eq!(read.offset, original.offset);
        assert_eq!(read.unit, original.unit);
        let mapping = imported.comm.isignal_pdu_mapping(read.id).expect("mapping");
        assert_eq!(mapping.start_bit, 0);
        assert_eq!(mapping.byte_order, ByteOrder::MostSignificantFirst);
        let no_range = imported
            .comm
            .signals
            .iter()
            .find(|signal| signal.name == "OilPressure")
            .expect("OilPressure after roundtrip");
        assert_eq!(
            (no_range.min, no_range.max),
            (None, None),
            "an unstated range must not become [0|0]"
        );
    }

    #[test]
    fn a_project_without_a_can_network_is_refused() {
        let mut project = mock::sample(None);
        for network in &mut project.comm.networks {
            network.medium = "Ethernet".into();
        }
        let (text, report) = dbc(&project, None);
        assert!(text.is_empty());
        assert!(report.blocked());
        assert!(report.lines.iter().any(|line| line.code == "RXA-3400"));
    }

    #[test]
    fn a_no_header_container_is_flattened_at_its_explicit_offsets() {
        let (mut project, network) = project();
        let frame = project
            .comm
            .frames
            .iter()
            .find(|frame| frame.name == "EngineStatus" && frame.network == network)
            .expect("EngineStatus");
        let container = project.comm.frame_pdu_id(frame.id).expect("container PDU");
        let child = PduId(
            project
                .comm
                .pdus
                .iter()
                .map(|pdu| pdu.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        );
        project.comm.pdus.push(model::Pdu {
            id: child,
            name: "EngineStatusChild".into(),
            length: 8,
            kind: PduKind::Signal,
            header_type: ContainerHeaderType::Short,
            selector: None,
            secured: None,
        });
        for mapping in &mut project.comm.isignal_pdu_mappings {
            if mapping.pdu == container {
                mapping.pdu = child;
            }
        }
        if let Some(pdu) = project.comm.pdu_mut(container) {
            pdu.kind = PduKind::Container;
            pdu.header_type = ContainerHeaderType::None;
        }
        let mapping_id = project
            .comm
            .contained_pdu_mappings
            .iter()
            .map(|mapping| mapping.id.get())
            .max()
            .unwrap_or(0)
            + 1;
        project
            .comm
            .contained_pdu_mappings
            .push(model::ContainedPduMapping {
                id: model::ContainedPduMappingId(mapping_id),
                container,
                pdu: child,
                header_id: 0,
                offset: 0,
            });

        let (text, report) = dbc(&project, Some(network));
        assert!(!report.blocked(), "{}", report.headline());
        assert!(text.contains("SG_ EngineSpeed"), "{text}");
        assert!(report.lines.iter().any(|line| line.code == "RXA-3407"));
    }

    #[test]
    fn a_container_frame_is_a_blocker_not_a_silent_loss() {
        let (mut project, network) = project();
        let frame = project
            .comm
            .frames
            .iter()
            .find(|frame| frame.network == network)
            .cloned()
            .expect("a CAN frame");
        let pdu_id = project.comm.frame_pdu_id(frame.id).expect("PDU");
        if let Some(pdu) = project.comm.pdu_mut(pdu_id) {
            pdu.kind = PduKind::Container;
        }
        let (text, report) = dbc(&project, Some(network));
        assert!(text.is_empty());
        assert!(report.blocked());
        assert!(report.lines.iter().any(|line| line.code == "RXA-3402"));
    }
}
