//! The mapping choices and the numbers the rules page shows for them.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grouping {
    /// One interface per frame: every signal a frame carries becomes a data
    /// element of that frame's interface.
    PerFrame,
    PerSendingEcu,
    PerNetwork,
    PerSignalGroup,
    SingleInterface,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Naming {
    KeepSignalName,
    UpperCamel,
    PrefixEcu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypeMapping {
    /// Only bit length and sign; a type carrying a scaling is flagged.
    Conservative,
    /// The same types, with the bit-length guess accepted as it stands.
    WithApplicationTypes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataTypeSharing {
    /// Every element owns its type; editing one type cannot change another.
    #[default]
    PerElement,
    /// Elements with the same storage type, width, scaling, unit and text table
    /// share one ApplicationDataType.
    PerEncoding,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rules {
    pub grouping: Grouping,
    pub naming: Naming,
    pub type_mapping: TypeMapping,
    pub package: String,
    pub interface_prefix: String,
    pub skip_duplicate_signals: bool,
    /// Emit a custom SW-BASE-TYPE whose size is the signal's exact bit length,
    /// instead of the next standard 8/16/32/64-bit platform type. Intended for
    /// Simulink `numerictype` workflows; off by default for AUTOSAR portability.
    #[serde(default)]
    pub preserve_signal_width: bool,
    /// Whether each element owns its type or elements with the same encoding
    /// share one. The default keeps per-element edits isolated.
    #[serde(default)]
    pub data_type_sharing: DataTypeSharing,
    /// PDUs the operator took out of generation. Named by id, because the matrix
    /// decides what a PDU is for; the tool never guesses it from the name.
    #[serde(default)]
    pub excluded_pdus: Vec<PduId>,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            grouping: Grouping::PerFrame,
            naming: Naming::KeepSignalName,
            type_mapping: TypeMapping::Conservative,
            package: "/ApplicationDataTypes".into(),
            // AUTOSAR's naming convention forbids prefixes that only repeat the
            // element class (TR_SWNR_00007), so the default has none.
            interface_prefix: String::new(),
            skip_duplicate_signals: true,
            preserve_signal_width: false,
            data_type_sharing: DataTypeSharing::PerElement,
            excluded_pdus: vec![],
        }
    }
}

impl Rules {
    /// Whether generation may use this PDU.
    pub fn includes(&self, pdu: impl Into<PduId>) -> bool {
        !self.excluded_pdus.contains(&pdu.into())
    }
}

/// Rule inputs that cannot yield a valid ARXML short name or package path.
pub fn rule_errors(rules: &Rules) -> Vec<Diagnostic> {
    let mut out = vec![];
    if !valid_identifier_part(&rules.interface_prefix) {
        out.push(
            Diagnostic::new(
                Severity::Error,
                "RXA-2206",
                format!(
                    "Interface prefix \"{}\" is not a valid ARXML identifier start.",
                    rules.interface_prefix
                ),
                Phase::Generation,
            )
            .object(Key::new(Kind::Rule, 0u32))
            .action("Use letters and digits, starting with a letter; empty means no prefix."),
        );
    }
    if !valid_package_path(&rules.package) {
        out.push(
            Diagnostic::new(
                Severity::Error,
                "RXA-2206",
                format!(
                    "Package path \"{}\" is not an ARXML package path.",
                    rules.package
                ),
                Phase::Generation,
            )
            .object(Key::new(Kind::Rule, 0u32))
            .action("Start it with / and separate segments with /, e.g. /ApplicationDataTypes. Each segment starts with a letter."),
        );
    }
    out
}

fn valid_identifier_part(text: &str) -> bool {
    // A prefix may be empty, which is the same as asking for none. Otherwise the
    // name has to match the schema's facet [a-zA-Z][a-zA-Z0-9_]{0,127}: a name
    // starting with an underscore or a digit is rejected by the importer, so it
    // must not be offered as a valid rule input either.
    text.is_empty() || crate::export::identifier_ok(text)
}

fn valid_package_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix('/') else {
        return false;
    };
    if rest.is_empty() {
        return true;
    }
    // The path is written into the file as given, so every segment has to be a
    // valid identifier on its own.
    rest.split('/').all(crate::export::identifier_ok)
}

impl Grouping {
    /// Every choice the rules page offers, in the order it shows them.
    pub fn all() -> [Grouping; 5] {
        [
            Grouping::PerFrame,
            Grouping::PerSendingEcu,
            Grouping::PerNetwork,
            Grouping::PerSignalGroup,
            Grouping::SingleInterface,
        ]
    }
}

impl Naming {
    pub fn all() -> [Naming; 3] {
        [
            Naming::KeepSignalName,
            Naming::UpperCamel,
            Naming::PrefixEcu,
        ]
    }
}

impl TypeMapping {
    pub fn all() -> [TypeMapping; 2] {
        [TypeMapping::Conservative, TypeMapping::WithApplicationTypes]
    }
}

pub fn describe_grouping(value: Grouping) -> String {
    match value {
        Grouping::PerFrame => "One interface per frame".into(),
        Grouping::PerSendingEcu => "One interface per sending ECU".into(),
        Grouping::PerNetwork => "One interface per network".into(),
        Grouping::PerSignalGroup => "One interface per signal group".into(),
        Grouping::SingleInterface => "One common interface".into(),
    }
}

pub fn describe_naming(value: Naming) -> String {
    match value {
        Naming::KeepSignalName => "Keep the signal name".into(),
        Naming::UpperCamel => "Upper camel case".into(),
        Naming::PrefixEcu => "Prefix with sending ECU".into(),
    }
}

pub fn describe_type_mapping(value: TypeMapping) -> String {
    match value {
        TypeMapping::Conservative => {
            "Guess the type from the bit length and flag it for review".into()
        }
        TypeMapping::WithApplicationTypes => {
            "Guess the type from the bit length and accept it".into()
        }
    }
}

/// One choice of a rule, with what it would produce on the matrix that is loaded.
#[derive(Clone, Debug, Serialize)]
pub struct RuleOption {
    pub name: String,
    pub result: String,
    pub current: bool,
}

/// The grouping, naming and type-mapping choices, each with its outcome on this
/// matrix. A rule is chosen by its consequence rather than its wording, and these
/// numbers come from the same code path that generates, so they cannot disagree
/// with what `Generate Interfaces` then reports.
fn with(base: &Rules, change: impl Fn(&mut Rules)) -> Rules {
    let mut rules = base.clone();
    change(&mut rules);
    rules
}

pub fn rule_options(project: &Project) -> Vec<(&'static str, Vec<RuleOption>)> {
    if project.comm.signals.is_empty() {
        return vec![];
    }
    // One trial project, re-ruled per option: cloning the whole project for each of
    // the nine choices dominated the cost of this preview.
    let mut trial = project.clone();
    let mut probe = |rules: Rules| -> (Option<IfModel>, GenerationReport) {
        trial.rules = rules;
        build_generation(&trial)
    };
    let blocked = "blocked by an invalid rule input".to_string();
    let counts = |model: &Option<IfModel>| match model {
        None => blocked.clone(),
        Some(model) => format!(
            "{} interfaces · {} data elements",
            model.interfaces.len(),
            model.elements.len()
        ),
    };

    let grouping = Grouping::all()
        .into_iter()
        .map(|value| {
            let (model, report) = probe(with(&project.rules, |rules| rules.grouping = value));
            let mut result = counts(&model);
            // Say here, before the operator commits, that this matrix cannot supply
            // what the option groups by — the same cause RXA-2212 reports.
            if report.lines.iter().any(|line| line.code == "RXA-2212") {
                result.push_str(" · this matrix cannot satisfy it");
            }
            RuleOption {
                name: describe_grouping(value),
                result,
                current: value == project.rules.grouping,
            }
        })
        .collect();

    let naming = Naming::all()
        .into_iter()
        .map(|value| {
            let (model, report) = probe(with(&project.rules, |rules| rules.naming = value));
            let result = match &model {
                None => blocked.clone(),
                Some(model) => {
                    let example = model
                        .elements
                        .iter()
                        .find_map(|element| {
                            element.source_signal.and_then(|id| project.comm.signal(id))
                        })
                        .zip(model.elements.first())
                        .map(|(signal, element)| format!("{} → {}", signal.name, element.name));
                    let conflicts = report.count(ReportKind::Conflict);
                    match (example, conflicts) {
                        (Some(example), 0) => example,
                        (Some(example), n) => format!("{example} · {n} name conflict(s)"),
                        (None, _) => "no data elements".to_string(),
                    }
                }
            };
            RuleOption {
                name: describe_naming(value),
                result,
                current: value == project.rules.naming,
            }
        })
        .collect();

    let types = TypeMapping::all()
        .into_iter()
        .map(|value| {
            let (model, _) = probe(with(&project.rules, |rules| rules.type_mapping = value));
            let result = match &model {
                None => blocked.clone(),
                Some(model) => format!(
                    "{} data types · {} flagged for review",
                    model.types.len(),
                    model
                        .types
                        .iter()
                        .filter(|data_type| data_type.needs_review)
                        .count()
                ),
            };
            RuleOption {
                name: describe_type_mapping(value),
                result,
                current: value == project.rules.type_mapping,
            }
        })
        .collect();

    vec![
        ("Interface grouping", grouping),
        ("Data element naming", naming),
        ("Data type mapping", types),
    ]
}

/// A one-line example of what the current rules produce, for the rules page.
pub fn rule_preview_example(project: &Project) -> String {
    let Some(signal) = project.comm.signals.first() else {
        return "Import a communication matrix to see an example.".into();
    };
    let Some(pdu) = project
        .comm
        .pdu_of(signal.id)
        .and_then(|id| project.comm.pdu(id))
    else {
        return format!(
            "Signal: {}  →  its PDU is not in the matrix, so nothing can be shown yet.",
            signal.name
        );
    };
    let group = group_key(&project.rules, project, signal, pdu);
    let name = element_name(
        &project.rules,
        project,
        signal,
        project
            .comm
            .pdu_relation_senders(pdu.id)
            .first()
            .copied()
            .unwrap_or(EcuId::NONE),
    );
    let mut out = String::new();
    let _ = write!(
        out,
        "Signal: {}  →  Data Element: {}  →  Interface: {}{}",
        signal.name, name, project.rules.interface_prefix, group
    );
    out
}
