//! Package rendering and the small number/name helpers every package uses.

use super::*;
use crate::model::{BaseTypeId, EthernetPhysicalLayer, Network};

pub(super) fn render_package(name: &str, tree: &Tree, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    let inner = "  ".repeat(depth + 1);
    let _ = writeln!(out, "{pad}<AR-PACKAGE>");
    let _ = writeln!(out, "{inner}<SHORT-NAME>{}</SHORT-NAME>", escape(name));
    if !tree.elements.is_empty() {
        let _ = writeln!(out, "{inner}<ELEMENTS>");
        for element in &tree.elements {
            for line in element.lines() {
                let _ = writeln!(out, "{inner}  {line}");
            }
        }
        let _ = writeln!(out, "{inner}</ELEMENTS>");
    }
    if !tree.children.is_empty() {
        let _ = writeln!(out, "{inner}<AR-PACKAGES>");
        for (child, child_tree) in &tree.children {
            render_package(child, child_tree, depth + 2, out);
        }
        let _ = writeln!(out, "{inner}</AR-PACKAGES>");
    }
    let _ = writeln!(out, "{pad}</AR-PACKAGE>");
}

/// The BaseType a written signal references. A catalog entry keeps the matrix's
/// own declaration; a signal that states no base type gets the platform type the
/// generator would choose, defined locally in the written file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum BaseKey {
    Catalog(BaseTypeId),
    Platform(String),
}

pub(super) fn base_key(comm: &Comm, signal: &Signal) -> BaseKey {
    if let Some(base) = signal.base_type.and_then(|id| comm.base_type(id)) {
        return BaseKey::Catalog(base.id);
    }
    let platform = platform_base_name(signal);
    comm.base_type_by_platform(&platform)
        .map(|base| BaseKey::Catalog(base.id))
        .unwrap_or(BaseKey::Platform(platform))
}

/// The storage type the generator would choose for a signal that states none.
/// Deterministic physical-channel name for an Ethernet VLAN. The first
/// configured VLAN keeps the historical channel name.
pub(super) fn ethernet_channel_short(
    network_short: &str,
    vlan: Option<u16>,
    primary: Option<u16>,
) -> String {
    match (vlan, primary) {
        (Some(id), Some(first)) if id == first => format!("{network_short}Channel"),
        (Some(id), _) => format!("{network_short}ChannelV{id}"),
        (None, None) => format!("{network_short}Channel"),
        (None, Some(_)) => format!("{network_short}UntaggedChannel"),
    }
}

pub(super) fn platform_base_name(signal: &Signal) -> String {    if signal.length <= 1 {
        return "boolean".to_string();
    }
    let width = if signal.length <= 8 {
        8
    } else if signal.length <= 16 {
        16
    } else if signal.length <= 32 {
        32
    } else {
        64
    };
    format!("{}{width}", if signal.signed { "sint" } else { "uint" })
}

/// The bit rate a model cluster text carries, when it has one: the reader stores
/// `CAN, 500000 bit/s`; anything else is not a fact this tool can write down.
pub(super) fn baud_of(cluster: &str) -> Option<u32> {
    cluster
        .strip_prefix("CAN, ")?
        .strip_suffix(" bit/s")?
        .parse()
        .ok()
}

/// The link speed an Ethernet cluster text carries, in bit/s.
pub(super) fn ethernet_speed_of(cluster: &str) -> Option<u64> {
    cluster
        .strip_prefix("Ethernet, ")?
        .strip_suffix(" bit/s")?
        .parse()
        .ok()
}

/// The declared PHY, or the automotive single-pair PHY matching the stated speed.
pub(super) fn ethernet_physical_layer(network: &Network) -> Option<EthernetPhysicalLayer> {
    network.physical_layer.or_else(|| {
        ethernet_speed_of(&network.cluster)
            .and_then(EthernetPhysicalLayer::from_speed)
    })
}

pub(super) fn indent_lines(text: &str, spaces: usize) -> String {
    let pad = " ".repeat(spaces);
    let mut out = String::new();
    for line in text.lines() {
        let _ = writeln!(out, "{pad}{line}");
    }
    out
}

pub(super) fn number(value: f64) -> String {
    if !value.is_finite() {
        return if value.is_nan() {
            "NaN".to_string()
        } else if value.is_sign_negative() {
            "-INF".to_string()
        } else {
            "INF".to_string()
        };
    }
    // 15 significant digits remove binary noise such as 102.30000000000001
    // while keeping every engineering value a matrix can state.
    let rounded: f64 = format!("{value:.14e}").parse().unwrap_or(value);
    if (rounded - rounded.round()).abs() < f64::EPSILON && rounded.abs() < 1e15 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

