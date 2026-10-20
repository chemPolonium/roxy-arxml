//! Package rendering and the small number/name helpers every package uses.

use super::*;
use crate::model::{EthernetPhysicalLayer, Network};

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

/// The storage type the matrix states, or the one the generator would choose
/// for a signal that states none. AUTOSAR has no signedness outside a base type,
/// so writing a type is the only way to carry an edited sign into the file.
pub(super) fn platform_base(signal: &Signal) -> String {
    if let Some(base) = &signal.base_type {
        return base.clone();
    }
    if signal.length <= 1 {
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

/// `(BASE-TYPE-SIZE, BASE-TYPE-ENCODING)` for a canonical platform type.
pub(super) fn base_shape(base: &str) -> (u32, &'static str) {
    if base == "boolean" {
        return (8, "BOOLEAN");
    }
    let size = base
        .chars()
        .filter(|ch| ch.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(8);
    let encoding = if base.starts_with("sint") {
        "2C"
    } else if base.starts_with("float") {
        "IEEE754"
    } else {
        "NONE"
    };
    (size, encoding)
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

