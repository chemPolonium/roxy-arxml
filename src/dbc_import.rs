//! Reading a Vector DBC database into the communication model.
//!
//! DBC has no PDU layer, so each message becomes one frame plus one PDU with the
//! same name and length. Start positions are copied unchanged: DBC and AUTOSAR
//! use the same convention (the most significant bit for Motorola signals, the
//! least significant for Intel), so no bit-number conversion is invented here.
//! Everything the model cannot carry is named in the import diagnostics.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use can_dbc::{
    AttributeValue, Dbc, MessageId, MultiplexIndicator, NumericValue, SignalExtendedValueType,
    ValueType,
};

use crate::arxml::{Import, SourceFormat, fingerprint};
use crate::model::{
    ByteOrder, Comm, Diagnostic, Ecu, EcuId, Frame, FrameId, FramePduMapping, FramePduMappingId,
    IsignalId, IsignalPduMapping, IsignalPduMappingId, Key, Kind, Network, NetworkId, Pdu, PduId,
    PduKind, Phase, SelectorField, Severity, Signal, SignalGroup, SignalGroupId,
};

/// Read one DBC file. A DBC is one CAN network; the file stem names it.
pub fn parse_file(path: &Path) -> Result<Import, String> {
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let bytes = std::fs::read(path).map_err(|error| format!("Could not read {file}: {error}"))?;
    let (text, encoding) = decode(&bytes, &file)?;
    let mut import = parse_text(&file, &text)?;
    if encoding != "UTF-8" {
        import.diagnostics.push(diagnostic(
            Severity::Info,
            "RXA-1139",
            None,
            format!(
                "{file} is not UTF-8; its text was read as {encoding}, the usual ANSI encoding of Chinese DBC tools."
            ),
            Some(&file),
            None,
        ));
    }
    import.stamps = vec![(path.display().to_string(), fingerprint(&text))];
    import.files = vec![file];
    Ok(import)
}

/// Parse DBC text that is already decoded. `file` names the network and is
/// shown in every diagnostic; it does not have to exist.
pub(crate) fn parse_text(file: &str, text: &str) -> Result<Import, String> {
    let text = text.trim_start_matches('\u{feff}');
    let dbc =
        Dbc::try_from(text).map_err(|error| format!("Could not parse {file} as a DBC: {error}"))?;
    if dbc.messages.is_empty() {
        return Err(format!(
            "{file} contains no BO_ messages, so it is not a communication matrix."
        ));
    }

    let network_name = Path::new(file)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "DBC".into());
    let can_fd = is_can_fd(&dbc);
    let mut comm = Comm::default();
    comm.networks.push(Network {
        id: NetworkId(0),
        name: network_name.clone(),
        cluster: "CAN".to_string(),
        medium: "CAN".into(),
        can_fd,
        data_rate: None,
        vlans: vec![],
        physical_layer: None,
        flexray: None,
    });

    let mut diagnostics: Vec<Diagnostic> = vec![];
    let mut provenance: BTreeMap<Key, (String, String)> = BTreeMap::new();
    let mut ecu_ids: HashMap<String, u32> = HashMap::new();
    let mut used_group_names: HashSet<String> = HashSet::new();
    let mut multiplexed_signals = 0usize;
    let mut multiplexed_messages: HashSet<MessageId> = HashSet::new();
    let mut nested_multiplexed = 0usize;
    let mut mixed_receiver_messages = 0usize;
    let mut dropped_comments = 0usize;
    let mut multiple_transmitters = 0usize;
    let mut low_extended_ids = 0usize;
    let mut signal_groups_read = 0usize;
    let mut signal_ids_by_message: HashMap<MessageId, HashMap<String, u32>> = HashMap::new();
    let mut pdu_by_message: HashMap<MessageId, u32> = HashMap::new();

    for node in &dbc.nodes {
        ensure_ecu(&mut comm, &mut ecu_ids, &node.0);
    }

    for message in &dbc.messages {
        let key = Key::new(Kind::Frame, comm.frames.len() as u32);
        let frame_path = format!("BO_ {} {}", message.id.raw(), message.name);
        let length = match u32::try_from(message.size) {
            Ok(length) if length <= 64 => length,
            _ => {
                let mut line = diagnostic(
                    Severity::Error,
                    "RXA-1130",
                    Some(key),
                    format!(
                        "Message {} is {} byte(s) long; this tool writes 1–64-byte frames, so the message and its signals were not imported.",
                        message.name, message.size
                    ),
                    Some(file),
                    Some(&frame_path),
                );
                line.suggested_action =
                    Some("Fix the message length in the DBC, or edit the imported frame.".into());
                diagnostics.push(line);
                continue;
            }
        };
        let frame_id = comm.frames.len() as u32;
        let can_id = match message.id {
            MessageId::Standard(id) => u32::from(id),
            MessageId::Extended(id) => id,
        };
        let cycle = cycle_ms(&dbc, message.id);
        comm.frames.push(Frame {
            id: FrameId(frame_id),
            name: message.name.clone(),
            can_id,
            network: NetworkId(0),
            length,
            cycle_ms: cycle,
            extended: matches!(message.id, MessageId::Extended(_)),
            can_fd: can_fd && length > 8,
            ethernet: None,
            flexray: None,
            vlan_id: None,
        });
        let selector = message.signals.iter().find(|signal| {
            matches!(
                signal.multiplexer_indicator,
                MultiplexIndicator::Multiplexor
                    | MultiplexIndicator::MultiplexorAndMultiplexedSignal(_)
            )
        });
        let variant_codes: std::collections::BTreeSet<u64> = message
            .signals
            .iter()
            .filter_map(|signal| match signal.multiplexer_indicator {
                MultiplexIndicator::MultiplexedSignal(code)
                | MultiplexIndicator::MultiplexorAndMultiplexedSignal(code) => Some(code),
                _ => None,
            })
            .collect();
        let has_plain = message
            .signals
            .iter()
            .any(|signal| matches!(signal.multiplexer_indicator, MultiplexIndicator::Plain));
        let is_multiplexed = selector.is_some() && !variant_codes.is_empty();

        let pdu_id = comm.pdus.len() as u32;
        let mut variant_pdu: HashMap<u64, u32> = HashMap::new();
        let mut static_pdu = None;
        if is_multiplexed {
            let selector = selector.expect("checked above");
            comm.pdus.push(Pdu {
                id: PduId(pdu_id),
                name: message.name.clone(),
                length,
                kind: PduKind::Multiplexed,
                header_type: Default::default(),
                selector: Some(SelectorField {
                    start_bit: selector.start_bit as u32,
                    length: selector.size as u32,
                    byte_order: match selector.byte_order {
                        can_dbc::ByteOrder::LittleEndian => ByteOrder::LeastSignificantFirst,
                        can_dbc::ByteOrder::BigEndian => ByteOrder::MostSignificantFirst,
                    },
                    signal: None,
                }),
                secured: None,
            });
            for code in &variant_codes {
                let id = comm.pdus.len() as u32;
                comm.pdus.push(Pdu {
                    id: PduId(id),
                    name: format!("{}_m{}", message.name, code),
                    length,
                    kind: PduKind::Signal,
                    header_type: Default::default(),
                    selector: None,
                    secured: None,
                });
                variant_pdu.insert(*code, id);
                provenance.insert(
                    Key::new(Kind::Pdu, id),
                    (
                        file.to_string(),
                        format!("multiplexed variant m{code} of {}", message.name),
                    ),
                );
            }
            if has_plain {
                let id = comm.pdus.len() as u32;
                comm.pdus.push(Pdu {
                    id: PduId(id),
                    name: format!("{}_static", message.name),
                    length,
                    kind: PduKind::Signal,
                    header_type: Default::default(),
                    selector: None,
                    secured: None,
                });
                static_pdu = Some(id);
                provenance.insert(
                    Key::new(Kind::Pdu, id),
                    (file.to_string(), format!("static part of {}", message.name)),
                );
            }
            let parts: Vec<(PduId, Option<u32>, bool)> = variant_codes
                .iter()
                .map(|code| {
                    (
                        PduId(variant_pdu[code]),
                        Some(*code as u32),
                        Some(*code) == variant_codes.iter().next().copied(),
                    )
                })
                .chain(static_pdu.map(|id| (PduId(id), None, false)))
                .collect();
            comm.replace_multiplexed_parts(PduId(pdu_id), &parts);
        } else {
            comm.pdus.push(Pdu {
                id: PduId(pdu_id),
                name: message.name.clone(),
                length,
                kind: Default::default(),
                header_type: Default::default(),
                selector: None,
                secured: None,
            });
        }
        comm.frame_pdu_mappings.push(FramePduMapping {
            id: FramePduMappingId(comm.frame_pdu_mappings.len() as u32),
            frame: FrameId(frame_id),
            pdu: PduId(pdu_id),
            start_position: 0,
            byte_order: ByteOrder::LeastSignificantFirst,
        });
        pdu_by_message.insert(message.id, pdu_id);
        provenance.insert(key, (file.to_string(), frame_path.clone()));
        provenance.insert(
            Key::new(Kind::Pdu, pdu_id),
            (file.to_string(), frame_path.clone()),
        );

        if matches!(message.id, MessageId::Extended(id) if id <= 0x7FF) {
            low_extended_ids += 1;
        }
        if dbc.message_comment(message.id).is_some() {
            dropped_comments += 1;
        }

        let explicit = dbc
            .message_transmitters
            .iter()
            .find(|transmitter| transmitter.message_id == message.id)
            .map(|transmitter| transmitter.transmitter.clone())
            .unwrap_or_default();
        let mut senders: Vec<String> = if explicit.is_empty() {
            message.transmitter.iter().cloned().collect()
        } else {
            explicit
        };
        senders.retain(|name| !is_placeholder(name));
        senders.dedup();
        if senders.len() > 1 {
            multiple_transmitters += 1;
        }
        for name in &senders {
            ensure_ecu(&mut comm, &mut ecu_ids, name);
        }
        let sender = senders
            .first()
            .and_then(|name| ecu_ids.get(name).copied())
            .unwrap_or(u32::MAX);

        let mut signal_ids = vec![];
        let mut signal_by_name: HashMap<String, u32> = HashMap::new();
        let mut receiver_sets: Vec<Vec<String>> = vec![];
        let mut selector_id = None;
        for signal in &message.signals {
            let multiplexer = &signal.multiplexer_indicator;
            if !matches!(multiplexer, MultiplexIndicator::Plain) {
                multiplexed_signals += 1;
                multiplexed_messages.insert(message.id);
            }
            if matches!(
                multiplexer,
                MultiplexIndicator::MultiplexorAndMultiplexedSignal(_)
            ) {
                nested_multiplexed += 1;
            }
            if signal.size == 0 || signal.size > 64 {
                let mut line = diagnostic(
                    Severity::Error,
                    "RXA-1130",
                    Some(Key::new(Kind::Signal, comm.signals.len() as u32)),
                    format!(
                        "Signal {} in message {} is {} bit(s) long; this tool writes 1–64-bit signals, so it was not imported.",
                        signal.name, message.name, signal.size
                    ),
                    Some(file),
                    Some(&format!("SG_ {} in {}", signal.name, message.name)),
                );
                line.suggested_action =
                    Some("Fix the signal width in the DBC, or edit the imported signal.".into());
                diagnostics.push(line);
                continue;
            }
            let mut receivers: Vec<String> = signal
                .receivers
                .iter()
                .filter(|name| !is_placeholder(name))
                .cloned()
                .collect();
            receivers.sort();
            receivers.dedup();
            for name in &receivers {
                ensure_ecu(&mut comm, &mut ecu_ids, name);
            }
            receiver_sets.push(receivers.clone());

            let id = comm.signals.len() as u32;
            let values = dbc
                .value_descriptions_for_signal(message.id, &signal.name)
                .map(|values| {
                    values
                        .iter()
                        .filter(|value| !value.description.trim().is_empty())
                        .map(|value| (value.id, value.description.trim().to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let base_type = match dbc.extended_value_type_for_signal(message.id, &signal.name) {
                Some(SignalExtendedValueType::IEEEfloat32Bit) => {
                    comm.base_type_by_name("float32").map(|base| base.id)
                }
                Some(SignalExtendedValueType::IEEEdouble64bit) => {
                    comm.base_type_by_name("float64").map(|base| base.id)
                }
                _ => None,
            };
            let unit = signal.unit.trim();
            let byte_order = match signal.byte_order {
                can_dbc::ByteOrder::LittleEndian => ByteOrder::LeastSignificantFirst,
                can_dbc::ByteOrder::BigEndian => ByteOrder::MostSignificantFirst,
            };
            let min = numeric_to_f64(&signal.min);
            let max = numeric_to_f64(&signal.max);
            let stated = min != 0.0 || max != 0.0;
            let init_value = dbc
                .signal_attribute(message.id, &signal.name, "GenSigStartValue")
                .and_then(|value| match value {
                    AttributeValue::Uint(value) => Some(*value as f64),
                    AttributeValue::Int(value) => Some(*value as f64),
                    AttributeValue::Double(value) => Some(*value),
                    AttributeValue::String(_) => None,
                });
            comm.signals.push(Signal {
                id: IsignalId(id),
                name: signal.name.clone(),
                system_signal: None,
                length: signal.size as u32,
                init_value,
                signed: signal.value_type == ValueType::Signed,
                factor: signal.factor,
                offset: signal.offset,
                // DBC has no "unspecified" marker; [0|0] is the conventional
                // way to say the matrix did not state a physical range.
                min: stated.then_some(min),
                max: stated.then_some(max),
                min_open: false,
                max_open: false,
                unit: (!unit.is_empty()).then(|| unit.to_string()),
                compu_method: None,
                values,
                base_type,
                structured_type: None,
                comment: dbc
                    .signal_comment(message.id, &signal.name)
                    .map(str::trim)
                    .filter(|comment| !comment.is_empty())
                    .map(str::to_string),
                duplicate_of: None,
            });
            let signal_pdu = if is_multiplexed {
                match multiplexer {
                    MultiplexIndicator::Plain => static_pdu.unwrap_or(pdu_id),
                    MultiplexIndicator::MultiplexedSignal(code)
                    | MultiplexIndicator::MultiplexorAndMultiplexedSignal(code) => {
                        variant_pdu.get(code).copied().unwrap_or(pdu_id)
                    }
                    MultiplexIndicator::Multiplexor => variant_pdu
                        .iter()
                        .min_by_key(|(code, _)| **code)
                        .map(|(_, id)| *id)
                        .unwrap_or(pdu_id),
                }
            } else {
                pdu_id
            };
            if is_multiplexed && selector.is_some_and(|selector| selector.name == signal.name) {
                selector_id = Some(id);
            }
            comm.isignal_pdu_mappings.push(IsignalPduMapping {
                id: IsignalPduMappingId(comm.isignal_pdu_mappings.len() as u32),
                isignal: IsignalId(id),
                pdu: PduId(signal_pdu),
                start_bit: signal.start_bit as u32,
                byte_order,
                update_bit: None,
            });
            provenance.insert(
                Key::new(Kind::Signal, id),
                (
                    file.to_string(),
                    format!("SG_ {} in {}", signal.name, message.name),
                ),
            );
            if signal_by_name.insert(signal.name.clone(), id).is_some() {
                diagnostics.push(diagnostic(
                    Severity::Info,
                    "RXA-1136",
                    Some(Key::new(Kind::Signal, id)),
                    format!(
                        "Message {} defines more than one signal named {}; signal groups resolve to the first definition.",
                        message.name, signal.name
                    ),
                    Some(file),
                    Some(&format!("SG_ {} in {}", signal.name, message.name)),
                ));
            }
            signal_ids.push(id);
        }
        if let Some(selector_id) = selector_id
            && let Some(parent) = comm.pdu_mut(pdu_id)
            && let Some(selector) = parent.selector.as_mut()
        {
            selector.signal = Some(IsignalId(selector_id));
        }

        if receiver_sets
            .iter()
            .map(|set| set.join(","))
            .collect::<HashSet<_>>()
            .len()
            > 1
        {
            mixed_receiver_messages += 1;
        }
        let mut union: Vec<String> = receiver_sets.into_iter().flatten().collect();
        union.sort();
        union.dedup();
        let receivers: Vec<u32> = union
            .iter()
            .filter_map(|name| ecu_ids.get(name).copied())
            .collect();
        comm.replace_pdu_ecus(
            PduId(pdu_id),
            &(sender != u32::MAX)
                .then_some(vec![EcuId(sender)])
                .unwrap_or_default(),
            &receivers.into_iter().map(EcuId).collect::<Vec<_>>(),
        );
        signal_ids_by_message.insert(message.id, signal_by_name);
    }

    for group in &dbc.signal_groups {
        if !pdu_by_message.contains_key(&group.message_id) {
            let mut line = diagnostic(
                Severity::Warning,
                "RXA-1122",
                None,
                format!(
                    "Signal group {} refers to message {}, which was not imported; the group was dropped.",
                    group.name,
                    group.message_id.raw()
                ),
                Some(file),
                Some(&format!("SIG_GROUP_ {}", group.name)),
            );
            line.suggested_action =
                Some("Fix the message reference in the DBC and import it again.".into());
            diagnostics.push(line);
            continue;
        };
        let Some(names) = signal_ids_by_message.get(&group.message_id) else {
            continue;
        };
        let group_id = comm.groups.len() as u32;
        let mut members = vec![];
        for name in &group.signal_names {
            match names.get(name) {
                Some(id) => {
                    if !members.contains(id) {
                        members.push(*id);
                    }
                }
                None => {
                    let mut line = diagnostic(
                        Severity::Warning,
                        "RXA-1122",
                        Some(Key::new(Kind::SignalGroup, group_id)),
                        format!(
                            "Signal group {} names {name}, which message {} does not define; that member was dropped.",
                            group.name,
                            message_name(&dbc, group.message_id)
                        ),
                        Some(file),
                        Some(&format!(
                            "SIG_GROUP_ {} in {}",
                            group.name,
                            message_name(&dbc, group.message_id)
                        )),
                    );
                    line.suggested_action = Some(
                        "Edit the signal group and choose its members, or fix the SIG_GROUP_ declaration in the DBC."
                            .into(),
                    );
                    diagnostics.push(line);
                }
            }
        }
        if members.is_empty() {
            continue;
        }
        members.sort();
        let mut name = group.name.clone();
        let message = message_name(&dbc, group.message_id);
        if !used_group_names.insert(name.clone()) {
            name = format!("{}_{}", group.name, message);
            let mut suffix = 2;
            while !used_group_names.insert(name.clone()) {
                name = format!("{}_{}_{}", group.name, message, suffix);
                suffix += 1;
            }
            diagnostics.push(diagnostic(
                Severity::Info,
                "RXA-1136",
                Some(Key::new(Kind::SignalGroup, group_id)),
                format!(
                    "Signal group {} from message {} was stored as {name} because another group already uses {}.",
                    group.name, message, group.name
                ),
                Some(file),
                Some(&format!("SIG_GROUP_ {} in {}", group.name, message)),
            ));
        }
        comm.groups.push(SignalGroup {
            id: SignalGroupId(group_id),
            name,
        });
        comm.replace_group_members(
            SignalGroupId(group_id),
            &members.into_iter().map(IsignalId).collect::<Vec<_>>(),
        );
        signal_groups_read += 1;
        provenance.insert(
            Key::new(Kind::SignalGroup, group_id),
            (
                file.to_string(),
                format!("SIG_GROUP_ {} in {}", group.name, message),
            ),
        );
    }

    provenance.insert(
        Key::new(Kind::Network, NetworkId(0)),
        (file.to_string(), format!("/{network_name}")),
    );
    for ecu in &comm.ecus {
        provenance.insert(
            Key::new(Kind::Ecu, ecu.id),
            (file.to_string(), format!("BU_: {}", ecu.name)),
        );
    }
    let ecu_ids: Vec<EcuId> = comm.ecus.iter().map(|ecu| ecu.id).collect();
    for ecu in ecu_ids {
        comm.replace_ecu_networks(ecu, &[NetworkId(0)]);
    }

    let senderless = comm
        .pdus
        .iter()
        .filter(|pdu| {
            comm.pdu_container(pdu.id).is_none() && comm.multiplexed_parent(pdu.id).is_none()
        })
        .filter(|pdu| comm.pdu_relation_senders(pdu.id).is_empty())
        .count();
    if senderless > 0 {
        let mut line = diagnostic(
            Severity::Warning,
            "RXA-1112",
            None,
            format!("{senderless} message(s) name no transmitter, so their sender is unknown."),
            Some(file),
            None,
        );
        line.suggested_action = Some(
            "Edit the PDU and set its sending ECU, or accept that target-ECU selection cannot narrow it."
                .into(),
        );
        diagnostics.push(line);
    }
    if multiplexed_signals > 0 {
        let severity = if nested_multiplexed > 0 {
            Severity::Warning
        } else {
            Severity::Info
        };
        let mut line = diagnostic(
            severity,
            "RXA-1131",
            None,
            format!(
                "{multiplexed_signals} multiplexed signal(s) in {} message(s) were imported as Multiplexed-I-PDU static and dynamic parts.",
                multiplexed_messages.len()
            ),
            Some(file),
            None,
        );
        line.suggested_action = Some(if nested_multiplexed > 0 {
            "Nested multiplexers are flattened into their outer selector code; review those signals on the PDUs page.".into()
        } else {
            "Review the selector field and dynamic parts on the PDUs page.".into()
        });
        diagnostics.push(line);
    }
    if mixed_receiver_messages > 0 {
        diagnostics.push(diagnostic(
            Severity::Info,
            "RXA-1132",
            None,
            format!(
                "DBC states receivers per signal; the model stores one receiver list per PDU ({mixed_receiver_messages} message(s) had signals with different receiver lists, whose union was used)."
            ),
            Some(file),
            None,
        ));
    }
    dropped_comments += dbc
        .comments
        .iter()
        .filter(|comment| matches!(comment, can_dbc::Comment::Node { .. }))
        .count();
    if dropped_comments > 0 {
        diagnostics.push(diagnostic(
            Severity::Info,
            "RXA-1133",
            None,
            format!(
                "{dropped_comments} message/node comment(s) were not carried over; the frame and ECU models have no comment field. Signal comments are kept."
            ),
            Some(file),
            None,
        ));
    }
    if multiple_transmitters > 0 {
        diagnostics.push(diagnostic(
            Severity::Info,
            "RXA-1134",
            None,
            format!(
                "{multiple_transmitters} message(s) name more than one transmitter; the first one was used as the PDU sender."
            ),
            Some(file),
            None,
        ));
    }
    if can_fd {
        let mut line = diagnostic(
            Severity::Info,
            "RXA-1135",
            None,
            "This DBC describes CAN FD, but states no data-phase bit rate; messages longer than 8 bytes are marked CAN FD. Set the network's CAN FD data-phase bit rate so Save Matrix writes a CAN FD cluster.".to_string(),
            Some(file),
            None,
        );
        line.suggested_action = Some(
            "Edit the CAN network and set its CAN FD data-phase bit rate, then save the matrix."
                .into(),
        );
        diagnostics.push(line);
    }
    if low_extended_ids > 0 {
        diagnostics.push(diagnostic(
            Severity::Info,
            "RXA-1137",
            None,
            format!(
                "{low_extended_ids} extended CAN id(s) are at or below 0x7FF; the model does not store the standard/extended flag, so Save Matrix will write them as standard frames."
            ),
            Some(file),
            None,
        ));
    }
    if !dbc.attribute_definitions.is_empty() {
        diagnostics.push(diagnostic(
            Severity::Info,
            "RXA-1138",
            None,
            "DBC attributes other than GenMsgCycleTime/CycleTime and GenSigStartValue are not imported; environment variables and signal types are outside the communication matrix model."
                .to_string(),
            Some(file),
            None,
        ));
    }
    if signal_groups_read > 0 {
        diagnostics.push(diagnostic(
            Severity::Info,
            "RXA-1121",
            None,
            format!("{signal_groups_read} signal group(s) read from the matrix."),
            Some(file),
            None,
        ));
    }

    Ok(Import {
        format: SourceFormat::Dbc,
        comm,
        diagnostics,
        schema: "DBC".to_string(),
        objects: 0,
        packages: 0,
        files: vec![file.to_string()],
        provenance,
        stamps: vec![],
        domains: Default::default(),
    })
}

/// Decode a DBC the way Chinese Vector tool chains write them: UTF-8 (with or
/// without BOM), then ANSI/GBK. CP1252 is only a last resort for Latin-1 files.
pub(crate) fn decode<'a>(
    bytes: &'a [u8],
    file: &str,
) -> Result<(std::borrow::Cow<'a, str>, &'static str), String> {
    const BYTE_ORDER_MARK: &[u8] = &[0xEF, 0xBB, 0xBF];
    let bytes = bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok((std::borrow::Cow::Borrowed(text), "UTF-8"));
    }
    let (text, _, had_errors) = encoding_rs::GBK.decode(bytes);
    if !had_errors {
        return Ok((text, "GBK (ANSI)"));
    }
    can_dbc::decode_cp1252(bytes)
        .map(|text| (text, "Windows-1252"))
        .ok_or_else(|| {
            format!("Could not read {file}: it is neither UTF-8, GBK/ANSI nor Windows-1252.")
        })
}

fn ensure_ecu(comm: &mut Comm, ids: &mut HashMap<String, u32>, name: &str) -> Option<u32> {
    let name = name.trim();
    if name.is_empty() || is_placeholder(name) {
        return None;
    }
    if let Some(id) = ids.get(name) {
        return Some(*id);
    }
    let id = comm.ecus.len() as u32;
    comm.ecus.push(Ecu {
        id: EcuId(id),
        name: name.to_string(),
        ethernet_mac: None,
    });
    ids.insert(name.to_string(), id);
    Some(id)
}

fn is_placeholder(name: &str) -> bool {
    name.eq_ignore_ascii_case("Vector__XXX") || name.trim().is_empty()
}

fn numeric_to_f64(value: &NumericValue) -> f64 {
    match value {
        NumericValue::Uint(value) => *value as f64,
        NumericValue::Int(value) => *value as f64,
        NumericValue::Double(value) => *value,
    }
}

fn cycle_ms(dbc: &Dbc, id: MessageId) -> Option<u32> {
    for name in ["GenMsgCycleTime", "CycleTime"] {
        let value = match dbc.resolved_message_attribute(id, name) {
            Some(AttributeValue::Uint(value)) => Some(*value as f64),
            Some(AttributeValue::Int(value)) => Some(*value as f64),
            Some(AttributeValue::Double(value)) => Some(*value),
            _ => None,
        };
        if let Some(value) = value.filter(|value| *value > 0.0) {
            return Some(value.round() as u32);
        }
    }
    None
}

fn is_can_fd(dbc: &Dbc) -> bool {
    let attribute = |name: &str| {
        dbc.attribute_values_database
            .iter()
            .find(|attribute| attribute.name == name)
            .and_then(|attribute| match &attribute.value {
                AttributeValue::String(value) => Some(value.as_str()),
                _ => None,
            })
    };
    if ["BusType", "ProtocolType"]
        .iter()
        .filter_map(|name| attribute(name))
        .any(|value| value.to_ascii_lowercase().contains("fd"))
    {
        return true;
    }
    dbc.messages.iter().any(|message| {
        message.size > 8
            || dbc
                .resolved_message_attribute(message.id, "VFrameFormat")
                .is_some_and(|value| {
                    matches!(value, AttributeValue::String(text) if text.to_ascii_lowercase().contains("fd"))
                })
    })
}

fn message_name(dbc: &Dbc, id: MessageId) -> String {
    dbc.messages
        .iter()
        .find(|message| message.id == id)
        .map(|message| message.name.clone())
        .unwrap_or_else(|| format!("message {}", id.raw()))
}

fn diagnostic(
    severity: Severity,
    code: &str,
    object: Option<Key>,
    message: String,
    file: Option<&str>,
    path: Option<&str>,
) -> Diagnostic {
    Diagnostic {
        severity,
        code: code.to_string(),
        message,
        object,
        arxml_path: path.map(str::to_string),
        source_file: file.map(str::to_string),
        suggested_action: None,
        phase: Phase::Import,
        fix: None,
    }
}
