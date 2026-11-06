//! The ARXML writer: identifiers, packages, platform types and their helpers.

use super::*;

pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

/// A short name ARXML and this tool's own reader can both handle.
/// The identifier a name is written as. AUTOSAR only allows
/// `[a-zA-Z][a-zA-Z0-9_]{0,127}`, so a name that starts with anything else - a `%`
/// unit, a leading digit - makes MATLAB's importer reject the whole file; the
/// SW-C naming guide also forbids underscores. Symbols that carry meaning are
/// spelled out and underscores become word boundaries, which keeps the written
/// name readable on the MATLAB side.
pub(crate) fn identifier(text: &str) -> String {
    const SYMBOLS: &[(&str, &str)] = &[
        ("%", "Pct"),
        ("°", "Deg"),
        ("/", "Per"),
        ("\\", "Per"),
        ("+", "Plus"),
    ];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut capitalize = false;
    while !rest.is_empty() {
        if let Some((from, to)) = SYMBOLS.iter().find(|(from, _)| rest.starts_with(from)) {
            out.push_str(to);
            capitalize = true;
            rest = &rest[from.len()..];
            continue;
        }
        let ch = rest.chars().next().unwrap_or(' ');
        if ch.is_ascii_alphanumeric() {
            if capitalize {
                out.push(ch.to_ascii_uppercase());
                capitalize = false;
            } else {
                out.push(ch);
            }
        } else {
            // The AUTOSAR naming convention forbids underscores in the short
            // names it covers; every separator (including a legacy `_`) becomes
            // a word boundary, so the written name stays CamelCase.
            capitalize = true;
        }
        rest = &rest[ch.len_utf8()..];
    }
    if out.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        out.insert(0, 'N');
    }
    if out.is_empty() {
        out.push_str("unnamed");
    }
    out.truncate(128);
    out
}

/// Short names that must be unique inside one ARXML package or one interface.
///
/// AUTOSAR checks the uniqueness of a SHORT-NAME case-insensitively, so the
/// comparison here does too; a plain `HashSet<String>` would let `Speed` and
/// `speed` through and produce a file that a schema-aware importer rejects.
#[derive(Default)]
pub(super) struct Names {
    taken: BTreeSet<String>,
}

impl Names {
    /// The name `wanted` is written as, made into a valid identifier and made
    /// unique with a numeric suffix when this package already holds it.
    pub(super) fn unique(&mut self, wanted: &str) -> String {
        let base = identifier(wanted);
        let stem = &base[..base.len().min(120)];
        let mut candidate = base.clone();
        let mut suffix = 2;
        while self
            .taken
            .iter()
            .any(|taken| taken.eq_ignore_ascii_case(&candidate))
        {
            candidate = identifier(&format!("{stem}_{suffix}"));
            suffix += 1;
        }
        self.taken.insert(candidate.clone());
        candidate
    }
}

/// Whether a name may be written as an AUTOSAR identifier: the schema's facet is
/// `[a-zA-Z][a-zA-Z0-9_]{0,127}`, and a file with anything else is rejected whole.
pub(crate) fn identifier_ok(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && text.len() <= 128
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// The symbol one text-table scale carries. MATLAB refuses a scale whose symbol
/// resolves to nothing: it takes `SYMBOL` when present, else a `VT` that is a C
/// identifier, else `SHORT-LABEL`. A matrix text is often not an identifier
/// (`空挡` has no ASCII at all), so the writer states a symbol of its own and
/// keeps the matrix text in `VT`. The raw code is the fallback and also keeps
/// two different values that share one text apart.
pub(crate) fn enum_label(text: &str, raw: i64, taken: &mut BTreeSet<String>) -> String {
    let base = if text.chars().any(|ch| ch.is_ascii_alphanumeric()) {
        identifier(text)
    } else {
        format!("Value{}", raw.to_string().replace('-', "m"))
    };
    let mut label = base.clone();
    let mut suffix = 2;
    while taken
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(&label))
    {
        let stem = &base[..base.len().min(120)];
        label = format!("{stem}{suffix}");
        suffix += 1;
    }
    taken.insert(label.clone());
    label
}

/// Short names of the units actually used, keyed by the unit as the matrix wrote
/// it. Two different units may sanitize to the same short name - `m.` and `m*`
/// both read as `m` - and a package cannot hold two objects of one name, so the
/// second of them is numbered. The number is appended to the stem, so the result
/// still has no separator: `m`, `m2`.
pub(crate) fn unit_names<'a>(used: impl Iterator<Item = &'a str>) -> Vec<(String, &'a str)> {
    let mut taken: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut out: Vec<(String, &str)> = vec![];
    for unit in used {
        let mut short = identifier(unit);
        if !taken.insert(short.to_ascii_lowercase()) {
            let mut suffix = 2;
            loop {
                let candidate = format!("{}{suffix}", &short[..short.len().min(120)]);
                if taken.insert(candidate.to_ascii_lowercase()) {
                    short = candidate;
                    break;
                }
                suffix += 1;
            }
        }
        out.push((short, unit));
    }
    out.sort();
    out
}

impl Writer {
    pub(super) fn new(base: String, schema: crate::model::SchemaVersion) -> Self {
        // A package path is always absolute here; "/" alone would produce doubled
        // separators in every reference, so fall back to a usable root.
        let trimmed = base.trim_end_matches('/');
        Self {
            base: if trimmed.is_empty() {
                "/RoxyExport".to_string()
            } else {
                trimmed.to_string()
            },
            schema,
            packages: vec![],
        }
    }

    pub(super) fn render(&mut self) -> String {
        // The packages were collected by absolute path; ARXML wants them nested,
        // so build the tree here and let every reference keep its full path.
        let mut root: BTreeMap<String, TreeNode> = BTreeMap::new();
        for package in &self.packages {
            let segments: Vec<&str> = package
                .path
                .split('/')
                .filter(|segment| !segment.is_empty())
                .collect();
            if segments.is_empty() {
                continue;
            }
            let mut siblings = &mut root;
            let mut path = String::new();
            for segment in segments {
                path = format!("{path}/{segment}");
                let node = siblings
                    .entry(segment.to_string())
                    .or_insert_with(|| TreeNode {
                        path: path.clone(),
                        body: String::new(),
                        children: BTreeMap::new(),
                    });
                if node.path == package.path {
                    if !node.body.is_empty() {
                        node.body.push('\n');
                    }
                    node.body.push_str(package.body.trim_end());
                }
                siblings = &mut node.children;
            }
        }

        let mut out = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!--Written by Roxy ARXML from a communication matrix; every object below traces back to a signal.-->\n\
             <AUTOSAR xmlns=\"http://autosar.org/schema/r4.0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://autosar.org/schema/r4.0 {}\">\n    <AR-PACKAGES>\n",
            self.schema.file()
        );
        for (name, node) in &root {
            out.push_str(&render_package(name, node, 3));
        }
        out.push_str("    </AR-PACKAGES>\n</AUTOSAR>\n");
        out
    }
}

struct TreeNode {
    path: String,
    body: String,
    children: BTreeMap<String, TreeNode>,
}

fn render_package(name: &str, node: &TreeNode, depth: usize) -> String {
    let pad: String = " ".repeat(depth * 2);
    let inner: String = " ".repeat(depth * 2 + 2);
    let mut out = format!(
        "{pad}<AR-PACKAGE>\n{inner}<SHORT-NAME>{}</SHORT-NAME>\n",
        escape(name)
    );
    if !node.body.trim().is_empty() {
        // Element bodies were accumulated one after another; put each on its own
        // line so the file stays readable in a text editor.
        let body = node.body.replace("      <", "\n      <");
        let _ = write!(
            out,
            "{inner}<ELEMENTS>\n{}\n{inner}</ELEMENTS>\n",
            body.trim_end()
        );
    }
    if !node.children.is_empty() {
        let _ = write!(out, "{inner}<AR-PACKAGES>\n");
        for (child, tree) in &node.children {
            out.push_str(&render_package(child, tree, depth + 2));
        }
        let _ = write!(out, "{inner}</AR-PACKAGES>\n");
    }
    let _ = write!(out, "{pad}</AR-PACKAGE>\n");
    out
}

impl Writer {
    pub(super) fn base(&self) -> String {
        self.base.clone()
    }
}

pub(super) fn implementation_base(data_type: &DataType) -> String {
    identifier(&data_type.impl_type)
}

/// `(BASE-TYPE-SIZE, BASE-TYPE-ENCODING)`; MATLAB wants `boolean` to occupy a byte.
pub(super) fn base_type_shape(name: &str) -> (u32, &'static str) {
    match name {
        "boolean" => (8, "BOOLEAN"),
        "sint8" | "uint8" => (8, if name.starts_with('s') { "2C" } else { "NONE" }),
        "sint16" | "uint16" => (16, if name.starts_with('s') { "2C" } else { "NONE" }),
        "sint32" | "uint32" => (32, if name.starts_with('s') { "2C" } else { "NONE" }),
        "sint64" | "uint64" => (64, if name.starts_with('s') { "2C" } else { "NONE" }),
        "float32" => (32, "IEEE754"),
        "float64" => (64, "IEEE754"),
        other => {
            let digits: String = other.chars().filter(char::is_ascii_digit).collect();
            let size = digits
                .parse::<u32>()
                .ok()
                .filter(|size| (1..=64).contains(size))
                .unwrap_or_else(|| {
                    if other.contains("64") {
                        64
                    } else if other.contains("32") {
                        32
                    } else if other.contains("16") {
                        16
                    } else {
                        8
                    }
                });
            let encoding = if other.starts_with('s') || other.starts_with("sint") {
                "2C"
            } else {
                "NONE"
            };
            (size, encoding)
        }
    }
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
