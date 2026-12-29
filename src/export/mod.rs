//! Writing the interface model out as AUTOSAR ARXML.
//!
//! The shape follows the files MATLAB's own code generator writes for R2025b
//! (`SENDER-RECEIVER-INTERFACE` with `VARIABLE-DATA-PROTOTYPE` and a
//! `TYPE-TREF` to an `APPLICATION-PRIMITIVE-DATA-TYPE`, that type mapped to an
//! `IMPLEMENTATION-DATA-TYPE` through a `DATA-TYPE-MAP`, and the implementation
//! type pointing at an `AUTOSAR_Platform` `SW-BASE-TYPE`). Every reference the
//! file contains is checked to resolve inside the same file before it is
//! offered for writing, so a broken export is reported rather than written.
//!
//! The writer itself (identifiers, packages, platform types) is in `writer`;
//! `check` verifies the references of finished text; `tests` covers both.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use crate::model::{self, DataType, ExportForm, ExportPlan, Key, Kind, ReportKind, ReportLine};

mod check;
#[cfg(test)]
mod tests;
mod writer;

pub use check::check_references;
use check::excluded_lines;
use writer::{Names, implementation_base};
pub(crate) use writer::{
    base_type_shape, enum_label, escape, identifier, identifier_ok, number, unit_names,
};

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
        if stops.iter().any(|line| line.code == "RXA-2206") {
            return "Export stopped: a rule input is invalid. Nothing was written.".into();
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
    schema: model::SchemaVersion,
    packages: Vec<Package>,
}

/// Give an object an Info row when its source name had to be rewritten for the
/// file. A matrix may legally call a signal `Speed km/h`, but an ARXML SHORT-NAME
/// may not; the file is fixed, and this is the record of what changed.
fn name_note(lines: &mut Vec<ReportLine>, key: Key, label: &str, original: &str, written: &str) {
    if original == written {
        return;
    }
    let reason = if written == identifier(original) {
        format!(
            "ARXML short names must start with a letter and use only letters and digits, so it is written as {written}."
        )
    } else {
        format!(
            "Another object in the same ARXML package already uses {original} (names are compared case-insensitively), so it is written as {written}."
        )
    };
    lines.push(ReportLine::new(
        ReportKind::Note,
        "RXA-3210",
        Some(key),
        format!("{label} {original}"),
        reason,
    ));
}

/// SOME/IP operation and argument names live inside one Client-Server interface,
/// not one package, so they get the same sanitizing and uniqueness without a
/// matrix Key.
fn someip_name_note(lines: &mut Vec<ReportLine>, subject: &str, original: &str, written: &str) {
    if original == written {
        return;
    }
    let reason = if written == identifier(original) {
        format!(
            "ARXML short names must start with a letter and use only letters and digits, so it is written as {written}."
        )
    } else {
        format!(
            "Another operation or argument in the same Client-Server interface already uses {original}, so it is written as {written}."
        )
    };
    lines.push(ReportLine::new(
        ReportKind::Note,
        "RXA-3210",
        None,
        format!("{subject} {original}"),
        reason,
    ));
}

/// The physical range stated by every exported signal that uses this type.
/// `None` when any of them states no range or has no source signal: a bound
/// inferred from the others would be a claim the matrix never made.
fn physical_range(
    project: &model::Project,
    plan: &ExportPlan,
    type_id: model::DataTypeId,
) -> Option<(Option<f64>, Option<f64>, bool, bool)> {
    let mut signals: Vec<model::IsignalId> = vec![];
    for item in &plan.elements {
        let Some(element) = project.model.element(item.key.id) else {
            continue;
        };
        if element.data_type != Some(type_id) {
            continue;
        }
        let Some(signal) = element.source_signal else {
            return None;
        };
        if !signals.contains(&signal) {
            signals.push(signal);
        }
    }
    if signals.is_empty() {
        return None;
    }
    let mut lower: Option<Option<f64>> = None;
    let mut lower_open = false;
    let mut upper: Option<Option<f64>> = None;
    let mut upper_open = false;
    for id in signals {
        let Some(signal) = project.comm.signal(id) else {
            return None;
        };
        match signal.min {
            Some(value) if value.is_finite() => match lower {
                None => {
                    lower = Some(Some(value));
                    lower_open = signal.min_open;
                }
                Some(None) => {}
                Some(Some(current)) if value < current => {
                    lower = Some(Some(value));
                    lower_open = signal.min_open;
                }
                _ => {}
            },
            _ => {
                lower = Some(None);
                lower_open = false;
            }
        }
        match signal.max {
            Some(value) if value.is_finite() => match upper {
                None => {
                    upper = Some(Some(value));
                    upper_open = signal.max_open;
                }
                Some(None) => {}
                Some(Some(current)) if value > current => {
                    upper = Some(Some(value));
                    upper_open = signal.max_open;
                }
                _ => {}
            },
            _ => {
                upper = Some(None);
                upper_open = false;
            }
        }
    }
    Some((
        lower.unwrap_or(None),
        upper.unwrap_or(None),
        lower_open,
        upper_open,
    ))
}

/// Settle the unit short names that will be written.
///
/// The matrix may keep two units whose names differ only by case (`bar` and
/// `Bar`), and the catalog may carry imported short names that already collide.
/// AUTOSAR CONSTR_2508 compares `SHORT-NAME`s case-insensitively, so the second
/// one gets a numeric suffix and the operator is warned instead of receiving a
/// file that Simulink rejects.
fn settle_unit_names<'a>(
    project: &model::Project,
    stated: &[&'a str],
    lines: &mut Vec<ReportLine>,
) -> Vec<(String, &'a str)> {
    let mut units = unit_names(stated.iter().copied());
    // Keep a catalog name when the matrix already has one, so the file stays
    // stable across exports.
    for (short, display) in &mut units {
        if let Some(unit) = project
            .comm
            .units
            .iter()
            .find(|unit| unit.display_name == *display)
        {
            *short = unit.short_name.clone();
        }
    }

    let mut taken: BTreeMap<String, String> = BTreeMap::new();
    let mut out: Vec<(String, &'a str)> = Vec::with_capacity(units.len());
    for (wanted, display) in units {
        let mut candidate = wanted.clone();
        let mut suffix = 2;
        let mut clash: Option<String> = None;
        while let Some(existing) = taken.get(&candidate.to_ascii_lowercase()) {
            clash.get_or_insert_with(|| existing.clone());
            let stem = &wanted[..wanted.len().min(120)];
            candidate = format!("{stem}{suffix}");
            suffix += 1;
        }
        taken.insert(candidate.to_ascii_lowercase(), candidate.clone());
        if let Some(existing) = clash {
            lines.push(
                ReportLine::new(
                    ReportKind::NeedsReview,
                    "RXA-3214",
                    None,
                    format!("Unit {display}"),
                    format!(
                        "Units {existing} and {wanted} are written into the same /Units package and \
                         differ only by case. AUTOSAR CONSTR_2508 compares SHORT-NAMEs \
                         case-insensitively, so {wanted} is written as {candidate}."
                    ),
                )
                .action("Rename one of the conflicting units, or keep the automatic suffix."),
            );
        }
        out.push((candidate, display));
    }
    out.sort();
    out
}

/// Build the ARXML text for the objects in `plan`, plus the report of what was
/// written and what could not be.
pub fn arxml(project: &model::Project, plan: &ExportPlan) -> (String, ExportReport) {
    // A package path or interface prefix is written into references and names.
    // Generation refuses an invalid one, but a model generated under the old
    // rules can still be exported after the rules were edited; the file must
    // not carry a name the schema rejects.
    let rule_errors = model::rule_errors(&project.rules);
    if !rule_errors.is_empty() {
        let lines: Vec<ReportLine> = rule_errors
            .into_iter()
            .map(|diagnostic| {
                ReportLine::new(
                    ReportKind::Blocked,
                    &diagnostic.code,
                    diagnostic.object,
                    "Export rules",
                    diagnostic.message,
                )
                .action(diagnostic.suggested_action.unwrap_or_default())
            })
            .collect();
        return (
            String::new(),
            ExportReport {
                stamp: crate::stamp(),
                path: None,
                interfaces: 0,
                elements: 0,
                types: 0,
                lines,
            },
        );
    }
    let mut writer = Writer::new(project.rules.package.clone(), project.schema);
    let mut lines: Vec<ReportLine> = vec![];
    let mut written_types = 0usize;
    let mut written_elements = 0usize;
    let mut written_interfaces = 0usize;
    let mut type_names = Names::default();
    let mut compu_names = Names::default();
    let mut constr_names = Names::default();
    let mut interface_names = Names::default();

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
        if project.rules.preserve_signal_width && !matches!(size, 1 | 8 | 16 | 32 | 64) {
            lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-3211",
                None,
                format!("Base type {name}"),
                format!(
                    "It is written with BASE-TYPE-SIZE {size}, preserving the exact signal width for a non-standard Simulink numerictype. Verify that the target AUTOSAR importer accepts custom base types."
                ),
            ));
        }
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
    let units = settle_unit_names(project, &stated_units, &mut lines);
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
    let mut implementation_body = String::new();
    let mut maps = String::new();
    let mut noted_units: Vec<&str> = Vec::new();
    // Type id → (is an application type, the path a TYPE-TREF must use).
    let mut written: HashMap<model::DataTypeId, (bool, String)> = HashMap::new();
    for item in &plan.types {
        let Some(data_type) = project.model.data_type(item.key.id) else {
            continue;
        };
        let name = type_names.unique(&data_type.name);
        name_note(
            &mut lines,
            Key::new(Kind::DataType, data_type.id),
            "Data type",
            &data_type.name,
            &name,
        );
        let base_name = implementation_base(data_type);
        let mut compu: Option<String> = None;
        let enumerated = !data_type.values.is_empty();
        let scaled =
            data_type.factor.is_some() || data_type.offset.is_some() || data_type.unit.is_some();
        // Generated types are application types: every data element owns one and
        // is therefore mapped to a local implementation type. A model saved under
        // the old shared-type rules can still carry implementation-only types,
        // which keep their previous form.
        let application = data_type.export_form() == ExportForm::ApplicationWithMapping;
        // Units and compu methods are settled before the type is written, because
        // the data constraint references the same unit.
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
                        "ARXML names use only letters and digits, so this unit is written as {short} \
                         in the file; the matrix text {unit} stays as its display name."
                    ),
                ));
            }
            format!("{}/Units/{}", writer.base(), short)
        });
        if enumerated || scaled {
            let cm = compu_names.unique(&name);
            let factor = data_type.factor.unwrap_or(1.0);
            let offset = data_type.offset.unwrap_or(0.0);
            let combined = enumerated && (factor != 1.0 || offset != 0.0);
            let category = if combined {
                "SCALE_LINEAR_AND_TEXTTABLE"
            } else if enumerated {
                "TEXTTABLE"
            } else {
                "LINEAR"
            };
            let mut scales = String::new();
            if enumerated {
                let mut labels = BTreeSet::new();
                for (value, text) in &data_type.values {
                    let label = enum_label(text, *value, &mut labels);
                    let _ = write!(
                        scales,
                        "            <COMPU-SCALE>\n              <SHORT-LABEL>{label}</SHORT-LABEL>\n              <SYMBOL>{label}</SYMBOL>\n              <LOWER-LIMIT>{value}</LOWER-LIMIT>\n              <UPPER-LIMIT>{value}</UPPER-LIMIT>\n              <COMPU-CONST>\n                <VT>{}</VT>\n              </COMPU-CONST>\n            </COMPU-SCALE>\n",
                        escape(text)
                    );
                }
            }
            if combined || !enumerated {
                let _ = write!(
                    scales,
                    "            <COMPU-SCALE>\n              <LOWER-LIMIT>-INF</LOWER-LIMIT>\n              <UPPER-LIMIT>INF</UPPER-LIMIT>\n              <COMPU-RATIONAL-COEFFS>\n                <COMPU-NUMERATOR>\n                  <V>{}</V>\n                  <V>{}</V>\n                </COMPU-NUMERATOR>\n                <COMPU-DENOMINATOR>\n                  <V>1</V>\n                </COMPU-DENOMINATOR>\n              </COMPU-RATIONAL-COEFFS>\n            </COMPU-SCALE>\n",
                    number(offset),
                    number(factor)
                );
            }
            let _ = write!(
                compus,
                "      <COMPU-METHOD>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>{category}</CATEGORY>\n        {}\n        <COMPU-INTERNAL-TO-PHYS>\n          <COMPU-SCALES>\n{}          </COMPU-SCALES>\n        </COMPU-INTERNAL-TO-PHYS>\n      </COMPU-METHOD>",
                escape(&cm),
                unit_ref
                    .as_ref()
                    .map(|path| format!("<UNIT-REF DEST=\"UNIT\">{}</UNIT-REF>", escape(path)))
                    .unwrap_or_default(),
                scales
            );
            if enumerated {
                lines.push(ReportLine::new(
                    ReportKind::Note,
                    "RXA-3208",
                    Some(Key::new(Kind::DataType, data_type.id)),
                    format!("Data type {}", data_type.name),
                    if combined {
                        format!(
                            "Its {}-value text table and factor/offset are written together as a SCALE_LINEAR_AND_TEXTTABLE compu method.",
                            data_type.values.len()
                        )
                    } else {
                        format!(
                            "Its {}-value text table is written as a TEXTTABLE compu method.",
                            data_type.values.len()
                        )
                    },
                ));
            }
            compu = Some(format!("{}/CompuMethods/{}", writer.base(), cm));
        }
        let constr = if application && !data_type.needs_review {
            let dc = constr_names.unique(&name);
            let mut limits = match physical_range(project, plan, data_type.id) {
                Some((min, max, min_open, max_open)) => {
                    let lower = match min {
                        Some(value) => format!(
                            "<LOWER-LIMIT INTERVAL-TYPE=\"{}\">{}</LOWER-LIMIT>",
                            if min_open { "OPEN" } else { "CLOSED" },
                            number(value)
                        ),
                        None => "<LOWER-LIMIT>-INF</LOWER-LIMIT>".to_string(),
                    };
                    let upper = match max {
                        Some(value) => format!(
                            "<UPPER-LIMIT INTERVAL-TYPE=\"{}\">{}</UPPER-LIMIT>",
                            if max_open { "OPEN" } else { "CLOSED" },
                            number(value)
                        ),
                        None => "<UPPER-LIMIT>INF</UPPER-LIMIT>".to_string(),
                    };
                    format!("{lower}\n              {upper}")
                }
                None => {
                    "<LOWER-LIMIT>-INF</LOWER-LIMIT>\n              <UPPER-LIMIT>INF</UPPER-LIMIT>"
                        .to_string()
                }
            };
            if let Some(path) = &unit_ref {
                let _ = write!(
                    limits,
                    "\n              <UNIT-REF DEST=\"UNIT\">{}</UNIT-REF>",
                    escape(path)
                );
            }
            let _ = write!(
                data_constrs,
                "      <DATA-CONSTR>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <DATA-CONSTR-RULES>\n          <DATA-CONSTR-RULE>\n            <PHYS-CONSTRS>\n              {}\n            </PHYS-CONSTRS>\n          </DATA-CONSTR-RULE>\n        </DATA-CONSTR-RULES>\n      </DATA-CONSTR>",
                escape(&dc),
                limits
            );
            Some(format!("{}/DataConstrs/{}", writer.base(), dc))
        } else {
            None
        };
        let implementation_path = format!("{}/ImplementationDataTypes/{}", writer.base(), name);
        if application {
            let description =
                description_xml(project, Key::new(Kind::DataType, data_type.id), "        ");
            let _ = write!(
                appl_body,
                "      <APPLICATION-PRIMITIVE-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <CATEGORY>VALUE</CATEGORY>\n        <SW-DATA-DEF-PROPS>\n          <SW-DATA-DEF-PROPS-VARIANTS>\n            <SW-DATA-DEF-PROPS-CONDITIONAL>\n              <SW-ADDR-METHOD-REF DEST=\"SW-ADDR-METHOD\">{}/VAR</SW-ADDR-METHOD-REF>\n              <SW-CALIBRATION-ACCESS>NOT-ACCESSIBLE</SW-CALIBRATION-ACCESS>\n              {}\n              {}\n            </SW-DATA-DEF-PROPS-CONDITIONAL>\n          </SW-DATA-DEF-PROPS-VARIANTS>\n        </SW-DATA-DEF-PROPS>\n      </APPLICATION-PRIMITIVE-DATA-TYPE>",
                escape(&name),
                description,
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
                implementation_body,
                "      <IMPLEMENTATION-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>VALUE</CATEGORY>\n        <SW-DATA-DEF-PROPS>\n          <SW-DATA-DEF-PROPS-VARIANTS>\n            <SW-DATA-DEF-PROPS-CONDITIONAL>\n              <BASE-TYPE-REF DEST=\"SW-BASE-TYPE\">{}/{}</BASE-TYPE-REF>\n            </SW-DATA-DEF-PROPS-CONDITIONAL>\n          </SW-DATA-DEF-PROPS-VARIANTS>\n        </SW-DATA-DEF-PROPS>\n      </IMPLEMENTATION-DATA-TYPE>",
                escape(&name),
                platform_base,
                escape(&base_name)
            );
            let _ = write!(
                maps,
                "        <DATA-TYPE-MAP>\n          <APPLICATION-DATA-TYPE-REF DEST=\"APPLICATION-PRIMITIVE-DATA-TYPE\">{}/ApplDataTypes/{}</APPLICATION-DATA-TYPE-REF>\n          <IMPLEMENTATION-DATA-TYPE-REF DEST=\"IMPLEMENTATION-DATA-TYPE\">{}</IMPLEMENTATION-DATA-TYPE-REF>\n        </DATA-TYPE-MAP>",
                escape(&writer.base()),
                escape(&name),
                escape(&implementation_path)
            );
            written.insert(
                data_type.id,
                (true, format!("{}/ApplDataTypes/{}", writer.base(), name)),
            );
            lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-3200",
                Some(Key::new(Kind::DataType, data_type.id)),
                format!("Data type {}", data_type.name),
                if data_type.needs_review {
                    format!(
                        "Written as an application type over implementation type {name}; its storage type is still unconfirmed."
                    )
                } else {
                    format!(
                        "Written as an application type over implementation type {name}."
                    )
                },
            ));
        } else if compu.is_some() {
            let _ = write!(
                implementation_body,
                "      <IMPLEMENTATION-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>VALUE</CATEGORY>\n        <SW-DATA-DEF-PROPS>\n          <SW-DATA-DEF-PROPS-VARIANTS>\n            <SW-DATA-DEF-PROPS-CONDITIONAL>\n              <BASE-TYPE-REF DEST=\"SW-BASE-TYPE\">{}/{}</BASE-TYPE-REF>\n              {}\n            </SW-DATA-DEF-PROPS-CONDITIONAL>\n          </SW-DATA-DEF-PROPS-VARIANTS>\n        </SW-DATA-DEF-PROPS>\n      </IMPLEMENTATION-DATA-TYPE>",
                escape(&name),
                platform_base,
                escape(&base_name),
                compu
                    .as_ref()
                    .map(|path| format!(
                        "<COMPU-METHOD-REF DEST=\"COMPU-METHOD\">{}</COMPU-METHOD-REF>",
                        escape(path)
                    ))
                    .unwrap_or_default()
            );
            written.insert(data_type.id, (false, implementation_path));
            lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-3200",
                Some(Key::new(Kind::DataType, data_type.id)),
                format!("Data type {}", data_type.name),
                format!(
                    "Written as an implementation type with a {} compu method over base type {base_name}; no data type mapping is needed.",
                    if enumerated { "TEXTTABLE" } else { "LINEAR" }
                ),
            ));
        } else {
            written.insert(
                data_type.id,
                (false, format!("{platform_impl}/{base_name}")),
            );
            lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-3200",
                Some(Key::new(Kind::DataType, data_type.id)),
                format!("Data type {}", data_type.name),
                format!(
                    "Written as the platform implementation type {base_name}; no application type or data type mapping is needed."
                ),
            ));
        }
        written_types += 1;
    }
    if !appl_body.is_empty() {
        writer.packages.push(Package {
            path: format!("{}/ApplDataTypes", writer.base()),
            body: appl_body,
        });
    }
    if !implementation_body.is_empty() {
        writer.packages.push(Package {
            path: format!("{}/ImplementationDataTypes", writer.base()),
            body: implementation_body,
        });
    }
    if !compus.is_empty() {
        writer.packages.push(Package {
            path: format!("{}/CompuMethods", writer.base()),
            body: compus,
        });
    }
    let mut unit_body = String::new();
    for (short, display) in &units {
        let catalog = project
            .comm
            .units
            .iter()
            .find(|unit| unit.display_name == *display);
        let _ = write!(
            unit_body,
            "      <UNIT>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <DISPLAY-NAME>{}</DISPLAY-NAME>\n        <FACTOR-SI-TO-UNIT>{}</FACTOR-SI-TO-UNIT>\n        <OFFSET-SI-TO-UNIT>{}</OFFSET-SI-TO-UNIT>\n      </UNIT>",
            escape(short),
            escape(display),
            number(catalog.map(|unit| unit.factor_si_to_unit).unwrap_or(1.0)),
            number(catalog.map(|unit| unit.offset_si_to_unit).unwrap_or(0.0))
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
    if !maps.is_empty() {
        writer.packages.push(Package {
            path: format!("{}/DataTypeMappings", writer.base()),
            body: format!(
                "      <DATA-TYPE-MAPPING-SET>\n        <SHORT-NAME>RoxyDataTypeMappings</SHORT-NAME>\n        <DATA-TYPE-MAPS>\n{}\n        </DATA-TYPE-MAPS>\n      </DATA-TYPE-MAPPING-SET>",
                maps
            ),
        });
    }

    // Interfaces with their data elements.
    let mut interfaces = String::new();
    for item in &plan.interfaces {
        let Some(interface) = project.model.interface(item.key.id) else {
            continue;
        };
        let mut elements = String::new();
        let mut element_names = Names::default();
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
            let data_type = element.data_type.and_then(|id| project.model.data_type(id));
            let Some(data_type) = data_type else {
                lines.push(ReportLine::new(
                    ReportKind::Blocked,
                    "RXA-3201",
                    Some(Key::new(Kind::DataElement, element.id)),
                    format!("Data element {}", element.name),
                    "It has no data type, so the interface cannot be written without inventing one.",
                )
                .action("Confirm a data type in Properties, then export again."));
                continue;
            };
            let Some((application, type_ref)) = written.get(&data_type.id) else {
                lines.push(ReportLine::new(
                    ReportKind::Blocked,
                    "RXA-3203",
                    Some(Key::new(Kind::DataElement, element.id)),
                    format!("Data element {}", element.name),
                    "Its data type was not among the types this export wrote, so the reference would be open.",
                )
                .action("Regenerate the interface model, then export again."));
                continue;
            };
            let dest = if *application {
                "APPLICATION-PRIMITIVE-DATA-TYPE"
            } else {
                "IMPLEMENTATION-DATA-TYPE"
            };
            let element_name = element_names.unique(&element.name);
            name_note(
                &mut lines,
                Key::new(Kind::DataElement, element.id),
                "Data element",
                &element.name,
                &element_name,
            );
            let description = description_xml(
                project,
                Key::new(Kind::DataElement, element.id),
                "          ",
            );
            let init_value = element
                .init_value
                .map(|value| {
                    format!(
                        "          <INIT-VALUE>\n            <NUMERICAL-VALUE-SPECIFICATION>\n              <VALUE>{}</VALUE>\n            </NUMERICAL-VALUE-SPECIFICATION>\n          </INIT-VALUE>\n",
                        number(value)
                    )
                })
                .unwrap_or_default();
            let _ = write!(
                elements,
                "        <VARIABLE-DATA-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}          <CATEGORY>VALUE</CATEGORY>\n          <SW-DATA-DEF-PROPS>\n            <SW-DATA-DEF-PROPS-VARIANTS>\n              <SW-DATA-DEF-PROPS-CONDITIONAL>\n                <SW-ADDR-METHOD-REF DEST=\"SW-ADDR-METHOD\">{}/VAR</SW-ADDR-METHOD-REF>\n                <SW-CALIBRATION-ACCESS>READ-ONLY</SW-CALIBRATION-ACCESS>\n                <SW-IMPL-POLICY>STANDARD</SW-IMPL-POLICY>\n              </SW-DATA-DEF-PROPS-CONDITIONAL>\n            </SW-DATA-DEF-PROPS-VARIANTS>\n          </SW-DATA-DEF-PROPS>\n          <TYPE-TREF DEST=\"{dest}\">{}</TYPE-TREF>\n{}        </VARIABLE-DATA-PROTOTYPE>",
                escape(&element_name),
                description,
                escape(&addr),
                escape(type_ref),
                init_value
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
        let interface_name = interface_names.unique(&interface.name);
        name_note(
            &mut lines,
            Key::new(Kind::Interface, interface.id),
            "Interface",
            &interface.name,
            &interface_name,
        );
        let description =
            description_xml(project, Key::new(Kind::Interface, interface.id), "        ");
        let _ = write!(
            interfaces,
            "      <SENDER-RECEIVER-INTERFACE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <IS-SERVICE>false</IS-SERVICE>\n        <DATA-ELEMENTS>\n{}\n        </DATA-ELEMENTS>\n      </SENDER-RECEIVER-INTERFACE>",
            escape(&interface_name),
            description,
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
    // SOME/IP methods become Client-Server operations. Event groups stay in the
    // service deployment; they are not operations in the interface.
    let mut services = String::new();
    let mut service_names = Names::default();
    for service in &project.comm.someip_services {
        let field_operations = service
            .fields
            .iter()
            .map(|field| {
                usize::from(field.getter_id.is_some()) + usize::from(field.setter_id.is_some())
            })
            .sum::<usize>();
        if service.methods.is_empty() && field_operations == 0 {
            continue;
        }
        let mut operations = String::new();
        let mut operation_names = Names::default();
        let argument_xml = |name: &str,
                            signal: Option<crate::model::IsignalId>,
                            direction: &str|
         -> Result<String, String> {
            let signal_id = signal
                .ok_or_else(|| "It names no I-Signal in the service deployment.".to_string())?;
            let element = project
                .model
                .elements
                .iter()
                .find(|element| element.source_signal == Some(signal_id))
                .ok_or_else(|| {
                    "Its signal has no generated data element; check the mapping rules and ECU selection."
                        .to_string()
                })?;
            let data_type = element.data_type.ok_or_else(|| {
                "Its signal has no generated data type; regenerate the interface model.".to_string()
            })?;
            let (application, type_ref) = written.get(&data_type).ok_or_else(|| {
                "Its data type was not among the types this export writes; regenerate the interface model."
                    .to_string()
            })?;
            let dest = if *application {
                "APPLICATION-PRIMITIVE-DATA-TYPE"
            } else {
                "IMPLEMENTATION-DATA-TYPE"
            };
            Ok(format!(
                "            <ARGUMENT-DATA-PROTOTYPE>\n              <SHORT-NAME>{}</SHORT-NAME>\n              <TYPE-TREF DEST=\"{dest}\">{}</TYPE-TREF>\n              <DIRECTION>{direction}</DIRECTION>\n            </ARGUMENT-DATA-PROTOTYPE>\n",
                escape(name),
                escape(type_ref)
            ))
        };
        for method in &service.methods {
            let operation_name = operation_names.unique(&method.name);
            someip_name_note(
                &mut lines,
                &format!("SOME/IP operation of {}", service.name),
                &method.name,
                &operation_name,
            );
            let mut arguments = String::new();
            let mut argument_names = Names::default();
            for argument in &method.arguments {
                let argument_name = argument_names.unique(&argument.name);
                someip_name_note(
                    &mut lines,
                    &format!("SOME/IP argument in {operation_name}"),
                    &argument.name,
                    &argument_name,
                );
                let direction = match argument.direction {
                    crate::model::SomeIpArgumentDirection::In => "IN",
                    crate::model::SomeIpArgumentDirection::Out => "OUT",
                    crate::model::SomeIpArgumentDirection::InOut => "INOUT",
                };
                match argument_xml(&argument_name, argument.signal, direction) {
                    Ok(xml) => arguments.push_str(&xml),
                    Err(reason) => lines.push(
                        ReportLine::new(
                            ReportKind::Blocked,
                            "RXA-3213",
                            None,
                            format!(
                                "SOME/IP operation {}.{operation_name} argument {}",
                                service.name, argument.name
                            ),
                            reason,
                        )
                        .action(
                            "Bind the argument to a generated signal or remove it from the method, then export again.",
                        ),
                    ),
                }
            }
            let _ = write!(
                operations,
                "        <CLIENT-SERVER-OPERATION>\n          <SHORT-NAME>{}</SHORT-NAME>\n          <ARGUMENTS>\n{}          </ARGUMENTS>\n        </CLIENT-SERVER-OPERATION>\n",
                escape(&operation_name),
                arguments
            );
        }
        for field in &service.fields {
            for (direction, prefix) in [("OUT", "Get"), ("IN", "Set")] {
                let enabled = if direction == "OUT" {
                    field.getter_id.is_some()
                } else {
                    field.setter_id.is_some()
                };
                if !enabled {
                    continue;
                }
                let raw_name = format!("{prefix}{}", field.name);
                let operation_name = operation_names.unique(&raw_name);
                someip_name_note(
                    &mut lines,
                    &format!("SOME/IP operation of {}", service.name),
                    &raw_name,
                    &operation_name,
                );
                let mut arguments = String::new();
                let mut argument_names = Names::default();
                let argument_name = argument_names.unique(&field.name);
                someip_name_note(
                    &mut lines,
                    &format!("SOME/IP argument in {operation_name}"),
                    &field.name,
                    &argument_name,
                );
                match argument_xml(&argument_name, field.signal, direction) {
                    Ok(xml) => arguments.push_str(&xml),
                    Err(reason) => lines.push(
                        ReportLine::new(
                            ReportKind::Blocked,
                            "RXA-3213",
                            None,
                            format!(
                                "SOME/IP operation {operation_name} argument {}",
                                field.name
                            ),
                            reason,
                        )
                        .action(
                            "Bind the field to a generated signal or remove the accessor, then export again.",
                        ),
                    ),
                }
                let _ = write!(
                    operations,
                    "        <CLIENT-SERVER-OPERATION>\n          <SHORT-NAME>{}</SHORT-NAME>\n          <ARGUMENTS>\n{}          </ARGUMENTS>\n        </CLIENT-SERVER-OPERATION>\n",
                    escape(&operation_name),
                    arguments
                );
            }
        }
        if operations.is_empty() {
            continue;
        }
        let service_name = service_names.unique(&service.name);
        let _ = write!(
            services,
            "      <CLIENT-SERVER-INTERFACE>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <IS-SERVICE>true</IS-SERVICE>\n        <OPERATIONS>\n{}        </OPERATIONS>\n      </CLIENT-SERVER-INTERFACE>\n",
            escape(&service_name),
            operations
        );
        lines.push(ReportLine::new(
            ReportKind::Created,
            "RXA-3209",
            None,
            format!("SOME/IP service {}", service.name),
            format!(
                "{} method(s) and {} field accessor(s) written as Client-Server operations; {} event(s) stay in the service deployment.",
                service.methods.len(),
                field_operations,
                service
                    .event_groups
                    .iter()
                    .map(|group| group.events.len())
                    .sum::<usize>()
            ),
        ));
    }
    let body = if services.is_empty() {
        interfaces
    } else {
        format!("{interfaces}\n{services}")
    };
    writer.packages.push(Package {
        path: writer.base(),
        body,
    });

    let text = writer.render();
    for line in excluded_lines(project, plan) {
        lines.push(line);
    }
    // The target ECUs cannot narrow a PDU that names no sender and no receiver, so its
    // signals are always written. Say so, or the file looks wider than the scope.
    let unowned = project
        .comm
        .pdus
        .iter()
        .filter(|pdu| {
            project.comm.pdu_senders(pdu.id).is_empty()
                && project.comm.pdu_receivers(pdu.id).is_empty()
        })
        .count();
    if unowned > 0 {
        lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3207",
            None,
            format!("{unowned} PDU(s) with no sender or receiver"),
            format!(
                "{unowned} PDU(s) name no sender and no receiver, so no ECU can reach them; \
                 their signals are exported whatever ECUs are ticked."
            ),
        ));
    }
    // The software component is built in System Composer, not here. Say what the
    // file gives that step, so an operator does not look for a component and an
    // unmapped application type does not look like a missing map.
    if written_interfaces > 0 {
        let mapping_path = format!("{}/DataTypeMappings/RoxyDataTypeMappings", writer.base());
        lines.push(ReportLine::new(
            ReportKind::Note,
            "RXA-3212",
            None,
            "Application component",
            if maps.is_empty() {
                "The file defines the interfaces and their data types, but no application \
                 component: build it in Simulink System Composer. No data type mapping is \
                 needed, because no exported type is an application type."
                    .to_string()
            } else {
                format!(
                    "The file defines the interfaces, their data types and the data type \
                     mapping set, but no application component: build it in Simulink System \
                     Composer and point its data type mapping reference at {mapping_path}."
                )
            },
        ));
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

fn description_xml(project: &model::Project, key: Key, indent: &str) -> String {
    project
        .description(key)
        .map(|text| {
            format!(
                "{indent}<DESC>\n{indent}  <L-2 L=\"FOR-ALL\">{}</L-2>\n{indent}</DESC>\n",
                escape(text)
            )
        })
        .unwrap_or_default()
}

/// The file name the export dialog offers.
pub fn default_name(project: &str) -> String {
    format!("{}_If.arxml", identifier(project))
}
