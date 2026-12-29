//! Import ASAM FIBEX 3.x XML files (clusters, frames, PDUs, signals, ECUs).
//!
//! FIBEX files normally use the `.xml` suffix, so the reader is selected by
//! inspecting the document root (`FIBEX`) instead of the file extension. The
//! internal model is the same as the ARXML/DBC readers: only facts stated by
//! the file are kept and references that cannot be resolved become diagnostics.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use roxmltree::{Document, Node};

use crate::arxml::{Import, SourceFormat, fingerprint};
use crate::model::{
    ByteOrder, Comm, ContainerHeaderType, Diagnostic, Ecu, EcuId, FlexRayChannels, FlexRayCluster,
    FlexRayFrame, Frame, FrameEcuRelation, FrameEcuRelationId, FrameId, FramePduMapping,
    FramePduMappingId, IsignalId, IsignalPduMapping, IsignalPduMappingId, Key, Kind, Network,
    NetworkId, Pdu, PduId, PduKind, Phase, RelationRole, Severity, Signal, Unit, UnitId,
};

fn local_name<'a>(node: Node<'a, 'a>) -> &'a str {
    node.tag_name().name()
}

fn attr<'a>(node: Node<'a, 'a>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|attribute| attribute.name() == name)
        .map(|attribute| attribute.value())
}

fn child<'a, 'b>(node: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    node.children()
        .find(|child| child.is_element() && local_name(*child) == tag)
}

fn children<'a, 'b>(
    node: Node<'a, 'a>,
    tag: &'static str,
) -> impl Iterator<Item = Node<'a, 'a>> + 'b
where
    'a: 'b,
{
    node.children()
        .filter(move |child| child.is_element() && local_name(*child) == tag)
}

fn descendant<'a>(node: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    node.descendants()
        .find(|child| child.is_element() && local_name(*child) == tag)
}

fn text_of(node: Node<'_, '_>) -> String {
    node.text().unwrap_or_default().trim().to_string()
}

fn child_text(node: Node<'_, '_>, tag: &str) -> Option<String> {
    child(node, tag).map(text_of)
}

fn number(node: Node<'_, '_>, tag: &str) -> Option<f64> {
    child_text(node, tag)?.parse().ok()
}

fn descendant_number(node: Node<'_, '_>, tag: &str) -> Option<f64> {
    node.descendants()
        .filter(|child| child.is_element() && local_name(*child) == tag)
        .find_map(|child| {
            let value = text_of(child);
            (!value.is_empty())
                .then(|| value.parse::<f64>().ok())
                .flatten()
        })
}

fn reference(node: Node<'_, '_>, tag: &str) -> Option<String> {
    let target = child(node, tag)?;
    if let Some(value) = attr(target, "ID-REF").or_else(|| attr(target, "IDREF")) {
        let value = value.trim();
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    let value = text_of(target);
    (!value.is_empty()).then_some(value)
}

fn short_name(node: Node<'_, '_>) -> String {
    child_text(node, "SHORT-NAME")
        .filter(|name| !name.is_empty())
        .or_else(|| attr(node, "ID").map(str::to_string))
        .unwrap_or_default()
}

fn description(node: Node<'_, '_>) -> Option<String> {
    child_text(node, "DESC").filter(|text| !text.is_empty())
}

fn yes(node: Node<'_, '_>, tag: &str) -> bool {
    child_text(node, tag)
        .map(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1"))
        .unwrap_or(false)
}

fn byte_order(node: Node<'_, '_>) -> ByteOrder {
    if yes(node, "IS-HIGH-LOW-BYTE-ORDER") {
        ByteOrder::MostSignificantFirst
    } else {
        ByteOrder::LeastSignificantFirst
    }
}

fn cycle_repetition(text: &str) -> u8 {
    let digits: String = text
        .trim()
        .chars()
        .rev()
        .take_while(|ch| ch.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits
        .parse::<u8>()
        .ok()
        .filter(|value| value.is_power_of_two() && *value <= 64)
        .unwrap_or(1)
}

/// True when `text` is an XML document whose root element is `FIBEX`.
pub fn is_fibex_text(text: &str) -> bool {
    let text = text.trim_start_matches('\u{feff}');
    Document::parse(text)
        .ok()
        .is_some_and(|doc| local_name(doc.root_element()) == "FIBEX")
}

pub fn parse_file(path: &Path) -> Result<Import, String> {
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("Could not read {file}: {error}"))?;
    let mut import = parse_text(&file, &text)?;
    import.stamps = vec![(path.display().to_string(), fingerprint(&text))];
    Ok(import)
}

fn diagnostic(
    severity: Severity,
    code: &str,
    object: Option<Key>,
    message: String,
    file: &str,
    path: Option<&str>,
) -> Diagnostic {
    Diagnostic {
        severity,
        code: code.to_string(),
        message,
        object,
        arxml_path: path.map(str::to_string),
        source_file: Some(file.to_string()),
        suggested_action: None,
        phase: Phase::Import,
        fix: None,
    }
}

#[derive(Clone)]
struct CodingInfo {
    length: u32,
    signed: bool,
    base_platform: Option<&'static str>,
    factor: f64,
    offset: f64,
    min: Option<f64>,
    max: Option<f64>,
    min_open: bool,
    max_open: bool,
    values: Vec<(i64, String)>,
    unit: Option<UnitId>,
    unit_name: Option<String>,
    method_name: String,
}

#[derive(Clone)]
struct ChannelInfo {
    name: String,
    flexray_name: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
enum ChannelSide {
    A,
    B,
    Unknown,
}

impl ChannelSide {
    fn channels(&self) -> FlexRayChannels {
        match self {
            Self::A => FlexRayChannels::A,
            Self::B => FlexRayChannels::B,
            Self::Unknown => FlexRayChannels::Ab,
        }
    }
}

#[derive(Clone)]
struct TriggerInfo {
    frame_ref: String,
    channel_id: String,
    channel: ChannelSide,
    slot_id: u16,
    base_cycle: u8,
    cycle_repetition: u8,
}

fn channel_side(info: &ChannelInfo) -> ChannelSide {
    let candidates = [
        info.flexray_name.as_deref().unwrap_or_default(),
        info.name.as_str(),
    ];
    for candidate in candidates {
        let upper = candidate.trim().to_ascii_uppercase();
        if upper.is_empty() {
            continue;
        }
        if upper == "A"
            || upper.ends_with("_A")
            || upper.ends_with("-A")
            || upper.ends_with("CHANNELA")
        {
            return ChannelSide::A;
        }
        if upper == "B"
            || upper.ends_with("_B")
            || upper.ends_with("-B")
            || upper.ends_with("CHANNELB")
        {
            return ChannelSide::B;
        }
    }
    ChannelSide::Unknown
}

fn parse_coding(node: Node<'_, '_>, unit_ids: &HashMap<String, (UnitId, String)>) -> CodingInfo {
    let name = short_name(node);
    let coded_type = child(node, "CODED-TYPE");
    let length = coded_type
        .and_then(|kind| number(kind, "BIT-LENGTH"))
        .unwrap_or_default()
        .round()
        .max(0.0) as u32;
    let base_type = coded_type
        .and_then(|kind| attr(kind, "BASE-DATA-TYPE"))
        .unwrap_or("");
    let upper_base = base_type.to_ascii_uppercase();
    let base_platform = match upper_base.as_str() {
        "A_BOOLEAN" | "BOOLEAN" => Some("boolean"),
        "A_UINT8" | "UINT8" => Some("uint8"),
        "A_UINT16" | "UINT16" => Some("uint16"),
        "A_UINT32" | "UINT32" => Some("uint32"),
        "A_UINT64" | "UINT64" => Some("uint64"),
        "A_INT8" | "SINT8" | "INT8" => Some("sint8"),
        "A_INT16" | "SINT16" | "INT16" => Some("sint16"),
        "A_INT32" | "SINT32" | "INT32" => Some("sint32"),
        "A_INT64" | "SINT64" | "INT64" => Some("sint64"),
        "A_FLOAT32" | "FLOAT32" => Some("float32"),
        "A_FLOAT64" | "FLOAT64" => Some("float64"),
        _ => None,
    };
    let signed = base_platform.is_some_and(|name| name.starts_with("sint"))
        || (upper_base.contains("INT") && !upper_base.contains("UINT"));

    let method = child(node, "COMPU-METHODS").and_then(|methods| child(methods, "COMPU-METHOD"));
    let method_name = method
        .map(short_name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("{name}_Encoding"));
    let unit_ref = method.and_then(|method| reference(method, "UNIT-REF"));
    let (unit, unit_name) = unit_ref
        .as_deref()
        .and_then(|id| unit_ids.get(id))
        .cloned()
        .map(|(id, name)| (Some(id), Some(name)))
        .unwrap_or((None, None));

    let mut factor = 1.0;
    let mut offset = 0.0;
    let mut values = Vec::new();
    let mut min = None;
    let mut max = None;
    let mut min_open = false;
    let mut max_open = false;

    if let Some(method) = method {
        if let Some(rational) = descendant(method, "COMPU-RATIONAL-COEFFS") {
            let numerator: Vec<f64> = child(rational, "COMPU-NUMERATOR")
                .map(|numerator| {
                    numerator
                        .descendants()
                        .filter(|value| value.is_element() && local_name(*value) == "V")
                        .filter_map(|value| text_of(value).parse::<f64>().ok())
                        .collect()
                })
                .unwrap_or_default();
            let denominator = child(rational, "COMPU-DENOMINATOR")
                .and_then(|denominator| {
                    denominator
                        .descendants()
                        .filter(|value| value.is_element() && local_name(*value) == "V")
                        .find_map(|value| text_of(value).parse::<f64>().ok())
                })
                .filter(|value| *value != 0.0)
                .unwrap_or(1.0);
            offset = numerator.first().copied().unwrap_or(0.0) / denominator;
            factor = numerator.get(1).copied().unwrap_or(1.0) / denominator;
        }

        for scale in method
            .descendants()
            .filter(|node| node.is_element() && local_name(*node) == "COMPU-SCALE")
        {
            let Some(constant) = descendant(scale, "COMPU-CONST") else {
                continue;
            };
            let Some(value) = child_text(constant, "VT").filter(|text| !text.is_empty()) else {
                continue;
            };
            let Some(lower) = number(scale, "LOWER-LIMIT") else {
                continue;
            };
            values.push((lower.round() as i64, value));
        }

        let constraints = child(method, "PHYS-CONSTRS").and_then(|constraints| {
            child(constraints, "SCALE-CONSTR").or_else(|| descendant(constraints, "SCALE-CONSTR"))
        });
        if let Some(constraints) = constraints {
            let limit = |tag: &str| -> Option<(Option<f64>, bool)> {
                let element = child(constraints, tag)?;
                let text = text_of(element);
                let open = attr(element, "INTERVAL-TYPE").is_some_and(|kind| {
                    matches!(
                        kind.trim().to_ascii_uppercase().as_str(),
                        "OPEN" | "INFINITE"
                    )
                });
                let value = match text.to_ascii_uppercase().as_str() {
                    "-INF" | "+INF" | "INF" | "INFINITE" | "-INFINITE" => None,
                    _ => Some(text.parse::<f64>().ok()?),
                };
                Some((value, open))
            };
            if let Some((lower, open)) = limit("LOWER-LIMIT") {
                min = lower;
                min_open = open;
            }
            if let Some((upper, open)) = limit("UPPER-LIMIT") {
                max = upper;
                max_open = open;
            }
        } else if descendant(method, "COMPU-RATIONAL-COEFFS").is_some() {
            let raw_scale = method.descendants().find(|node| {
                node.is_element()
                    && local_name(*node) == "COMPU-SCALE"
                    && descendant(*node, "COMPU-RATIONAL-COEFFS").is_some()
            });
            if let Some(scale) = raw_scale {
                let lower = number(scale, "LOWER-LIMIT");
                let upper = number(scale, "UPPER-LIMIT");
                min = lower.map(|value| offset + factor * value);
                max = upper.map(|value| offset + factor * value);
            }
        }
        if factor < 0.0 {
            std::mem::swap(&mut min, &mut max);
            std::mem::swap(&mut min_open, &mut max_open);
        }
    }

    CodingInfo {
        length,
        signed,
        base_platform,
        factor,
        offset,
        min,
        max,
        min_open,
        max_open,
        values,
        unit,
        unit_name,
        method_name,
    }
}

pub fn parse_text(file: &str, text: &str) -> Result<Import, String> {
    let text = text.trim_start_matches('\u{feff}');
    let doc = Document::parse(text).map_err(|error| format!("{file}: {error}"))?;
    let root = doc.root_element();
    if local_name(root) != "FIBEX" {
        return Err(format!(
            "{file}: the document element is <{}>, not <FIBEX>, so this is not a FIBEX file.",
            local_name(root)
        ));
    }
    let mut comm = Comm::default();
    let mut diagnostics = Vec::new();
    let mut provenance = BTreeMap::new();
    let mut indexed = 0usize;
    for node in root.descendants() {
        if node.is_element() && attr(node, "ID").is_some() {
            indexed += 1;
        }
    }

    // Units from UNIT-SPEC/UNITS. Keep their FIBEX display names so signals
    // and methods refer to the same catalog entries after sync.
    let mut unit_ids: HashMap<String, (UnitId, String)> = HashMap::new();
    for unit in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "UNIT")
    {
        let Some(xml_id) = attr(unit, "ID").map(str::to_string) else {
            continue;
        };
        let short = short_name(unit);
        let display = child_text(unit, "DISPLAY-NAME")
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| short.clone());
        let display = display.trim().to_string();
        if display.is_empty() {
            continue;
        }
        let short = if short.trim().is_empty() {
            display.clone()
        } else {
            short.trim().to_string()
        };
        let id = UnitId(comm.units.len() as u32);
        comm.units.push(Unit {
            id,
            short_name: short.clone(),
            long_name: display.clone(),
            display_name: display.clone(),
            factor_si_to_unit: 1.0,
            offset_si_to_unit: 0.0,
        });
        unit_ids.insert(xml_id, (id, display));
    }

    // CODING objects live under PROCESSING-INFORMATION.
    let mut codings: HashMap<String, CodingInfo> = HashMap::new();
    for coding in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "CODING")
    {
        let Some(xml_id) = attr(coding, "ID").map(str::to_string) else {
            continue;
        };
        codings.insert(xml_id, parse_coding(coding, &unit_ids));
    }

    // Global SIGNALs with their coding. The internal model gives every
    // I-Signal exactly one PDU mapping, so a global FIBEX SIGNAL reused by
    // several PDU instances is cloned per instance below.
    let mut signal_defs: HashMap<String, Signal> = HashMap::new();
    let mut coding_methods: HashMap<String, crate::model::CompuMethodId> = HashMap::new();
    for signal in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "SIGNAL")
    {
        let Some(xml_id) = attr(signal, "ID").map(str::to_string) else {
            continue;
        };
        let name = short_name(signal);
        if name.is_empty() {
            continue;
        }
        let coding_ref = reference(signal, "CODING-REF");
        let coding = coding_ref
            .as_deref()
            .and_then(|id| codings.get(id))
            .cloned();
        if coding.is_none() && coding_ref.is_some() {
            diagnostics.push(diagnostic(
                Severity::Warning,
                "RXA-1101",
                None,
                format!(
                    "Signal {name} refers to coding {}, which is not defined in the file; its encoding is kept as raw integer.",
                    coding_ref.as_deref().unwrap_or("?")
                ),
                file,
                None,
            ));
        }
        let one = |value: Option<&CodingInfo>| -> f64 {
            value.map(|coding| coding.factor).unwrap_or(1.0)
        };
        let zero = |value: Option<&CodingInfo>| -> f64 {
            value.map(|coding| coding.offset).unwrap_or(0.0)
        };
        let method_id = if let Some(coding) = coding.as_ref() {
            let key = coding_ref.clone().unwrap_or_else(|| name.clone());
            if let Some(id) = coding_methods.get(&key).copied() {
                Some(id)
            } else {
                let id = crate::model::ensure_named_method(
                    &mut comm,
                    &coding.method_name,
                    coding.unit,
                    coding.factor,
                    coding.offset,
                    &coding.values,
                );
                coding_methods.insert(key, id);
                Some(id)
            }
        } else {
            None
        };
        let base_type = coding
            .as_ref()
            .and_then(|coding| coding.base_platform)
            .and_then(|platform| comm.ensure_platform_base(platform));
        signal_defs.insert(
            xml_id,
            Signal {
                id: IsignalId(0),
                name,
                system_signal: None,
                length: coding.as_ref().map(|coding| coding.length).unwrap_or(0),
                init_value: None,
                signed: coding.as_ref().is_some_and(|coding| coding.signed),
                factor: one(coding.as_ref()),
                offset: zero(coding.as_ref()),
                min: coding.as_ref().and_then(|coding| coding.min),
                max: coding.as_ref().and_then(|coding| coding.max),
                min_open: coding.as_ref().is_some_and(|coding| coding.min_open),
                max_open: coding.as_ref().is_some_and(|coding| coding.max_open),
                unit: coding.as_ref().and_then(|coding| coding.unit_name.clone()),
                compu_method: method_id,
                values: coding
                    .as_ref()
                    .map(|coding| coding.values.clone())
                    .unwrap_or_default(),
                base_type,
                structured_type: None,
                comment: description(signal),
                duplicate_of: None,
            },
        );
    }

    // Channels and their frame triggerings.
    let mut channels: HashMap<String, ChannelInfo> = HashMap::new();
    for channel in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "CHANNEL")
    {
        let Some(xml_id) = attr(channel, "ID").map(str::to_string) else {
            continue;
        };
        let info = ChannelInfo {
            name: short_name(channel),
            flexray_name: child_text(channel, "FLEXRAY-CHANNEL-NAME"),
        };
        channels.insert(xml_id, info);
    }

    // Clusters become networks and own the channels referenced by CHANNEL-REFS.
    let mut channel_network: HashMap<String, NetworkId> = HashMap::new();
    let mut first_network: Option<NetworkId> = None;
    for cluster_node in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "CLUSTER")
    {
        if attr(cluster_node, "ID").is_none() {
            continue;
        }
        let name = short_name(cluster_node);
        let protocol = child_text(cluster_node, "PROTOCOL").unwrap_or_default();
        let is_flexray = protocol.to_ascii_lowercase().contains("flexray")
            || attr(cluster_node, "type")
                .is_some_and(|kind| kind.to_ascii_lowercase().contains("flexray"));
        let channel_refs: Vec<String> = child(cluster_node, "CHANNEL-REFS")
            .map(|refs| {
                children(refs, "CHANNEL-REF")
                    .filter_map(|reference| {
                        attr(reference, "ID-REF")
                            .or_else(|| attr(reference, "IDREF"))
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();

        let flexray = if is_flexray {
            let mut flexray = FlexRayCluster::default();
            if let Some(speed) = number(cluster_node, "SPEED").filter(|speed| *speed > 0.0) {
                flexray.bit_rate = speed.round() as u32;
            }
            let macrotick_us = number(cluster_node, "MACROTICK")
                .filter(|value| *value > 0.0)
                .unwrap_or(1.0);
            let micros = |macroticks: f64| (macroticks * macrotick_us).round().max(0.0) as u32;
            if let Some(cycle) = number(cluster_node, "CYCLE").filter(|value| *value > 0.0) {
                flexray.cycle_length_us = cycle.round().max(0.0) as u32;
            } else if let Some(macros) = number(cluster_node, "MACRO-PER-CYCLE") {
                flexray.cycle_length_us = (macros * macrotick_us).round().max(0.0) as u32;
            }
            if let Some(count) = number(cluster_node, "NUMBER-OF-STATIC-SLOTS") {
                flexray.static_slot_count = count.round().max(0.0) as u16;
            }
            if let Some(value) = number(cluster_node, "STATIC-SLOT") {
                flexray.static_slot_length_us = micros(value);
            }
            if let Some(count) = number(cluster_node, "NUMBER-OF-MINISLOTS") {
                flexray.mini_slot_count = count.round().max(0.0) as u16;
            }
            if let Some(value) = number(cluster_node, "MINISLOT") {
                flexray.mini_slot_length_us = micros(value);
            }
            if let Some(value) = number(cluster_node, "SYMBOL-WINDOW") {
                flexray.symbol_window_us = micros(value);
            }
            if let Some(value) = number(cluster_node, "N-I-T") {
                flexray.nit_us = micros(value);
            }
            if let Some(value) = number(cluster_node, "PAYLOAD-LENGTH-STATIC") {
                flexray.payload_length_static = value.round().clamp(0.0, 127.0) as u8;
            }
            if let Some(value) = number(cluster_node, "COLD-START-ATTEMPTS") {
                flexray.coldstart_attempts = value.round().clamp(1.0, 31.0) as u8;
            }
            if let Some(value) = number(cluster_node, "CYCLE-COUNT-MAX") {
                flexray.cycle_count_max = value.round().clamp(0.0, 63.0) as u8;
            }
            let mut has_a = false;
            let mut has_b = false;
            for channel_id in &channel_refs {
                if let Some(channel) = channels.get(channel_id) {
                    match channel_side(channel) {
                        ChannelSide::A => has_a = true,
                        ChannelSide::B => has_b = true,
                        ChannelSide::Unknown => {}
                    }
                }
            }
            flexray.channels = match (has_a, has_b) {
                (true, false) => FlexRayChannels::A,
                (false, true) => FlexRayChannels::B,
                _ => FlexRayChannels::Ab,
            };
            Some(flexray)
        } else {
            None
        };

        let id = NetworkId(comm.networks.len() as u32);
        let medium = if is_flexray {
            "FlexRay".to_string()
        } else if protocol.trim().is_empty() {
            "FlexRay".to_string()
        } else {
            protocol.trim().to_string()
        };
        let cluster_text = if let Some(flexray) = &flexray {
            format!("FlexRay, {} bit/s", flexray.bit_rate)
        } else {
            medium.clone()
        };
        comm.networks.push(Network {
            id,
            name: name.clone(),
            cluster: cluster_text,
            medium,
            can_fd: false,
            data_rate: None,
            vlans: Vec::new(),
            physical_layer: None,
            flexray,
        });
        if let Some(desc) = description(cluster_node) {
            comm.set_description(Key::new(Kind::Network, id.get()), Some(&desc));
        }
        provenance.insert(
            Key::new(Kind::Network, id.get()),
            (file.to_string(), format!("/Clusters/{name}")),
        );
        first_network.get_or_insert(id);
        for channel_id in channel_refs {
            channel_network.insert(channel_id, id);
        }
    }
    // Channels not named by a cluster ref still belong to the only cluster.
    if let Some(network) = first_network {
        for channel_id in channels.keys() {
            channel_network.entry(channel_id.clone()).or_insert(network);
        }
    }
    if comm.networks.is_empty() && !channels.is_empty() {
        let id = NetworkId(0);
        comm.networks.push(Network {
            id,
            name: "FIBEX".into(),
            cluster: "FlexRay, 10000000 bit/s".into(),
            medium: "FlexRay".into(),
            can_fd: false,
            data_rate: None,
            vlans: Vec::new(),
            physical_layer: None,
            flexray: Some(FlexRayCluster::default()),
        });
        first_network = Some(id);
        for channel_id in channels.keys() {
            channel_network.insert(channel_id.clone(), id);
        }
    } else {
        first_network = comm.networks.first().map(|network| network.id);
    }

    // Triggerings under every channel. They reference frames and carry the
    // FlexRay slot schedule.
    let mut triggers: HashMap<String, TriggerInfo> = HashMap::new();
    let mut frame_triggers: HashMap<String, Vec<TriggerInfo>> = HashMap::new();
    for channel_node in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "CHANNEL")
    {
        let Some(channel_id) = attr(channel_node, "ID").map(str::to_string) else {
            continue;
        };
        let channel_side = channels
            .get(&channel_id)
            .map(channel_side)
            .unwrap_or(ChannelSide::Unknown);
        let Some(triggerings) = child(channel_node, "FRAME-TRIGGERINGS") else {
            continue;
        };
        for triggering in children(triggerings, "FRAME-TRIGGERING") {
            let Some(frame_ref) = reference(triggering, "FRAME-REF") else {
                continue;
            };
            let timing = descendant(triggering, "ABSOLUTELY-SCHEDULED-TIMING")
                .or_else(|| descendant(triggering, "ABSOLUTELY-SCHEDULED-TIMING"));
            let slot = timing
                .and_then(|timing| number(timing, "SLOT-ID"))
                .or_else(|| number(triggering, "SLOT-ID"));
            let Some(slot) = slot else {
                continue;
            };
            let base_cycle = timing
                .and_then(|timing| number(timing, "BASE-CYCLE"))
                .or_else(|| number(triggering, "BASE-CYCLE"))
                .unwrap_or_default()
                .round()
                .clamp(0.0, u8::MAX as f64) as u8;
            let repetition = timing
                .and_then(|timing| {
                    timing
                        .descendants()
                        .filter(|node| node.is_element() && local_name(*node) == "CYCLE-REPETITION")
                        .find_map(|node| {
                            let text = text_of(node);
                            (!text.is_empty()).then(|| cycle_repetition(&text))
                        })
                })
                .or_else(|| {
                    child_text(triggering, "CYCLE-REPETITION").map(|text| cycle_repetition(&text))
                })
                .unwrap_or(1);
            let info = TriggerInfo {
                frame_ref: frame_ref.clone(),
                channel_id: channel_id.clone(),
                channel: channel_side.clone(),
                slot_id: slot.round().clamp(0.0, u16::MAX as f64) as u16,
                base_cycle,
                cycle_repetition: repetition,
            };
            if let Some(trigger_id) = attr(triggering, "ID") {
                triggers.insert(trigger_id.to_string(), info.clone());
            }
            frame_triggers.entry(frame_ref).or_default().push(info);
        }
    }

    // FRAMEs.
    let mut frame_ids: HashMap<String, FrameId> = HashMap::new();
    for frame_node in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "FRAME")
    {
        let Some(xml_id) = attr(frame_node, "ID").map(str::to_string) else {
            continue;
        };
        let name = short_name(frame_node);
        if name.is_empty() {
            continue;
        }
        let length = number(frame_node, "BYTE-LENGTH")
            .unwrap_or_default()
            .round()
            .max(0.0) as u32;
        let schedule = frame_triggers.get(&xml_id).and_then(|list| list.first());
        let network = schedule
            .and_then(|trigger| channel_network.get(&trigger.channel_id).copied())
            .or_else(|| {
                frame_triggers.get(&xml_id).and_then(|list| {
                    list.iter()
                        .find_map(|trigger| channel_network.get(&trigger.channel_id).copied())
                })
            })
            .or(first_network)
            .unwrap_or(NetworkId(0));
        if let Some(list) = frame_triggers.get(&xml_id)
            && list.len() > 1
            && list.iter().any(|trigger| {
                (
                    trigger.slot_id,
                    trigger.base_cycle,
                    trigger.cycle_repetition,
                ) != (
                    schedule.unwrap().slot_id,
                    schedule.unwrap().base_cycle,
                    schedule.unwrap().cycle_repetition,
                )
            })
        {
            diagnostics.push(diagnostic(
                Severity::Warning,
                "RXA-1160",
                Some(Key::new(Kind::Frame, FrameId(comm.frames.len() as u32).get())),
                format!(
                    "Frame {name} has multiple FlexRay triggerings with different timings; only the first schedule is kept."
                ),
                file,
                None,
            ));
        }
        if schedule.is_none() {
            diagnostics.push(diagnostic(
                Severity::Warning,
                "RXA-1102",
                None,
                format!(
                    "Frame {name} has no FlexRay frame triggering, so its slot schedule is unknown."
                ),
                file,
                None,
            ));
        }
        let flexray = schedule.map(|trigger| {
            let mut channel = trigger.channel.channels();
            if let Some(list) = frame_triggers.get(&xml_id) {
                let mut sides = HashSet::new();
                for item in list {
                    match item.channel {
                        ChannelSide::A => sides.insert(0u8),
                        ChannelSide::B => sides.insert(1u8),
                        ChannelSide::Unknown => sides.insert(2u8),
                    };
                }
                if sides.contains(&0) && sides.contains(&1) {
                    channel = FlexRayChannels::Ab;
                } else if sides.len() > 1 || sides.contains(&2) {
                    channel = FlexRayChannels::Ab;
                }
            }
            FlexRayFrame {
                slot_id: trigger.slot_id,
                base_cycle: trigger.base_cycle,
                cycle_repetition: trigger.cycle_repetition,
                channel,
                payload_preamble: false,
                message_id: None,
            }
        });
        let id = FrameId(comm.frames.len() as u32);
        comm.frames.push(Frame {
            id,
            name: name.clone(),
            can_id: 0,
            network,
            length,
            cycle_ms: None,
            extended: false,
            can_fd: false,
            ethernet: None,
            flexray,
            vlan_id: None,
        });
        if let Some(desc) = description(frame_node) {
            comm.set_description(Key::new(Kind::Frame, id.get()), Some(&desc));
        }
        provenance.insert(
            Key::new(Kind::Frame, id.get()),
            (file.to_string(), format!("/Frames/{name}")),
        );
        frame_ids.insert(xml_id, id);
    }

    // PDUs.
    let mut pdu_ids: HashMap<String, PduId> = HashMap::new();
    for pdu_node in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "PDU")
    {
        let Some(xml_id) = attr(pdu_node, "ID").map(str::to_string) else {
            continue;
        };
        let name = short_name(pdu_node);
        if name.is_empty() {
            continue;
        }
        let length = number(pdu_node, "BYTE-LENGTH")
            .unwrap_or_default()
            .round()
            .max(0.0) as u32;
        let id = PduId(comm.pdus.len() as u32);
        comm.pdus.push(Pdu {
            id,
            name: name.clone(),
            length,
            kind: PduKind::Signal,
            header_type: ContainerHeaderType::default(),
            selector: None,
            secured: None,
        });
        if let Some(desc) = description(pdu_node) {
            comm.set_description(Key::new(Kind::Pdu, id.get()), Some(&desc));
        }
        provenance.insert(
            Key::new(Kind::Pdu, id.get()),
            (file.to_string(), format!("/Pdus/{name}")),
        );
        pdu_ids.insert(xml_id, id);
    }

    // FRAME -> PDU mappings. FIBEX PDU-INSTANCE BIT-POSITION is the position
    // of the PDU's least significant byte (in DBC-style bit numbers); the
    // internal model stores the byte-aligned start offset.
    for frame_node in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "FRAME")
    {
        let Some(xml_id) = attr(frame_node, "ID") else {
            continue;
        };
        let Some(&frame_id) = frame_ids.get(xml_id) else {
            continue;
        };
        let frame_bytes = comm.frames[frame_id.index()].length;
        for instance in frame_node
            .descendants()
            .filter(|node| node.is_element() && local_name(*node) == "PDU-INSTANCE")
        {
            let Some(pdu_ref) = reference(instance, "PDU-REF") else {
                continue;
            };
            let Some(&pdu_id) = pdu_ids.get(&pdu_ref) else {
                diagnostics.push(diagnostic(
                    Severity::Warning,
                    "RXA-1101",
                    Some(Key::new(Kind::Frame, frame_id.get())),
                    format!(
                        "Frame {} maps PDU {pdu_ref}, which is not defined in the file.",
                        comm.frames[frame_id.index()].name
                    ),
                    file,
                    None,
                ));
                continue;
            };
            let order = byte_order(instance);
            let bit_position = number(instance, "BIT-POSITION").unwrap_or_default();
            let pdu_bytes = comm.pdus[pdu_id.index()].length;
            let lsb_byte = (bit_position / 8.0).round() as i64;
            let start_byte = if order == ByteOrder::MostSignificantFirst {
                let standard = lsb_byte - (pdu_bytes as i64 - 1);
                if standard >= 0 && standard + pdu_bytes as i64 <= frame_bytes as i64 {
                    standard
                } else {
                    // Some exporters write the byte-aligned start directly.
                    lsb_byte.max(0)
                }
            } else {
                lsb_byte
            };
            let start_position = (start_byte.max(0) as u32).saturating_mul(8);
            let id = FramePduMappingId(comm.frame_pdu_mappings.len() as u32);
            comm.frame_pdu_mappings.push(FramePduMapping {
                id,
                frame: frame_id,
                pdu: pdu_id,
                start_position,
                byte_order: order,
            });
        }
    }

    // PDU -> Signal mappings. Each instance becomes its own I-Signal so it has
    // exactly one PDU position; repeated uses of one global SIGNAL point back
    // to the first instance as duplicates, matching the ARXML reader.
    let mut first_signal: HashMap<String, IsignalId> = HashMap::new();
    let mut used_global: HashSet<String> = HashSet::new();
    for pdu_node in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "PDU")
    {
        let Some(xml_id) = attr(pdu_node, "ID") else {
            continue;
        };
        let Some(&pdu_id) = pdu_ids.get(xml_id) else {
            continue;
        };
        for instance in pdu_node
            .descendants()
            .filter(|node| node.is_element() && local_name(*node) == "SIGNAL-INSTANCE")
        {
            let Some(signal_ref) = reference(instance, "SIGNAL-REF") else {
                continue;
            };
            let Some(definition) = signal_defs.get(&signal_ref) else {
                diagnostics.push(diagnostic(
                    Severity::Warning,
                    "RXA-1101",
                    Some(Key::new(Kind::Pdu, pdu_id.get())),
                    format!(
                        "PDU {} maps signal {signal_ref}, which is not defined in the file.",
                        comm.pdus[pdu_id.index()].name
                    ),
                    file,
                    None,
                ));
                continue;
            };
            let duplicate_of = first_signal.get(&signal_ref).copied();
            let isignal = IsignalId(comm.signals.len() as u32);
            let mut signal = definition.clone();
            signal.id = isignal;
            signal.duplicate_of = duplicate_of;
            let signal_name = signal.name.clone();
            comm.signals.push(signal);
            if duplicate_of.is_none() {
                first_signal.insert(signal_ref.clone(), isignal);
            }
            used_global.insert(signal_ref.clone());
            provenance.insert(
                Key::new(Kind::Signal, isignal.get()),
                (file.to_string(), format!("/Signals/{signal_name}")),
            );
            let start_bit = number(instance, "BIT-POSITION")
                .unwrap_or_default()
                .round()
                .max(0.0) as u32;
            let update_bit =
                number(instance, "UPDATE-BIT-POSITION").map(|value| value.round().max(0.0) as u32);
            let id = IsignalPduMappingId(comm.isignal_pdu_mappings.len() as u32);
            comm.isignal_pdu_mappings.push(IsignalPduMapping {
                id,
                isignal,
                pdu: pdu_id,
                start_bit,
                byte_order: byte_order(instance),
                update_bit,
            });
        }
    }
    for (xml_id, definition) in &signal_defs {
        if !used_global.contains(xml_id) {
            diagnostics.push(diagnostic(
                Severity::Warning,
                "RXA-1107",
                None,
                format!(
                    "Signal {} is not mapped into any PDU, so it is not part of the traffic.",
                    definition.name
                ),
                file,
                None,
            ));
        }
    }

    // ECUs and their connectors.
    let mut ecu_ids: HashMap<String, EcuId> = HashMap::new();
    let mut ecu_nodes = Vec::new();
    for ecu_node in root
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "ECU")
    {
        let Some(xml_id) = attr(ecu_node, "ID").map(str::to_string) else {
            continue;
        };
        let name = short_name(ecu_node);
        if name.is_empty() {
            continue;
        }
        let id = EcuId(comm.ecus.len() as u32);
        comm.ecus.push(Ecu {
            id,
            name: name.clone(),
            ethernet_mac: None,
        });
        if let Some(desc) = description(ecu_node) {
            comm.set_description(Key::new(Kind::Ecu, id.get()), Some(&desc));
        }
        provenance.insert(
            Key::new(Kind::Ecu, id.get()),
            (file.to_string(), format!("/ECUs/{name}")),
        );
        ecu_ids.insert(xml_id, id);
        ecu_nodes.push(ecu_node);
    }

    for ecu_node in ecu_nodes {
        let Some(xml_id) = attr(ecu_node, "ID") else {
            continue;
        };
        let Some(&ecu_id) = ecu_ids.get(xml_id) else {
            continue;
        };
        let Some(connectors) = child(ecu_node, "CONNECTORS") else {
            continue;
        };
        for connector in children(connectors, "CONNECTOR") {
            if let Some(channel_ref) = reference(connector, "CHANNEL-REF")
                && let Some(network) = channel_network.get(&channel_ref).copied()
            {
                comm.ensure_ecu_network(ecu_id, network);
            }
            for (list_tag, port_tag, role) in [
                ("INPUTS", "INPUT-PORT", RelationRole::Receiver),
                ("OUTPUTS", "OUTPUT-PORT", RelationRole::Sender),
            ] {
                let Some(list) = child(connector, list_tag) else {
                    continue;
                };
                for port in children(list, port_tag) {
                    let Some(trigger_ref) =
                        descendant(port, "FRAME-TRIGGERING-REF").and_then(|reference| {
                            attr(reference, "ID-REF")
                                .or_else(|| attr(reference, "IDREF"))
                                .map(str::to_string)
                        })
                    else {
                        continue;
                    };
                    let Some(trigger) = triggers.get(&trigger_ref) else {
                        continue;
                    };
                    let Some(&frame_id) = frame_ids.get(&trigger.frame_ref) else {
                        continue;
                    };
                    let frame_pdus: Vec<PduId> = comm
                        .frame_pdu_mappings
                        .iter()
                        .filter(|mapping| mapping.frame == frame_id)
                        .map(|mapping| mapping.pdu)
                        .collect();
                    for pdu_id in frame_pdus {
                        comm.ensure_pdu_ecu(pdu_id, ecu_id, role);
                    }
                    if role == RelationRole::Sender
                        && !comm.frame_ecu_relations.iter().any(|relation| {
                            relation.frame == frame_id
                                && relation.ecu == ecu_id
                                && relation.role == RelationRole::Sender
                        })
                    {
                        let id = FrameEcuRelationId(comm.frame_ecu_relations.len() as u32);
                        comm.frame_ecu_relations.push(FrameEcuRelation {
                            id,
                            frame: frame_id,
                            ecu: ecu_id,
                            role: RelationRole::Sender,
                        });
                    }
                }
            }
        }
    }

    let version = attr(root, "VERSION").unwrap_or("unknown");
    let schema = format!("FIBEX {version}");
    diagnostics.push(diagnostic(
        Severity::Info,
        "RXA-1113",
        None,
        format!(
            "Read {} signal(s), {} PDU(s), {} frame(s), {} ECU(s) and {} network(s) from FIBEX {version}.",
            comm.signals.len(),
            comm.pdus.len(),
            comm.frames.len(),
            comm.ecus.len(),
            comm.networks.len()
        ),
        file,
        None,
    ));

    Ok(Import {
        format: SourceFormat::Fibex,
        comm,
        diagnostics,
        schema,
        objects: indexed,
        packages: 0,
        files: vec![file.to_string()],
        provenance,
        stamps: vec![],
        domains: Default::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<fx:FIBEX xmlns:fx="http://www.asam.net/xml/fbx"
          xmlns:ho="http://www.asam.net/xml"
          xmlns:flexray="http://www.asam.net/xml/fbx/flexray"
          xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
          VERSION="3.1.0">
  <fx:PROJECT ID="Project_1"><ho:SHORT-NAME>Sample</ho:SHORT-NAME></fx:PROJECT>
  <fx:ELEMENTS>
    <fx:CLUSTERS>
      <fx:CLUSTER ID="Cluster_1" xsi:type="flexray:CLUSTER-TYPE">
        <ho:SHORT-NAME>FlexCluster</ho:SHORT-NAME>
        <ho:DESC>Cluster description</ho:DESC>
        <fx:SPEED>10000000</fx:SPEED>
        <fx:PROTOCOL xsi:type="flexray:PROTOCOL-TYPE">FlexRay</fx:PROTOCOL>
        <fx:CHANNEL-REFS>
          <fx:CHANNEL-REF ID-REF="Channel_A"/>
          <fx:CHANNEL-REF ID-REF="Channel_B"/>
        </fx:CHANNEL-REFS>
        <fx:COLD-START-ATTEMPTS>4</fx:COLD-START-ATTEMPTS>
        <flexray:MINISLOT>3</flexray:MINISLOT>
        <flexray:N-I-T>20</flexray:N-I-T>
        <flexray:STATIC-SLOT>21</flexray:STATIC-SLOT>
        <flexray:SYMBOL-WINDOW>8</flexray:SYMBOL-WINDOW>
        <flexray:MACRO-PER-CYCLE>1000</flexray:MACRO-PER-CYCLE>
        <flexray:MACROTICK>5</flexray:MACROTICK>
        <flexray:NUMBER-OF-MINISLOTS>20</flexray:NUMBER-OF-MINISLOTS>
        <flexray:NUMBER-OF-STATIC-SLOTS>8</flexray:NUMBER-OF-STATIC-SLOTS>
        <flexray:PAYLOAD-LENGTH-STATIC>16</flexray:PAYLOAD-LENGTH-STATIC>
        <flexray:CYCLE>5000</flexray:CYCLE>
      </fx:CLUSTER>
    </fx:CLUSTERS>
    <fx:CHANNELS>
      <fx:CHANNEL ID="Channel_A" xsi:type="flexray:CHANNEL-TYPE">
        <ho:SHORT-NAME>Channel_A</ho:SHORT-NAME>
        <fx:FRAME-TRIGGERINGS>
          <fx:FRAME-TRIGGERING ID="TriggerA">
            <fx:TIMINGS><fx:ABSOLUTELY-SCHEDULED-TIMING>
              <fx:SLOT-ID xsi:type="flexray:SLOT-ID-TYPE">1</fx:SLOT-ID>
              <fx:BASE-CYCLE>0</fx:BASE-CYCLE>
              <fx:CYCLE-REPETITION>1</fx:CYCLE-REPETITION>
            </fx:ABSOLUTELY-SCHEDULED-TIMING></fx:TIMINGS>
            <fx:FRAME-REF ID-REF="Frame_F1"/>
          </fx:FRAME-TRIGGERING>
        </fx:FRAME-TRIGGERINGS>
        <flexray:FLEXRAY-CHANNEL-NAME>A</flexray:FLEXRAY-CHANNEL-NAME>
      </fx:CHANNEL>
      <fx:CHANNEL ID="Channel_B" xsi:type="flexray:CHANNEL-TYPE">
        <ho:SHORT-NAME>Channel_B</ho:SHORT-NAME>
        <fx:FRAME-TRIGGERINGS>
          <fx:FRAME-TRIGGERING ID="TriggerB">
            <fx:TIMINGS><fx:ABSOLUTELY-SCHEDULED-TIMING>
              <fx:SLOT-ID xsi:type="flexray:SLOT-ID-TYPE">1</fx:SLOT-ID>
              <fx:BASE-CYCLE>0</fx:BASE-CYCLE>
              <fx:CYCLE-REPETITION>1</fx:CYCLE-REPETITION>
            </fx:ABSOLUTELY-SCHEDULED-TIMING></fx:TIMINGS>
            <fx:FRAME-REF ID-REF="Frame_F1"/>
          </fx:FRAME-TRIGGERING>
          <fx:FRAME-TRIGGERING ID="TriggerF2">
            <fx:TIMINGS><fx:ABSOLUTELY-SCHEDULED-TIMING>
              <fx:SLOT-ID xsi:type="flexray:SLOT-ID-TYPE">2</fx:SLOT-ID>
              <fx:BASE-CYCLE>1</fx:BASE-CYCLE>
              <fx:CYCLE-REPETITION>2</fx:CYCLE-REPETITION>
            </fx:ABSOLUTELY-SCHEDULED-TIMING></fx:TIMINGS>
            <fx:FRAME-REF ID-REF="Frame_F2"/>
          </fx:FRAME-TRIGGERING>
        </fx:FRAME-TRIGGERINGS>
        <flexray:FLEXRAY-CHANNEL-NAME>B</flexray:FLEXRAY-CHANNEL-NAME>
      </fx:CHANNEL>
    </fx:CHANNELS>
    <fx:ECUS>
      <fx:ECU ID="ECU_A">
        <ho:SHORT-NAME>EcuA</ho:SHORT-NAME>
        <ho:DESC>Sender ECU</ho:DESC>
        <fx:CONNECTORS>
          <fx:CONNECTOR ID="Conn_A" xsi:type="flexray:CONNECTOR-TYPE">
            <fx:CHANNEL-REF ID-REF="Channel_A"/>
            <fx:OUTPUTS>
              <fx:OUTPUT-PORT ID="Out_A">
                <fx:FRAME-TRIGGERING-REF ID-REF="TriggerA"/>
                <fx:COMPLETE-FRAME/>
              </fx:OUTPUT-PORT>
            </fx:OUTPUTS>
          </fx:CONNECTOR>
        </fx:CONNECTORS>
      </fx:ECU>
      <fx:ECU ID="ECU_B">
        <ho:SHORT-NAME>EcuB</ho:SHORT-NAME>
        <fx:CONNECTORS>
          <fx:CONNECTOR ID="Conn_B" xsi:type="flexray:CONNECTOR-TYPE">
            <fx:CHANNEL-REF ID-REF="Channel_B"/>
            <fx:INPUTS>
              <fx:INPUT-PORT ID="In_B">
                <fx:FRAME-TRIGGERING-REF ID-REF="TriggerB"/>
                <fx:COMPLETE-FRAME/>
              </fx:INPUT-PORT>
            </fx:INPUTS>
          </fx:CONNECTOR>
        </fx:CONNECTORS>
      </fx:ECU>
    </fx:ECUS>
    <fx:PDUS>
      <fx:PDU ID="PDU_1">
        <ho:SHORT-NAME>PduOne</ho:SHORT-NAME>
        <fx:BYTE-LENGTH>8</fx:BYTE-LENGTH>
        <fx:PDU-TYPE>APPLICATION</fx:PDU-TYPE>
        <fx:SIGNAL-INSTANCES>
          <fx:SIGNAL-INSTANCE ID="SI_1">
            <fx:BIT-POSITION>0</fx:BIT-POSITION>
            <fx:IS-HIGH-LOW-BYTE-ORDER>true</fx:IS-HIGH-LOW-BYTE-ORDER>
            <fx:SIGNAL-REF ID-REF="Signal_S1"/>
          </fx:SIGNAL-INSTANCE>
          <fx:SIGNAL-INSTANCE ID="SI_2">
            <fx:BIT-POSITION>8</fx:BIT-POSITION>
            <fx:IS-HIGH-LOW-BYTE-ORDER>false</fx:IS-HIGH-LOW-BYTE-ORDER>
            <fx:SIGNAL-REF ID-REF="Signal_S2"/>
          </fx:SIGNAL-INSTANCE>
        </fx:SIGNAL-INSTANCES>
      </fx:PDU>
    </fx:PDUS>
    <fx:FRAMES>
      <fx:FRAME ID="Frame_F1">
        <ho:SHORT-NAME>FrameOne</ho:SHORT-NAME>
        <ho:DESC>First frame</ho:DESC>
        <fx:BYTE-LENGTH>8</fx:BYTE-LENGTH>
        <fx:PDU-INSTANCES>
          <fx:PDU-INSTANCE ID="PI_1">
            <fx:PDU-REF ID-REF="PDU_1"/>
            <fx:BIT-POSITION>56</fx:BIT-POSITION>
            <fx:IS-HIGH-LOW-BYTE-ORDER>true</fx:IS-HIGH-LOW-BYTE-ORDER>
          </fx:PDU-INSTANCE>
        </fx:PDU-INSTANCES>
      </fx:FRAME>
      <fx:FRAME ID="Frame_F2">
        <ho:SHORT-NAME>FrameTwo</ho:SHORT-NAME>
        <fx:BYTE-LENGTH>16</fx:BYTE-LENGTH>
        <fx:PDU-INSTANCES>
          <fx:PDU-INSTANCE ID="PI_2">
            <fx:PDU-REF ID-REF="PDU_1"/>
            <fx:BIT-POSITION>120</fx:BIT-POSITION>
            <fx:IS-HIGH-LOW-BYTE-ORDER>true</fx:IS-HIGH-LOW-BYTE-ORDER>
          </fx:PDU-INSTANCE>
        </fx:PDU-INSTANCES>
      </fx:FRAME>
    </fx:FRAMES>
    <fx:SIGNALS>
      <fx:SIGNAL ID="Signal_S1">
        <ho:SHORT-NAME>SigOne</ho:SHORT-NAME>
        <ho:DESC>Scaled signal</ho:DESC>
        <fx:CODING-REF ID-REF="Coding_1"/>
      </fx:SIGNAL>
      <fx:SIGNAL ID="Signal_S2">
        <ho:SHORT-NAME>SigTwo</ho:SHORT-NAME>
        <fx:CODING-REF ID-REF="Coding_2"/>
      </fx:SIGNAL>
    </fx:SIGNALS>
  </fx:ELEMENTS>
  <fx:PROCESSING-INFORMATION>
    <fx:UNIT-SPEC><fx:UNITS>
      <fx:UNIT ID="Unit_Volt">
        <ho:SHORT-NAME>Unit_V</ho:SHORT-NAME>
        <ho:DISPLAY-NAME>V</ho:DISPLAY-NAME>
      </fx:UNIT>
    </fx:UNITS></fx:UNIT-SPEC>
    <fx:CODINGS>
      <fx:CODING ID="Coding_1">
        <ho:SHORT-NAME>CodingOne</ho:SHORT-NAME>
        <ho:CODED-TYPE ho:BASE-DATA-TYPE="A_UINT8" CATEGORY="STANDARD-LENGTH-TYPE">
          <ho:BIT-LENGTH>8</ho:BIT-LENGTH>
        </ho:CODED-TYPE>
        <ho:COMPU-METHODS><ho:COMPU-METHOD>
          <ho:SHORT-NAME>LinearOne</ho:SHORT-NAME>
          <ho:CATEGORY>LINEAR</ho:CATEGORY>
          <ho:UNIT-REF ID-REF="Unit_Volt"/>
          <ho:PHYS-CONSTRS><ho:SCALE-CONSTR>
            <ho:LOWER-LIMIT>5</ho:LOWER-LIMIT>
            <ho:UPPER-LIMIT>30</ho:UPPER-LIMIT>
          </ho:SCALE-CONSTR></ho:PHYS-CONSTRS>
          <ho:COMPU-INTERNAL-TO-PHYS><ho:COMPU-SCALES><ho:COMPU-SCALE>
            <ho:COMPU-RATIONAL-COEFFS>
              <ho:COMPU-NUMERATOR><ho:V>10</ho:V><ho:V>5</ho:V></ho:COMPU-NUMERATOR>
              <ho:COMPU-DENOMINATOR><ho:V>2</ho:V></ho:COMPU-DENOMINATOR>
            </ho:COMPU-RATIONAL-COEFFS>
          </ho:COMPU-SCALE></ho:COMPU-SCALES></ho:COMPU-INTERNAL-TO-PHYS>
        </ho:COMPU-METHOD></ho:COMPU-METHODS>
      </fx:CODING>
      <fx:CODING ID="Coding_2">
        <ho:SHORT-NAME>CodingTwo</ho:SHORT-NAME>
        <ho:CODED-TYPE ho:BASE-DATA-TYPE="A_INT16" CATEGORY="STANDARD-LENGTH-TYPE">
          <ho:BIT-LENGTH>16</ho:BIT-LENGTH>
        </ho:CODED-TYPE>
        <ho:COMPU-METHODS><ho:COMPU-METHOD>
          <ho:SHORT-NAME>TextTwo</ho:SHORT-NAME>
          <ho:CATEGORY>TEXTTABLE</ho:CATEGORY>
          <ho:COMPU-INTERNAL-TO-PHYS><ho:COMPU-SCALES>
            <ho:COMPU-SCALE>
              <ho:LOWER-LIMIT>0</ho:LOWER-LIMIT><ho:UPPER-LIMIT>0</ho:UPPER-LIMIT>
              <ho:COMPU-CONST><ho:VT>Off</ho:VT></ho:COMPU-CONST>
            </ho:COMPU-SCALE>
            <ho:COMPU-SCALE>
              <ho:LOWER-LIMIT>1</ho:LOWER-LIMIT><ho:UPPER-LIMIT>1</ho:UPPER-LIMIT>
              <ho:COMPU-CONST><ho:VT>On</ho:VT></ho:COMPU-CONST>
            </ho:COMPU-SCALE>
          </ho:COMPU-SCALES></ho:COMPU-INTERNAL-TO-PHYS>
        </ho:COMPU-METHOD></ho:COMPU-METHODS>
      </fx:CODING>
    </fx:CODINGS>
  </fx:PROCESSING-INFORMATION>
</fx:FIBEX>
"##;

    #[test]
    fn fibex_xml_is_detected_and_imported_through_xml_files() {
        assert!(is_fibex_text(SAMPLE));
        assert!(!is_fibex_text("<AUTOSAR/>"));
        let import = crate::import::parse_entries(&[("sample.xml".into(), SAMPLE.into())])
            .expect("FIBEX through the generic importer");
        assert_eq!(import.format, SourceFormat::Fibex);
        assert_eq!(import.schema, "FIBEX 3.1.0");
        assert_eq!(import.files, vec!["sample.xml"]);

        let comm = import.comm;
        assert_eq!(comm.signals.len(), 2);
        assert_eq!(comm.pdus.len(), 1);
        assert_eq!(comm.frames.len(), 2);
        assert_eq!(comm.ecus.len(), 2);
        assert_eq!(comm.networks.len(), 1);

        let network = &comm.networks[0];
        assert_eq!(network.name, "FlexCluster");
        assert_eq!(network.medium, "FlexRay");
        let cluster = network.flexray.as_ref().expect("FlexRay cluster");
        assert_eq!(cluster.bit_rate, 10_000_000);
        assert_eq!(cluster.cycle_length_us, 5000);
        assert_eq!(cluster.static_slot_count, 8);
        assert_eq!(cluster.static_slot_length_us, 105);
        assert_eq!(cluster.mini_slot_count, 20);
        assert_eq!(cluster.mini_slot_length_us, 15);
        assert_eq!(cluster.symbol_window_us, 40);
        assert_eq!(cluster.nit_us, 100);
        assert_eq!(cluster.payload_length_static, 16);
        assert_eq!(cluster.coldstart_attempts, 4);
        assert_eq!(cluster.channels, FlexRayChannels::Ab);

        let f1 = comm.frame(FrameId(0)).expect("frame 1");
        let s1 = f1.flexray.as_ref().expect("schedule 1");
        assert_eq!((s1.slot_id, s1.base_cycle, s1.cycle_repetition), (1, 0, 1));
        assert_eq!(s1.channel, FlexRayChannels::Ab);
        assert_eq!(
            comm.frame(f1.id).map(|frame| frame.name.as_str()),
            Some("FrameOne")
        );
        assert_eq!(
            comm.description(Key::new(Kind::Frame, f1.id.get())),
            Some("First frame")
        );
        let f2 = comm.frame(FrameId(1)).expect("frame 2");
        let s2 = f2.flexray.as_ref().expect("schedule 2");
        assert_eq!((s2.slot_id, s2.base_cycle, s2.cycle_repetition), (2, 1, 2));
        assert_eq!(s2.channel, FlexRayChannels::B);

        let mappings: Vec<_> = comm.frame_pdu_mappings.iter().collect();
        assert_eq!(mappings.len(), 2);
        assert_eq!(mappings[0].start_position, 0);
        assert_eq!(mappings[1].start_position, 64);
        assert_eq!(mappings[0].byte_order, ByteOrder::MostSignificantFirst);

        let sig1 = comm.signal(IsignalId(0)).expect("signal 1");
        assert_eq!(sig1.name, "SigOne");
        assert_eq!(sig1.length, 8);
        assert!(!sig1.signed);
        assert_eq!(sig1.factor, 2.5);
        assert_eq!(sig1.offset, 5.0);
        assert_eq!(sig1.min, Some(5.0));
        assert_eq!(sig1.max, Some(30.0));
        assert_eq!(sig1.unit.as_deref(), Some("V"));
        assert_eq!(sig1.comment.as_deref(), Some("Scaled signal"));
        assert_eq!(
            sig1.base_type
                .and_then(|id| comm.base_type(id))
                .map(|base| base.name.as_str()),
            Some("uint8")
        );
        let sig2 = comm.signal(IsignalId(1)).expect("signal 2");
        assert_eq!(sig2.length, 16);
        assert!(sig2.signed);
        assert_eq!(
            sig2.values,
            vec![(0, "Off".to_string()), (1, "On".to_string())]
        );
        assert_eq!(
            sig2.base_type
                .and_then(|id| comm.base_type(id))
                .map(|base| base.name.as_str()),
            Some("sint16")
        );

        let pdu = comm.pdu(PduId(0)).expect("pdu");
        assert_eq!(pdu.name, "PduOne");
        assert_eq!(pdu.length, 8);
        let signal_mappings: Vec<_> = comm.isignal_pdu_mappings.iter().collect();
        assert_eq!(signal_mappings.len(), 2);
        assert_eq!(signal_mappings[0].start_bit, 0);
        assert_eq!(
            signal_mappings[0].byte_order,
            ByteOrder::MostSignificantFirst
        );
        assert_eq!(signal_mappings[1].start_bit, 8);
        assert_eq!(
            signal_mappings[1].byte_order,
            ByteOrder::LeastSignificantFirst
        );

        assert_eq!(comm.frame_senders(f1.id), vec![EcuId(0)]);
        assert_eq!(comm.frame_receivers(f1.id), vec![EcuId(1)]);
        assert_eq!(comm.networks_of_ecu(EcuId(0)), vec![NetworkId(0)]);
        assert_eq!(comm.networks_of_ecu(EcuId(1)), vec![NetworkId(0)]);
        assert_eq!(
            comm.ecu(EcuId(0)).map(|ecu| ecu.name.as_str()),
            Some("EcuA")
        );
        assert_eq!(
            comm.description(Key::new(Kind::Ecu, 0u32)),
            Some("Sender ECU")
        );
        assert!(import.diagnostics.iter().any(|d| d.code == "RXA-1113"));
        assert!(
            !import
                .diagnostics
                .iter()
                .any(|d| d.severity == Severity::Error)
        );
    }

    #[test]
    fn fibex_xml_path_with_xml_extension_is_detected_and_keeps_stamps() {
        let path = std::env::temp_dir().join(format!(
            "roxy-arxml-fibex-{}-{}.xml",
            std::process::id(),
            std::thread::current().name().unwrap_or("test").len()
        ));
        std::fs::write(&path, SAMPLE).expect("write temporary FIBEX file");
        let result = crate::import::parse_files(std::slice::from_ref(&path));
        let _ = std::fs::remove_file(&path);
        let import = result.expect("FIBEX path with .xml extension");
        assert_eq!(import.format, SourceFormat::Fibex);
        assert_eq!(import.comm.frames.len(), 2);
        assert_eq!(import.stamps.len(), 1);
        assert_eq!(import.stamps[0].0, path.display().to_string());
    }

    #[test]
    fn exported_fibex_round_trips_through_the_importer() {
        let text = include_str!("../samples/flexray-demo.arxml");
        let import = crate::import::parse_entries(&[("flexray-demo.arxml".into(), text.into())])
            .expect("read public FlexRay sample");
        let mut project = crate::model::Project {
            comm: import.comm,
            ..crate::model::Project::default()
        };
        crate::model::sync_encoding_catalog(&mut project);
        let (xml, report) = crate::fibex_export::fibex(&project, None);
        assert!(!report.blocked(), "{:?}", report.lines);
        let reread = parse_text("exported.xml", &xml).expect("re-import exported FIBEX");
        assert_eq!(reread.format, SourceFormat::Fibex);
        assert_eq!(reread.comm.networks.len(), 1);
        assert_eq!(reread.comm.frames.len(), project.comm.frames.len());
        assert_eq!(reread.comm.pdus.len(), project.comm.pdus.len());
        assert_eq!(reread.comm.ecus.len(), project.comm.ecus.len());
        for original in &project.comm.frames {
            let Some(schedule) = &original.flexray else {
                continue;
            };
            let copied = reread
                .comm
                .frames
                .iter()
                .find(|frame| frame.name == original.name)
                .unwrap_or_else(|| panic!("frame {} missing after round trip", original.name));
            let copied_schedule = copied.flexray.as_ref().expect("FlexRay schedule");
            assert_eq!(copied_schedule.slot_id, schedule.slot_id);
            assert_eq!(copied_schedule.base_cycle, schedule.base_cycle);
            assert_eq!(copied_schedule.cycle_repetition, schedule.cycle_repetition);
            assert_eq!(copied_schedule.channel, schedule.channel);
            assert_eq!(copied.network, original.network);
            assert_eq!(copied.length, original.length);
        }
        for original in &project.comm.signals {
            let Some(copied) = reread
                .comm
                .signals
                .iter()
                .find(|signal| signal.name == original.name)
            else {
                continue;
            };
            assert_eq!(copied.length, original.length);
            assert_eq!(copied.factor, original.factor);
            assert_eq!(copied.offset, original.offset);
            assert_eq!(copied.values, original.values);
            assert_eq!(copied.unit, original.unit);
        }
    }
}
