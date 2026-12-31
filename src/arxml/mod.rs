//! Reading a communication matrix ARXML into the domain model.
//!
//! The input is an AUTOSAR Classic system description (FIBEX): clusters, CAN
//! frames, PDUs, signals and the ECU instances that send and receive them. Only
//! what the file actually states is taken; anything a signal needs but the file
//! does not carry is reported as a diagnostic instead of being guessed.
//!
//! Ids follow the ARXML package path sorted alphabetically, so the same file
//! always produces the same model.
//!
//! The parser is split by the data it reads:
//! - `xml` holds the path index and the small XML readers.
//! - `reader` builds the communication skeleton: ECUs, networks, frames, PDUs,
//!   directions and triggerings.
//! - `signals` reads signals, their encodings, ports and groups.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};

use crate::model::{
    BaseTypeId, ByteOrder, Comm, ContainedPduMapping, ContainedPduMappingId, ContainerHeaderType,
    Diagnostic, Ecu, EcuId, EthernetFrame, FlexRayChannels, FlexRayCluster, FlexRayFrame, Frame,
    FrameEcuRelation, FrameEcuRelationId, FrameId, FramePduMapping, FramePduMappingId, IsignalId,
    IsignalPduMapping, IsignalPduMappingId, Key, Kind, Network, NetworkId, Pdu, PduId, PduKind,
    Phase, RelationRole, SecureAuthenticationProps, SecureAuthenticationPropsId,
    SecureFreshnessProps, SecureFreshnessPropsId, SecuredPdu, SecuredPduHeader, SelectorField,
    Severity, Signal, SignalGroup, SignalGroupId, SoAdBundle, SoAdBundleId, SoAdPduRoute,
    SocketAddress, SocketAddressId, SomeIpArgument, SomeIpArgumentDirection, SomeIpConsumer,
    SomeIpEvent, SomeIpEventGroup, SomeIpField, SomeIpMethod, SomeIpSdConfig, SomeIpService,
    SomeIpServiceId, SystemSignal, SystemSignalId,
};

pub mod domains;
pub mod interface_diff;
pub(crate) mod package_tree;
mod reader;
mod signals;
pub mod swc_diff;
mod xml;

pub(crate) use xml::declared_base;
pub(super) use xml::{
    ancestor_cluster, ancestor_ecu, below, character_array, child_text, comment, desc, index,
    number, reference, references, short_name, unsupported_base_reason,
};

/// Which file format a read pass came from. The model is the same; only the
/// wording of the summary and the things that cannot be carried differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceFormat {
    Arxml,
    Dbc,
    Fibex,
}

/// What one read pass produced.
pub struct Import {
    pub format: SourceFormat,
    pub comm: Comm,
    pub diagnostics: Vec<Diagnostic>,
    /// The `xsi:schemaLocation` of the root element, as written by the tool.
    pub schema: String,
    /// Package-level ARXML objects found.
    pub objects: usize,
    /// AR-PACKAGE elements found.
    pub packages: usize,
    /// The files that were read, in the order given.
    pub files: Vec<String>,
    /// Where each imported object came from: file name and ARXML path.
    pub provenance: BTreeMap<Key, (String, String)>,
    /// `(path, content fingerprint)` for each file, filled in only when real
    /// files were read. A project keeps these so a reopen can notice that the
    /// file on disk is no longer the copy the model came from.
    pub stamps: Vec<(String, String)>,
    /// Independent data dictionary and basic SWC objects found in the files.
    pub domains: crate::model::ProjectDomains,
}

const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// The schema versions this reader has actually been run against.
const TESTED_SCHEMAS: [&str; 4] = [
    "AUTOSAR_00044.xsd",
    "AUTOSAR_4-2-1.xsd",
    "AUTOSAR_00050.xsd",
    "AUTOSAR_00052.xsd",
];

/// Say which schema the file claims and whether this build was tested against it.
fn version_note(schema: &str, file: &Option<String>) -> Diagnostic {
    let name = schema.split_whitespace().last().unwrap_or(schema);
    let tested = TESTED_SCHEMAS.contains(&name);
    Diagnostic {
        severity: if tested {
            Severity::Info
        } else {
            Severity::Warning
        },
        code: "RXA-1113".into(),
        message: format!(
            "The file declares schema {name}, {}.",
            if tested {
                "which this reader was tested against"
            } else {
                "which this build has not been tested against"
            }
        ),
        object: None,
        arxml_path: None,
        source_file: file.clone(),
        suggested_action: if tested {
            None
        } else {
            Some(
                "If objects are missing, re-export the matrix with a tested AUTOSAR release."
                    .into(),
            )
        },
        phase: Phase::Import,
        fix: None,
    }
}

/// Parse already loaded ARXML text, one entry per file. The entries are read
/// in the order given, so a path defined twice keeps the first copy.
/// Read several matrix files as one communication model. References resolve
/// across the whole set, which is what a split export needs.
pub fn parse_files(paths: &[PathBuf]) -> Result<Import, String> {
    let mut entries = Vec::with_capacity(paths.len());
    for path in paths {
        let file = name_of(path);
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("Could not read {file}: {error}"))?;
        entries.push((file, text));
    }
    let mut import = parse_all(&entries)?;
    import.stamps = paths
        .iter()
        .zip(entries.iter())
        .map(|(path, (_, text))| (path.display().to_string(), fingerprint(text)))
        .collect();
    Ok(import)
}

/// FNV-1a over the file text. This is a change detector for the matrix on disk,
/// not a security checksum, so it needs no hashing dependency.
pub(crate) fn fingerprint(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn parse_all(entries: &[(String, String)]) -> Result<Import, String> {
    let mut documents = Vec::with_capacity(entries.len());
    let mut schema = String::from("no schemaLocation attribute");
    for (file, text) in entries {
        let doc = Document::parse(text).map_err(|error| format!("{file}: {error}"))?;
        let root = doc.root_element();
        if !root.has_tag_name("AUTOSAR") {
            return Err(format!(
                "{file}: the document element is <{}>, not <AUTOSAR>, so this is not an AUTOSAR file.",
                root.tag_name().name()
            ));
        }
        if documents.is_empty() {
            schema = root
                .attribute((XSI, "schemaLocation"))
                .unwrap_or("no schemaLocation attribute")
                .to_string();
        }
        documents.push(doc);
    }

    let mut objects: BTreeMap<String, Node> = BTreeMap::new();
    let mut file_of: BTreeMap<String, String> = BTreeMap::new();
    // Short-named objects nested inside another object are not addressable by path,
    // but a matrix keeps its ports and signal triggerings there.
    let mut nested: Vec<Node> = Vec::new();
    let mut packages = 0usize;
    let mut clashes: Vec<(String, String)> = vec![];
    for (file_index, doc) in documents.iter().enumerate() {
        index(
            doc.root_element(),
            "",
            false,
            &entries[file_index].0,
            &mut objects,
            &mut file_of,
            &mut nested,
            &mut packages,
            &mut clashes,
        );
    }
    let count = objects.len();
    let files: Vec<String> = entries.iter().map(|(file, _)| file.clone()).collect();

    let mut reader = Reader {
        file: files.first().cloned(),
        file_of,
        objects,
        nested,
        diagnostics: vec![],
        mappings: HashMap::new(),
        ecu_networks: HashMap::new(),
        ecu_physical_layers: HashMap::new(),
        signal_ids: HashMap::new(),
        base_type_ids: HashMap::new(),
        secure_authentication_ids: HashMap::new(),
        secure_freshness_ids: HashMap::new(),
        system_signal_ids: HashMap::new(),
        synthetic_systems: HashSet::new(),
        provenance: BTreeMap::new(),
    };
    if !clashes.is_empty() {
        let shown: Vec<&str> = clashes
            .iter()
            .take(3)
            .map(|(path, _)| path.as_str())
            .collect();
        reader.diagnostics.push(Diagnostic {
            severity: Severity::Info,
            code: "RXA-1114".into(),
            message: format!(
                "{} path(s) are defined in more than one of the read files; the copy from the first file is kept ({}{}).",
                clashes.len(),
                shown.join(", "),
                if clashes.len() > shown.len() {
                    ", …"
                } else {
                    ""
                }
            ),
            object: None,
            arxml_path: None,
            source_file: reader.file.clone(),
            suggested_action: Some(
                "Read one matrix per project, or drop the duplicated files.".into(),
            ),
            fix: None,
            phase: Phase::Import,
        });
    }
    let comm = reader.build();
    reader.note_duplicates(&comm);
    reader
        .diagnostics
        .push(version_note(&schema, &reader.file.clone()));
    if files.len() > 1 {
        let list = files.join(", ");
        reader.diagnostics.push(Diagnostic {
            severity: Severity::Info,
            code: "RXA-1115".into(),
            message: format!(
                "{list} were read as one matrix; objects are matched by their ARXML path."
            ),
            object: None,
            arxml_path: None,
            source_file: reader.file.clone(),
            suggested_action: None,
            fix: None,
            phase: Phase::Import,
        });
    }
    let provenance = std::mem::take(&mut reader.provenance);
    let domains = domains::parse_entries_with_comm(entries, &comm);
    Ok(Import {
        format: SourceFormat::Arxml,
        comm,
        diagnostics: reader.diagnostics,
        schema,
        objects: count,
        packages,
        files,
        provenance,
        stamps: vec![],
        domains,
    })
}

/// Where a signal sits inside its PDU, as stated by the PDU's mapping.
#[derive(Clone, Copy)]
struct Mapping {
    pdu: PduId,
    start_bit: u32,
    big_endian: bool,
    update_bit: Option<u32>,
}

struct Reader<'a> {
    file: Option<String>,
    file_of: BTreeMap<String, String>,
    objects: BTreeMap<String, Node<'a, 'a>>,
    /// Short-named objects nested inside another object (ports, signal triggerings).
    nested: Vec<Node<'a, 'a>>,
    diagnostics: Vec<Diagnostic>,
    mappings: HashMap<String, Mapping>,
    ecu_networks: HashMap<EcuId, HashSet<NetworkId>>,
    /// PHY read from each ECU's Ethernet controller; used when the cluster
    /// itself does not state a link speed.
    ecu_physical_layers: HashMap<EcuId, crate::model::EthernetPhysicalLayer>,
    /// The id each I-SIGNAL path got, so I-SIGNAL-GROUP members can be resolved.
    signal_ids: HashMap<String, IsignalId>,
    /// The catalog entry each SW-BASE-TYPE path got.
    base_type_ids: HashMap<String, BaseTypeId>,
    /// The reusable secure communication property each ARXML path got.
    secure_authentication_ids: HashMap<String, crate::model::SecureAuthenticationPropsId>,
    secure_freshness_ids: HashMap<String, crate::model::SecureFreshnessPropsId>,
    /// The id each SYSTEM-SIGNAL path got, so I-SIGNAL instances can share one
    /// logical signal (fan-out).
    system_signal_ids: HashMap<String, SystemSignalId>,
    /// SYSTEM-SIGNALs the writer added only to carry physical properties; a
    /// reference to one does not make the I-SIGNAL a fan-out instance.
    synthetic_systems: HashSet<String>,
    provenance: BTreeMap<Key, (String, String)>,
}

impl<'a> Reader<'a> {
    fn nodes(&self, tag: &str) -> Vec<(String, Node<'a, 'a>)> {
        self.objects
            .iter()
            .filter(|(_, node)| node.has_tag_name(tag))
            .map(|(path, node)| (path.clone(), *node))
            .collect()
    }

    /// The short-named objects nested inside another object, which have no path.
    fn nested_nodes(&self, tag: &str) -> Vec<Node<'a, 'a>> {
        self.nested
            .iter()
            .copied()
            .filter(|node| node.has_tag_name(tag))
            .collect()
    }

    fn report(&mut self, severity: Severity, code: &str, message: String, path: &str) {
        let source = self
            .file_of
            .get(path)
            .cloned()
            .or_else(|| self.file.clone());
        self.diagnostics.push(Diagnostic {
            severity,
            code: code.into(),
            message,
            object: None,
            arxml_path: Some(path.into()),
            source_file: source,
            suggested_action: None,
            fix: None,
            phase: Phase::Import,
        });
    }

    /// `report` plus the step the operator can take. The Problems list shows that
    /// step in its Suggested action column, so a finding never ends as a dead end.
    fn report_action(
        &mut self,
        severity: Severity,
        code: &str,
        message: String,
        path: &str,
        action: &str,
    ) {
        self.report(severity, code, message, path);
        if let Some(last) = self.diagnostics.last_mut() {
            last.suggested_action = Some(action.into());
        }
    }

    /// Remember where an imported object came from, so Properties can name the
    /// file and ARXML path it was read from.
    fn note(&mut self, key: Key, path: &str) {
        let file = self
            .file_of
            .get(path)
            .cloned()
            .or_else(|| self.file.clone());
        if let Some(file) = file {
            self.provenance.insert(key, (file, path.to_string()));
        }
    }

    /// The cluster a package path sits under: `/Cluster/Comfort/…` → `Comfort`.
    fn cluster_of_path(path: &str) -> Option<&str> {
        let mut parts = path.split('/');
        parts.next()?;
        match (parts.next(), parts.next()) {
            (Some("Cluster"), Some(cluster)) => Some(cluster),
            _ => None,
        }
    }

    /// The ECU a port path points at: `/ECU/Console/CN_CAN00/FP_x` → `Console`.
    fn ecu_of_path(path: &str) -> Option<&str> {
        let mut parts = path.split('/');
        parts.next()?;
        match (parts.next(), parts.next()) {
            (Some("ECU"), Some(ecu)) => Some(ecu),
            _ => None,
        }
    }
}
trait Named {
    fn name_id(&self) -> (&str, u32);
}

impl Named for Network {
    fn name_id(&self) -> (&str, u32) {
        (self.name.as_str(), self.id.get())
    }
}

impl Named for Ecu {
    fn name_id(&self) -> (&str, u32) {
        (self.name.as_str(), self.id.get())
    }
}

fn ids<T: Named>(items: &[T]) -> HashMap<String, u32> {
    items
        .iter()
        .map(|item| {
            let (name, id) = item.name_id();
            (name.to_string(), id)
        })
        .collect()
}
