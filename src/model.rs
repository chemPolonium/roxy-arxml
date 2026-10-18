//! Domain model. The UI reads this and never touches XML.
//!
//! The communication side (`Project::comm`) is what an ARXML import would fill in
//! Phase 1; the interface side (`Project::model`) is generated from it by rules.
//! `Project::mock` records that the communication data was hand-made rather than
//! parsed, and every screen that shows it says so.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Ecu,
    Network,
    Frame,
    Pdu,
    Signal,
    SignalGroup,
    Interface,
    DataElement,
    DataType,
    Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Key {
    pub kind: Kind,
    pub id: u32,
}

impl Key {
    pub fn new(kind: Kind, id: u32) -> Self {
        Self { kind, id }
    }
}

impl Kind {
    /// The kinds that make up the communication matrix the interfaces are generated
    /// from, as opposed to the interface model itself.
    pub fn is_matrix(self) -> bool {
        matches!(
            self,
            Kind::Ecu
                | Kind::Network
                | Kind::Frame
                | Kind::Pdu
                | Kind::Signal
                | Kind::SignalGroup
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ByteOrder {
    #[default]
    MostSignificantFirst,
    LeastSignificantFirst,
}

impl ByteOrder {
    pub fn label(self) -> &'static str {
        match self {
            Self::MostSignificantFirst => "Motorola",
            Self::LeastSignificantFirst => "Intel",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Issue {
    Ok,
    Warning,
    Error,
}

impl Issue {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ok => "Valid",
            Self::Warning => "Needs Review",
            Self::Error => "Invalid",
        }
    }

    pub fn worse(self, other: Self) -> Self {
        if self == Self::Error || other == Self::Error {
            Self::Error
        } else if self == Self::Warning || other == Self::Warning {
            Self::Warning
        } else {
            Self::Ok
        }
    }

    /// Lower is more serious, so a queue of things to look at can be sorted.
    pub fn rank(self) -> u8 {
        match self {
            Self::Error => 0,
            Self::Warning => 1,
            Self::Ok => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenStatus {
    Generated,
    Modified,
    Conflict,
    Orphaned,
}

impl GenStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Generated => "Generated",
            Self::Modified => "Modified",
            Self::Conflict => "Conflict",
            Self::Orphaned => "Orphaned",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapStatus {
    Mapped,
    Unmapped,
    Conflict,
}

impl MapStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mapped => "Mapped",
            Self::Unmapped => "Unmapped",
            Self::Conflict => "Conflict",
        }
    }
}

// ---------------------------------------------------------------------------
// Communication model
// ---------------------------------------------------------------------------

fn find<T>(items: &[T], id: u32, get: impl Fn(&T) -> u32) -> Option<&T> {
    items.iter().find(|item| get(*item) == id)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ecu {
    pub id: u32,
    pub name: String,
    pub networks: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Network {
    pub id: u32,
    pub name: String,
    pub cluster: String,
    pub medium: String,
    pub ecus: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Frame {
    pub id: u32,
    pub name: String,
    pub can_id: u32,
    pub network: u32,
    pub pdu: u32,
    pub length: u32,
    pub cycle_ms: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pdu {
    pub id: u32,
    pub name: String,
    pub length: u32,
    pub frame: Option<u32>,
    pub sender: u32,
    pub receivers: Vec<u32>,
    pub signals: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Signal {
    pub id: u32,
    pub name: String,
    pub pdu: u32,
    pub start_bit: u32,
    pub length: u32,
    pub signed: bool,
    pub byte_order: ByteOrder,
    pub factor: f64,
    pub offset: f64,
    pub min: f64,
    pub max: f64,
    pub unit: Option<String>,
    /// The `SW-BASE-TYPE` the matrix named for this signal, when it named one.
    /// A type taken from here is not a guess, so nothing has to be confirmed.
    #[serde(default)]
    pub base_type: Option<String>,
    pub comment: Option<String>,
    /// Set when the matrix names the same signal twice with different encoding.
    pub duplicate_of: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalGroup {
    pub id: u32,
    pub name: String,
    pub signals: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Comm {
    pub ecus: Vec<Ecu>,
    pub networks: Vec<Network>,
    pub frames: Vec<Frame>,
    pub pdus: Vec<Pdu>,
    pub signals: Vec<Signal>,
    pub groups: Vec<SignalGroup>,
}

impl Comm {
    /// How much matrix a read produced, before any interface model exists.
    pub fn counts(&self) -> Counts {
        Counts {
            ecus: self.ecus.len(),
            networks: self.networks.len(),
            frames: self.frames.len(),
            pdus: self.pdus.len(),
            signals: self.signals.len(),
            groups: self.groups.len(),
            interfaces: 0,
            elements: 0,
            types: 0,
        }
    }
    /// A loaded matrix always has signals; that is what "nothing imported yet"
    /// means. The source file name is separate: a sample model has one too.
    pub fn is_empty(&self) -> bool {
        self.signals.is_empty() && self.pdus.is_empty() && self.ecus.is_empty()
    }

    fn find<T>(items: &[T], id: u32, get: impl Fn(&T) -> u32) -> Option<&T> {
        items.iter().find(|item| get(*item) == id)
    }

    pub fn ecu(&self, id: u32) -> Option<&Ecu> {
        Self::find(&self.ecus, id, |e| e.id)
    }
    pub fn network(&self, id: u32) -> Option<&Network> {
        Self::find(&self.networks, id, |n| n.id)
    }
    pub fn frame(&self, id: u32) -> Option<&Frame> {
        Self::find(&self.frames, id, |f| f.id)
    }
    pub fn pdu(&self, id: u32) -> Option<&Pdu> {
        Self::find(&self.pdus, id, |p| p.id)
    }
    pub fn signal(&self, id: u32) -> Option<&Signal> {
        Self::find(&self.signals, id, |s| s.id)
    }
    pub fn group(&self, id: u32) -> Option<&SignalGroup> {
        Self::find(&self.groups, id, |g| g.id)
    }

    pub fn ecu_mut(&mut self, id: u32) -> Option<&mut Ecu> {
        self.ecus.iter_mut().find(|ecu| ecu.id == id)
    }
    pub fn network_mut(&mut self, id: u32) -> Option<&mut Network> {
        self.networks.iter_mut().find(|network| network.id == id)
    }
    pub fn frame_mut(&mut self, id: u32) -> Option<&mut Frame> {
        self.frames.iter_mut().find(|frame| frame.id == id)
    }
    pub fn pdu_mut(&mut self, id: u32) -> Option<&mut Pdu> {
        self.pdus.iter_mut().find(|pdu| pdu.id == id)
    }
    pub fn signal_mut(&mut self, id: u32) -> Option<&mut Signal> {
        self.signals.iter_mut().find(|signal| signal.id == id)
    }
    pub fn group_mut(&mut self, id: u32) -> Option<&mut SignalGroup> {
        self.groups.iter_mut().find(|group| group.id == id)
    }

    pub fn pdu_of(&self, signal_id: u32) -> Option<u32> {
        self.signal(signal_id).map(|s| s.pdu)
    }

    /// ECUs that send / receive this signal, resolved through its PDU.
    pub fn peers_of(&self, signal_id: u32) -> (Vec<String>, Vec<String>) {
        let Some(pdu) = self.pdu_of(signal_id).and_then(|id| self.pdu(id)) else {
            return (vec![], vec![]);
        };
        let name = |id: u32| self.ecu(id).map(|e| e.name.clone()).unwrap_or_default();
        (
            vec![name(pdu.sender)],
            pdu.receivers.iter().map(|id| name(*id)).collect(),
        )
    }
}

// ---------------------------------------------------------------------------
// Interface model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypeCategory {
    Implementation,
    Application,
    Candidate,
}

impl TypeCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Implementation => "Implementation",
            Self::Application => "Application",
            Self::Candidate => "Derived",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataType {
    pub id: u32,
    pub name: String,
    pub category: TypeCategory,
    pub impl_type: String,
    pub size_bits: u32,
    pub unit: Option<String>,
    /// Physical scaling the signals mapped onto this type carry, when present.
    pub factor: Option<f64>,
    pub offset: Option<f64>,
    /// True when the type is only a guess from bit length and needs a decision.
    pub needs_review: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataElement {
    pub id: u32,
    pub name: String,
    pub interface_id: u32,
    pub data_type: Option<u32>,
    pub source_signal: Option<u32>,
    pub access: String,
    pub status: GenStatus,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Interface {
    pub id: u32,
    pub name: String,
    pub package: String,
    pub elements: Vec<u32>,
    pub source: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct IfModel {
    pub interfaces: Vec<Interface>,
    pub elements: Vec<DataElement>,
    pub types: Vec<DataType>,
}

impl IfModel {
    pub fn interface(&self, id: u32) -> Option<&Interface> {
        find(&self.interfaces, id, |i| i.id)
    }
    pub fn element(&self, id: u32) -> Option<&DataElement> {
        find(&self.elements, id, |e| e.id)
    }
    pub fn element_mut(&mut self, id: u32) -> Option<&mut DataElement> {
        self.elements.iter_mut().find(|e| e.id == id)
    }
    pub fn data_type(&self, id: u32) -> Option<&DataType> {
        find(&self.types, id, |t| t.id)
    }
}

// ---------------------------------------------------------------------------
// Mapping rules
// ---------------------------------------------------------------------------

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rules {
    pub grouping: Grouping,
    pub naming: Naming,
    pub type_mapping: TypeMapping,
    pub package: String,
    pub interface_prefix: String,
    pub skip_duplicate_signals: bool,
    /// PDUs the operator took out of generation. Named by id, because the matrix
    /// decides what a PDU is for; the tool never guesses it from the name.
    #[serde(default)]
    pub excluded_pdus: Vec<u32>,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            grouping: Grouping::PerFrame,
            naming: Naming::KeepSignalName,
            type_mapping: TypeMapping::Conservative,
            package: "/ApplicationDataTypes".into(),
            interface_prefix: "If_".into(),
            skip_duplicate_signals: true,
            excluded_pdus: vec![],
        }
    }
}

impl Rules {
    /// Whether generation may use this PDU.
    pub fn includes(&self, pdu: u32) -> bool {
        !self.excluded_pdus.contains(&pdu)
    }
}

// ---------------------------------------------------------------------------
// Diagnostics and logs
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warning => "Warning",
            Self::Info => "Info",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    pub object: Option<Key>,
    pub arxml_path: Option<String>,
    pub source_file: Option<String>,
    pub suggested_action: Option<String>,
    pub phase: Phase,
    /// The fix, when the tool can carry it out itself: the same button the report
    /// row offers, so the problem list is as actionable as the report.
    #[serde(default)]
    pub fix: Option<Fix>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Import,
    Generation,
    Validation,
    Export,
}

/// One grid's saved arrangement. Columns are named by their key, not their
/// position, so a table that gains or reorders a column keeps the settings that
/// still apply instead of sorting the wrong column.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PageLayout {
    pub page: String,
    /// `(column key, descending)`.
    pub sort: Option<(String, bool)>,
    /// The state chip left on, e.g. `Unmapped`.
    pub filter: Option<String>,
    /// `(column key, width in px)` as the operator dragged them.
    pub widths: Vec<(String, f32)>,
}

impl Diagnostic {
    pub fn new(severity: Severity, code: &str, message: impl Into<String>, phase: Phase) -> Self {
        Self {
            severity,
            code: code.into(),
            message: message.into(),
            object: None,
            arxml_path: None,
            source_file: None,
            suggested_action: None,
            phase,
            fix: None,
        }
    }

    pub fn object(mut self, object: Key) -> Self {
        self.object = Some(object);
        self
    }

    pub fn action(mut self, action: impl Into<String>) -> Self {
        self.suggested_action = Some(action.into());
        self
    }

    pub fn fix(mut self, fix: Fix) -> Self {
        self.fix = Some(fix);
        self
    }
}

#[derive(Clone, Debug)]
pub struct LogLine {
    pub text: String,
    pub phase: Phase,
}

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub ecus: usize,
    pub networks: usize,
    pub frames: usize,
    pub pdus: usize,
    pub signals: usize,
    pub groups: usize,
    pub interfaces: usize,
    pub elements: usize,
    pub types: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    Empty,
    Imported,
    Generated,
    Validated,
    Exported,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "Nothing imported",
            Self::Imported => "Matrix imported",
            Self::Generated => "Interfaces generated",
            Self::Validated => "Validated",
            Self::Exported => "Exported",
        }
    }
}

/// What an ARXML reader would produce in Phase 1.
#[derive(Clone, Default)]
pub struct Project {
    pub name: String,
    pub source_file: Option<String>,
    /// Absolute paths of the matrices that were read, in the order they were
    /// read, when a real file was read. A merge keeps every file, so a reopen can
    /// re-read the same matrix instead of only the first one.
    pub source_paths: Vec<std::path::PathBuf>,
    /// `(path, content fingerprint)` for each file in `source_paths`, so a reopen
    /// can tell the operator that the file on disk is no longer the copy the
    /// model was generated from.
    pub source_stamps: Vec<(String, String)>,
    /// Where the `.roxyproj` this project came from (or was saved to) lives.
    pub path: Option<std::path::PathBuf>,
    /// True while `comm` came from the built-in sample instead of a parsed file.
    pub mock: bool,
    pub stage: Stage,
    pub dirty: bool,
    pub comm: Comm,
    /// True once a matrix object was added, renamed or removed here. The matrix in
    /// this project is then the edited one, and the source files no longer describe
    /// what the operator is looking at.
    pub matrix_edited: bool,
    /// The name each renamed object had when the matrix was read, so the edit can be
    /// shown as one and put back. A deleted object's entry is dropped with it.
    pub matrix_origin: Vec<(Kind, u32, String)>,
    pub model: IfModel,
    pub rules: Rules,
    pub export_ecus: Vec<u32>,
    pub diagnostics: Vec<Diagnostic>,
    /// What the last `Generate interfaces` (or preview) decided, line by line.
    pub generation: Option<GenerationReport>,
    /// Data type names the engineer confirmed by hand. Generation clears the
    /// review flag for these, so the decision survives a regenerate.
    pub confirmed_types: Vec<String>,
    /// For objects read from a real matrix: the file and ARXML path each one
    /// came from. Rebuilt by every import, so it is never saved.
    pub provenance: std::collections::BTreeMap<Key, (String, String)>,
    /// What the last `Export ARXML` wrote, or why it wrote nothing.
    pub export_report: Option<crate::export::ExportReport>,
    pub logs: Vec<LogLine>,
    pub last_export: Option<String>,
    /// How each grid was left — sorted by which column, which state chip is on,
    /// and the widths the operator dragged. Saved with the project so a reopen
    /// looks like the table they closed.
    pub layout: Vec<PageLayout>,
    /// Bumped by every change a view could be caching. Grids, the tree marks and
    /// the export plan rebuild only when this moves, so scrolling does not
    /// rebuild the whole model view.
    pub revision: u64,
}

impl Project {
    /// Record that something a view may have cached has changed.
    pub fn touch(&mut self) {
        self.revision += 1;
    }

    /// The name this matrix object had when the matrix was read, when it was renamed
    /// here. A reopen keeps the entry, so the edit is still visible as one.
    pub fn origin_name(&self, key: Key) -> Option<&str> {
        self.matrix_origin
            .iter()
            .find(|(kind, id, _)| *kind == key.kind && *id == key.id)
            .map(|(_, _, name)| name.as_str())
    }

    /// Remember the source name before the first rename of an object. A second rename
    /// keeps the original, so `Reset` still goes back to what the file said.
    pub fn note_origin(&mut self, key: Key, name: &str) {
        if self.origin_name(key).is_none() {
            self.matrix_origin.push((key.kind, key.id, name.to_string()));
        }
        self.matrix_edited = true;
    }

    pub fn is_empty(&self) -> bool {
        self.comm.is_empty()
    }

    /// Whether a report row's button would still change something. A report is a
    /// snapshot of one generation, so a row can outlive the state it was written
    /// for - and the same command run against a settled object would do the
    /// opposite of its label.
    pub fn fix_applies(&self, fix: Fix) -> bool {
        match fix {
            Fix::ConfirmType(id) => self
                .model
                .data_type(id)
                .is_some_and(|data_type| data_type.needs_review),
            Fix::ResetElement(id) => self
                .model
                .element(id)
                .is_some_and(|element| element.status == GenStatus::Modified),
        }
    }

    pub fn counts(&self) -> Counts {
        Counts {
            ecus: self.comm.ecus.len(),
            networks: self.comm.networks.len(),
            frames: self.comm.frames.len(),
            pdus: self.comm.pdus.len(),
            signals: self.comm.signals.len(),
            groups: self.comm.groups.len(),
            interfaces: self.model.interfaces.len(),
            elements: self.model.elements.len(),
            types: self.model.types.len(),
        }
    }

    pub fn problem_counts(&self) -> (usize, usize) {
        let errors = self
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        let warnings = self
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .count();
        (errors, warnings)
    }

    pub fn log(&mut self, phase: Phase, text: impl Into<String>) {
        let stamp = crate::stamp();
        self.logs.push(LogLine {
            text: format!("{stamp}  {}", text.into()),
            phase,
        });
        self.touch();
    }

    pub fn title(&self) -> String {
        match &self.source_file {
            Some(file) => format!("{} — {}", self.name, file),
            None => self.name.clone(),
        }
    }

    /// Display name plus the source object for a generated element.
    pub fn describe(&self, key: Key) -> Option<String> {
        Some(match key.kind {
            Kind::Signal => self.comm.signal(key.id)?.name.clone(),
            Kind::Pdu => self.comm.pdu(key.id)?.name.clone(),
            Kind::Frame => self.comm.frame(key.id)?.name.clone(),
            Kind::Ecu => self.comm.ecu(key.id)?.name.clone(),
            Kind::Network => self.comm.network(key.id)?.name.clone(),
            Kind::SignalGroup => self.comm.group(key.id)?.name.clone(),
            Kind::Interface => self.model.interface(key.id)?.name.clone(),
            Kind::DataElement => self.model.element(key.id)?.name.clone(),
            Kind::DataType => self.model.data_type(key.id)?.name.clone(),
            Kind::Rule => "Mapping Rules".into(),
        })
    }
}

// ---------------------------------------------------------------------------
// Generation
// ---------------------------------------------------------------------------

/// The interface group a signal's rule choice puts it in. Generation and the rules
/// page example both ask this, so the example cannot name an interface the
/// generator would not have written.
pub(crate) fn group_key(rules: &Rules, project: &Project, signal: &Signal, pdu: &Pdu) -> String {
    let sender = pdu.sender;
    match rules.grouping {
        Grouping::PerFrame => pdu
            .frame
            .and_then(|id| project.comm.frame(id))
            .map(|frame| frame.name.clone())
            .unwrap_or_else(|| "Unframed".into()),
        Grouping::PerSendingEcu if sender == u32::MAX => "Unassigned".into(),
        Grouping::PerSendingEcu => project
            .comm
            .ecu(sender)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| format!("Ecu{sender}")),
        Grouping::PerNetwork => pdu
            .frame
            .and_then(|id| project.comm.frame(id))
            .and_then(|frame| project.comm.network(frame.network))
            .map(|network| network.name.clone())
            .unwrap_or_else(|| "Unassigned".into()),
        Grouping::PerSignalGroup => project
            .comm
            .groups
            .iter()
            .find(|group| group.signals.contains(&signal.id))
            .map(|group| group.name.clone())
            .unwrap_or_else(|| "Ungrouped".into()),
        Grouping::SingleInterface => "Common".into(),
    }
}

/// The data element name the naming rule gives a signal.
pub(crate) fn element_name(
    rules: &Rules,
    project: &Project,
    signal: &Signal,
    sender: u32,
) -> String {
    match rules.naming {
        Naming::KeepSignalName => signal.name.clone(),
        Naming::UpperCamel => upper_camel(&signal.name),
        Naming::PrefixEcu => format!(
            "{}{}",
            project
                .comm
                .ecu(sender)
                .map(|ecu| ecu.name.clone())
                .unwrap_or_default(),
            upper_camel(&signal.name)
        ),
    }
}

/// Build the interface model for the current rules and report every decision.
pub fn plan_generation(project: &Project) -> (IfModel, GenerationReport) {
    let rules = &project.rules;
    let mut build = Builder::default();
    let mut lines: Vec<ReportLine> = vec![];
    let mut created = 0usize;
    // What is already placed in an interface: `(interface, element name)` to the
    // data element, its type and the bit length it was made from. A matrix that
    // carries the same signal in two frames must produce one data element, not
    // a name collision.
    let mut placed: HashMap<(u32, String), (u32, u32, u32)> = HashMap::new();

    if let Some(line) = grouping_cause(rules, project) {
        lines.push(line);
    }

    for signal in &project.comm.signals {
        if !rules.includes(signal.pdu) {
            let pdu = project
                .comm
                .pdu(signal.pdu)
                .map(|pdu| pdu.name.clone())
                .unwrap_or_else(|| format!("PDU #{}", signal.pdu));
            lines.push(
                ReportLine::new(
                    ReportKind::Skipped,
                    "RXA-2201",
                    Some(Key::new(Kind::Signal, signal.id)),
                    format!("Signal {}", signal.name),
                    format!("Its PDU {pdu} is excluded from generation."),
                )
                .action("Turn the PDU back on under Mapping Rules / Signal selection."),
            );
            continue;
        }
        if let Some(duplicate) = signal.duplicate_of {
            if rules.skip_duplicate_signals {
                let other = project
                    .comm
                    .signal(duplicate)
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| format!("signal #{duplicate}"));
                lines.push(
                    ReportLine::new(
                        ReportKind::Skipped,
                        "RXA-2201",
                        Some(Key::new(Kind::Signal, signal.id)),
                        format!("Signal {}", signal.name),
                        format!(
                            "Marked as a duplicate of {other}, and skip-duplicate-signals is on."
                        ),
                    )
                    .action("Turn the option off to generate a data element for it as well."),
                );
                continue;
            }
        }
        let Some(pdu) = project.comm.pdu(signal.pdu) else {
            lines.push(
                ReportLine::new(
                    ReportKind::Skipped,
                    "RXA-2201",
                    Some(Key::new(Kind::Signal, signal.id)),
                    format!("Signal {}", signal.name),
                    format!(
                        "It maps to PDU #{}, which the imported matrix does not contain.",
                        signal.pdu
                    ),
                )
                .action("Check the import diagnostics for the broken PDU reference."),
            );
            continue;
        };
        let sender = pdu.sender;
        let group_key = group_key(rules, project, signal, pdu);
        if let Some(line) = grouping_note(rules, signal, pdu, &group_key, project) {
            lines.push(line);
        }

        let interface_id = build.interface(
            &group_key,
            &rules.package,
            &rules.interface_prefix,
            describe_grouping(rules.grouping),
        );

        let (type_name, size_bits, declared) = candidate_type(signal);
        let review = !declared && rules.type_mapping == TypeMapping::Conservative;
        let type_id = build.data_type(&type_name, size_bits, review, signal);

        let name = element_name(rules, project, signal, sender);

        let access = if pdu.receivers.is_empty() {
            "read"
        } else {
            "readWrite"
        };
        if let Some((kept, kept_type, kept_length)) = placed.get(&(interface_id, name.clone()))
            && *kept_type == type_id
            && *kept_length == signal.length
        {
            lines.push(
                ReportLine::new(
                    ReportKind::Note,
                    "RXA-2214",
                    Some(Key::new(Kind::Signal, signal.id)),
                    format!("Signal {}", signal.name),
                    format!(
                        "It arrives again on {} with the same name and encoding as data element \
                     #{kept} in this interface, so no second element was made. Nothing was lost: \
                     one element carries both.",
                        pdu.name
                    ),
                )
                .action("Rename one of the signals if they really are two different items."),
            );
            continue;
        }
        let element_id = build.element(name.clone(), interface_id, type_id, signal.id, access);
        placed.insert(
            (interface_id, name.clone()),
            (element_id, type_id, signal.length),
        );
        created += 1;

        // A signal narrower than its type is not a decision: the storage types are
        // 1, 8, 16, 32 and 64 bit, so a 3-bit signal is carried by uint8 in every
        // tool. Say it once as a fact, and ask for nothing.
        if signal.length > 1 && size_bits != signal.length {
            lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-2203",
                Some(Key::new(Kind::DataElement, element_id)),
                format!("Data element {name}"),
                format!(
                    "The signal is {} bit wide, so {type_name} carries it with {} bit spare - \
                     the storage types are 1, 8, 16, 32 and 64 bit.",
                    signal.length,
                    size_bits - signal.length
                ),
            ));
        }
    }

    // Two signals that map to the same element name *inside one interface*
    // collide - a data element name only has to be unique within its interface,
    // so the same name in two interfaces is fine. The generator keeps both and
    // marks the second so the engineer decides, instead of guessing.
    let mut seen: HashMap<(u32, String), usize> = HashMap::new();
    for index in 0..build.elements.len() {
        let name = build.elements[index].name.clone();
        let interface_id = build.elements[index].interface_id;
        let key = (interface_id, name.clone());
        if let Some(first) = seen.get(&key).copied() {
            let other_id = build.elements[first].id;
            let other_signal = build.elements[first]
                .source_signal
                .and_then(|id| project.comm.signal(id))
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "an unknown source".into());
            let this_signal = build.elements[index]
                .source_signal
                .and_then(|id| project.comm.signal(id))
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "an unknown source".into());
            let reason = format!(
                "The naming rule produced this name for signal {this_signal} as well as for signal {other_signal} (data element #{other_id})."
            );
            build.elements[index].status = GenStatus::Conflict;
            build.elements[index].note = Some(format!(
                "Same name as data element #{other_id}; rename one of them or change the naming rule."
            ));
            lines.push(
                ReportLine::new(
                    ReportKind::Conflict,
                    "RXA-2202",
                    Some(Key::new(Kind::DataElement, build.elements[index].id)),
                    format!("Data element {name}"),
                    reason,
                )
                .action("Rename one of them in Properties, or change the naming rule."),
            );
        } else {
            seen.insert(key, index);
        }
    }

    let mut model = build.finish();
    rename_duplicate_types(&mut model, &mut lines);
    // Folding every signal of one bit length onto one type used to throw the
    // scaling away. The types are split now, so say once per base type what each
    // of them carries - the count moved without the operator asking for it.
    let mut bases: Vec<(String, Vec<usize>)> = vec![];
    for data_type in &model.types {
        match bases
            .iter_mut()
            .find(|(base, _)| *base == data_type.impl_type)
        {
            Some((_, ids)) => ids.push(data_type.id as usize),
            None => bases.push((data_type.impl_type.clone(), vec![data_type.id as usize])),
        }
    }
    for (base, ids) in bases {
        if ids.len() < 2 {
            continue;
        }
        let listed = ids
            .iter()
            .filter_map(|id| model.data_type(*id as u32))
            .map(|data_type| format!("{} ({})", data_type.name, scaling_of(data_type)))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(ReportLine::new(
            ReportKind::Created,
            "RXA-2213",
            None,
            format!("Base type {base}"),
            format!(
                "The signals on {base} do not share one scaling or unit, so each form became its \
                 own type and keeps its own: {listed}."
            ),
        ));
    }
    // The decision about a guessed type is taken once for the type, not once per
    // element, so the type itself gets a line and a mark on the page list.
    for data_type in &model.types {
        if !data_type.needs_review {
            continue;
        }
        let used = model
            .elements
            .iter()
            .filter(|element| element.data_type == Some(data_type.id))
            .count();
        lines.push(
            ReportLine::new(
                ReportKind::NeedsReview,
                "RXA-2211",
                Some(Key::new(Kind::DataType, data_type.id)),
                format!("Data type {}", data_type.name),
                format!(
                    "The matrix stated a bit length and a sign but no storage type for the signals \
                 using it, so this type was chosen from the width, and {} data element(s) use it.",
                    used
                ),
            )
            .action("Confirm this data type, or replace it on the elements that use it.")
            .fix(Fix::ConfirmType(data_type.id)),
        );
    }
    apply_type_confirmations(&mut model, &project.confirmed_types, &mut lines);
    for interface in &model.interfaces {
        lines.push(ReportLine::new(
            ReportKind::Created,
            "RXA-2200",
            Some(Key::new(Kind::Interface, interface.id)),
            format!("Interface {}", interface.name),
            format!(
                "{} data elements, grouped by {}",
                interface.elements.len(),
                interface.source
            ),
        ));
    }
    let report = GenerationReport {
        stamp: crate::stamp(),
        applied: false,
        rules: rules.clone(),
        created,
        interfaces: model.interfaces.len(),
        types: model.types.len(),
        lines,
    };
    (model, report)
}

/// Frame names that more than one frame carries, so grouping by frame is known
/// to be merging two frames into one interface.
fn frame_name_clashes(project: &Project) -> Vec<&str> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for frame in &project.comm.frames {
        *seen.entry(frame.name.as_str()).or_default() += 1;
    }
    seen.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name)
        .collect()
}

/// A note about a signal that did not land in the group the rule asks for.
/// When the chosen grouping cannot apply to anything in this matrix, name the
/// cause once. The per-signal lines still follow; this is the line that tells the
/// operator the rule choice itself, not the objects, is what needs looking at.
fn grouping_cause(rules: &Rules, project: &Project) -> Option<ReportLine> {
    let (reason, action): (String, String) = match rules.grouping {
        Grouping::PerFrame
            if project.comm.frames.is_empty()
                || project.comm.pdus.iter().all(|pdu| pdu.frame.is_none()) =>
        {
            (
                "No PDU in this matrix is mapped to a frame, so grouping by frame cannot place any \
                 signal."
                .into(),
                "Group by sending ECU instead, or import the part of the matrix that maps PDUs to frames."
                    .into(),
            )
        }
        Grouping::PerFrame => {
            let mut shared: Vec<&str> = frame_name_clashes(project);
            shared.sort();
            shared.dedup();
            if shared.is_empty() {
                return None;
            }
            (
                format!(
                    "{} frame name(s) in this matrix belong to more than one frame, so their signals \
                     are merged into one interface: {}.",
                    shared.len(),
                    shared.join(", ")
                ),
                "Rename the frames in the matrix so each one gets its own interface, or group by \
                 sending ECU."
                    .into(),
            )
        }
        Grouping::PerSignalGroup if project.comm.groups.is_empty() => (
            "This matrix declares no signal groups, so grouping by signal group cannot place any signal."
                .into(),
            "Choose another grouping, or import a matrix that declares signal groups.".into(),
        ),
        Grouping::PerNetwork if project.comm.pdus.iter().all(|pdu| pdu.frame.is_none()) => (
            "No PDU in this matrix is mapped to a frame, so grouping by network cannot place any signal."
                .into(),
            "Group by sending ECU instead, or import the part of the matrix that maps PDUs to frames."
                .into(),
        ),
        Grouping::PerSendingEcu if project.comm.ecus.is_empty() => (
            "This matrix names no ECUs, so grouping by sending ECU cannot place any signal.".into(),
            "Choose another grouping, or check the ECU list from the import.".into(),
        ),
        _ => return None,
    };
    Some(
        ReportLine::new(
            ReportKind::NeedsReview,
            "RXA-2212",
            None,
            "Mapping rules".to_string(),
            reason,
        )
        .action(action),
    )
}

fn grouping_note(
    rules: &Rules,
    signal: &Signal,
    pdu: &Pdu,
    group: &str,
    project: &Project,
) -> Option<ReportLine> {
    let (missing, hint) = match rules.grouping {
        Grouping::PerFrame if pdu.frame.is_none() => (
            "This PDU is not mapped to a frame, so it has no frame to group by".into(),
            "Map the PDU to a frame in the matrix, or group by sending ECU instead.",
        ),
        Grouping::PerSendingEcu if pdu.sender == u32::MAX => (
            "No ECU sends this PDU in the matrix".into(),
            "Check the ECU list from the import; the sender cannot be guessed.",
        ),
        Grouping::PerSendingEcu if project.comm.ecu(pdu.sender).is_none() => (
            format!("Sender ECU #{} is not in the matrix", pdu.sender),
            "Check the ECU list from the import.",
        ),
        Grouping::PerNetwork if pdu.frame.is_none() => (
            "This PDU is not mapped to a frame, so it has no network".into(),
            "Map the PDU to a frame, or group by sending ECU instead.",
        ),
        Grouping::PerSignalGroup
            if !project
                .comm
                .groups
                .iter()
                .any(|g| g.signals.contains(&signal.id)) =>
        {
            (
                "The signal is not a member of any signal group".into(),
                "Add it to a signal group, or group by sending ECU instead.",
            )
        }
        _ => return None,
    };
    Some(
        ReportLine::new(
            ReportKind::NeedsReview,
            "RXA-2204",
            Some(Key::new(Kind::Signal, signal.id)),
            format!("Signal {}", signal.name),
            format!("{missing}; it went into interface group \"{group}\" instead."),
        )
        .action(hint),
    )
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
            .object(Key::new(Kind::Rule, 0))
            .action("Use letters, digits and underscores, starting with a letter; empty means no prefix."),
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
            .object(Key::new(Kind::Rule, 0))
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

/// Regenerate the model and write the outcome into the project. Hand-edited and
/// hand-created objects survive; every decision is reported.
pub fn apply_generation(project: &mut Project) -> GenerationReport {
    project.diagnostics.retain(|d| d.phase != Phase::Generation);
    let blocking = rule_errors(&project.rules);
    let (model, mut report) = build_generation(project);
    let Some(model) = model else {
        project.diagnostics.extend(blocking);
        project.generation = Some(report.clone());
        project.log(Phase::Generation, report.headline());
        project.touch();
        return report;
    };

    report.applied = true;
    project.diagnostics.extend(
        report
            .lines
            .iter()
            .filter(|line| line.issue() != Issue::Ok)
            .map(ReportLine::diagnostic),
    );
    project.model = model;
    project.stage = Stage::Generated;
    project.generation = Some(report.clone());
    project.log(Phase::Generation, report.headline());
    project.touch();
    report
}

/// The objects still waiting for a decision, in the order the operator should
/// meet them: errors first, then warnings, each keeping the order the report
/// listed them in. `ReviewNext` walks this list.
pub fn review_queue(project: &Project) -> Vec<(Key, String)> {
    let Some(report) = project.generation.as_ref() else {
        return vec![];
    };
    let mut queue: Vec<(Key, String, Issue)> = vec![];
    for line in &report.lines {
        let (Some(key), Some(action)) = (line.object, line.action.clone()) else {
            continue;
        };
        if line.issue() == Issue::Ok {
            continue;
        };
        if let Some(existing) = queue.iter().position(|(at, _, _)| *at == key) {
            // One object is one stop on the walk; keep the more serious reason.
            if line.issue().rank() < queue[existing].2.rank() {
                queue[existing] = (key, action, line.issue());
            }
            continue;
        }
        queue.push((key, action, line.issue()));
    }
    queue.sort_by_key(|(_, _, issue)| issue.rank());
    queue
        .into_iter()
        .map(|(key, action, _)| (key, action))
        .collect()
}

/// What the current rules would produce, without writing anything.
pub fn preview_generation(project: &Project) -> GenerationReport {
    let mut report = build_generation(project).1;
    // A preview has written nothing, so nothing on its rows is yours to accept:
    // the buttons belong to a report of what was actually generated.
    for line in &mut report.lines {
        line.fix = None;
    }
    report
}

/// The data types a confirmation would answer, each with how many data elements
/// it settles. This is what the batch confirm dialog lists: the types the rules
/// had to choose for themselves, each settling every element that uses it.
pub fn reviewable_types(project: &Project) -> Vec<(u32, String, usize)> {
    let mut out: Vec<(u32, String, usize)> = project
        .model
        .types
        .iter()
        .filter(|data_type| data_type.needs_review)
        .map(|data_type| {
            let settled = project
                .model
                .elements
                .iter()
                .filter(|element| element.data_type == Some(data_type.id))
                .count();
            (data_type.id, data_type.name.clone(), settled)
        })
        .collect();
    out.sort_by_key(|(id, _, _)| *id);
    out
}

/// Record a hand confirmation for the types in `ids`. Returns the names that
/// changed; the caller regenerates so the report matches the decision.
pub fn confirm_data_types(project: &mut Project, ids: &[u32]) -> Vec<String> {
    let names: Vec<String> = ids
        .iter()
        .filter_map(|id| project.model.data_type(*id))
        .map(|data_type| data_type.name.clone())
        .collect();
    for name in &names {
        if !project.confirmed_types.iter().any(|kept| kept == name) {
            project.confirmed_types.push(name.clone());
        }
    }
    if !names.is_empty() {
        project.dirty = true;
        project.touch();
    }
    names
}

/// Drop one hand confirmation, so the rules flag that type again.
pub fn clear_type_confirmation(project: &mut Project, name: &str) -> bool {
    let before = project.confirmed_types.len();
    project.confirmed_types.retain(|kept| kept != name);
    if project.confirmed_types.len() != before {
        project.dirty = true;
        project.touch();
        return true;
    }
    false
}

/// Write back what the current rules produce for one hand-edited data element, so
/// a `Kept` line can be settled instead of accepted on every run. Says what moved
/// back, e.g. `name and data type`.
pub fn reset_to_rules(project: &mut Project, element_id: u32) -> Option<String> {
    let source = project
        .model
        .element(element_id)
        .and_then(|element| element.source_signal)?;
    let (fresh, _) = plan_generation(project);
    let twin = fresh
        .elements
        .iter()
        .find(|element| element.source_signal == Some(source))?;
    // The trial model numbers its types on its own, so its type comes back by name.
    let wanted_type = twin
        .data_type
        .and_then(|id| fresh.data_type(id))
        .and_then(|data_type| {
            project
                .model
                .types
                .iter()
                .find(|candidate| candidate.name == data_type.name)
                .map(|candidate| candidate.id)
        });
    let wanted_name = twin.name.clone();
    let element = project.model.element_mut(element_id)?;
    let mut moved: Vec<&'static str> = vec![];
    if element.name != wanted_name {
        element.name = wanted_name;
        moved.push("name");
    }
    if let Some(id) = wanted_type
        && element.data_type != Some(id)
    {
        element.data_type = Some(id);
        moved.push("data type");
    }
    let stale_note = element
        .note
        .as_deref()
        .is_some_and(|note| note.starts_with("Kept:"));
    if moved.is_empty() && element.status != GenStatus::Modified && !stale_note {
        return None;
    }
    if moved.is_empty() {
        moved.push("hand-edit mark");
    }
    if stale_note {
        element.note = None;
    }
    element.status = GenStatus::Generated;
    project.dirty = true;
    project.touch();
    Some(moved.join(" and "))
}

/// The model the current rules produce, plus the report of every decision.
/// `None` model means the rule inputs are unusable and nothing may be written.
pub fn build_generation(project: &Project) -> (Option<IfModel>, GenerationReport) {
    let rules = &project.rules;
    let blocking = rule_errors(rules);
    if !blocking.is_empty() {
        let report = GenerationReport {
            stamp: crate::stamp(),
            applied: false,
            rules: rules.clone(),
            created: 0,
            interfaces: 0,
            types: 0,
            lines: blocking
                .iter()
                .map(|d| ReportLine {
                    kind: ReportKind::Blocked,
                    code: d.code.clone(),
                    object: d.object,
                    subject: "Mapping rules".into(),
                    reason: d.message.clone(),
                    action: d.suggested_action.clone(),
                    fix: None,
                })
                .collect(),
        };
        return (None, report);
    }

    let previous = project.model.clone();
    let (mut fresh, mut report) = plan_generation(project);

    // Hand-edited and hand-created elements are never overwritten or dropped.
    for old in previous
        .elements
        .iter()
        .filter(|element| element.status == GenStatus::Modified || element.source_signal.is_none())
    {
        let hand_made = old.source_signal.is_none();
        let twin = old.source_signal.and_then(|signal| {
            fresh
                .elements
                .iter()
                .position(|e| e.source_signal == Some(signal))
        });
        match twin {
            Some(index) => {
                let written = fresh.elements[index].name.clone();
                let interface_id = fresh.elements[index].interface_id;
                // The rules' own type for this element, before the hand edit wins.
                let written_type = fresh.elements[index]
                    .data_type
                    .and_then(|id| fresh.data_type(id))
                    .map(|data_type| data_type.name.clone());
                let type_edit =
                    old.data_type.is_some() && old.data_type != fresh.elements[index].data_type;
                if fresh.elements[index].name != old.name || hand_made {
                    fresh.elements[index].name = old.name.clone();
                }
                fresh.elements[index].status = GenStatus::Modified;
                let reason = if written != old.name {
                    format!("Hand-edited name kept; the current rule writes \"{written}\".")
                } else {
                    format!(
                        "Hand-set data type kept; the rules derive \"{}\".",
                        written_type.as_deref().unwrap_or("no type")
                    )
                };
                fresh.elements[index].note = old.note.clone().or_else(|| {
                    Some(if written != old.name {
                        format!("Kept: hand edit, the rules would have written {written}.")
                    } else {
                        format!(
                            "Kept: hand-set type, the rules derive \"{}\".",
                            written_type.as_deref().unwrap_or("no type")
                        )
                    })
                });
                fresh.elements[index].data_type = old.data_type.or(fresh.elements[index].data_type);
                report.lines.push(
                    ReportLine::new(
                        ReportKind::Kept,
                        "RXA-2205",
                        Some(Key::new(Kind::DataElement, fresh.elements[index].id)),
                        format!("Data element {}", old.name),
                        reason,
                    )
                    .action(if type_edit {
                        "Accept the type you set, or choose Reset to the rules."
                    } else {
                        "Keep the name, or choose Reset to the rules."
                    })
                    .fix(Fix::ResetElement(fresh.elements[index].id)),
                );
                let _ = interface_id;
            }
            None => {
                let mut element = old.clone();
                element.id = fresh.elements.len() as u32;
                let signal_gone = old
                    .source_signal
                    .is_some_and(|id| project.comm.signal(id).is_none());
                element.status = if signal_gone {
                    GenStatus::Orphaned
                } else {
                    GenStatus::Modified
                };
                let reason = if hand_made {
                    "Created by hand, so no rule produces or removes it.".to_string()
                } else if signal_gone {
                    format!(
                        "Its source signal #{} is no longer in the matrix.",
                        old.source_signal.unwrap_or_default()
                    )
                } else {
                    "The current rules skip its source signal, so it was kept as it is.".to_string()
                };
                let action = if hand_made {
                    "Keep it as it is; it has no source signal, so nothing regenerates it."
                } else if signal_gone {
                    "Import a matrix that still contains the signal, or keep the element as a record of it."
                } else {
                    "Check the mapping rules or the skip-duplicate-signals option."
                };
                report.lines.push(
                    ReportLine::new(
                        if signal_gone {
                            ReportKind::Removed
                        } else {
                            ReportKind::Kept
                        },
                        if signal_gone { "RXA-2101" } else { "RXA-2205" },
                        Some(Key::new(Kind::DataElement, element.id)),
                        format!("Data element {}", element.name),
                        reason,
                    )
                    .action(action),
                );
                element.interface_id = fresh
                    .elements
                    .iter()
                    .find(|e| Some(element.interface_id) == e.interface_id.into())
                    .map(|e| e.interface_id)
                    .unwrap_or(element.interface_id);
                fresh.elements.push(element);
            }
        }
    }

    // Objects the previous model had and this one no longer produces.
    for old in &previous.elements {
        let kept = fresh
            .elements
            .iter()
            .any(|e| e.source_signal.is_some() && e.source_signal == old.source_signal)
            || fresh
                .elements
                .iter()
                .any(|e| e.id == old.id && e.source_signal.is_none());
        if kept || old.source_signal.is_none() {
            continue;
        }
        let signal = old
            .source_signal
            .and_then(|id| project.comm.signal(id))
            .map(|s| s.name.clone());
        let reason = match signal {
            Some(name) => format!(
                "Its source signal {name} produces no data element under the current rules."
            ),
            None => "Its source signal is no longer in the imported matrix.".into(),
        };
        report.lines.push(
            ReportLine::new(
                ReportKind::Removed,
                "RXA-2207",
                old.source_signal.map(|id| Key::new(Kind::Signal, id)),
                format!("Data element {}", old.name),
                reason,
            )
            .action("If it was edited by hand, recreate it or relax the rule that dropped it."),
        );
    }

    for interface in fresh.interfaces.iter_mut() {
        interface.elements = fresh
            .elements
            .iter()
            .filter(|element| element.interface_id == interface.id)
            .map(|element| element.id)
            .collect();
    }
    report_changes(&previous, &fresh, &mut report.lines);
    report.created = fresh.elements.len();
    report.interfaces = fresh.interfaces.len();
    report.types = fresh.types.len();
    (Some(fresh), report)
}

/// Everything the project knows about why one object needs attention.
pub fn notes_for(project: &Project, key: Key) -> Vec<Diagnostic> {
    project
        .diagnostics
        .iter()
        .filter(|d| d.object == Some(key))
        .cloned()
        .collect()
}

fn trim_number(value: f64) -> String {
    if (value - value.round()).abs() < f64::EPSILON {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// `km/h` -> `km_h`, so a unit can sit inside an ARXML identifier.
/// The name a type carries: its base type, plus what sets it apart from the other
/// types built on that base - the unit, or the scaling when no unit says it.
fn type_display(name: &str, signal: &Signal) -> String {
    match signal.unit.as_deref().map(sanitize_unit) {
        Some(unit) if !unit.is_empty() => format!("{name}_{unit}"),
        _ => {
            let mut tag = String::new();
            if signal.factor != 1.0 {
                tag.push_str(&format!("_x{}", scaling_tag(signal.factor)));
            }
            if signal.offset != 0.0 {
                tag.push_str(&format!("_o{}", scaling_tag(signal.offset)));
            }
            format!("{name}{tag}")
        }
    }
}

/// A number made safe for an ARXML short name: `0.5` becomes `0_5`, `-40` `m40`.
fn scaling_tag(value: f64) -> String {
    trim_number(value).replace('.', "_").replace('-', "m")
}

fn sanitize_unit(unit: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    for ch in unit.chars() {
        if ch.is_ascii_alphanumeric() {
            if pending && !out.is_empty() {
                out.push('_');
            }
            pending = false;
            out.push(ch);
        } else {
            pending = true;
        }
    }
    out
}

/// Two encodings can collapse onto one type name; the second gets a numeric
/// suffix and a report line, because the name is now the only thing telling the
/// engineer the types differ.
fn rename_duplicate_types(model: &mut IfModel, lines: &mut Vec<ReportLine>) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for index in 0..model.types.len() {
        let name = model.types[index].name.clone();
        if let Some(first) = seen.get(&name).copied() {
            let first_name = model.types[first].name.clone();
            let mut suffix = 2;
            let renamed = loop {
                let candidate = format!("{name}_{suffix}");
                if !seen.contains_key(&candidate) {
                    break candidate;
                }
                suffix += 1;
            };
            let impl_type = model.types[index].impl_type.clone();
            model.types[index].name = renamed.clone();
            seen.insert(renamed.clone(), index);
            lines.push(ReportLine::new(
                ReportKind::NeedsReview,
                "RXA-2208",
                Some(Key::new(Kind::DataType, model.types[index].id)),
                format!("Data type {first_name}"),
                format!(
                    "Two encodings produced the same name from base type {impl_type}; the later one is now \"{renamed}\"."
                ),
            )
            .action("Rename them, or merge the signals onto one type."));
        } else {
            seen.insert(name, index);
        }
    }
}

/// Clear the review flag on the data types the engineer confirmed, then rewrite
/// the lines that flagged them so the report still explains the difference
/// between what the rules would have said and what was written.
fn apply_type_confirmations(
    model: &mut IfModel,
    confirmed: &[String],
    lines: &mut Vec<ReportLine>,
) {
    if confirmed.is_empty() {
        return;
    }
    let mut answered: HashMap<u32, String> = HashMap::new();
    for data_type in model.types.iter_mut() {
        if !confirmed.iter().any(|name| *name == data_type.name) {
            continue;
        }
        data_type.needs_review = false;
        answered.insert(data_type.id, data_type.name.clone());
    }
    if answered.is_empty() {
        return;
    }
    for line in lines.iter_mut() {
        if line.code != "RXA-2211" {
            continue;
        }
        let type_id = line
            .object
            .filter(|key| key.kind == Kind::DataType)
            .map(|key| key.id);
        if !type_id.is_some_and(|id| answered.contains_key(&id)) {
            continue;
        }
        // The decision is made, so this row is a record, not a question: it goes
        // to Info, leaves Problems, and stops counting as something to review.
        line.kind = ReportKind::Note;
        line.code = "RXA-2209".into();
        line.reason = format!(
            "{} You confirmed this data type, so its review flag was cleared.",
            line.reason
        );
        line.action = None;
        line.fix = None;
    }
}

/// What the rules now write differently about an object that already existed,
/// matched by its source signal. A rule edit that silently renames or re-types
/// the model is the thing an engineer must not have to discover by eye.
fn report_changes(previous: &IfModel, fresh: &IfModel, lines: &mut Vec<ReportLine>) {
    let type_name = |model: &IfModel, id: Option<u32>| {
        id.and_then(|id| model.data_type(id))
            .map(|data_type| data_type.name.clone())
    };
    let interface_name =
        |model: &IfModel, id: u32| model.interface(id).map(|interface| interface.name.clone());
    for element in &fresh.elements {
        let Some(signal) = element.source_signal else {
            continue;
        };
        // Hand-edited objects are reported as Kept, with the rule's answer named.
        if element.status == GenStatus::Modified {
            continue;
        }
        let Some(old) = previous
            .elements
            .iter()
            .find(|candidate| candidate.source_signal == Some(signal))
        else {
            continue;
        };
        let mut changes = vec![];
        if old.name != element.name {
            changes.push(format!("name {} → {}", old.name, element.name));
        }
        match (
            type_name(previous, old.data_type),
            type_name(fresh, element.data_type),
        ) {
            (Some(before), Some(now)) if before != now => {
                changes.push(format!("data type {before} → {now}"))
            }
            (None, Some(now)) => changes.push(format!("data type none → {now}")),
            (Some(before), None) => changes.push(format!("data type {before} → none")),
            _ => {}
        }
        match (
            interface_name(previous, old.interface_id),
            interface_name(fresh, element.interface_id),
        ) {
            (Some(before), Some(now)) if before != now => {
                changes.push(format!("interface {before} → {now}"))
            }
            (None, Some(now)) => changes.push(format!("interface none → {now}")),
            (Some(before), None) => changes.push(format!("interface {before} → none")),
            _ => {}
        }
        if changes.is_empty() {
            continue;
        }
        lines.push(
            ReportLine::new(
                ReportKind::Changed,
                "RXA-2210",
                Some(Key::new(Kind::DataElement, element.id)),
                format!("Data element {}", element.name),
                format!("The rules now write: {}.", changes.join("; ")),
            )
            .action("Accept the new result, or change the rule back and regenerate."),
        );
    }
}

// ---------------------------------------------------------------------------
// Report types
// ---------------------------------------------------------------------------

/// One decision the generator took.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReportKind {
    Created,
    Kept,
    Changed,
    Skipped,
    Conflict,
    NeedsReview,
    /// A fact worth reading but not a decision: nothing waits on it, so it is
    /// neither a warning nor an error.
    Note,
    Removed,
    Blocked,
}

impl ReportKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Created => "Created",
            Self::Kept => "Kept",
            Self::Changed => "Changed",
            Self::Skipped => "Skipped",
            Self::Conflict => "Conflict",
            Self::NeedsReview => "Needs Review",
            Self::Note => "Info",
            Self::Removed => "Removed",
            Self::Blocked => "Blocked",
        }
    }

    pub fn issue(self) -> Issue {
        match self {
            Self::Created => Issue::Ok,
            // A kept hand edit and a rewrite by the new rules are both records of
            // what generation did, not questions: the model is already what it is,
            // and the row stays in the report at Info so the counts mean something.
            Self::Kept => Issue::Ok,
            Self::Changed => Issue::Ok,
            Self::Skipped => Issue::Warning,
            Self::Conflict => Issue::Error,
            Self::NeedsReview => Issue::Warning,
            Self::Note => Issue::Ok,
            Self::Removed => Issue::Warning,
            Self::Blocked => Issue::Error,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportLine {
    pub kind: ReportKind,
    pub code: String,
    pub object: Option<Key>,
    /// What the line is about, e.g. `Signal EngineSpeed`.
    pub subject: String,
    /// Why the generator did what it did.
    pub reason: String,
    pub action: Option<String>,
    /// The fix, when the tool can carry it out itself. A row with one of these
    /// gets a button; a row without one only names what the operator must decide.
    #[serde(default)]
    pub fix: Option<Fix>,
}

/// A report row's fix that needs no judgement: it is the same command the object
/// tables already offer, just aimed at this row's object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fix {
    /// Accept the data type the generator picked from the bit length.
    ConfirmType(u32),
    /// Write a hand-edited data element back the way the rules would have it.
    ResetElement(u32),
}

impl Fix {
    pub fn label(self) -> &'static str {
        match self {
            Self::ConfirmType(_) => "Confirm",
            Self::ResetElement(_) => "Reset",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::ConfirmType(_) => "Accept this data type and generate again",
            Self::ResetElement(_) => "Write this data element back the way the rules would have it",
        }
    }
}

impl ReportLine {
    pub(crate) fn new(
        kind: ReportKind,
        code: &str,
        object: Option<Key>,
        subject: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            code: code.into(),
            object,
            subject: subject.into(),
            reason: reason.into(),
            action: None,
            fix: None,
        }
    }

    pub(crate) fn action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    pub(crate) fn fix(mut self, fix: Fix) -> Self {
        self.fix = Some(fix);
        self
    }

    pub fn issue(&self) -> Issue {
        self.kind.issue()
    }

    /// The level the row is filed at - the same three words the `Problems` list
    /// uses, so one row never has to be read two ways.
    pub fn severity(&self) -> Severity {
        match self.kind.issue() {
            Issue::Ok => Severity::Info,
            Issue::Warning => Severity::Warning,
            Issue::Error => Severity::Error,
        }
    }

    /// The same statement as a diagnostic, so it reaches the Problems list.
    pub fn diagnostic(&self) -> Diagnostic {
        Diagnostic {
            severity: self.severity(),
            code: self.code.clone(),
            message: {
                let mut message = format!("{}: {}", self.subject, self.reason);
                if !message.ends_with('.') {
                    message.push('.');
                }
                message
            },
            object: self.object,
            arxml_path: None,
            source_file: None,
            suggested_action: self.action.clone(),
            phase: Phase::Generation,
            fix: self.fix,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GenerationReport {
    pub stamp: String,
    /// False for a preview: the model was left alone.
    pub applied: bool,
    pub rules: Rules,
    pub created: usize,
    pub interfaces: usize,
    pub types: usize,
    pub lines: Vec<ReportLine>,
}

impl GenerationReport {
    pub fn count(&self, kind: ReportKind) -> usize {
        self.lines.iter().filter(|line| line.kind == kind).count()
    }

    /// The first line that waits on the operator. Info and Created lines never
    /// count: they say what happened, they do not ask for anything.
    pub fn first_question(&self) -> Option<&ReportLine> {
        self.lines
            .iter()
            .find(|line| line.issue() != Issue::Ok && line.object.is_some())
    }

    pub fn blocked(&self) -> bool {
        self.count(ReportKind::Blocked) > 0
    }

    /// One line that says what happened, in the same words as the log.
    pub fn headline(&self) -> String {
        if self.blocked() {
            return format!(
                "Generation stopped: {} rule input(s) invalid. Nothing was changed.",
                self.count(ReportKind::Blocked)
            );
        }
        let mut parts = vec![format!(
            "{} data elements in {} interfaces, {} data types",
            self.created, self.interfaces, self.types
        )];
        for (kind, word) in [
            (ReportKind::Changed, "changed"),
            (ReportKind::Conflict, "conflict"),
            (ReportKind::NeedsReview, "needs review"),
            (ReportKind::Skipped, "skipped"),
            (ReportKind::Kept, "hand edit kept"),
            (ReportKind::Removed, "removed"),
        ] {
            let count = self.count(kind);
            if count > 0 {
                parts.push(format!("{count} {word}"));
            }
        }
        if self.applied {
            format!("Generated {}", parts.join(" · "))
        } else {
            format!("Preview of these rules: {}", parts.join(" · "))
        }
    }

    pub fn rules_digest(&self) -> String {
        format!(
            "grouping: {} · naming: {} · types: {} · package: {} · prefix: {} · skip duplicates: {}",
            describe_grouping(self.rules.grouping),
            describe_naming(self.rules.naming),
            describe_type_mapping(self.rules.type_mapping),
            self.rules.package,
            if self.rules.interface_prefix.is_empty() {
                "(none)"
            } else {
                &self.rules.interface_prefix
            },
            if self.rules.skip_duplicate_signals {
                "yes"
            } else {
                "no"
            },
        )
    }
}

/// The type a signal gets: the base type the matrix named, when this tool can
/// write it as a platform type; otherwise a guess from the bit length. The third
/// value says which of the two it was - only a guess is worth asking about.
fn candidate_type(signal: &Signal) -> (String, u32, bool) {
    if let Some(base) = signal.base_type.as_deref().filter(|base| known_base(base)) {
        return (base.to_string(), name_bits(base), true);
    }
    let name = if signal.length <= 1 {
        "boolean"
    } else if signal.length <= 8 {
        if signal.signed { "sint8" } else { "uint8" }
    } else if signal.length <= 16 {
        if signal.signed { "sint16" } else { "uint16" }
    } else if signal.length <= 32 {
        if signal.signed { "sint32" } else { "uint32" }
    } else {
        "uint64"
    };
    (name.to_string(), name_bits(name), false)
}

/// The base types the exporter can write as a platform `SW-BASE-TYPE`.
pub(crate) fn known_base(name: &str) -> bool {
    matches!(
        name,
        "boolean"
            | "sint8"
            | "uint8"
            | "sint16"
            | "uint16"
            | "sint32"
            | "uint32"
            | "sint64"
            | "uint64"
            | "float32"
            | "float64"
    )
}

fn name_bits(name: &str) -> u32 {
    match name {
        "boolean" => 1,
        "sint8" | "uint8" => 8,
        "sint16" | "uint16" => 16,
        "sint32" | "uint32" | "float32" => 32,
        _ => 64,
    }
}

fn upper_camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut cap = true;
    for ch in name.chars() {
        if ch == '_' || ch == ' ' || ch == '-' {
            cap = true;
            continue;
        }
        if ch == '.' {
            continue;
        }
        if cap {
            out.extend(ch.to_uppercase());
        } else {
            out.push(ch);
        }
        cap = false;
    }
    out
}

#[derive(Default)]
struct Builder {
    interfaces: Vec<Interface>,
    elements: Vec<DataElement>,
    types: Vec<DataType>,
    interface_index: HashMap<String, usize>,
    type_index: HashMap<String, usize>,
}

impl Builder {
    fn interface(&mut self, group: &str, package: &str, prefix: &str, source: String) -> u32 {
        if let Some(index) = self.interface_index.get(group) {
            return self.interfaces[*index].id;
        }
        let id = self.interfaces.len() as u32;
        self.interface_index.insert(group.to_string(), id as usize);
        self.interfaces.push(Interface {
            id,
            name: format!("{prefix}{group}"),
            package: package.to_string(),
            elements: vec![],
            source,
        });
        id
    }

    /// Two signals share a type only when they agree on everything the type has
    /// to carry: base type, factor, offset and unit. The base type's own name
    /// already states the width and the sign, so the signal's bit length is not
    /// part of the type's identity - it belongs to the data element. That is what
    /// lets the type keep its scaling: the exported application type is the only
    /// place a `numerictype` slope and offset can live, so a type shared by two
    /// different scalings would have to drop one of them.
    fn data_type(&mut self, name: &str, size_bits: u32, review: bool, signal: &Signal) -> u32 {
        let key = format!(
            "{name}|{}|{}|{}",
            trim_number(signal.factor),
            trim_number(signal.offset),
            signal.unit.clone().unwrap_or_default()
        );
        if let Some(index) = self.type_index.get(&key) {
            self.types[*index].needs_review |= review;
            return self.types[*index].id;
        }
        let display = type_display(name, signal);
        let physical = signal.factor != 1.0 || signal.offset != 0.0 || signal.unit.is_some();
        let id = self.types.len() as u32;
        self.type_index.insert(key, id as usize);
        self.types.push(DataType {
            id,
            name: display,
            category: if physical {
                TypeCategory::Application
            } else {
                TypeCategory::Implementation
            },
            impl_type: name.to_string(),
            size_bits,
            unit: signal.unit.clone(),
            factor: (signal.factor != 1.0).then_some(signal.factor),
            offset: (signal.offset != 0.0).then_some(signal.offset),
            needs_review: review,
        });
        id
    }

    fn element(
        &mut self,
        name: String,
        interface_id: u32,
        type_id: u32,
        signal_id: u32,
        access: &str,
    ) -> u32 {
        let id = self.elements.len() as u32;
        self.elements.push(DataElement {
            id,
            name,
            interface_id,
            data_type: Some(type_id),
            source_signal: Some(signal_id),
            access: access.to_string(),
            status: GenStatus::Generated,
            note: None,
        });
        if let Some(interface) = self.interfaces.iter_mut().find(|i| i.id == interface_id) {
            interface.elements.push(id);
        }
        id
    }

    fn finish(self) -> IfModel {
        IfModel {
            interfaces: self.interfaces,
            elements: self.elements,
            types: self.types,
        }
    }
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// Checks the generated model against the communication model.
pub fn validate(project: &mut Project) {
    project.diagnostics.retain(|d| d.phase != Phase::Validation);

    // The generator already names the signals it left out and why, so validation
    // stays quiet about those and only reports what it can see.
    let reported: std::collections::HashSet<u32> = project
        .diagnostics
        .iter()
        .filter(|d| d.phase == Phase::Generation && d.code == "RXA-2201")
        .filter_map(|d| d.object.filter(|key| key.kind == Kind::Signal))
        .map(|key| key.id)
        .collect();
    for signal in &project.comm.signals {
        let mapped = project
            .model
            .elements
            .iter()
            .any(|e| e.source_signal == Some(signal.id));
        if !mapped && !reported.contains(&signal.id) {
            let pdu = project
                .comm
                .pdu(signal.pdu)
                .map(|pdu| pdu.name.clone())
                .unwrap_or_else(|| format!("PDU #{}", signal.pdu));
            project.diagnostics.push(
                Diagnostic::new(
                    Severity::Warning,
                    "RXA-2100",
                    format!(
                        "Signal {} in {pdu} has no data element; the current rules exclude it.",
                        signal.name
                    ),
                    Phase::Validation,
                )
                .object(Key::new(Kind::Signal, signal.id))
                .action("Check the grouping rule, or clear skip-duplicate-signals."),
            );
        }
    }

    for element in &project.model.elements {
        if let Some(signal_id) = element.source_signal
            && project.comm.signal(signal_id).is_none()
        {
            project.diagnostics.push(
                Diagnostic::new(
                    Severity::Error,
                    "RXA-2101",
                    format!(
                        "Data element {} refers to source signal #{signal_id}, which is not in the imported model.",
                        element.name
                    ),
                    Phase::Validation,
                )
                .object(Key::new(Kind::DataElement, element.id))
                .action("Import a matrix that still contains the signal; the element has no data source without it."),
            );
        }
        if element.data_type.is_none() {
            project.diagnostics.push(
                Diagnostic::new(
                    Severity::Error,
                    "RXA-2102",
                    format!("Data element {} has no data type.", element.name),
                    Phase::Validation,
                )
                .object(Key::new(Kind::DataElement, element.id))
                .action("Pick an application or implementation data type in Properties."),
            );
        }
    }

    for interface in &project.model.interfaces {
        if interface.elements.is_empty() {
            project.diagnostics.push(
                Diagnostic::new(
                    Severity::Warning,
                    "RXA-2103",
                    format!("Interface {} has no data elements.", interface.name),
                    Phase::Validation,
                )
                .object(Key::new(Kind::Interface, interface.id))
                .action("Check the Skipped lines for the signals that should land here, or change the grouping rule."),
            );
        }
    }

    for data_type in &project.model.types {
        if !data_type.needs_review {
            continue;
        }
        // The generation report already named this type (RXA-2211), so repeating
        // it here would give the same object two problem rows.
        let named = project.diagnostics.iter().any(|d| {
            d.phase == Phase::Generation
                && d.code == "RXA-2211"
                && d.object == Some(Key::new(Kind::DataType, data_type.id))
        });
        if named {
            continue;
        }
        project.diagnostics.push(
            Diagnostic::new(
                Severity::Warning,
                "RXA-2104",
                format!(
                    "Data type {} is derived from bit length only; its scaling and unit are not confirmed.",
                    data_type.name
                ),
                Phase::Validation,
            )
            .object(Key::new(Kind::DataType, data_type.id))
            .action("Confirm the application data type before exporting.")
            .fix(Fix::ConfirmType(data_type.id)),
        );
    }
    project.touch();
}

pub fn element_status(project: &Project, element: &DataElement) -> (GenStatus, Issue) {
    let orphaned = element
        .source_signal
        .is_some_and(|id| project.comm.signal(id).is_none());
    if orphaned {
        return (GenStatus::Orphaned, Issue::Error);
    }
    if element.status == GenStatus::Conflict {
        return (GenStatus::Conflict, Issue::Error);
    }
    let type_review = element
        .data_type
        .and_then(|id| project.model.data_type(id))
        .is_some_and(|t| t.needs_review);
    let issue = if element.data_type.is_none() {
        Issue::Error
    } else if type_review || element.status == GenStatus::Modified {
        Issue::Warning
    } else {
        Issue::Ok
    };
    (element.status, issue)
}

pub fn interface_status(project: &Project, interface: &Interface) -> Issue {
    interface
        .elements
        .iter()
        .filter_map(|id| project.model.element(*id))
        .map(|element| element_status(project, element).1)
        .fold(Issue::Ok, Issue::worse)
}

pub fn signal_map_status(project: &Project, signal_id: u32) -> MapStatus {
    let mapped: Vec<&DataElement> = project
        .model
        .elements
        .iter()
        .filter(|e| e.source_signal == Some(signal_id))
        .collect();
    if mapped.is_empty() {
        MapStatus::Unmapped
    } else if mapped.len() > 1 || mapped[0].status == GenStatus::Conflict {
        MapStatus::Conflict
    } else {
        MapStatus::Mapped
    }
}

// ---------------------------------------------------------------------------
// Export planning
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct ExportItem {
    pub key: Key,
    pub name: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub struct ExportPlan {
    pub interfaces: Vec<ExportItem>,
    pub elements: Vec<ExportItem>,
    pub types: Vec<ExportItem>,
    /// `(key, name, why it is out, what to do about it)`. Every model object that is
    /// not written has to appear here, so the export accounts for the whole model.
    pub excluded: Vec<(Key, String, String, String)>,
    pub blockers: Vec<Diagnostic>,
}

impl ExportPlan {
    pub fn total(&self) -> usize {
        self.interfaces.len() + self.elements.len() + self.types.len()
    }

    pub fn is_blocked(&self) -> bool {
        self.blockers.iter().any(|d| d.severity == Severity::Error)
    }
}

/// Dependency closure for the selected ECUs, following real references rather
/// than name filters.
pub fn plan_export(project: &Project) -> ExportPlan {
    let mut plan = ExportPlan::default();

    let selected: Vec<u32> = if project.export_ecus.is_empty() {
        project.comm.ecus.iter().map(|e| e.id).collect()
    } else {
        project.export_ecus.clone()
    };

    let mut wanted_signals: Vec<u32> = vec![];
    for ecu in &selected {
        for signal in &project.comm.signals {
            let Some(pdu) = project.comm.pdu(signal.pdu) else {
                continue;
            };
            let touches = pdu.sender == *ecu || pdu.receivers.contains(ecu);
            if touches && !wanted_signals.contains(&signal.id) {
                wanted_signals.push(signal.id);
            }
        }
    }

    for signal_id in &wanted_signals {
        let Some(signal) = project.comm.signal(*signal_id) else {
            continue;
        };
        let matching: Vec<&DataElement> = project
            .model
            .elements
            .iter()
            .filter(|e| e.source_signal == Some(*signal_id))
            .collect();
        let Some(element) = matching.first() else {
            plan.excluded.push((
                Key::new(Kind::Signal, *signal_id),
                signal.name.clone(),
                "no generated data element".into(),
                "Generate interfaces for it, or leave it out of this export.".into(),
            ));
            continue;
        };
        if element.status == GenStatus::Conflict {
            plan.blockers.push(
                Diagnostic::new(
                    Severity::Error,
                    "RXA-3100",
                    format!(
                        "Data element {} conflicts with another element of the same name.",
                        element.name
                    ),
                    Phase::Export,
                )
                .object(Key::new(Kind::DataElement, element.id))
                .action("Rename it in Properties, or change the data element naming rule."),
            );
        }
        push_element(&mut plan, project, element);
    }

    // Account for what the selection leaves out. Without this the preview lists only
    // the survivors, so an object that is simply absent looks like nothing happened
    // rather than like a deliberate exclusion with a reason.
    for element in &project.model.elements {
        let key = Key::new(Kind::DataElement, element.id);
        if !plan.elements.iter().any(|item| item.key == key)
            && !plan.excluded.iter().any(|(at, _, _, _)| *at == key)
        {
            plan.excluded.push((
                key,
                element.name.clone(),
                "No selected ECU sends or receives its source signal.".into(),
                "Tick the ECU that uses it, or leave it out of this export.".into(),
            ));
        }
    }
    for interface in &project.model.interfaces {
        let key = Key::new(Kind::Interface, interface.id);
        if !plan.interfaces.iter().any(|item| item.key == key)
            && !plan.excluded.iter().any(|(at, _, _, _)| *at == key)
        {
            plan.excluded.push((
                key,
                interface.name.clone(),
                "None of its data elements are exported.".into(),
                "Tick the ECU that uses its data elements, or check the grouping rule.".into(),
            ));
        }
    }
    for data_type in &project.model.types {
        let key = Key::new(Kind::DataType, data_type.id);
        if !plan.types.iter().any(|item| item.key == key)
            && !plan.excluded.iter().any(|(at, _, _, _)| *at == key)
        {
            plan.excluded.push((
                key,
                data_type.name.clone(),
                "No exported data element uses it.".into(),
                "Nothing to do: it stays in the model and out of this file.".into(),
            ));
        }
    }

    plan
}

fn push_element(plan: &mut ExportPlan, project: &Project, element: &DataElement) {
    if plan.elements.iter().any(|i| i.key.id == element.id) {
        return;
    }
    plan.elements.push(ExportItem {
        key: Key::new(Kind::DataElement, element.id),
        name: element.name.clone(),
        detail: format!("from {}", format_signal(project, element)),
    });

    if let Some(interface) = project.model.interface(element.interface_id)
        && !plan.interfaces.iter().any(|i| i.key.id == interface.id)
    {
        plan.interfaces.push(ExportItem {
            key: Key::new(Kind::Interface, interface.id),
            name: interface.name.clone(),
            detail: interface.package.clone(),
        });
    }

    if let Some(id) = element.data_type
        && let Some(data_type) = project.model.data_type(id)
    {
        if !plan.types.iter().any(|i| i.key.id == data_type.id) {
            plan.types.push(ExportItem {
                key: Key::new(Kind::DataType, data_type.id),
                name: data_type.name.clone(),
                detail: format!(
                    "{} · {} bit",
                    data_type.category.label(),
                    data_type.size_bits
                ),
            });
        }
        if data_type.needs_review {
            plan.blockers.push(
                Diagnostic::new(
                    Severity::Warning,
                    "RXA-3101",
                    format!(
                        "Data type {} is an unconfirmed candidate used by {}.",
                        data_type.name, element.name
                    ),
                    Phase::Export,
                )
                .object(Key::new(Kind::DataType, data_type.id)),
            );
        }
    } else {
        plan.blockers.push(
            Diagnostic::new(
                Severity::Error,
                "RXA-3102",
                format!(
                    "Data element {} has no data type; it cannot be exported.",
                    element.name
                ),
                Phase::Export,
            )
            .object(Key::new(Kind::DataElement, element.id)),
        );
    }
}

fn format_signal(project: &Project, element: &DataElement) -> String {
    element
        .source_signal
        .and_then(|id| project.comm.signal(id))
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "manual object".into())
}

/// What a type carries physically: the factor, offset and unit the exported
/// application type turns into a `numerictype` on the MATLAB side.
pub(crate) fn scaling_of(data_type: &DataType) -> String {
    let mut parts: Vec<String> = vec![];
    if let Some(factor) = data_type.factor {
        parts.push(format!("factor {}", trim_number(factor)));
    }
    if let Some(offset) = data_type.offset {
        parts.push(format!("offset {}", trim_number(offset)));
    }
    if let Some(unit) = &data_type.unit {
        parts.push(format!("unit {unit}"));
    }
    if parts.is_empty() {
        return "no scaling".to_string();
    }
    parts.join(", ")
}

// ---------------------------------------------------------------------------
// Properties, for the inspector
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum Value {
    Text(String),
    Bool(bool),
    Empty,
    /// Clickable reference to another object.
    Ref {
        label: String,
        target: Key,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    None,
    ElementName(u32),
    ElementComment(u32),
    ElementType(u32),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub label: String,
    pub value: Value,
    pub editable: Field,
    pub tooltip: Option<String>,
}

impl Row {
    pub fn new(label: impl Into<String>, value: Value) -> Self {
        Self {
            label: label.into(),
            value,
            editable: Field::None,
            tooltip: None,
        }
    }

    pub fn field(mut self, field: Field) -> Self {
        self.editable = field;
        self
    }

    pub fn tip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
}

#[derive(Clone, Debug)]
pub struct Group {
    pub title: &'static str,
    pub rows: Vec<Row>,
}

impl Group {
    pub fn new(title: &'static str, rows: Vec<Row>) -> Self {
        Self { title, rows }
    }
}

pub fn properties(project: &Project, key: Key) -> Vec<Group> {
    let mut groups = match key.kind {
        Kind::Signal => signal_properties(project, key.id),
        Kind::Pdu => pdu_properties(project, key.id),
        Kind::Frame => frame_properties(project, key.id),
        Kind::Ecu => ecu_properties(project, key.id),
        Kind::Network => network_properties(project, key.id),
        Kind::SignalGroup => group_properties(project, key.id),
        Kind::Interface => interface_properties(project, key.id),
        Kind::DataElement => element_properties(project, key.id),
        Kind::DataType => type_properties(project, key.id),
        Kind::Rule => rules_properties(project),
    };
    if let Some(group) = why_group(project, key) {
        groups.push(group);
    }
    groups
}

/// Everything the generation report and the diagnostics say about one object.
fn why_group(project: &Project, key: Key) -> Option<Group> {
    let notes = notes_for(project, key);
    if notes.is_empty() {
        return None;
    }
    let rows = notes
        .iter()
        .map(|diagnostic| {
            let mut text = diagnostic
                .message
                .trim_start_matches(&format!("{}: ", project.describe(key).unwrap_or_default()))
                .to_string();
            if let Some(action) = &diagnostic.suggested_action {
                text.push_str(&format!("  ->  {action}"));
            }
            Row::new(
                format!("{} {}", diagnostic.severity.label(), diagnostic.code),
                Value::Text(text),
            )
        })
        .collect();
    Some(Group::new("Why This Needs Attention", rows))
}

/// Where this object came from: the file and ARXML path when a real matrix was
/// read, and an explicit label when it is the built-in sample.
fn source_path(project: &Project, key: Key, name: &str) -> Value {
    if let Some((file, path)) = project.provenance.get(&key) {
        return Value::Text(format!("{file}  {path}"));
    }
    match &project.source_file {
        Some(file) if !project.mock => Value::Text(file.clone()),
        _ => Value::Text(format!("{name} (mock sample)")),
    }
}

fn signal_properties(project: &Project, id: u32) -> Vec<Group> {
    let Some(signal) = project.comm.signal(id) else {
        return vec![];
    };
    let pdu = project.comm.pdu(signal.pdu);
    let frame = pdu
        .and_then(|p| p.frame)
        .and_then(|f| project.comm.frame(f));
    let (senders, receivers) = project.comm.peers_of(id);

    let general = Group::new(
        "General",
        vec![
            Row::new("Name", Value::Text(signal.name.clone())),
            Row::new(
                "PDU",
                pdu.map(|p| Value::Ref {
                    label: p.name.clone(),
                    target: Key::new(Kind::Pdu, p.id),
                })
                .unwrap_or(Value::Empty),
            ),
            Row::new(
                "Frame",
                frame
                    .map(|f| Value::Text(format!("{} (0x{:X})", f.name, f.can_id)))
                    .unwrap_or(Value::Empty),
            ),
            Row::new(
                "Source",
                source_path(project, Key::new(Kind::Signal, id), &signal.name),
            ),
        ],
    );

    let location = Group::new(
        "Location / Mapping",
        vec![
            Row::new("Start bit", Value::Text(signal.start_bit.to_string())),
            Row::new("Length", Value::Text(format!("{} bit", signal.length))),
            Row::new("Senders", Value::Text(join(&senders))),
            Row::new("Receivers", Value::Text(join(&receivers))),
            Row::new(
                "Mapping",
                Value::Text(signal_map_status(project, id).label().into()),
            ),
            Row::new(
                "Data element",
                project
                    .model
                    .elements
                    .iter()
                    .find(|e| e.source_signal == Some(id))
                    .map(|e| Value::Ref {
                        label: e.name.clone(),
                        target: Key::new(Kind::DataElement, e.id),
                    })
                    .unwrap_or(Value::Empty),
            ),
        ],
    );

    let encoding = Group::new(
        "Physical / Encoding",
        vec![
            Row::new("Byte order", Value::Text(signal.byte_order.label().into())),
            Row::new("Signed", Value::Bool(signal.signed)),
            Row::new("Factor", Value::Text(num(signal.factor))),
            Row::new("Offset", Value::Text(num(signal.offset))),
            Row::new(
                "Range",
                Value::Text(format!("{} … {}", num(signal.min), num(signal.max))),
            ),
            Row::new(
                "Unit",
                signal.unit.clone().map(Value::Text).unwrap_or(Value::Empty),
            ),
        ],
    );

    let mut generated = vec![Row::new(
        "Status",
        Value::Text(signal_map_status(project, id).label().into()),
    )];
    if signal.duplicate_of.is_some() {
        generated.push(Row::new(
            "Duplicate of",
            Value::Text("same signal name appears twice in the matrix".into()),
        ));
    }
    if let Some(comment) = &signal.comment {
        generated.push(Row::new("Comment", Value::Text(comment.clone())));
    }

    vec![
        general,
        location,
        encoding,
        Group::new("Generated Mapping", generated),
    ]
}

fn join(items: &[String]) -> String {
    if items.is_empty() {
        "—".into()
    } else {
        items.join(", ")
    }
}

fn num(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn pdu_properties(project: &Project, id: u32) -> Vec<Group> {
    let Some(pdu) = project.comm.pdu(id) else {
        return vec![];
    };
    let frame = pdu.frame.and_then(|f| project.comm.frame(f));
    vec![
        Group::new(
            "General",
            vec![
                Row::new("Name", Value::Text(pdu.name.clone())),
                Row::new("Length", Value::Text(format!("{} bytes", pdu.length))),
                Row::new(
                    "Sender",
                    project
                        .comm
                        .ecu(pdu.sender)
                        .map(|e| Value::Ref {
                            label: e.name.clone(),
                            target: Key::new(Kind::Ecu, e.id),
                        })
                        .unwrap_or(Value::Empty),
                ),
                Row::new(
                    "Receivers",
                    Value::Text(join(
                        &pdu.receivers
                            .iter()
                            .filter_map(|r| project.comm.ecu(*r))
                            .map(|e| e.name.clone())
                            .collect::<Vec<_>>(),
                    )),
                ),
            ],
        ),
        Group::new(
            "Mapping",
            vec![
                Row::new(
                    "Frame",
                    frame
                        .map(|f| Value::Ref {
                            label: f.name.clone(),
                            target: Key::new(Kind::Frame, f.id),
                        })
                        .unwrap_or(Value::Empty),
                ),
                Row::new("Signals", Value::Text(pdu.signals.len().to_string())),
                Row::new(
                    "Source",
                    source_path(project, Key::new(Kind::Pdu, id), &pdu.name),
                ),
            ],
        ),
    ]
}

fn frame_properties(project: &Project, id: u32) -> Vec<Group> {
    let Some(frame) = project.comm.frame(id) else {
        return vec![];
    };
    vec![Group::new(
        "General",
        vec![
            Row::new("Name", Value::Text(frame.name.clone())),
            Row::new("CAN-ID", Value::Text(format!("0x{:X}", frame.can_id))),
            Row::new("Length", Value::Text(format!("{} bytes", frame.length))),
            Row::new(
                "Cycle",
                frame
                    .cycle_ms
                    .map(|c| Value::Text(format!("{c} ms")))
                    .unwrap_or(Value::Empty),
            ),
            Row::new(
                "Network",
                project
                    .comm
                    .network(frame.network)
                    .map(|n| Value::Ref {
                        label: n.name.clone(),
                        target: Key::new(Kind::Network, n.id),
                    })
                    .unwrap_or(Value::Empty),
            ),
            Row::new(
                "PDU",
                project
                    .comm
                    .pdu(frame.pdu)
                    .map(|p| Value::Ref {
                        label: p.name.clone(),
                        target: Key::new(Kind::Pdu, p.id),
                    })
                    .unwrap_or(Value::Empty),
            ),
        ],
    )]
}

fn ecu_properties(project: &Project, id: u32) -> Vec<Group> {
    let Some(ecu) = project.comm.ecu(id) else {
        return vec![];
    };
    let sent = project.comm.pdus.iter().filter(|p| p.sender == id).count();
    let received = project
        .comm
        .pdus
        .iter()
        .filter(|p| p.receivers.contains(&id))
        .count();
    vec![Group::new(
        "General",
        vec![
            Row::new("Name", Value::Text(ecu.name.clone())),
            Row::new(
                "Networks",
                Value::Text(join(
                    &ecu.networks
                        .iter()
                        .filter_map(|n| project.comm.network(*n))
                        .map(|n| n.name.clone())
                        .collect::<Vec<_>>(),
                )),
            ),
            Row::new("Sent PDUs", Value::Text(sent.to_string())),
            Row::new("Received PDUs", Value::Text(received.to_string())),
            Row::new("In export", Value::Bool(project.export_ecus.contains(&id))),
        ],
    )]
}

fn network_properties(project: &Project, id: u32) -> Vec<Group> {
    let Some(network) = project.comm.network(id) else {
        return vec![];
    };
    vec![Group::new(
        "General",
        vec![
            Row::new("Name", Value::Text(network.name.clone())),
            Row::new("Cluster", Value::Text(network.cluster.clone())),
            Row::new("Medium", Value::Text(network.medium.clone())),
            Row::new(
                "ECUs",
                Value::Text(join(
                    &network
                        .ecus
                        .iter()
                        .filter_map(|e| project.comm.ecu(*e))
                        .map(|e| e.name.clone())
                        .collect::<Vec<_>>(),
                )),
            ),
        ],
    )]
}

fn group_properties(project: &Project, id: u32) -> Vec<Group> {
    let Some(group) = project.comm.group(id) else {
        return vec![];
    };
    vec![Group::new(
        "General",
        vec![
            Row::new("Name", Value::Text(group.name.clone())),
            Row::new("Signals", Value::Text(group.signals.len().to_string())),
            Row::new(
                "Source",
                source_path(project, Key::new(Kind::SignalGroup, id), &group.name),
            ),
        ],
    )]
}

fn interface_properties(project: &Project, id: u32) -> Vec<Group> {
    let Some(interface) = project.model.interface(id) else {
        return vec![];
    };
    vec![
        Group::new(
            "General",
            vec![
                Row::new("Name", Value::Text(interface.name.clone())),
                Row::new("Kind", Value::Text("Sender-Receiver".into())),
                Row::new(
                    "Data elements",
                    Value::Text(interface.elements.len().to_string()),
                ),
            ],
        ),
        Group::new(
            "Package",
            vec![Row::new("Path", Value::Text(interface.package.clone()))],
        ),
        Group::new(
            "Generation",
            vec![Row::new("Rule", Value::Text(interface.source.clone()))],
        ),
        Group::new(
            "Validation",
            vec![Row::new(
                "Status",
                Value::Text(interface_status(project, interface).label().into()),
            )],
        ),
        Group::new(
            "Data Elements",
            interface
                .elements
                .iter()
                .filter_map(|e| project.model.element(*e))
                .map(|e| {
                    Row::new(
                        "",
                        Value::Ref {
                            label: e.name.clone(),
                            target: Key::new(Kind::DataElement, e.id),
                        },
                    )
                })
                .collect(),
        ),
    ]
}

fn element_properties(project: &Project, id: u32) -> Vec<Group> {
    let Some(element) = project.model.element(id) else {
        return vec![];
    };
    let (status, issue) = element_status(project, element);
    let comment = element
        .note
        .clone()
        .unwrap_or_else(|| "Created by the mapping rules.".into());

    vec![
        Group::new(
            "General",
            vec![
                Row::new("Name", Value::Text(element.name.clone()))
                    .field(Field::ElementName(id))
                    .tip("Renaming keeps the link to the source signal."),
                Row::new("Access mode", Value::Text(element.access.clone())),
            ],
        ),
        Group::new(
            "Interface",
            vec![Row::new(
                "Owner",
                project
                    .model
                    .interface(element.interface_id)
                    .map(|i| Value::Ref {
                        label: i.name.clone(),
                        target: Key::new(Kind::Interface, i.id),
                    })
                    .unwrap_or(Value::Empty),
            )],
        ),
        Group::new(
            "Data Type",
            vec![
                Row::new(
                    "Type",
                    element
                        .data_type
                        .and_then(|t| project.model.data_type(t))
                        .map(|t| Value::Ref {
                            label: t.name.clone(),
                            target: Key::new(Kind::DataType, t.id),
                        })
                        .unwrap_or(Value::Empty),
                )
                .field(Field::ElementType(id))
                .tip("Choose among the data types already in the model."),
                Row::new(
                    "Needs review",
                    Value::Bool(
                        element
                            .data_type
                            .and_then(|t| project.model.data_type(t))
                            .is_some_and(|t| t.needs_review),
                    ),
                ),
            ],
        ),
        Group::new(
            "Source Traceability",
            vec![Row::new(
                "Signal",
                element
                    .source_signal
                    .and_then(|s| project.comm.signal(s))
                    .map(|s| Value::Ref {
                        label: s.name.clone(),
                        target: Key::new(Kind::Signal, s.id),
                    })
                    .unwrap_or(Value::Empty),
            )],
        ),
        Group::new(
            "Generation Status",
            vec![
                Row::new("Status", Value::Text(status.label().into())),
                Row::new("Note", Value::Text(comment)).field(Field::ElementComment(id)),
            ],
        ),
        Group::new(
            "Validation",
            vec![Row::new("Result", Value::Text(issue.label().into()))],
        ),
    ]
}

fn type_properties(project: &Project, id: u32) -> Vec<Group> {
    let Some(data_type) = project.model.data_type(id) else {
        return vec![];
    };
    let used_by: Vec<&DataElement> = project
        .model
        .elements
        .iter()
        .filter(|e| e.data_type == Some(id))
        .collect();
    vec![
        Group::new(
            "General",
            vec![
                Row::new("Name", Value::Text(data_type.name.clone())),
                Row::new("Category", Value::Text(data_type.category.label().into())),
                Row::new("Base type", Value::Text(data_type.impl_type.clone())),
                Row::new("Size", Value::Text(format!("{} bit", data_type.size_bits))),
                Row::new(
                    "Unit",
                    data_type
                        .unit
                        .clone()
                        .map(Value::Text)
                        .unwrap_or(Value::Empty),
                ),
                Row::new(
                    "Scaling",
                    match (data_type.factor, data_type.offset) {
                        (None, None) => Value::Text("raw value, no scaling".into()),
                        (factor, offset) => Value::Text(format!(
                            "factor {}, offset {}",
                            trim_number(factor.unwrap_or(1.0)),
                            trim_number(offset.unwrap_or(0.0))
                        )),
                    },
                ),
            ],
        ),
        Group::new("Validation", {
            let mut rows = vec![
                Row::new(
                    "Status",
                    Value::Text(if data_type.needs_review {
                        Issue::Warning.label().into()
                    } else {
                        Issue::Ok.label().into()
                    }),
                ),
                Row::new("Used by", Value::Text(used_by.len().to_string())),
            ];
            if project
                .confirmed_types
                .iter()
                .any(|name| *name == data_type.name)
            {
                rows.push(
                    Row::new("Confirmed by you", Value::Bool(true))
                        .tip("Generation keeps this flag cleared; clear it from the row menu."),
                );
            }
            rows
        }),
    ]
}

fn rules_properties(project: &Project) -> Vec<Group> {
    let rules = &project.rules;
    let excluded: Vec<String> = rules
        .excluded_pdus
        .iter()
        .filter_map(|id| project.comm.pdu(*id).map(|pdu| pdu.name.clone()))
        .collect();
    vec![
        Group::new(
            "Grouping",
            vec![
                Row::new("Strategy", Value::Text(describe_grouping(rules.grouping))),
                Row::new(
                    "Interface prefix",
                    Value::Text(rules.interface_prefix.clone()),
                ),
                Row::new("Package", Value::Text(rules.package.clone())),
            ],
        ),
        Group::new(
            "Naming",
            vec![Row::new(
                "Data element name",
                Value::Text(describe_naming(rules.naming)),
            )],
        ),
        Group::new(
            "Type mapping",
            vec![
                Row::new(
                    "Strategy",
                    Value::Text(describe_type_mapping(rules.type_mapping)),
                ),
                Row::new(
                    "Skip duplicate signals",
                    Value::Bool(rules.skip_duplicate_signals),
                ),
            ],
        ),
        Group::new(
            "Signal selection",
            vec![Row::new(
                "Excluded PDUs",
                if excluded.is_empty() {
                    Value::Text("none — every PDU is used".into())
                } else {
                    Value::Text(excluded.join(", "))
                },
            )],
        ),
    ]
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
    let Some(pdu) = project.comm.pdu(signal.pdu) else {
        return format!(
            "Signal: {}  →  its PDU is not in the matrix, so nothing can be shown yet.",
            signal.name
        );
    };
    let group = group_key(&project.rules, project, signal, pdu);
    let name = element_name(&project.rules, project, signal, pdu.sender);
    let mut out = String::new();
    let _ = write!(
        out,
        "Signal: {}  →  Data Element: {}  →  Interface: {}{}",
        signal.name, name, project.rules.interface_prefix, group
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock;

    fn sample() -> Project {
        let mut project = mock::sample(None);
        project.rules.interface_prefix = "If_".into();
        // The fixture asks for one interface per sending ECU, because that is what
        // puts its two same-named door signals (which ride in two frames) into one
        // interface, so the collision and merge rows are there to be tested.
        project.rules.grouping = Grouping::PerSendingEcu;
        project
    }

    fn line<'a>(
        report: &'a GenerationReport,
        kind: ReportKind,
        needle: &str,
    ) -> Option<&'a ReportLine> {
        report.lines.iter().find(|candidate| {
            candidate.kind == kind
                && (candidate.subject.contains(needle) || candidate.reason.contains(needle))
        })
    }

    #[test]
    fn a_skipped_signal_is_reported_with_its_reason() {
        let report = preview_generation(&sample());
        let line = line(&report, ReportKind::Skipped, "EngineSpeed")
            .expect("the duplicate EngineSpeed signal is skipped by the default rules");
        assert!(
            line.reason.contains("duplicate of EngineSpeed"),
            "the reason must name the original: {}",
            line.reason
        );
        assert!(line.action.is_some(), "a skip must say how to undo it");
        assert_eq!(line.object.map(|key| key.kind), Some(Kind::Signal));
    }

    #[test]
    fn a_name_conflict_names_both_source_signals() {
        let mut project = sample();
        // The two DoorLockStatus signals sit in two frames, so only a grouping that
        // puts one ECU's signals into one interface brings them into collision.
        project.rules.grouping = Grouping::PerSendingEcu;
        let report = preview_generation(&project);
        let line = line(&report, ReportKind::Conflict, "DoorLockStatus")
            .expect("two DoorLockStatus signals collide");
        assert_eq!(line.code, "RXA-2202");
        assert!(
            line.reason.contains("naming rule") && line.reason.contains("data element #"),
            "the reason must name the twin: {}",
            line.reason
        );
        assert_eq!(line.object.map(|key| key.kind), Some(Kind::DataElement));
    }

    /// Two signals of one interface that share a name *and* an encoding are one
    /// data element, not a collision - that is what a matrix carrying the same
    /// signal in two frames means. Give them different encodings and the
    /// collision is real, and stays reported.
    #[test]
    fn one_signal_in_two_frames_becomes_one_element() {
        let mut project = sample();
        let twins: Vec<u32> = project
            .comm
            .signals
            .iter()
            .filter(|signal| signal.name == "DoorLockStatus")
            .map(|signal| signal.id)
            .collect();
        assert_eq!(twins.len(), 2, "the sample carries the name twice");

        let (model, report) = plan_generation(&project);
        assert!(
            report.lines.iter().any(|line| line.code == "RXA-2202"),
            "two different widths under one name must collide: {:?}",
            codes(&report)
        );
        assert_eq!(
            model
                .elements
                .iter()
                .filter(|element| element.name == "DoorLockStatus")
                .count(),
            2,
            "a real collision keeps both elements for the operator to settle"
        );

        // Same width, same type: one element, and the other signal is named.
        for signal in &mut project.comm.signals {
            if signal.id == twins[1] {
                signal.length = 1;
            }
        }
        let (model, report) = plan_generation(&project);
        assert!(
            !report.lines.iter().any(|line| line.code == "RXA-2202"),
            "identical encodings must not be called a collision: {:?}",
            codes(&report)
        );
        let merged = report
            .lines
            .iter()
            .find(|line| line.code == "RXA-2214")
            .expect("the merged signal has to be named somewhere");
        assert_eq!(
            merged.object,
            Some(Key::new(Kind::Signal, twins[1])),
            "the line must name the signal that did not get its own element"
        );
        assert_eq!(
            model
                .elements
                .iter()
                .filter(|element| element.name == "DoorLockStatus")
                .count(),
            1,
            "one element carries both PDUs"
        );

        // The same two signals in two different interfaces do not collide: a data
        // element name only has to be unique inside its own interface.
        for signal in &mut project.comm.signals {
            if signal.id == twins[1] {
                signal.pdu = 2;
            }
        }
        let (model, report) = plan_generation(&project);
        assert!(
            !report.lines.iter().any(|line| line.code == "RXA-2202"),
            "one name in two interfaces is not a collision: {:?}",
            codes(&report)
        );
        assert_eq!(
            model
                .elements
                .iter()
                .filter(|element| element.name == "DoorLockStatus")
                .count(),
            2,
            "each interface carries its own element"
        );
    }

    /// Every report code, for the failure messages.
    fn codes(report: &GenerationReport) -> Vec<String> {
        report.lines.iter().map(|line| line.code.clone()).collect()
    }

    /// A type taken from a base type the matrix named is not a guess, so nothing
    /// asks about it; a type taken from the bit length alone is. The scaling is
    /// not the question - the type carries it either way.
    #[test]
    fn only_an_undeclared_base_type_is_flagged() {
        /// The platform type a matrix would name for a signal of this width.
        fn base_for(length: u32) -> &'static str {
            match length {
                0..=1 => "boolean",
                2..=8 => "uint8",
                9..=16 => "uint16",
                17..=32 => "uint32",
                _ => "uint64",
            }
        }

        let mut project = sample();
        for signal in &mut project.comm.signals {
            signal.base_type = Some(base_for(signal.length).into());
        }
        let declared = preview_generation(&project);
        let asked: Vec<&str> = declared
            .lines
            .iter()
            .filter(|line| line.code == "RXA-2211" || line.reason.contains("guess"))
            .map(|line| line.reason.as_str())
            .collect();
        assert!(
            asked.is_empty(),
            "a matrix that named every base type still got asked to confirm a guessed type: \
             {asked:?}"
        );

        project.comm.signals[0].base_type = None;
        let guessed = preview_generation(&project);
        let line = guessed
            .lines
            .iter()
            .find(|line| line.code == "RXA-2211")
            .expect("the signal without a base type makes its type a guess");
        assert!(
            line.reason.contains("no storage type"),
            "the line has to say what is missing: {}",
            line.reason
        );
        assert!(
            !line.reason.contains("scaling") && !line.reason.contains("factor"),
            "a carried scaling is not a reason to review: {}",
            line.reason
        );
    }

    #[test]
    fn hand_edited_names_survive_regeneration_and_are_reported() {
        let mut project = sample();
        apply_generation(&mut project);
        let edited = project.model.elements[0].id;
        let element = project.model.element_mut(edited).expect("element exists");
        element.name = "OperatorChosenName".into();
        element.status = GenStatus::Modified;

        let report = apply_generation(&mut project);
        assert!(
            project
                .model
                .elements
                .iter()
                .any(|element| element.name == "OperatorChosenName"),
            "a hand edit must not be overwritten"
        );
        let kept = line(&report, ReportKind::Kept, "OperatorChosenName")
            .expect("the protection is reported, not silent");
        assert!(
            kept.reason.contains("Hand-edited name kept"),
            "{}",
            kept.reason
        );
    }

    /// Setting a type by hand changes no name, so the protection line has to talk
    /// about the type. Saying "name kept" would point at an edit never made.
    #[test]
    fn a_hand_set_type_is_reported_as_a_type_not_a_name() {
        let mut project = sample();
        apply_generation(&mut project);
        let edited = project.model.elements[0].id;
        let name = project.model.elements[0].name.clone();
        let other = project
            .model
            .types
            .iter()
            .find(|data_type| Some(data_type.id) != project.model.elements[0].data_type)
            .expect("a type this element does not use yet")
            .id;
        let element = project.model.element_mut(edited).expect("element exists");
        element.data_type = Some(other);
        element.status = GenStatus::Modified;

        let report = apply_generation(&mut project);
        let kept = line(&report, ReportKind::Kept, &name).expect("the hand type is reported");
        assert!(
            kept.reason.contains("Hand-set data type kept"),
            "{}",
            kept.reason
        );
        assert!(
            !kept.reason.contains("name kept"),
            "no name was edited: {}",
            kept.reason
        );
        assert_eq!(
            kept.action,
            Some("Accept the type you set, or choose Reset to the rules.".into()),
            "the suggested action must name the command that does it"
        );
        assert_eq!(
            project.model.element(edited).expect("element").data_type,
            Some(other),
            "the rules must not overwrite a type set by hand"
        );
    }

    /// Every problem the tool raises has to say what to do next: the Problems list
    /// carries a Suggested action column, and an empty one leaves the operator with
    /// a finding and no way forward.
    #[test]
    fn every_problem_offers_a_suggested_action() {
        let mut project = sample();
        project.rules.interface_prefix = "2Bad".into();
        let blocked = apply_generation(&mut project);
        project.rules.interface_prefix = "If_".into();
        let report = apply_generation(&mut project);
        // Empty one interface so the validation code for it is in play too.
        project
            .model
            .interfaces
            .last_mut()
            .expect("an interface")
            .elements
            .clear();
        validate(&mut project);
        // Narrow the export so the excluded-object lines appear as well.
        project.export_ecus = vec![project.comm.ecus[0].id];
        let plan = plan_export(&project);
        let (_text, export) = crate::export::arxml(&project, &plan);
        assert!(
            !plan.excluded.is_empty(),
            "the scenario must leave objects out of the export"
        );

        let mut missing: Vec<String> = project
            .diagnostics
            .iter()
            .filter(|entry| entry.severity != Severity::Info)
            .filter(|entry| {
                entry
                    .suggested_action
                    .as_deref()
                    .unwrap_or_default()
                    .is_empty()
            })
            .map(|entry| entry.code.clone())
            .collect();
        for line in blocked
            .lines
            .iter()
            .chain(report.lines.iter())
            .chain(export.lines.iter())
        {
            if line.issue() == Issue::Ok {
                continue;
            }
            if line.action.as_deref().unwrap_or_default().is_empty() {
                missing.push(line.code.clone());
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "problems with no suggested action: {missing:?}"
        );
    }

    /// The headline is the one line the operator reads to know what happened, and
    /// it quotes counts stored beside the lines. They have to agree with the model
    /// the same call just wrote.
    #[test]
    fn the_headline_counts_match_the_model_it_describes() {
        for value in Grouping::all() {
            let mut project = sample();
            project.rules.grouping = value;
            let report = apply_generation(&mut project);
            let headline = report.headline();
            assert_eq!(
                report.created,
                project.model.elements.len(),
                "a fresh generation creates every element: {headline}"
            );
            assert_eq!(
                report.interfaces,
                project.model.interfaces.len(),
                "the headline's interface count must match the model: {headline}"
            );
            assert_eq!(
                report.types,
                project.model.types.len(),
                "the headline's type count must match the model: {headline}"
            );
            assert!(
                headline.contains(&format!("{} data elements", report.created))
                    && headline.contains(&format!("in {} interfaces", report.interfaces))
                    && headline.contains(&format!("{} data types", report.types)),
                "the headline must state those counts: {headline}"
            );
        }
    }

    /// One problem, one row. Two rows for the same object read as two separate
    /// troubles and inflate the count in the status bar — including the pair that
    /// differs only by code, which is how validation used to repeat the generator.
    #[test]
    fn no_problem_is_listed_twice() {
        const OVERLAPS: &[(&str, &str)] = &[("RXA-2104", "RXA-2211"), ("RXA-2100", "RXA-2201")];
        let mut project = sample();
        apply_generation(&mut project);
        validate(&mut project);
        let problems: Vec<(String, Option<Key>)> = project
            .diagnostics
            .iter()
            .filter(|entry| entry.severity != Severity::Info)
            .map(|entry| (entry.code.clone(), entry.object))
            .collect();

        let mut seen: Vec<(String, Option<Key>)> = vec![];
        let mut doubled: Vec<String> = vec![];
        for entry in &problems {
            if seen.contains(entry) {
                doubled.push(format!("{} on {:?}", entry.0, entry.1));
            }
            seen.push(entry.clone());
        }
        assert!(
            doubled.is_empty(),
            "the same problem listed more than once: {doubled:?}"
        );

        let mut both: Vec<String> = vec![];
        for (first, second) in OVERLAPS {
            for object in problems.iter().filter_map(|(_, object)| *object) {
                let has = |code: &str| {
                    problems
                        .iter()
                        .any(|(at, at_object)| at == code && *at_object == Some(object))
                };
                if has(first) && has(second) {
                    both.push(format!("{first} + {second} on {object:?}"));
                }
            }
        }
        assert!(
            both.is_empty(),
            "one object reported under two codes for the same thing: {both:?}"
        );
    }

    /// The `On this matrix` numbers are the promise behind every rule choice, so
    /// each row has to equal what really happens when that choice is applied.
    #[test]
    fn the_rules_page_numbers_match_a_real_generation() {
        let base = sample();
        let options = rule_options(&base);
        let row = |title: &str| -> Vec<&RuleOption> {
            options
                .iter()
                .find(|(name, _)| *name == title)
                .expect("a rule section")
                .1
                .iter()
                .collect()
        };

        for value in Grouping::all() {
            let option = row("Interface grouping")
                .into_iter()
                .find(|option| option.name == describe_grouping(value))
                .expect("the grouping option");
            let mut applied = sample();
            applied.rules.grouping = value;
            let (model, _) = plan_generation(&applied);
            assert_eq!(
                option.result,
                format!(
                    "{} interfaces · {} data elements",
                    model.interfaces.len(),
                    model.elements.len()
                ),
                "the grouping row must state what applying it gives",
            );
        }

        for value in TypeMapping::all() {
            let option = row("Data type mapping")
                .into_iter()
                .find(|option| option.name == describe_type_mapping(value))
                .expect("the type option");
            let mut applied = sample();
            applied.rules.type_mapping = value;
            let (model, _) = plan_generation(&applied);
            assert_eq!(
                option.result,
                format!(
                    "{} data types · {} flagged for review",
                    model.types.len(),
                    model
                        .types
                        .iter()
                        .filter(|data_type| data_type.needs_review)
                        .count()
                ),
                "the type row must count the same types generation makes",
            );
        }

        for value in Naming::all() {
            let option = row("Data element naming")
                .into_iter()
                .find(|option| option.name == describe_naming(value))
                .expect("the naming option");
            let mut applied = sample();
            applied.rules.naming = value;
            let (model, _) = plan_generation(&applied);
            let example = option.result.split(" · ").next().expect("an example");
            let (signal_name, element_name) = example.split_once(" → ").expect("signal → element");
            let element = model
                .elements
                .iter()
                .find(|element| element.name == element_name)
                .unwrap_or_else(|| {
                    panic!(
                        "{} names no element {element_name}; it claimed {example}",
                        option.name
                    )
                });
            let source = applied
                .comm
                .signal(element.source_signal.expect("a sourced element"))
                .expect("the source signal");
            assert_eq!(
                source.name, signal_name,
                "the example must pair that signal with that element"
            );
        }
    }

    /// A grouping the matrix cannot satisfy is a rule-choice problem, so the report
    /// states the cause once instead of leaving the operator to read thirty
    /// identical lines and infer it.
    #[test]
    fn a_grouping_the_matrix_cannot_satisfy_says_so_once() {
        let mut project = sample();
        project.comm.groups.clear();
        project.rules.grouping = Grouping::PerSignalGroup;
        let report = apply_generation(&mut project);
        let causes: Vec<&ReportLine> = report
            .lines
            .iter()
            .filter(|line| line.code == "RXA-2212")
            .collect();
        assert_eq!(causes.len(), 1, "the cause must stand once: {causes:?}");
        assert_eq!(
            causes[0].object, None,
            "it is about the rules, not an object"
        );
        assert!(
            causes[0].reason.contains("no signal groups"),
            "{}",
            causes[0].reason
        );
        assert!(
            causes[0]
                .action
                .as_deref()
                .unwrap_or_default()
                .contains("another grouping"),
            "{:?}",
            causes[0].action
        );
        assert!(
            report
                .lines
                .iter()
                .any(|line| line.code == "RXA-2204" && line.object.is_some()),
            "the per-signal lines must still account for every signal"
        );

        let mut declared = sample();
        declared.rules.grouping = Grouping::PerSignalGroup;
        assert!(
            apply_generation(&mut declared)
                .lines
                .iter()
                .all(|line| line.code != "RXA-2212"),
            "a matrix that does declare groups must not be told it declares none"
        );

        // The same cause has to reach the rules page, where the choice is made.
        let marked = rule_options(&project)
            .into_iter()
            .flat_map(|(_, options)| options)
            .find(|option| option.name.contains("signal group"))
            .expect("the signal-group option");
        assert!(
            marked.result.contains("cannot satisfy"),
            "the option row must say the matrix cannot supply it: {}",
            marked.result
        );
        let satisfied = rule_options(&declared)
            .into_iter()
            .flat_map(|(_, options)| options)
            .find(|option| option.name.contains("signal group"))
            .expect("the signal-group option");
        assert!(
            !satisfied.result.contains("cannot satisfy"),
            "a matrix with groups must not mark the option unusable: {}",
            satisfied.result
        );
    }

    /// Every signal in the matrix must end up either as a data element or as a
    /// report line saying why it did not. A signal that simply vanishes is the one
    /// thing the operator cannot be left with.
    #[test]
    fn every_signal_is_either_generated_or_explained() {
        let unexplained = |project: &Project, report: &GenerationReport| -> Vec<String> {
            project
                .comm
                .signals
                .iter()
                .filter(|signal| {
                    !project
                        .model
                        .elements
                        .iter()
                        .any(|element| element.source_signal == Some(signal.id))
                })
                .filter(|signal| {
                    !report.lines.iter().any(|line| {
                        line.subject.contains(&signal.name)
                            || line.reason.contains(&signal.name)
                            || line.object == Some(Key::new(Kind::Signal, signal.id))
                    })
                })
                .map(|signal| signal.name.clone())
                .collect()
        };

        let mut project = sample();
        let report = apply_generation(&mut project);
        assert!(
            unexplained(&project, &report).is_empty(),
            "signals with no data element and no report line: {:?}",
            unexplained(&project, &report)
        );

        // The check above is only worth having if it bites, so take a whole PDU out
        // of the generation: every signal it carried must now be explained instead
        // of quietly disappearing from the model.
        let (pdu_id, pdu_name, dropped) = {
            let pdu = project
                .comm
                .pdus
                .iter()
                .find(|pdu| !pdu.signals.is_empty())
                .expect("a PDU with signals");
            let dropped: Vec<String> = pdu
                .signals
                .iter()
                .filter_map(|id| project.comm.signal(*id))
                .map(|signal| signal.name.clone())
                .collect();
            (pdu.id, pdu.name.clone(), dropped)
        };
        let before = project.model.elements.len();
        project.rules.excluded_pdus = vec![pdu_id];
        let report = apply_generation(&mut project);
        assert!(
            dropped.len() > 1,
            "the scenario must actually drop several signals"
        );
        assert_eq!(
            before - project.model.elements.len(),
            dropped.len(),
            "excluding {pdu_name} must remove exactly its {} data elements",
            dropped.len()
        );
        let silent: Vec<String> = dropped
            .iter()
            .filter(|name| {
                !report
                    .lines
                    .iter()
                    .any(|line| line.code == "RXA-2201" && line.subject.contains(name.as_str()))
            })
            .cloned()
            .collect();
        assert!(
            silent.is_empty(),
            "excluding {pdu_name} left these signals with no skip line saying why: {silent:?}"
        );
    }

    /// The report tells the operator to reset a hand edit, so the command has to
    /// write back exactly what the rules would have produced.
    #[test]
    fn resetting_a_hand_edit_writes_back_what_the_rules_produce() {
        let mut project = sample();
        apply_generation(&mut project);
        let edited = project.model.elements[0].id;
        let rule_name = project.model.elements[0].name.clone();
        let rule_type = project.model.elements[0].data_type;
        let other = project
            .model
            .types
            .iter()
            .find(|data_type| Some(data_type.id) != rule_type)
            .expect("a type this element does not use yet")
            .id;
        let element = project.model.element_mut(edited).expect("element exists");
        element.name = "OperatorChosenName".into();
        element.data_type = Some(other);
        element.status = GenStatus::Modified;
        element.note = Some("Kept: hand edit, the rules would have written X.".into());

        assert_eq!(
            reset_to_rules(&mut project, edited).as_deref(),
            Some("name and data type"),
            "the reset must say what it moved back"
        );
        let element = project.model.element(edited).expect("element exists");
        assert_eq!(element.name, rule_name, "the rule's name must come back");
        assert_eq!(
            element.data_type, rule_type,
            "the rule's type must come back"
        );
        assert_eq!(element.status, GenStatus::Generated);
        assert_eq!(element.note, None, "the stale hand-edit note must go");

        let report = apply_generation(&mut project);
        assert!(
            !report.lines.iter().any(|line| line.code == "RXA-2205"
                && line.subject == format!("Data element {rule_name}")),
            "a reset element must not come back asking for the same decision"
        );
    }

    #[test]
    fn an_invalid_prefix_blocks_generation_and_says_why() {
        let mut project = sample();
        project.rules.interface_prefix = "2Bad".into();

        let report = apply_generation(&mut project);
        assert!(report.blocked());
        assert!(
            project.model.elements.is_empty(),
            "nothing may be written while the rules are invalid"
        );
        assert!(report.headline().contains("Generation stopped"));
        let diagnostic = project
            .diagnostics
            .iter()
            .find(|d| d.code == "RXA-2206")
            .expect("the rule error is a diagnostic too");
        assert_eq!(diagnostic.severity, Severity::Error);
        assert!(diagnostic.suggested_action.is_some());
    }

    #[test]
    fn a_preview_never_writes_the_model() {
        let mut project = sample();
        apply_generation(&mut project);
        let before = project.model.clone();
        let report = preview_generation(&project);
        assert!(!report.applied);
        assert_eq!(project.model.elements.len(), before.elements.len());
        assert!(
            !project
                .diagnostics
                .iter()
                .any(|d| { d.phase == Phase::Generation && d.message.contains("Preview") }),
            "a preview must not add problems"
        );
    }

    #[test]
    fn the_same_input_and_rules_produce_the_same_model() {
        let project = sample();
        let names = |model: &IfModel| {
            model
                .elements
                .iter()
                .map(|element| element.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&plan_generation(&project).0),
            names(&plan_generation(&project).0)
        );
    }

    #[test]
    fn every_reported_object_still_resolves() {
        let mut project = sample();
        apply_generation(&mut project);
        let report = project.generation.clone().expect("applied report");
        assert!(report.applied);
        for line in &report.lines {
            if let Some(key) = line.object {
                assert!(
                    project.describe(key).is_some(),
                    "{} points at a missing object",
                    line.subject
                );
            }
        }
        assert!(
            project
                .model
                .elements
                .iter()
                .all(|element| element.source_signal.is_some())
        );
    }

    #[test]
    fn the_inspector_can_explain_any_object_on_the_report() {
        let mut project = sample();
        apply_generation(&mut project);
        let conflict = project
            .model
            .elements
            .iter()
            .find(|element| element.status == GenStatus::Conflict)
            .expect("the sample produces a conflict");
        let notes = notes_for(&project, Key::new(Kind::DataElement, conflict.id));
        assert!(
            notes.iter().any(|d| d.code == "RXA-2202"),
            "the conflict reason must reach the object that owns it"
        );
        let groups = properties(&project, Key::new(Kind::DataElement, conflict.id));
        assert!(
            groups.iter().any(|g| g.title == "Why This Needs Attention"),
            "the inspector must show why"
        );
    }

    #[test]
    fn validation_does_not_repeat_what_the_report_already_explained() {
        let mut project = sample();
        apply_generation(&mut project);
        validate(&mut project);
        let twice: Vec<u32> = project
            .diagnostics
            .iter()
            .filter(|d| d.code == "RXA-2100")
            .filter_map(|d| d.object.filter(|key| key.kind == Kind::Signal))
            .map(|key| key.id)
            .filter(|id| {
                project.diagnostics.iter().any(|other| {
                    other.code == "RXA-2201" && other.object == Some(Key::new(Kind::Signal, *id))
                })
            })
            .collect();
        assert!(
            twice.is_empty(),
            "signal reported by both passes: {twice:?}"
        );
        assert!(
            preview_generation(&project).count(ReportKind::Skipped) > 0,
            "the sample still has a skipped signal to talk about"
        );
    }

    /// A type may only be shared by signals that agree on the scaling it has to
    /// carry, under either mapping rule: the exported application type is the one
    /// place a `numerictype` factor and offset can live, so a type holding two of
    /// them would have to drop one.
    #[test]
    fn no_type_is_shared_by_signals_that_disagree_on_scaling() {
        for rule in [TypeMapping::Conservative, TypeMapping::WithApplicationTypes] {
            let mut project = sample();
            project.rules.type_mapping = rule;
            let (model, report) = plan_generation(&project);
            for data_type in &model.types {
                let mut seen: Option<(f64, f64, Option<String>)> = None;
                for element in model
                    .elements
                    .iter()
                    .filter(|element| element.data_type == Some(data_type.id))
                {
                    let Some(signal) = element.source_signal.and_then(|id| project.comm.signal(id))
                    else {
                        continue;
                    };
                    let form = (signal.factor, signal.offset, signal.unit.clone());
                    if let Some(previous) = seen {
                        assert_eq!(
                            previous, form,
                            "{rule:?}: type {} carries two different scalings",
                            data_type.name
                        );
                    }
                    seen = Some(form);
                }
                if let Some((factor, offset, unit)) = seen {
                    assert_eq!(
                        data_type.unit, unit,
                        "{rule:?}: type {} lost or invented a unit",
                        data_type.name
                    );
                    assert_eq!(
                        data_type.factor.unwrap_or(1.0),
                        factor,
                        "{rule:?}: type {} does not carry its signals' factor",
                        data_type.name
                    );
                    assert_eq!(
                        data_type.offset.unwrap_or(0.0),
                        offset,
                        "{rule:?}: type {} does not carry its signals' offset",
                        data_type.name
                    );
                }
            }
            assert!(
                model.types.len() > 4,
                "{rule:?}: the sample's scalings should make more than the four base types, \
                 got {}",
                model.types.len()
            );
            assert!(
                report.lines.iter().any(|line| line.code == "RXA-2213"),
                "{rule:?}: splitting a base type has to be reported"
            );
        }
    }

    #[test]
    fn confirming_a_data_type_clears_its_flag_and_says_so_next_time() {
        let mut project = sample();
        apply_generation(&mut project);
        let flagged = reviewable_types(&project);
        assert!(
            !flagged.is_empty(),
            "the sample has bit-length guesses the operator can confirm"
        );
        let ids: Vec<u32> = flagged.iter().map(|(id, _, _)| *id).collect();
        assert!(
            project
                .generation
                .as_ref()
                .is_some_and(|report| report.lines.iter().any(|line| line.code == "RXA-2211")),
            "the first report must ask about them"
        );
        // The width facts are not questions, so confirming types may not silence them.
        let rows = |report: &GenerationReport, code: &str| {
            report.lines.iter().filter(|line| line.code == code).count()
        };
        let infos = rows(project.generation.as_ref().expect("a report"), "RXA-2203");

        let names = confirm_data_types(&mut project, &ids);
        assert_eq!(names.len(), ids.len(), "every flagged type is confirmed");
        let report = apply_generation(&mut project);
        assert!(
            report.lines.iter().all(|line| line.code != "RXA-2211"),
            "a confirmed type must not be flagged again"
        );
        assert_eq!(
            rows(&report, "RXA-2203"),
            infos,
            "the info rows are facts, so they stay whether or not a type was confirmed"
        );
        assert!(
            report
                .lines
                .iter()
                .any(|line| line.code == "RXA-2209" && line.reason.contains("You confirmed")),
            "the report says why the flag is gone instead of going quiet"
        );
        assert!(
            project
                .model
                .types
                .iter()
                .all(|data_type| !data_type.needs_review),
            "the model on screen matches the report"
        );

        let first = project.confirmed_types[0].clone();
        assert!(clear_type_confirmation(&mut project, &first));
        let report = apply_generation(&mut project);
        assert!(
            report.lines.iter().any(|line| line.code == "RXA-2211"),
            "dropping the confirmation hands the decision back to the rules"
        );
    }

    /// Answering a warning has to take the warning away. A row that stays a
    /// warning after the operator decided trains them to ignore the count.
    #[test]
    fn answering_a_warning_leaves_no_warning() {
        let mut project = sample();
        apply_generation(&mut project);
        let asked = project
            .generation
            .as_ref()
            .expect("a report")
            .lines
            .iter()
            .filter(|line| line.code == "RXA-2211")
            .count();
        assert!(
            asked > 1,
            "the sample must offer more than one type to confirm, got {asked}"
        );

        let ids: Vec<u32> = reviewable_types(&project)
            .iter()
            .map(|(id, _, _)| *id)
            .collect();
        confirm_data_types(&mut project, &ids);
        apply_generation(&mut project);
        let report = project.generation.as_ref().expect("a fresh report");
        let settled: Vec<&ReportLine> = report
            .lines
            .iter()
            .filter(|line| line.code == "RXA-2209")
            .collect();
        assert_eq!(
            report
                .lines
                .iter()
                .filter(|line| line.code == "RXA-2211")
                .count(),
            0,
            "every type the operator answered still asks"
        );
        assert_eq!(
            settled.len(),
            asked,
            "each answered row must stay readable as a record"
        );
        assert!(
            settled.iter().all(|line| line.severity() == Severity::Info),
            "an answered question may not still count as a warning"
        );
        assert!(
            project
                .diagnostics
                .iter()
                .all(|entry| entry.code != "RXA-2209" && entry.code != "RXA-2211"),
            "the answered types must leave Problems, not only the report"
        );
        assert!(
            review_queue(&project)
                .iter()
                .all(|(key, _)| key.kind != Kind::DataType),
            "the review walk may not stop at a type that was already confirmed"
        );
    }

    /// A frame is what actually carries the signals, so one interface per frame is
    /// the choice a new project starts on: the same signal name in two frames of one
    /// ECU is two data elements, not a collision.
    #[test]
    fn the_default_groups_one_interface_per_frame() {
        assert_eq!(
            Rules::default().grouping,
            Grouping::PerFrame,
            "a new project must start on the frame grouping"
        );
        let mut project = mock::sample(None);
        project.rules.grouping = Grouping::PerFrame;
        let (model, report) = plan_generation(&project);
        assert!(
            !report.lines.iter().any(|line| line.code == "RXA-2202"),
            "two door signals in two frames must not be called a collision: {:?}",
            codes(&report)
        );
        let mut from_frames: Vec<&str> = model
            .elements
            .iter()
            .filter_map(|element| element.source_signal)
            .filter_map(|id| project.comm.signal(id))
            .filter_map(|signal| project.comm.pdu(signal.pdu))
            .filter_map(|pdu| pdu.frame)
            .filter_map(|id| project.comm.frame(id))
            .map(|frame| frame.name.as_str())
            .collect();
        from_frames.sort();
        from_frames.dedup();
        assert_eq!(
            model.interfaces.len(),
            from_frames.len(),
            "one interface per frame that contributed a signal"
        );
        for interface in &model.interfaces {
            let signals: Vec<u32> = model
                .elements
                .iter()
                .filter(|element| element.interface_id == interface.id)
                .filter_map(|element| element.source_signal)
                .collect();
            let frame_of = |id: u32| {
                project
                    .comm
                    .signal(id)
                    .and_then(|signal| project.comm.pdu(signal.pdu))
                    .and_then(|pdu| pdu.frame)
            };
            assert!(
                signals.len() < 2
                    || signals
                        .iter()
                        .all(|second| frame_of(*second) == frame_of(signals[0])),
                "{} mixes signals from more than one frame",
                interface.name
            );
            assert_eq!(
                interface.name,
                format!(
                    "If_{}",
                    project
                        .comm
                        .frame(
                            frame_of(*signals.first().expect("an interface with a signal"))
                                .expect("a signal whose PDU is mapped")
                        )
                        .expect("the frame")
                        .name
                ),
                "the interface must be named after the frame it carries"
            );
        }
        // And the door name still has to be reachable: it exists twice, once per frame.
        project.rules.naming = Naming::KeepSignalName;
        let (model, _) = plan_generation(&project);
        assert_eq!(
            model
                .elements
                .iter()
                .filter(|element| element.name == "DoorLockStatus")
                .count(),
            2,
            "each frame's interface carries its own DoorLockStatus"
        );
    }

    /// The rules page example is the one place a rule choice is shown as a name, so
    /// it has to be the name the generator writes - for every grouping and naming.
    #[test]
    fn the_rules_page_example_names_what_generation_actually_writes() {
        let mut project = mock::sample(None);
        for grouping in Grouping::all() {
            for naming in Naming::all() {
                project.rules.grouping = grouping;
                project.rules.naming = naming;
                let (model, _) = plan_generation(&project);
                let signal = project
                    .comm
                    .signals
                    .first()
                    .expect("the sample has signals");
                let element = model
                    .elements
                    .iter()
                    .find(|element| element.source_signal == Some(signal.id))
                    .unwrap_or_else(|| {
                        panic!("{grouping:?} {naming:?}: no element for the example signal")
                    });
                let interface = model
                    .interface(element.interface_id)
                    .expect("its interface");
                let example = rule_preview_example(&project);
                assert!(
                    example.contains(&format!(
                        "Data Element: {}  →  Interface: {}",
                        element.name, interface.name
                    )),
                    "{grouping:?} {naming:?}: the example says {example}, generation wrote \
                     {} in {}",
                    element.name,
                    interface.name
                );
            }
        }
    }

    /// The guard behind the buttons: a row from an older report may not run the
    /// opposite of its label, so a fix only applies while its object waits for it.
    #[test]
    fn a_fix_only_applies_while_its_object_waits_for_it() {
        let mut project = sample();
        apply_generation(&mut project);
        let flagged = project
            .model
            .types
            .iter()
            .find(|data_type| data_type.needs_review)
            .expect("the sample guesses a type")
            .id;
        assert!(project.fix_applies(Fix::ConfirmType(flagged)));
        assert!(
            !project.fix_applies(Fix::ConfirmType(9_999)),
            "a row from a model that no longer exists has nothing to confirm"
        );
        assert!(
            !project.fix_applies(Fix::ResetElement(9_999)),
            "a row from a model that no longer exists has nothing to reset"
        );

        confirm_data_types(&mut project, &[flagged]);
        apply_generation(&mut project);
        assert!(
            !project.fix_applies(Fix::ConfirmType(flagged)),
            "pressing Confirm twice must not undo the confirmation"
        );
    }

    /// A preview writes nothing, so none of its rows may offer to change
    /// something: the operator would be accepting a model that does not exist.
    #[test]
    fn a_preview_report_offers_no_buttons() {
        let preview = preview_generation(&sample());
        assert!(!preview.applied, "a preview writes nothing");
        assert!(
            preview.lines.iter().any(|line| line.code == "RXA-2211"),
            "the sample must have rows that a real generation would offer a button for"
        );
        let offered: Vec<&str> = preview
            .lines
            .iter()
            .filter_map(|line| line.fix.map(|fix| fix.label()))
            .collect();
        assert!(offered.is_empty(), "the preview offers {offered:?} buttons");
    }

    /// The button on a report row is only worth pressing while its object still
    /// waits for that fix. A row may state a fact and still offer one (a kept hand
    /// edit can be written back), but then the button and the sentence beside it
    /// have to name the same command.
    #[test]
    fn a_report_row_offers_only_a_fix_that_still_applies() {
        let mut project = sample();
        apply_generation(&mut project);
        let edited = project
            .model
            .elements
            .iter()
            .position(|element| element.source_signal.is_some())
            .expect("the sample generates elements");
        project.model.elements[edited].name = "HandChosen".into();
        project.model.elements[edited].status = GenStatus::Modified;
        apply_generation(&mut project);

        let mut offered_words: Vec<&str> = vec![];
        for round in 0..6 {
            let report = project.generation.clone().expect("a report");
            let fixes: Vec<Fix> = report.lines.iter().filter_map(|line| line.fix).collect();
            for fix in &fixes {
                assert!(
                    project.fix_applies(*fix),
                    "round {round}: a row offers {} for an object that does not wait for it",
                    fix.label()
                );
            }
            for line in report.lines.iter().filter(|line| line.fix.is_some()) {
                let action = line.action.clone().unwrap_or_default();
                assert!(
                    action.contains(line.fix.expect("checked").label()),
                    "round {round}: {} offers a {} button its action does not name: {action}",
                    line.code,
                    line.fix.expect("checked").label()
                );
            }
            let Some(fix) = fixes
                .into_iter()
                .find(|fix| !offered_words.contains(&fix.label()))
            else {
                break;
            };
            offered_words.push(fix.label());
            press_fix(&mut project, fix);
        }
        for word in ["Confirm", "Reset"] {
            assert!(
                offered_words.contains(&word),
                "the sample never offered a {word} button, so the other one proves nothing"
            );
        }
    }

    /// The same thing the button in the report row does.
    fn press_fix(project: &mut Project, fix: Fix) {
        match fix {
            Fix::ConfirmType(id) => {
                confirm_data_types(project, &[id]);
            }
            Fix::ResetElement(id) => {
                reset_to_rules(project, id);
            }
        }
        apply_generation(project);
    }

    #[test]
    fn the_rule_choices_are_priced_with_the_real_numbers() {
        let project = sample();
        let options = rule_options(&project);
        assert_eq!(
            options.len(),
            3,
            "grouping, naming and type mapping are the choice rules"
        );
        assert_eq!(options[0].1.len(), Grouping::all().len());
        assert_eq!(options[1].1.len(), Naming::all().len());
        assert_eq!(options[2].1.len(), TypeMapping::all().len());

        fn current(rows: &[RuleOption]) -> &RuleOption {
            rows.iter().find(|row| row.current).expect("one current")
        }
        let real = build_generation(&project).0.expect("the sample generates");
        assert_eq!(
            current(&options[0].1).result,
            format!(
                "{} interfaces · {} data elements",
                real.interfaces.len(),
                real.elements.len()
            ),
            "the current grouping choice must state exactly what generation gives"
        );
        assert!(
            options
                .iter()
                .all(|(_, rows)| rows.iter().all(|row| !row.result.is_empty())),
            "every choice must say something"
        );
        let single = options[0]
            .1
            .iter()
            .find(|row| row.name == describe_grouping(Grouping::SingleInterface))
            .expect("single interface is offered");
        assert_eq!(
            single.result,
            format!("1 interfaces · {} data elements", real.elements.len()),
            "one common interface must collect every element"
        );
        assert_ne!(
            single.result,
            current(&options[0].1).result,
            "the choices must actually differ on this matrix"
        );
    }

    #[test]
    fn an_invalid_rule_prices_every_choice_as_blocked() {
        let mut broken = sample();
        broken.rules.interface_prefix = "9not-an-identifier".into();
        for (_, rows) in rule_options(&broken) {
            assert!(
                rows.iter()
                    .all(|row| row.result.contains("invalid rule input")),
                "a blocked rule set must not show counts it cannot produce: {:?}",
                rows.iter()
                    .map(|row| row.result.clone())
                    .collect::<Vec<_>>()
            );
        }
    }

    /// A flagged data type is one problem, not one from the report and one from
    /// validation.
    #[test]
    fn a_flagged_type_appears_in_the_problems_once() {
        let mut project = sample();
        apply_generation(&mut project);
        validate(&mut project);
        let mut counts: HashMap<u32, usize> = HashMap::new();
        for diagnostic in project
            .diagnostics
            .iter()
            .filter(|d| matches!(d.code.as_str(), "RXA-2104" | "RXA-2211"))
        {
            if let Some(key) = diagnostic.object.filter(|key| key.kind == Kind::DataType) {
                *counts.entry(key.id).or_default() += 1;
            }
        }
        assert!(
            !counts.is_empty(),
            "the sample leaves data types unconfirmed"
        );
        assert!(
            counts.values().all(|n| *n == 1),
            "each flagged type must be named once, got {:?}",
            counts
        );
    }

    /// The decision walk has to lead with what is actually broken, visit each
    /// object once, and be empty before anything was generated.
    #[test]
    fn the_review_queue_leads_with_the_serious_stops() {
        let fresh = sample();
        assert!(
            review_queue(&fresh).is_empty(),
            "nothing has been generated, so nothing waits"
        );

        let mut project = sample();
        apply_generation(&mut project);
        let queue = review_queue(&project);
        assert!(!queue.is_empty(), "the sample leaves decisions open");

        let keys: std::collections::HashSet<Key> = queue.iter().map(|(key, _)| *key).collect();
        assert_eq!(
            keys.len(),
            queue.len(),
            "an object is one stop, not several"
        );

        let conflict = project
            .generation
            .as_ref()
            .expect("a report")
            .lines
            .iter()
            .find(|line| line.code == "RXA-2202" && line.object.is_some())
            .and_then(|line| line.object)
            .expect("the sample produces a name conflict");
        assert_eq!(
            queue.first().map(|(key, _)| *key),
            Some(conflict),
            "the error must be the first stop of the walk"
        );
        assert!(
            queue.iter().all(|(_, action)| !action.is_empty()),
            "every stop has to say what to do there"
        );
    }

    #[test]
    fn a_rule_change_reports_every_field_it_rewrote() {
        let mut project = sample();
        apply_generation(&mut project);
        let before = project
            .model
            .elements
            .iter()
            .map(|element| element.name.clone())
            .collect::<Vec<_>>();

        project.rules.grouping = Grouping::SingleInterface;
        project.rules.naming = Naming::PrefixEcu;
        let report = apply_generation(&mut project);
        let changed: Vec<&ReportLine> = report
            .lines
            .iter()
            .filter(|line| line.kind == ReportKind::Changed)
            .collect();
        assert!(
            !changed.is_empty(),
            "regrouping and renaming the whole model must be reported, not just applied"
        );
        assert!(
            changed.len() == project.model.elements.len(),
            "every element the rules rewrote gets a line: {} of {}",
            changed.len(),
            project.model.elements.len()
        );
        let line = changed
            .iter()
            .find(|line| line.reason.contains("interface ") && line.reason.contains("name "))
            .expect("one line must carry both the rename and the move");
        assert_eq!(line.code, "RXA-2210");
        assert_eq!(line.object.map(|key| key.kind), Some(Kind::DataElement));
        assert!(
            line.reason.contains(" → "),
            "the reason must show the old and the new value: {}",
            line.reason
        );
        assert!(
            line.action.is_some(),
            "a change must say what to do about it"
        );
        assert!(
            !before.contains(&line.subject.replace("Data element ", "")),
            "the new name must really differ from the one reported before"
        );
    }

    #[test]
    fn the_same_rules_again_report_no_changes() {
        let mut project = sample();
        apply_generation(&mut project);
        let again = apply_generation(&mut project);
        assert_eq!(
            again.count(ReportKind::Changed),
            0,
            "a regenerate with unchanged rules must not claim it rewrote anything: {:?}",
            again
                .lines
                .iter()
                .filter(|line| line.kind == ReportKind::Changed)
                .map(|line| line.reason.clone())
                .collect::<Vec<_>>()
        );
    }
}
