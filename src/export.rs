//! Writing the interface model out as AUTOSAR ARXML.
//!
//! The shape follows the files MATLAB's own code generator writes for R2025b
//! (`SENDER-RECEIVER-INTERFACE` with `VARIABLE-DATA-PROTOTYPE` and a
//! `TYPE-TREF` to an `APPLICATION-PRIMITIVE-DATA-TYPE`, that type mapped to an
//! `IMPLEMENTATION-DATA-TYPE` through a `DATA-TYPE-MAP`, and the implementation
//! type pointing at an `AUTOSAR_Platform` `SW-BASE-TYPE`). Every reference the
//! file contains is checked to resolve inside the same file before it is
//! offered for writing, so a broken export is reported rather than written.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::model::{self, DataType, ExportPlan, Key, Kind, ReportKind, ReportLine};

/// What one export run produced.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ExportReport {
    pub stamp: String,
    /// Path the text was written to, when it was written.
    pub path: Option<String>,
    pub interfaces: usize,
    pub elements: usize,
    pub types: usize,
    pub lines: Vec<ReportLine>,
}

impl ExportReport {
    pub fn headline(&self) -> String {
        let stops: Vec<&ReportLine> = self
            .lines
            .iter()
            .filter(|line| line.kind == ReportKind::Blocked)
            .collect();
        if stops.iter().any(|line| line.code == "RXA-3205") {
            return "Export stopped: no object is reachable from the selected ECUs. Nothing was written.".into();
        }
        if !stops.is_empty() {
            return format!(
                "Export stopped: {} unresolved reference(s). Nothing was written.",
                stops.len()
            );
        }
        format!(
            "Wrote {} interfaces, {} data elements, {} data types",
            self.interfaces, self.elements, self.types
        )
    }

    pub fn blocked(&self) -> bool {
        self.lines
            .iter()
            .any(|line| line.kind == ReportKind::Blocked)
    }
}

/// One package: a name plus the ARXML text of its elements.
struct Package {
    path: String,
    body: String,
}

struct Writer {
    base: String,
    packages: Vec<Package>,
}

fn escape(text: &str) -> String {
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
/// unit, a leading digit - makes MATLAB's importer reject the whole file, and a
/// plain underscore is not a way out. Symbols that carry meaning are spelled out
/// instead, which keeps the name readable on the MATLAB side.
fn identifier(text: &str) -> String {
    const SYMBOLS: &[(&str, &str)] = &[
        ("%", "_pct_"),
        ("°", "_deg_"),
        ("/", "_per_"),
        ("\\", "_per_"),
        ("+", "_plus_"),
    ];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some((from, to)) = SYMBOLS.iter().find(|(from, _)| rest.starts_with(from)) {
            out.push_str(to);
            rest = &rest[from.len()..];
            continue;
        }
        let ch = rest.chars().next().unwrap_or(' ');
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
        rest = &rest[ch.len_utf8()..];
    }
    while out.contains("__") {
        out = out.replace("__", "_");
    }
    while out.starts_with('_') {
        out.remove(0);
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        out.insert(0, 'N');
    }
    if out.is_empty() {
        out.push_str("unnamed");
    }
    out.truncate(128);
    while out.ends_with('_') {
        out.pop();
    }
    out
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

/// Short names of the units actually used, keyed by the unit as the matrix wrote
/// it. Two different units may sanitize to the same short name - `m.` and `m*`
/// both read as `m` - and a package cannot hold two objects of one name, so the
/// second of them is numbered. The underscore in `m_2` keeps the number off a
/// name that another unit might really have, like `m2`.
fn unit_names<'a>(used: impl Iterator<Item = &'a str>) -> Vec<(String, &'a str)> {
    let mut taken: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut out: Vec<(String, &str)> = vec![];
    for unit in used {
        let mut short = identifier(unit);
        if !taken.insert(short.clone()) {
            let mut suffix = 2;
            loop {
                let candidate = format!("{}_{suffix}", &short[..short.len().min(120)]);
                if taken.insert(candidate.clone()) {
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
    fn new(base: String) -> Self {
        // A package path is always absolute here; "/" alone would produce doubled
        // separators in every reference, so fall back to a usable root.
        let trimmed = base.trim_end_matches('/');
        Self {
            base: if trimmed.is_empty() {
                "/RoxyExport".to_string()
            } else {
                trimmed.to_string()
            },
            packages: vec![],
        }
    }

    fn render(&mut self) -> String {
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

        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!--Written by Roxy ARXML from a communication matrix; every object below traces back to a signal.-->\n\
             <AUTOSAR xmlns=\"http://autosar.org/schema/r4.0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://autosar.org/schema/r4.0 AUTOSAR_00052.xsd\">\n    <AR-PACKAGES>\n",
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

/// Build the ARXML text for the objects in `plan`, plus the report of what was
/// written and what could not be.
pub fn arxml(project: &model::Project, plan: &ExportPlan) -> (String, ExportReport) {
    let mut writer = Writer::new(project.rules.package.clone());
    let mut lines: Vec<ReportLine> = vec![];
    let mut written_types = 0usize;
    let mut written_elements = 0usize;
    let mut written_interfaces = 0usize;

    // Platform implementation types, as MATLAB expects them.
    let mut base_types: BTreeSet<String> = BTreeSet::new();
    for item in &plan.types {
        if let Some(data_type) = project.model.data_type(item.key.id) {
            base_types.insert(implementation_base(data_type));
        }
    }
    let mut body = String::new();
    for name in &base_types {
        let (size, encoding) = base_type_shape(name);
        let _ = write!(
            body,
            "      <SW-BASE-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>FIXED_LENGTH</CATEGORY>\n        <BASE-TYPE-SIZE>{}</BASE-TYPE-SIZE>\n        <BASE-TYPE-ENCODING>{}</BASE-TYPE-ENCODING>\n        <NATIVE-DECLARATION>{}</NATIVE-DECLARATION>\n      </SW-BASE-TYPE>",
            escape(name),
            size,
            encoding,
            escape(name)
        );
    }
    let platform_base = "/AUTOSAR_Platform/BaseTypes".to_string();
    if !body.is_empty() {
        writer.packages.push(Package {
            path: platform_base.clone(),
            body,
        });
    }
    let mut impl_body = String::new();
    for name in &base_types {
        let _ = write!(
            impl_body,
            "      <IMPLEMENTATION-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>VALUE</CATEGORY>\n        <SW-DATA-DEF-PROPS>\n          <SW-DATA-DEF-PROPS-VARIANTS>\n            <SW-DATA-DEF-PROPS-CONDITIONAL>\n              <BASE-TYPE-REF DEST=\"SW-BASE-TYPE\">{}/{}</BASE-TYPE-REF>\n            </SW-DATA-DEF-PROPS-CONDITIONAL>\n          </SW-DATA-DEF-PROPS-VARIANTS>\n        </SW-DATA-DEF-PROPS>\n      </IMPLEMENTATION-DATA-TYPE>",
            escape(name),
            platform_base,
            escape(name)
        );
    }
    let platform_impl = "/AUTOSAR_Platform/ImplementationDataTypes".to_string();
    if !impl_body.is_empty() {
        writer.packages.push(Package {
            path: platform_impl.clone(),
            body: impl_body,
        });
    }

    // Address method the data elements point at.
    let addr = format!("{}/SwAddrMethods", writer.base());
    writer.packages.push(Package {
        path: addr.clone(),
        body: "      <SW-ADDR-METHOD>\n        <SHORT-NAME>VAR</SHORT-NAME>\n        <MEMORY-ALLOCATION-KEYWORD-POLICY>ADDR-METHOD-SHORT-NAME</MEMORY-ALLOCATION-KEYWORD-POLICY>\n        <SECTION-INITIALIZATION-POLICY>INIT</SECTION-INITIALIZATION-POLICY>\n        <SECTION-TYPE>VAR</SECTION-TYPE>\n      </SW-ADDR-METHOD>".to_string(),
    });

    // Units and compu methods, only for what the matrix actually stated. The unit
    // names are settled first, because two different units can sanitize to the same
    // short name (`m.` and `m*` both read as `mx`) and a package cannot hold two
    // objects of one name.
    let mut stated_units: Vec<&str> = Vec::new();
    for item in &plan.types {
        if let Some(unit) = project
            .model
            .data_type(item.key.id)
            .and_then(|data_type| data_type.unit.as_deref())
            && !stated_units.contains(&unit)
        {
            stated_units.push(unit);
        }
    }
    let units = unit_names(stated_units.iter().copied());
    let unit_short = |unit: &str| {
        units
            .iter()
            .find(|(_, stated)| *stated == unit)
            .map(|(short, _)| short.clone())
            .unwrap_or_else(|| identifier(unit))
    };
    let mut compus = String::new();
    let mut data_constrs = String::new();
    let mut appl_body = String::new();
    let mut maps = String::new();
    let mut noted_units: Vec<&str> = Vec::new();
    for item in &plan.types {
        let Some(data_type) = project.model.data_type(item.key.id) else {
            continue;
        };
        let name = identifier(&data_type.name);
        let base_name = implementation_base(data_type);
        let mut compu: Option<String> = None;
        if data_type.factor.is_some() || data_type.offset.is_some() || data_type.unit.is_some() {
            let cm = format!("CM_{name}");
            let unit_ref = data_type.unit.as_ref().map(|unit| {
                let short = unit_short(unit);
                if short.as_str() != unit.as_str() && !noted_units.contains(&unit.as_str()) {
                    noted_units.push(unit);
                    lines.push(ReportLine::new(
                        ReportKind::Note,
                        "RXA-3206",
                        Some(Key::new(Kind::DataType, data_type.id)),
                        format!("Unit {unit}"),
                        format!(
                            "ARXML names start with a letter, so this unit is written as {short} \
                             in the file; the matrix text {unit} stays as its display name."
                        ),
                    ));
                }
                format!("{}/Units/{}", writer.base(), short)
            });
            let factor = data_type.factor.unwrap_or(1.0);
            let offset = data_type.offset.unwrap_or(0.0);
            let _ = write!(
                compus,
                "      <COMPU-METHOD>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>LINEAR</CATEGORY>\n        {}\n        <COMPU-INTERNAL-TO-PHYS>\n          <COMPU-SCALES>\n            <COMPU-SCALE>\n              <LOWER-LIMIT>-INF</LOWER-LIMIT>\n              <UPPER-LIMIT>INF</UPPER-LIMIT>\n              <COMPU-RATIONAL-COEFFS>\n                <COMPU-NUMERATOR>\n                  <V>{}</V>\n                  <V>{}</V>\n                </COMPU-NUMERATOR>\n                <COMPU-DENOMINATOR>\n                  <V>1</V>\n                </COMPU-DENOMINATOR>\n              </COMPU-RATIONAL-COEFFS>\n            </COMPU-SCALE>\n          </COMPU-SCALES>\n        </COMPU-INTERNAL-TO-PHYS>\n      </COMPU-METHOD>",
                escape(&cm),
                unit_ref
                    .as_ref()
                    .map(|path| format!("<UNIT-REF DEST=\"UNIT\">{}</UNIT-REF>", escape(path)))
                    .unwrap_or_default(),
                number(offset),
                number(factor)
            );
            compu = Some(format!("{}/CompuMethods/{}", writer.base(), cm));
        }
        let constr = if data_type.needs_review {
            None
        } else {
            let dc = format!("DC_{name}");
            let _ = write!(
                data_constrs,
                "      <DATA-CONSTR>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <DATA-CONSTR-RULES>\n          <DATA-CONSTR-RULE>\n            <PHYS-CONSTRS>\n              <LOWER-LIMIT INTERVAL-TYPE=\"CLOSED\">-INF</LOWER-LIMIT>\n              <UPPER-LIMIT INTERVAL-TYPE=\"CLOSED\">INF</UPPER-LIMIT>\n            </PHYS-CONSTRS>\n          </DATA-CONSTR-RULE>\n        </DATA-CONSTR-RULES>\n      </DATA-CONSTR>",
                escape(&dc)
            );
            Some(format!("{}/DataConstrs/{}", writer.base(), dc))
        };
        let _ = write!(
            appl_body,
            "      <APPLICATION-PRIMITIVE-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>VALUE</CATEGORY>\n        <SW-DATA-DEF-PROPS>\n          <SW-DATA-DEF-PROPS-VARIANTS>\n            <SW-DATA-DEF-PROPS-CONDITIONAL>\n              <SW-ADDR-METHOD-REF DEST=\"SW-ADDR-METHOD\">{}/VAR</SW-ADDR-METHOD-REF>\n              <SW-CALIBRATION-ACCESS>NOT-ACCESSIBLE</SW-CALIBRATION-ACCESS>\n              {}\n              {}\n            </SW-DATA-DEF-PROPS-CONDITIONAL>\n          </SW-DATA-DEF-PROPS-VARIANTS>\n        </SW-DATA-DEF-PROPS>\n      </APPLICATION-PRIMITIVE-DATA-TYPE>",
            escape(&name),
            escape(&addr),
            compu
                .as_ref()
                .map(|path| format!(
                    "<COMPU-METHOD-REF DEST=\"COMPU-METHOD\">{}</COMPU-METHOD-REF>",
                    escape(path)
                ))
                .unwrap_or_default(),
            constr
                .as_ref()
                .map(|path| format!(
                    "<DATA-CONSTR-REF DEST=\"DATA-CONSTR\">{}</DATA-CONSTR-REF>",
                    escape(path)
                ))
                .unwrap_or_default()
        );
        let _ = write!(
            maps,
            "        <DATA-TYPE-MAP>\n          <APPLICATION-DATA-TYPE-REF DEST=\"APPLICATION-PRIMITIVE-DATA-TYPE\">{}/ApplDataTypes/{}</APPLICATION-DATA-TYPE-REF>\n          <IMPLEMENTATION-DATA-TYPE-REF DEST=\"IMPLEMENTATION-DATA-TYPE\">{}/{}</IMPLEMENTATION-DATA-TYPE-REF>\n        </DATA-TYPE-MAP>",
            escape(&writer.base()),
            escape(&name),
            platform_impl,
            escape(&base_name)
        );
        written_types += 1;
        lines.push(ReportLine::new(
            ReportKind::Created,
            "RXA-3200",
            Some(Key::new(Kind::DataType, data_type.id)),
            format!("Data type {}", data_type.name),
            if data_type.needs_review {
                format!(
                    "Written as an application type over the platform type {base_name}; its scaling is still unconfirmed."
                )
            } else {
                format!("Written as an application type over the platform type {base_name}.")
            },
        ));
    }
    let appl = format!("{}/ApplDataTypes", writer.base());
    writer.packages.push(Package {
        path: appl.clone(),
        body: appl_body,
    });
    if !compus.is_empty() {
        writer.packages.push(Package {
            path: format!("{}/CompuMethods", writer.base()),
            body: compus,
        });
    }
    let mut unit_body = String::new();
    for (short, display) in &units {
        let _ = write!(
            unit_body,
            "      <UNIT>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <DISPLAY-NAME>{}</DISPLAY-NAME>\n        <FACTOR-SI-TO-UNIT>1</FACTOR-SI-TO-UNIT>\n        <OFFSET-SI-TO-UNIT>0</OFFSET-SI-TO-UNIT>\n      </UNIT>",
            escape(short),
            escape(display)
        );
    }
    if !unit_body.is_empty() {
        writer.packages.push(Package {
            path: format!("{}/Units", writer.base()),
            body: unit_body,
        });
    }
    if !data_constrs.is_empty() {
        writer.packages.push(Package {
            path: format!("{}/DataConstrs", writer.base()),
            body: data_constrs,
        });
    }
    writer.packages.push(Package {
        path: format!("{}/DataTypeMappings", writer.base()),
        body: format!(
            "      <DATA-TYPE-MAPPING-SET>\n        <SHORT-NAME>RoxyDataTypeMappings</SHORT-NAME>\n        <DATA-TYPE-MAPS>\n{}\n        </DATA-TYPE-MAPS>\n      </DATA-TYPE-MAPPING-SET>",
            maps
        ),
    });

    // Interfaces with their data elements.
    let mut interfaces = String::new();
    for item in &plan.interfaces {
        let Some(interface) = project.model.interface(item.key.id) else {
            continue;
        };
        let mut elements = String::new();
        for element_id in &interface.elements {
            let Some(element) = project.model.element(*element_id) else {
                continue;
            };
            if !plan
                .elements
                .iter()
                .any(|element| element.key.id == *element_id)
            {
                continue;
            }
            let type_ref = match element.data_type.and_then(|id| project.model.data_type(id)) {
                Some(data_type) => format!(
                    "{}/ApplDataTypes/{}",
                    writer.base(),
                    identifier(&data_type.name)
                ),
                None => {
                    lines.push(ReportLine::new(
                        ReportKind::Blocked,
                        "RXA-3201",
                        Some(Key::new(Kind::DataElement, element.id)),
                        format!("Data element {}", element.name),
                        "It has no data type, so the interface cannot be written without inventing one.",
                    )
                    .action("Confirm a data type in Properties, then export again."));
                    continue;
                }
            };
            let _ = write!(
                elements,
                "        <VARIABLE-DATA-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n          <CATEGORY>VALUE</CATEGORY>\n          <SW-DATA-DEF-PROPS>\n            <SW-DATA-DEF-PROPS-VARIANTS>\n              <SW-DATA-DEF-PROPS-CONDITIONAL>\n                <SW-ADDR-METHOD-REF DEST=\"SW-ADDR-METHOD\">{}/VAR</SW-ADDR-METHOD-REF>\n                <SW-CALIBRATION-ACCESS>READ-ONLY</SW-CALIBRATION-ACCESS>\n                <SW-IMPL-POLICY>STANDARD</SW-IMPL-POLICY>\n              </SW-DATA-DEF-PROPS-CONDITIONAL>\n            </SW-DATA-DEF-PROPS-VARIANTS>\n          </SW-DATA-DEF-PROPS>\n          <TYPE-TREF DEST=\"APPLICATION-PRIMITIVE-DATA-TYPE\">{}</TYPE-TREF>\n        </VARIABLE-DATA-PROTOTYPE>",
                escape(&identifier(&element.name)),
                escape(&addr),
                escape(&type_ref)
            );
            written_elements += 1;
        }
        if elements.is_empty() {
            lines.push(
                ReportLine::new(
                    ReportKind::Skipped,
                    "RXA-3202",
                    Some(Key::new(Kind::Interface, interface.id)),
                    format!("Interface {}", interface.name),
                    "None of its data elements are reachable from the selected ECUs.",
                )
                .action("Select the ECUs that use it on the Export Preview page."),
            );
            continue;
        }
        let _ = write!(
            interfaces,
            "      <SENDER-RECEIVER-INTERFACE>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <IS-SERVICE>false</IS-SERVICE>\n        <DATA-ELEMENTS>\n{}\n        </DATA-ELEMENTS>\n      </SENDER-RECEIVER-INTERFACE>",
            escape(&identifier(&interface.name)),
            elements.trim_end()
        );
        written_interfaces += 1;
        lines.push(ReportLine::new(
            ReportKind::Created,
            "RXA-3200",
            Some(Key::new(Kind::Interface, interface.id)),
            format!("Interface {}", interface.name),
            format!(
                "{} data element(s) written into {}.",
                interface.elements.len(),
                project.rules.package
            ),
        ));
    }
    writer.packages.push(Package {
        path: writer.base(),
        body: interfaces,
    });

    let text = writer.render();
    for line in excluded_lines(project, plan) {
        lines.push(line);
    }
    let unresolved = check_references(&text);
    for problem in &unresolved {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-3203",
            None,
            "Written ARXML",
            problem.clone(),
        )
        .action("Fix the names or types involved; the file is not written while a reference is open."));
    }
    // An empty document is still a document: writing one would look like success
    // while exporting nothing, so the case has to stop the write and say why.
    if written_interfaces == 0 && written_elements == 0 {
        lines.push(
            ReportLine::new(
                ReportKind::Blocked,
                "RXA-3205",
                None,
                "Written ARXML",
                "No object is reachable from the ECUs that are ticked, so there is nothing to write.",
            )
            .action("Tick a target ECU that uses these interfaces, or widen the ECU selection."),
        );
    }
    let blocked = lines.iter().any(|line| line.kind == ReportKind::Blocked);
    // A file with an open reference is never offered: the caller gets empty text
    // and the report says which reference is open.
    let text = if blocked { String::new() } else { text };
    (
        text,
        ExportReport {
            stamp: crate::stamp(),
            path: None,
            interfaces: written_interfaces,
            elements: written_elements,
            types: written_types,
            lines,
        },
    )
}

impl Writer {
    fn base(&self) -> String {
        self.base.clone()
    }
}

/// The file name the export dialog offers.
pub fn default_name(project: &str) -> String {
    format!("{}_If.arxml", identifier(project))
}

/// The platform implementation type a model type is written onto.
fn implementation_base(data_type: &DataType) -> String {
    identifier(&data_type.impl_type)
}

/// `(BASE-TYPE-SIZE, BASE-TYPE-ENCODING)`; MATLAB wants `boolean` to occupy a byte.
fn base_type_shape(name: &str) -> (u32, &'static str) {
    match name {
        "boolean" => (8, "BOOLEAN"),
        "sint8" | "uint8" => (8, if name.starts_with('s') { "2C" } else { "NONE" }),
        "sint16" | "uint16" => (16, if name.starts_with('s') { "2C" } else { "NONE" }),
        "sint32" | "uint32" => (32, if name.starts_with('s') { "2C" } else { "NONE" }),
        "sint64" | "uint64" => (64, if name.starts_with('s') { "2C" } else { "NONE" }),
        "float32" => (32, "IEEE754"),
        "float64" => (64, "IEEE754"),
        other => (
            if other.contains("64") {
                64
            } else if other.contains("32") {
                32
            } else if other.contains("16") {
                16
            } else {
                8
            },
            "NONE",
        ),
    }
}

fn number(value: f64) -> String {
    if (value - value.round()).abs() < f64::EPSILON {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// Every `*-REF` in the document must point at an element the same document
/// defines. Returns the references that do not.
pub fn check_references(text: &str) -> Vec<String> {
    let Ok(doc) = roxmltree::Document::parse(text) else {
        return vec!["the generated document is not well-formed XML".into()];
    };
    let mut defined: BTreeSet<String> = BTreeSet::new();
    collect(doc.root_element(), "", false, &mut defined);
    let mut problems = vec![];
    for node in doc.descendants().filter(|node| node.is_element()) {
        let name = node.tag_name().name();
        if !name.ends_with("-REF") || name == "SHORT-NAME" {
            continue;
        }
        let Some(target) = node.text().map(|text| text.trim().to_string()) else {
            continue;
        };
        if target.is_empty() {
            problems.push(format!("{name} has an empty target"));
        } else if !defined.contains(&target) {
            problems.push(format!(
                "{name} points at {target}, which the file does not define"
            ));
        }
    }
    problems
}

/// The absolute path of every package-level object, using the same rule the
/// reader applies: a wrapper without a short name keeps the package context.
fn collect(node: roxmltree::Node, package: &str, inside_object: bool, out: &mut BTreeSet<String>) {
    for child in node.children().filter(|child| child.is_element()) {
        let name = child
            .children()
            .find(|child| child.has_tag_name("SHORT-NAME"))
            .and_then(|child| child.text())
            .unwrap_or_default()
            .to_string();
        if child.has_tag_name("AR-PACKAGE") && !inside_object {
            collect(child, &format!("{package}/{name}"), false, out);
            continue;
        }
        if !inside_object && !name.is_empty() {
            out.insert(format!("{package}/{name}"));
        }
        collect(child, package, inside_object || !name.is_empty(), out);
    }
}

/// The objects the plan says are excluded, phrased for the export report.
pub fn excluded_lines(project: &model::Project, plan: &ExportPlan) -> Vec<ReportLine> {
    plan.excluded
        .iter()
        .map(|(key, _name, reason, action)| {
            ReportLine::new(
                ReportKind::Skipped,
                "RXA-3204",
                Some(*key),
                project.describe(*key).unwrap_or_default(),
                reason.clone(),
            )
            .action(action.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An export that would contain nothing must stop and say so, rather than
    /// writing a valid file with no objects in it and looking like it worked.
    #[test]
    fn an_export_with_nothing_reachable_writes_no_file() {
        let mut project = crate::mock::sample(None);
        project.rules.excluded_pdus = project.comm.pdus.iter().map(|pdu| pdu.id).collect();
        crate::model::apply_generation(&mut project);
        assert!(
            project.model.elements.is_empty(),
            "the scenario must leave no data element"
        );

        let plan = crate::model::plan_export(&project);
        let (text, report) = arxml(&project, &plan);
        assert!(
            text.is_empty(),
            "an empty export must not be offered as a file: {text}"
        );
        assert!(report.blocked(), "the report must say the export stopped");
        assert!(
            report.lines.iter().any(|line| line.code == "RXA-3205"),
            "the cause must be its own line: {:?}",
            report
                .lines
                .iter()
                .map(|line| line.code.as_str())
                .collect::<Vec<_>>()
        );
        assert!(
            report.headline().contains("no object is reachable"),
            "the headline must not blame unresolved references: {}",
            report.headline()
        );
    }

    /// The importer validates the file against the schema, whose identifier facet
    /// is `[a-zA-Z][a-zA-Z0-9_]{0,127}`. The sample's `%` unit used to be written as
    /// the short name `_`, which is not one, and that single name made MATLAB reject
    /// the whole document - so every name and every path segment is checked here.
    #[test]
    fn every_written_name_and_path_is_a_valid_autosar_identifier() {
        let mut project = crate::mock::sample(None);
        crate::model::apply_generation(&mut project);
        let plan = crate::model::plan_export(&project);
        let (text, report) = arxml(&project, &plan);
        assert!(!text.is_empty(), "{}", report.headline());

        let doc = roxmltree::Document::parse(&text).expect("the sample export must be well-formed");
        let mut bad: Vec<String> = vec![];
        let mut checked = 0usize;
        for node in doc.descendants().filter(|node| node.is_element()) {
            let tag = node.tag_name().name();
            let Some(value) = node.text().map(|text| text.trim().to_string()) else {
                continue;
            };
            if value.is_empty() {
                continue;
            }
            if tag == "SHORT-NAME" {
                checked += 1;
                if !identifier_ok(&value) {
                    bad.push(format!("SHORT-NAME {value:?}"));
                }
                continue;
            }
            if tag.ends_with("-REF") {
                checked += 1;
                for segment in value.trim_start_matches('/').split('/') {
                    if !identifier_ok(segment) {
                        bad.push(format!("{tag} {value:?} segment {segment:?}"));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:?} of {checked} names");
        assert!(
            checked > 30,
            "the check looked at only {checked} names, so it proves nothing"
        );
        // And the unit that caused it is still there, readable, under its own name.
        assert!(
            text.contains("<SHORT-NAME>pct</SHORT-NAME>")
                && text.contains("<DISPLAY-NAME>%</DISPLAY-NAME>"),
            "the % unit must be written as pct with its display name kept"
        );
    }

    /// A unit the file cannot spell the way the matrix does is renamed, and the
    /// operator has to hear that from the tool before MATLAB shows a different word.
    #[test]
    fn a_rewritten_unit_name_is_reported() {
        let mut project = crate::mock::sample(None);
        crate::model::apply_generation(&mut project);
        let plan = crate::model::plan_export(&project);
        let (text, report) = arxml(&project, &plan);
        let rows: Vec<&ReportLine> = report
            .lines
            .iter()
            .filter(|line| line.code == "RXA-3206")
            .collect();
        assert!(
            !rows.is_empty(),
            "the sample has units the file cannot spell, so the rewrite must be reported"
        );
        for line in &rows {
            assert_eq!(
                line.severity(),
                model::Severity::Info,
                "a name the schema forces is not a question: {}",
                line.reason
            );
            assert!(
                line.action.is_none(),
                "an Info row must not promise a fix: {}",
                line.reason
            );
        }
        let percent = rows
            .iter()
            .find(|line| line.subject == "Unit %")
            .expect("the % unit must be named by the report");
        assert!(
            percent.reason.contains("pct") && text.contains("<SHORT-NAME>pct</SHORT-NAME>"),
            "the row must name the word the file really holds: {}",
            percent.reason
        );
    }

    /// Two types on one unit still mean one unit in the file, so the rewrite is a
    /// fact about that unit and must be stated once.
    #[test]
    fn one_rewritten_unit_is_reported_once_however_many_types_use_it() {
        let mut project = crate::mock::sample(None);
        crate::model::apply_generation(&mut project);
        assert!(
            project.model.types.len() > 2,
            "the sample must hold several types to share one unit"
        );
        for data_type in project.model.types.iter_mut().take(3) {
            data_type.unit = Some("%".into());
        }
        let plan = crate::model::plan_export(&project);
        let (_, report) = arxml(&project, &plan);
        let rows: Vec<&ReportLine> = report
            .lines
            .iter()
            .filter(|line| line.code == "RXA-3206" && line.subject == "Unit %")
            .collect();
        assert_eq!(
            rows.len(),
            1,
            "three types share the % unit, so the rewrite is one row, not three"
        );
    }

    /// A symbol is spelled out rather than flattened into underscores, because an
    /// underscore is not allowed where a letter is required.
    #[test]
    fn an_awkward_unit_is_written_as_a_readable_name() {
        assert_eq!(identifier("%"), "pct");
        assert_eq!(identifier("km/h"), "km_per_h");
        assert_eq!(identifier("°C"), "deg_C");
        assert_eq!(identifier("1/s"), "N1_per_s");
        assert_eq!(identifier("m."), "m");
        assert_eq!(identifier("---"), "unnamed");
        assert_eq!(identifier(""), "unnamed");
        for unit in ["%", "km/h", "°C", "1/s", "m.", "", "---", "2", "_", "%"] {
            let name = identifier(unit);
            assert!(identifier_ok(&name), "{unit:?} was written as {name:?}");
        }
    }

    /// Two units that read the same once written down still need two objects, and
    /// a package cannot hold two of one name.
    #[test]
    fn units_that_share_a_written_name_are_numbered() {
        let names = unit_names(["m.", "m*", "m", "Nm"].iter().copied());
        let shorts: Vec<&str> = names.iter().map(|(short, _)| short.as_str()).collect();
        let mut sorted = shorts.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(
            sorted.len(),
            shorts.len(),
            "two units share one short name: {names:?}"
        );
        assert_eq!(
            shorts,
            ["Nm", "m", "m_2", "m_3"],
            "each of the three spellings of metre-per-second must get its own name"
        );
    }

    /// The normal path still writes, so the new stop cannot be a blanket block.
    #[test]
    fn a_reachable_export_is_still_written() {
        let mut project = crate::mock::sample(None);
        crate::model::apply_generation(&mut project);
        let plan = crate::model::plan_export(&project);
        let (text, report) = arxml(&project, &plan);
        assert!(!text.is_empty(), "a full model must still export");
        assert!(!report.blocked(), "{}", report.headline());
        assert!(
            report.headline().starts_with("Wrote "),
            "{}",
            report.headline()
        );
    }

    /// Narrowing to one ECU leaves most of the model out of the file, and every one
    /// of those objects has to be named as excluded. An object that is in neither
    /// list is an omission the operator cannot see.
    #[test]
    fn every_model_object_is_written_or_listed_as_excluded() {
        let mut project = crate::mock::sample(None);
        crate::model::apply_generation(&mut project);
        project.export_ecus = vec![project.comm.ecus[0].id];

        let plan = crate::model::plan_export(&project);
        let lines = excluded_lines(&project, &plan);
        let accounted = |key: model::Key, name: &str| {
            lines
                .iter()
                .any(|line| line.object == Some(key) || line.reason.contains(name))
        };
        let mut missing: Vec<String> = vec![];
        for element in &project.model.elements {
            let key = model::Key::new(model::Kind::DataElement, element.id);
            if !plan.elements.iter().any(|item| item.key == key) && !accounted(key, &element.name) {
                missing.push(format!("data element {}", element.name));
            }
        }
        for interface in &project.model.interfaces {
            let key = model::Key::new(model::Kind::Interface, interface.id);
            if !plan.interfaces.iter().any(|item| item.key == key)
                && !accounted(key, &interface.name)
            {
                missing.push(format!("interface {}", interface.name));
            }
        }
        for data_type in &project.model.types {
            let key = model::Key::new(model::Kind::DataType, data_type.id);
            if !plan.types.iter().any(|item| item.key == key) && !accounted(key, &data_type.name) {
                missing.push(format!("data type {}", data_type.name));
            }
        }
        assert!(
            !plan.elements.is_empty() && plan.elements.len() < project.model.elements.len(),
            "the scenario must write some but not all of the model: {} of {}",
            plan.elements.len(),
            project.model.elements.len()
        );
        assert!(
            missing.is_empty(),
            "objects neither written nor listed as excluded: {missing:?}"
        );
    }
}
