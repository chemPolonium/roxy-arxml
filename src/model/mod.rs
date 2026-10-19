//! Domain model. The UI reads this and never touches XML.
//!
//! The communication side (`Project::comm`) is what an ARXML import would fill in
//! Phase 1; the interface side (`Project::model`) is generated from it by rules.
//! `Project::mock` records that the communication data was hand-made rather than
//! parsed, and every screen that shows it says so.
//!
//! The model is split by responsibility:
//! - `Comm`, `IfModel` and `Project` (this file) hold the data.
//! - `rules` turns the mapping choices into the model's names and types.
//! - `generation` plans and applies a regeneration.
//! - `build` rebuilds the interface model while preserving hand edits.
//! - `report` is the vocabulary a generation reports its decisions in.
//! - `validate` checks the generated model against the matrix.
//! - `export` plans which objects an ARXML export writes.
//! - `properties` builds the inspector's rows.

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
    Unit,
    CompuMethod,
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
    /// Human-readable cluster text. For CAN it carries the nominal bit rate;
    /// `can_fd` and `data_rate` carry the optional data phase separately.
    pub cluster: String,
    pub medium: String,
    /// True when this CAN network also supports a CAN FD data phase.
    #[serde(default)]
    pub can_fd: bool,
    /// CAN FD data-phase bit rate in bit/s. `None` for classic CAN/Ethernet.
    #[serde(default)]
    pub data_rate: Option<u64>,
    pub ecus: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EthernetFrame {
    /// AUTOSAR frame type; the default is `IEEE802.3`.
    pub frame_type: String,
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
    /// True for a 29-bit extended CAN identifier.
    #[serde(default)]
    pub extended: bool,
    /// Present when the frame belongs to an Ethernet network. CAN frames keep
    /// `None`; `can_id` is ignored for Ethernet frames.
    #[serde(default)]
    pub ethernet: Option<EthernetFrame>,
    /// ECUs that transmit this frame. A PDU's senders are a subset of these.
    #[serde(default)]
    pub senders: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pdu {
    pub id: u32,
    pub name: String,
    pub length: u32,
    pub frame: Option<u32>,
    pub sender: u32,
    /// Multiple senders, in UI order. `sender` stays the primary/first for
    /// compatibility with callers that still need one ECU.
    #[serde(default)]
    pub senders: Vec<u32>,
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
    /// The encoding catalog entry this signal uses.
    #[serde(default)]
    pub compu_method: Option<u32>,
    /// The text table the matrix stated for this signal (`0 = Off`, `1 = On`), when
    /// its compu method is a TEXTTABLE. Generation still uses the raw integer; the
    /// table is carried so the meaning is not lost on the way to the interface.
    #[serde(default)]
    pub values: Vec<(i64, String)>,
    /// The `SW-BASE-TYPE` the matrix named for this signal, when it named one.
    /// A type taken from here is not a guess, so nothing has to be confirmed.
    #[serde(default)]
    pub base_type: Option<String>,
    pub comment: Option<String>,
    /// Set when the matrix names the same signal twice with different encoding.
    pub duplicate_of: Option<u32>,
    /// Sender ECUs for a signal that is not part of a signal group. A grouped
    /// signal inherits its group's senders instead.
    #[serde(default)]
    pub senders: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalGroup {
    pub id: u32,
    pub name: String,
    pub signals: Vec<u32>,
    /// Sender ECUs shared by every member that does not override them.
    #[serde(default)]
    pub senders: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Comm {
    pub ecus: Vec<Ecu>,
    pub networks: Vec<Network>,
    pub frames: Vec<Frame>,
    pub pdus: Vec<Pdu>,
    pub signals: Vec<Signal>,
    pub groups: Vec<SignalGroup>,
    #[serde(default)]
    pub units: Vec<Unit>,
    #[serde(default)]
    pub compu_methods: Vec<CompuMethod>,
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
        let signal = self.signal(signal_id);
        let group = self
            .groups
            .iter()
            .find(|group| group.signals.contains(&signal_id));
        let senders: Vec<u32> = if let Some(group) = group {
            group.senders.clone()
        } else if signal.is_some_and(|signal| !signal.senders.is_empty()) {
            signal.map(|signal| signal.senders.clone()).unwrap_or_default()
        } else if !pdu.senders.is_empty() {
            pdu.senders.clone()
        } else if pdu.sender != u32::MAX {
            vec![pdu.sender]
        } else {
            vec![]
        };
        (
            senders.into_iter().map(name).collect(),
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub short_name: String,
    pub long_name: String,
    pub display_name: String,
    pub factor_si_to_unit: f64,
    pub offset_si_to_unit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompuMethodCategory {
    Linear,
    TextTable,
}

impl CompuMethodCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::TextTable => "Text Table",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompuMethod {
    pub id: u32,
    pub name: String,
    pub category: CompuMethodCategory,
    pub unit: Option<u32>,
    pub factor: f64,
    pub offset: f64,
    pub values: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataType {
    pub id: u32,
    pub name: String,
    pub category: TypeCategory,
    pub impl_type: String,
    pub size_bits: u32,
    pub unit: Option<String>,
    #[serde(default)]
    pub compu_method: Option<u32>,
    /// The text table the type's signals carry (`0 = Off`), when enumerated.
    /// An enumerated type is written with a `TEXTTABLE` compu method, so the
    /// table is part of what makes the type what it is.
    #[serde(default)]
    pub values: Vec<(i64, String)>,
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

#[derive(Clone, Debug, Serialize)]
pub struct LogLine {
    pub text: String,
    pub phase: Phase,
}

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize)]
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
    /// What the last `Save Matrix` wrote, and what it could not carry over.
    pub matrix_report: Option<crate::matrix_write::MatrixReport>,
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
            Kind::Unit => self
                .comm
                .units
                .iter()
                .find(|unit| unit.id == key.id)?
                .display_name
                .clone(),
            Kind::CompuMethod => self
                .comm
                .compu_methods
                .iter()
                .find(|method| method.id == key.id)?
                .name
                .clone(),
            Kind::Rule => "Mapping Rules".into(),
        })
    }
}
// ---------------------------------------------------------------------------
// Shared formatting helpers
// ---------------------------------------------------------------------------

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

/// What a type carries physically: the factor, offset and unit the exported
/// application type turns into a `numerictype` on the MATLAB side, or the text
/// table it turns into an enumeration.
pub(crate) fn scaling_of(data_type: &DataType) -> String {
    let mut parts: Vec<String> = vec![];
    if !data_type.values.is_empty() {
        parts.push(format!("text table, {} values", data_type.values.len()));
    }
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
// Submodules
// ---------------------------------------------------------------------------

mod apply;
mod build;
mod catalog;
mod export;
mod generation;
mod properties;
mod report;
mod rules;
#[cfg(test)]
mod tests;
mod validate;

pub use build::build_generation;
pub use catalog::sync as sync_encoding_catalog;
pub use export::{ExportPlan, plan_export};
pub use properties::{Group, properties};
#[cfg(test)]
pub use properties::Value;
pub(crate) use build::known_base;
pub use apply::{
    apply_generation, clear_type_confirmation, confirm_data_types, reviewable_types,
};
#[cfg(test)]
pub use apply::{preview_generation, reset_to_rules, review_queue};
pub use generation::plan_generation;
pub use report::{Fix, GenerationReport, ReportKind, ReportLine};
pub use rules::RuleOption;
pub use rules::{
    Grouping, Naming, Rules, TypeMapping, describe_grouping, describe_naming,
    describe_type_mapping, rule_errors, rule_options, rule_preview_example,
};
pub use validate::{element_status, interface_status, signal_map_status, validate};

pub(crate) use generation::{element_name, group_key};
