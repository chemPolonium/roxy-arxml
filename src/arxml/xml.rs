//! The XML primitives: path indexing and the scalar readers every pass uses.

use super::*;

/// Index every package-level object by its absolute ARXML path, remembering
/// which file each path came from.
pub(crate) fn index<'a>(
    node: Node<'a, 'a>,
    package: &str,
    inside_object: bool,
    file: &str,
    out: &mut BTreeMap<String, Node<'a, 'a>>,
    file_of: &mut BTreeMap<String, String>,
    nested: &mut Vec<Node<'a, 'a>>,
    packages: &mut usize,
    clashes: &mut Vec<(String, String)>,
) {
    for child in node.children().filter(|child| child.is_element()) {
        let name = short_name(child);
        if child.has_tag_name("AR-PACKAGE") && !inside_object {
            *packages += 1;
            let path = if name.is_empty() {
                package.to_string()
            } else {
                format!("{package}/{name}")
            };
            index(
                child, &path, false, file, out, file_of, nested, packages, clashes,
            );
            continue;
        }
        if !inside_object && !name.is_empty() {
            let path = format!("{package}/{name}");
            match out.entry(path.clone()) {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(child);
                    file_of.insert(path, file.to_string());
                }
                std::collections::btree_map::Entry::Occupied(slot) => {
                    clashes.push((path, file_of.get(slot.key()).cloned().unwrap_or_default()));
                }
            }
        }
        // These are the short-named objects a matrix nests inside an ECU or a frame
        // triggering; keep them for the direction pass even though they have no path.
        if inside_object
            && !name.is_empty()
            && matches!(
                child.tag_name().name(),
                "I-SIGNAL-PORT"
                    | "I-SIGNAL-TRIGGERING"
                    | "PDU-TRIGGERING"
                    | "CAN-FRAME-TRIGGERING"
                    | "ETHERNET-FRAME-TRIGGERING"
            )
        {
            nested.push(child);
        }
        // Children of an object are its attributes; their short names are not
        // addressable paths. A wrapper such as AR-PACKAGES or ELEMENTS has no
        // short name of its own, so it keeps the package context open.
        let keeps_context = name.is_empty();
        index(
            child,
            package,
            inside_object || !keeps_context,
            file,
            out,
            file_of,
            nested,
            packages,
            clashes,
        );
    }
}

pub(crate) fn short_name(node: Node) -> String {
    child_text(node, "SHORT-NAME").unwrap_or_default()
}

pub(crate) fn child_text(node: Node, tag: &str) -> Option<String> {
    node.children()
        .find(|child| child.has_tag_name(tag))
        .and_then(|child| child.text())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// The platform type a `SW-BASE-TYPE` declares, read from its encoding and width:
/// the short name is only what the author called it. `None` when what it declares
/// is not a numeric type this tool can write - character data, an encoding it does
/// not know, or a width that is not one of the platform sizes.
pub(crate) fn declared_base(node: Node) -> Option<String> {
    let size = child_text(node, "BASE-TYPE-SIZE").and_then(|text| text.parse::<u32>().ok());
    let name = match child_text(node, "BASE-TYPE-ENCODING").as_deref() {
        Some("BOOLEAN") => "boolean".to_string(),
        Some("2C") if size.is_some() => platform_number("sint", size?)?,
        Some("NONE") if size.is_some() => platform_number("uint", size?)?,
        // AUTOSAR spells this IEEE754; some matrix tools write IEE754, and the
        // declared width still says exactly which float it is.
        Some("IEEE754" | "IEE754") if size.is_some() => match size? {
            32 => "float32".to_string(),
            64 => "float64".to_string(),
            _ => return None,
        },
        // No width stated, or an encoding that says nothing on its own: fall back
        // to what the author called it, which is a platform name in most matrices.
        _ => short_name(node),
    };
    crate::model::known_base(&name).then_some(name)
}

/// The smallest platform width that holds `bits`. `AUTOSAR_Platform` only has
/// 8/16/32/64-bit types, while a matrix may declare a 3-bit field (`Uint3`) or a
/// 48-bit one; the declared encoding still decides signedness and the declared
/// width which platform type carries it, so none of this is a guess.
pub(crate) fn platform_number(prefix: &str, bits: u32) -> Option<String> {
    let width = match bits {
        1..=8 => 8,
        9..=16 => 16,
        17..=32 => 32,
        33..=64 => 64,
        _ => return None,
    };
    Some(format!("{prefix}{width}"))
}

/// Whether an encoding name means character data rather than a number. Such a
/// base type is an array of characters, which this tool has no interface type for.
pub(crate) fn is_character_encoding(encoding: &str) -> bool {
    encoding.starts_with("ISO-8859")
        || encoding.starts_with("UTF-")
        || encoding.starts_with("UCS-")
        || encoding.starts_with("WINDOWS-")
        || encoding == "ASCII"
}

pub(crate) fn character_array(node: Node) -> bool {
    child_text(node, "BASE-TYPE-ENCODING").is_some_and(|encoding| is_character_encoding(&encoding))
}

/// Why a declared base type did not become a platform type, in the matrix's own
/// words. The operator has to be able to tell a text message apart from a width
/// the platform cannot hold.
pub(crate) fn unsupported_base_reason(node: Node) -> String {
    let name = short_name(node);
    let encoding = child_text(node, "BASE-TYPE-ENCODING");
    let size = child_text(node, "BASE-TYPE-SIZE");
    match (encoding.as_deref(), size.as_deref()) {
        (Some(encoding), Some(bits)) if is_character_encoding(encoding) => format!(
            "names the character-array base type {name} ({encoding}, {bits} bit per character); this tool writes numeric types only, so its storage type is taken from the bit length"
        ),
        (Some(encoding), Some(bits)) => format!(
            "names base type {name} with {bits}-bit encoding {encoding}, which this tool cannot write as a platform numeric type, so its storage type is taken from the bit length"
        ),
        (Some(encoding), None) => format!(
            "names base type {name} with encoding {encoding} but no BASE-TYPE-SIZE, so its storage type is taken from the bit length"
        ),
        _ => format!(
            "names base type {name}, which states no usable encoding or width, so its storage type is taken from the bit length"
        ),
    }
}

/// The first element with this tag anywhere below `node`.
pub(crate) fn below<'a>(node: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    node.descendants().find(|child| child.has_tag_name(tag))
}

pub(crate) fn number(node: Node, tag: &str) -> Option<f64> {
    let node = below(node, tag)?;
    // A pretty-printed VALUE element leaves a whitespace text node before the
    // number, so the direct text has to be tried for a number, not merely for
    // existence before falling back to VALUE.
    if let Some(value) = node.text().and_then(|text| text.trim().parse::<f64>().ok()) {
        return Some(value);
    }
    child_text(node, "VALUE").and_then(|text| text.trim().parse::<f64>().ok())
}

/// The ECU that holds this port, from the ECU-INSTANCE it is nested in.
pub(crate) fn ancestor_ecu(node: Node) -> Option<String> {
    node.ancestors()
        .find(|ancestor| ancestor.has_tag_name("ECU-INSTANCE"))
        .map(short_name)
}

/// The cluster a nested triggering sits in.
pub(crate) fn ancestor_cluster(node: Node) -> Option<String> {
    node.ancestors()
        .find(|ancestor| {
            ancestor.has_tag_name("CAN-CLUSTER") || ancestor.has_tag_name("ETHERNET-CLUSTER")
        })
        .map(short_name)
}

pub(crate) fn reference(node: Node, tag: &str) -> Option<String> {
    below(node, tag).and_then(|node| node.text().map(|text| text.trim().to_string()))
}

pub(crate) fn references(node: Node, tag: &str) -> Vec<String> {
    node.descendants()
        .filter(|child| child.has_tag_name(tag))
        .filter_map(|child| child.text().map(|text| text.trim().to_string()))
        .collect()
}

/// `DESC/L-2` or `LONG-NAME/L-4`, which is where a matrix puts a comment.
pub(crate) fn comment(node: Node) -> Option<String> {
    ["DESC", "LONG-NAME"]
        .iter()
        .find_map(|wrapper| node.children().find(|child| child.has_tag_name(*wrapper)))
        .and_then(|wrapper| {
            // Pretty-printed files put whitespace between DESC and L-2; only the
            // element child carries the text.
            wrapper
                .children()
                .filter(|line| line.is_element())
                .find_map(|line| line.text().map(|text| text.trim().to_string()))
        })
        .filter(|text| !text.is_empty())
}
