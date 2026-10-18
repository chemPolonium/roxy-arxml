//! Reading a communication matrix ARXML into the domain model.
//!
//! The input is an AUTOSAR Classic system description (FIBEX): clusters, CAN
//! frames, PDUs, signals and the ECU instances that send and receive them. Only
//! what the file actually states is taken; anything a signal needs but the file
//! does not carry is reported as a diagnostic instead of being guessed.
//!
//! Ids follow the ARXML package path sorted alphabetically, so the same file
//! always produces the same model.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};

use crate::model::{
    ByteOrder, Comm, Diagnostic, Ecu, Frame, Key, Kind, Network, Pdu, Phase, Severity, Signal,
};

/// What one read pass produced.
pub struct Import {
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
}

const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// The schema versions this reader has actually been run against.
const TESTED_SCHEMAS: [&str; 2] = ["AUTOSAR_4-2-1.xsd", "AUTOSAR_00052.xsd"];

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
fn fingerprint(text: &str) -> String {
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
        diagnostics: vec![],
        mappings: HashMap::new(),
        ecu_networks: HashMap::new(),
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
    Ok(Import {
        comm,
        diagnostics: reader.diagnostics,
        schema,
        objects: count,
        packages,
        files,
        provenance,
        stamps: vec![],
    })
}

/// Index every package-level object by its absolute ARXML path, remembering
/// which file each path came from.
fn index<'a>(
    node: Node<'a, 'a>,
    package: &str,
    inside_object: bool,
    file: &str,
    out: &mut BTreeMap<String, Node<'a, 'a>>,
    file_of: &mut BTreeMap<String, String>,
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
            index(child, &path, false, file, out, file_of, packages, clashes);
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
            packages,
            clashes,
        );
    }
}

fn short_name(node: Node) -> String {
    child_text(node, "SHORT-NAME").unwrap_or_default()
}

fn child_text(node: Node, tag: &str) -> Option<String> {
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
        Some("2C") if size.is_some() => format!("sint{}", size?),
        Some("NONE") if size.is_some() => format!("uint{}", size?),
        Some("IEEE754") if size.is_some() => format!("float{}", size?),
        // No width stated, or an encoding that says nothing on its own: fall back
        // to what the author called it, which is a platform name in most matrices.
        _ => short_name(node),
    };
    crate::model::known_base(&name).then_some(name)
}

/// The first element with this tag anywhere below `node`.
fn below<'a>(node: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    node.descendants().find(|child| child.has_tag_name(tag))
}

fn number(node: Node, tag: &str) -> Option<f64> {
    below(node, tag)
        .and_then(|node| node.text())
        .and_then(|text| text.trim().parse::<f64>().ok())
}

fn reference(node: Node, tag: &str) -> Option<String> {
    below(node, tag).and_then(|node| node.text().map(|text| text.trim().to_string()))
}

fn references(node: Node, tag: &str) -> Vec<String> {
    node.descendants()
        .filter(|child| child.has_tag_name(tag))
        .filter_map(|child| child.text().map(|text| text.trim().to_string()))
        .collect()
}

/// `DESC/L-2` or `LONG-NAME/L-4`, which is where a matrix puts a comment.
fn comment(node: Node) -> Option<String> {
    ["DESC", "LONG-NAME"]
        .iter()
        .find_map(|wrapper| node.children().find(|child| child.has_tag_name(*wrapper)))
        .and_then(|wrapper| {
            wrapper
                .children()
                .find_map(|line| line.text().map(|text| text.trim().to_string()))
        })
        .filter(|text| !text.is_empty())
}

/// Where a signal sits inside its PDU, as stated by the PDU's mapping.
#[derive(Clone, Copy)]
struct Mapping {
    pdu: u32,
    start_bit: u32,
    big_endian: bool,
}

struct Reader<'a> {
    file: Option<String>,
    file_of: BTreeMap<String, String>,
    objects: BTreeMap<String, Node<'a, 'a>>,
    diagnostics: Vec<Diagnostic>,
    mappings: HashMap<String, Mapping>,
    ecu_networks: HashMap<u32, HashSet<u32>>,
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

    fn build(&mut self) -> Comm {
        let mut comm = Comm::default();
        if self.nodes("I-SIGNAL").is_empty() {
            self.report(
                Severity::Error,
                "RXA-1100",
                "The file contains no I-SIGNAL elements, so it is not a communication matrix."
                    .into(),
                "/",
            );
            return comm;
        }

        for (_, node) in self.nodes("ECU-INSTANCE") {
            comm.ecus.push(Ecu {
                id: comm.ecus.len() as u32,
                name: short_name(node),
                networks: vec![],
            });
        }
        for (_, node) in self.nodes("CAN-CLUSTER") {
            let baud = number(node, "BAUDRATE");
            comm.networks.push(Network {
                id: comm.networks.len() as u32,
                name: short_name(node),
                cluster: match baud {
                    Some(baud) => format!("CAN, {} bit/s", baud as u32),
                    None => "CAN".into(),
                },
                medium: "CAN".into(),
                ecus: vec![],
            });
        }
        for (_, node) in self.nodes("CAN-FRAME") {
            comm.frames.push(Frame {
                id: comm.frames.len() as u32,
                name: short_name(node),
                can_id: 0,
                network: 0,
                pdu: u32::MAX,
                length: number(node, "FRAME-LENGTH").unwrap_or_default() as u32,
                cycle_ms: None,
            });
        }
        for (_, node) in self.nodes("I-SIGNAL-I-PDU") {
            comm.pdus.push(Pdu {
                id: comm.pdus.len() as u32,
                name: short_name(node),
                length: number(node, "LENGTH").unwrap_or_default() as u32,
                frame: None,
                sender: u32::MAX,
                receivers: vec![],
                signals: vec![],
            });
        }

        let ecu_ids: HashMap<String, u32> = ids(&comm.ecus);
        let network_ids: HashMap<String, u32> = ids(&comm.networks);
        let frame_ids: HashMap<String, u32> = self
            .nodes("CAN-FRAME")
            .into_iter()
            .enumerate()
            .map(|(index, (path, _))| (path, index as u32))
            .collect();
        let pdu_ids: HashMap<String, u32> = self
            .nodes("I-SIGNAL-I-PDU")
            .into_iter()
            .enumerate()
            .map(|(index, (path, _))| (path, index as u32))
            .collect();

        self.read_triggerings(&mut comm, &frame_ids, &network_ids, &ecu_ids);
        self.read_pdu_mappings(&mut comm, &pdu_ids);
        self.read_frame_pdus(&mut comm, &frame_ids, &pdu_ids);
        self.wire_directions(&mut comm, &pdu_ids, &ecu_ids);
        self.read_signals(&mut comm, &pdu_ids);

        for pdu in comm.pdus.iter_mut() {
            pdu.signals.sort();
            pdu.receivers.sort();
        }
        for ecu in comm.ecus.iter_mut() {
            let mut networks: Vec<u32> = self
                .ecu_networks
                .get(&ecu.id)
                .map(|set| set.iter().copied().collect())
                .unwrap_or_default();
            networks.sort();
            ecu.networks = networks;
        }
        for network in comm.networks.iter_mut() {
            network.ecus = comm
                .ecus
                .iter()
                .filter(|ecu| ecu.networks.contains(&network.id))
                .map(|ecu| ecu.id)
                .collect();
        }
        self.record_provenance(&comm);
        comm
    }

    /// Identifier, network and the ECUs on the bus all come from the triggerings.
    fn read_triggerings(
        &mut self,
        comm: &mut Comm,
        frame_ids: &HashMap<String, u32>,
        network_ids: &HashMap<String, u32>,
        ecu_ids: &HashMap<String, u32>,
    ) {
        let triggerings = self.nodes("CAN-FRAME-TRIGGERING");
        for (path, node) in triggerings {
            let Some(frame_path) = reference(node, "FRAME-REF") else {
                continue;
            };
            let frame_id = frame_ids.get(&frame_path).copied();
            let Some(frame_id) = frame_id else {
                self.report_action(
                    Severity::Error,
                    "RXA-1101",
                    format!(
                        "Frame triggering {} refers to {frame_path}, which is not defined by the files read.",
                        short_name(node)
                    ),
                    &path,
                    &format!(
                        "Add the file that defines {frame_path} to the import, or fix that reference in the database."
                    ),
                );
                continue;
            };
            let frame = &mut comm.frames[frame_id as usize];
            frame.can_id = number(node, "IDENTIFIER").unwrap_or_default() as u32;
            let network = Reader::cluster_of_path(&path)
                .and_then(|cluster| network_ids.get(cluster))
                .copied();
            match network {
                Some(network) => frame.network = network,
                None => self.report(
                    Severity::Warning,
                    "RXA-1102",
                    format!(
                        "Frame {} is not triggered under any CAN-CLUSTER, so it has no network.",
                        frame.name
                    ),
                    &path,
                ),
            }
            for port in references(node, "FRAME-PORT-REF") {
                if let (Some(ecu), Some(network)) = (
                    Reader::ecu_of_path(&port).and_then(|ecu| ecu_ids.get(ecu)),
                    network,
                ) {
                    self.ecu_networks.entry(*ecu).or_default().insert(network);
                }
            }
        }
    }

    /// Signal position and byte order belong to the PDU's mapping, not the signal.
    fn read_pdu_mappings(&mut self, comm: &mut Comm, pdu_ids: &HashMap<String, u32>) {
        let pdus = self.nodes("I-SIGNAL-I-PDU");
        for (path, pdu) in pdus {
            let Some(id) = pdu_ids.get(&path).copied() else {
                continue;
            };
            if let Some(cycle) = number(pdu, "TIME-PERIOD") {
                if let Some(frame) = comm.frames.iter().position(|frame| frame.pdu == id) {
                    comm.frames[frame].cycle_ms = Some((cycle * 1000.0).round() as u32);
                }
            }
            for mapping in pdu
                .descendants()
                .filter(|child| child.has_tag_name("I-SIGNAL-TO-I-PDU-MAPPING"))
            {
                let Some(signal_path) = reference(mapping, "I-SIGNAL-REF") else {
                    continue;
                };
                if self.mappings.contains_key(&signal_path) {
                    self.report_action(
                        Severity::Warning,
                        "RXA-1110",
                        format!(
                            "Signal {signal_path} is mapped more than once; the first mapping is kept."
                        ),
                        &path,
                        "Leave the signal mapped in one PDU; the later mapping is not read.",
                    );
                    continue;
                }
                self.mappings.insert(
                    signal_path,
                    Mapping {
                        pdu: id,
                        start_bit: number(mapping, "START-POSITION").unwrap_or_default() as u32,
                        big_endian: child_text(mapping, "PACKING-BYTE-ORDER").as_deref()
                            == Some("MOST-SIGNIFICANT-BYTE-FIRST"),
                    },
                );
            }
        }
    }

    fn read_frame_pdus(
        &mut self,
        comm: &mut Comm,
        frame_ids: &HashMap<String, u32>,
        pdu_ids: &HashMap<String, u32>,
    ) {
        let frames = self.nodes("CAN-FRAME");
        for (path, frame) in frames {
            let pdu_path = below(frame, "PDU-TO-FRAME-MAPPING")
                .and_then(|mapping| reference(mapping, "PDU-REF"));
            let frame_id = frame_ids.get(&path).copied().unwrap_or_default();
            match pdu_path.as_deref().and_then(|pdu| pdu_ids.get(pdu)) {
                Some(pdu_id) => {
                    comm.pdus[*pdu_id as usize].frame = Some(frame_id);
                    comm.frames[frame_id as usize].pdu = *pdu_id;
                }
                None => self.report_action(
                    Severity::Warning,
                    "RXA-1103",
                    format!(
                        "Frame {} maps no PDU that the files read define, so it carries no signals.",
                        short_name(frame)
                    ),
                    &path,
                    "Check this frame's PDU reference in the database; the frame stays listed but contributes no signals.",
                ),
            }
        }
    }

    /// Senders and receivers come from the ECU's PDU groups, which state a
    /// direction and list the PDUs the ECU communicates.
    fn wire_directions(
        &mut self,
        comm: &mut Comm,
        pdu_ids: &HashMap<String, u32>,
        ecu_ids: &HashMap<String, u32>,
    ) {
        let ecus = self.nodes("ECU-INSTANCE");
        for (_, ecu) in ecus {
            let name = short_name(ecu);
            let Some(ecu_id) = ecu_ids.get(&name).copied() else {
                continue;
            };
            let groups = references(ecu, "ASSOCIATED-COM-I-PDU-GROUP-REF");
            for group_path in groups {
                let group = self.objects.get(&group_path).copied();
                let Some(group) = group else {
                    self.report_action(
                        Severity::Error,
                        "RXA-1101",
                        format!(
                            "ECU {name} refers to PDU group {group_path}, which is not defined by the files read."
                        ),
                        &group_path,
                        &format!(
                            "Add the file that defines {group_path} to the import, or remove that group reference from the ECU."
                        ),
                    );
                    continue;
                };
                let direction = child_text(group, "COMMUNICATION-DIRECTION").unwrap_or_default();
                let pdus = references(group, "I-SIGNAL-I-PDU-REF");
                for pdu_path in pdus {
                    let pdu = pdu_ids.get(&pdu_path).copied();
                    let Some(pdu) = pdu else {
                        self.report_action(
                            Severity::Error,
                            "RXA-1101",
                            format!(
                                "PDU group {group_path} refers to {pdu_path}, which is not defined by the files read."
                            ),
                            &pdu_path,
                            &format!(
                                "Add the file that defines {pdu_path} to the import, or remove it from the PDU group."
                            ),
                        );
                        continue;
                    };
                    match direction.as_str() {
                        "OUT" => comm.pdus[pdu as usize].sender = ecu_id,
                        "IN" if !comm.pdus[pdu as usize].receivers.contains(&ecu_id) => {
                            comm.pdus[pdu as usize].receivers.push(ecu_id)
                        }
                        "IN" => {}
                        other => self.report(
                            Severity::Warning,
                            "RXA-1104",
                            format!(
                                "PDU group {group_path} has COMMUNICATION-DIRECTION {other}, which is neither IN nor OUT."
                            ),
                            &group_path,
                        ),
                    }
                }
            }
        }
    }

    fn read_signals(&mut self, comm: &mut Comm, _pdu_ids: &HashMap<String, u32>) {
        let signals = self.nodes("I-SIGNAL");
        // A repeated short name is only a duplicate definition when the encoding
        // matches too: two different signals that happen to share a name (the
        // same switch in two frames) are not one signal defined twice.
        let mut first_of: HashMap<String, (u32, (u32, bool, bool, f64, f64, Option<String>))> =
            HashMap::new();
        for (path, node) in signals {
            let name = short_name(node);
            let length = match number(node, "LENGTH") {
                Some(length) => length as u32,
                None => {
                    self.report(
                        Severity::Error,
                        "RXA-1105",
                        format!("Signal {name} has no LENGTH, so its bit width is unknown."),
                        &path,
                    );
                    0
                }
            };
            let base_path = reference(node, "BASE-TYPE-REF");
            let base_node = base_path
                .as_deref()
                .and_then(|path| self.objects.get(path))
                .copied();
            let base_name = base_node.map(short_name);
            if base_path.is_some() && base_node.is_none() {
                self.report_action(
                    Severity::Error,
                    "RXA-1101",
                    format!(
                        "Signal {name} refers to a SW-BASE-TYPE that is not defined by the files read, so signedness is unknown."
                    ),
                    &path,
                    "Add the file that defines the SW-BASE-TYPE to the import; the signal is read as unsigned.",
                );
            }
            // The declared encoding and width are the fact; the short name is only
            // what the author called it.
            let declared = base_node.and_then(declared_base);
            if declared.is_none() {
                // Both ways the storage type ends up as a choice, and that choice is
                // questioned once per type by RXA-2211 with a button to settle it. A
                // matrix that states no base type is normal (that is how a DBC-style
                // export reads), and a character array is outside what this tool
                // writes, so this row only states which of the two it was.
                let why = match (&base_name, base_node) {
                    (Some(_), Some(_)) => "names a base type this tool cannot write as a numeric \
                                           type (character data, or an encoding it does not know), so its \
                                           storage type is taken from the bit length"
                        .to_string(),
                    _ => "names no base type, so signedness cannot be decided".to_string(),
                };
                self.report_action(
                    Severity::Info,
                    "RXA-1106",
                    format!("Signal {name} {why}."),
                    &path,
                    "Open Data Types and confirm the type the reader guessed, or replace it on the elements that use it.",
                );
            }
            let signed = declared
                .as_deref()
                .map(|base| base.starts_with("sint"))
                .unwrap_or_else(|| {
                    base_name
                        .as_deref()
                        .is_some_and(|base| base.starts_with("sint") || base.starts_with("sfloat"))
                });
            let compu = reference(node, "COMPU-METHOD-REF");
            let compu_node = compu
                .as_deref()
                .and_then(|path| self.objects.get(path))
                .copied();
            if compu.is_some() && compu_node.is_none() {
                self.report(
                    Severity::Warning,
                    "RXA-1109",
                    format!(
                        "Signal {name} refers to a COMPU-METHOD that is not defined by the files read, so its physical values are unknown."
                    ),
                    &path,
                );
            }
            let scaling = match compu_node {
                Some(node) => self.scaling(node),
                None => (1.0, 0.0, None, 0.0, 0.0),
            };

            let mapping = self.mappings.get(&path).copied();
            let Some(mapping) = mapping else {
                self.report_action(
                    Severity::Warning,
                    "RXA-1107",
                    format!(
                        "Signal {name} is not mapped into any PDU, so it is not part of the traffic."
                    ),
                    &path,
                    "Map the signal into a PDU in the database; an unmapped signal gets no data element.",
                );
                continue;
            };
            let encoding = (
                length,
                signed,
                mapping.big_endian,
                scaling.0,
                scaling.1,
                scaling.2.clone(),
            );
            let duplicate_of = match first_of.get(&name) {
                Some((first, kept)) if kept == &encoding => Some(*first),
                _ => None,
            };
            match duplicate_of {
                Some(first) => self.report(
                    Severity::Info,
                    "RXA-1108",
                    format!(
                        "Signal {name} is defined more than once with the same encoding (first as #{first}); the later definition is marked as a duplicate."
                    ),
                    &path,
                ),
                None => {
                    if !first_of.contains_key(&name) {
                        first_of
                            .insert(name.clone(), (comm.signals.len() as u32, encoding.clone()));
                    }
                }
            }

            let id = comm.signals.len() as u32;
            comm.pdus[mapping.pdu as usize].signals.push(id);
            comm.signals.push(Signal {
                id,
                name,
                pdu: mapping.pdu,
                start_bit: mapping.start_bit,
                length,
                signed,
                byte_order: if mapping.big_endian {
                    ByteOrder::MostSignificantFirst
                } else {
                    ByteOrder::LeastSignificantFirst
                },
                factor: scaling.0,
                offset: scaling.1,
                min: scaling.3,
                max: scaling.4,
                unit: scaling.2,
                base_type: declared,
                comment: comment(node),
                duplicate_of,
            });
        }
    }

    /// Point each imported object back at the file and ARXML path it came from.
    /// A name that occurs twice in the read files is skipped rather than
    /// attributed to the wrong one; that case is already reported as RXA-1108.
    fn record_provenance(&mut self, comm: &Comm) {
        let objects: Vec<(String, String)> = self
            .objects
            .iter()
            .map(|(path, node)| (path.clone(), node.tag_name().name().to_string()))
            .collect();
        let mut repeated: HashSet<(String, String)> = HashSet::new();
        let mut seen: HashSet<(String, String)> = HashSet::new();
        for (path, tag) in &objects {
            let name = path.rsplit('/').next().unwrap_or_default().to_string();
            if !seen.insert((tag.clone(), name.clone())) {
                repeated.insert((tag.clone(), name));
            }
        }
        for (path, tag) in objects {
            let name = match path.rsplit('/').next() {
                Some(name) => name,
                None => continue,
            };
            if repeated.contains(&(tag.clone(), name.to_string())) {
                continue;
            }
            let key = match tag.as_str() {
                "ECU-INSTANCE" => comm
                    .ecus
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Ecu, item.id)),
                "CAN-CLUSTER" => comm
                    .networks
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Network, item.id)),
                "CAN-FRAME" => comm
                    .frames
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Frame, item.id)),
                "I-SIGNAL-I-PDU" => comm
                    .pdus
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Pdu, item.id)),
                "I-SIGNAL" => comm
                    .signals
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Signal, item.id)),
                _ => None,
            };
            if let Some(key) = key {
                self.note(key, &path);
            }
        }
    }

    /// `factor`, `offset`, `unit`, `min`, `max` from a COMPU-METHOD. A text table
    /// (`COMPU-CONST`) carries no scaling, and none is invented for it.
    fn scaling(&self, node: Node) -> (f64, f64, Option<String>, f64, f64) {
        let unit = reference(node, "UNIT-REF")
            .as_deref()
            .and_then(|path| self.objects.get(path))
            .and_then(|unit| child_text(*unit, "DISPLAY-NAME").or_else(|| Some(short_name(*unit))));
        let Some(scale) = below(node, "COMPU-SCALE") else {
            return (1.0, 0.0, unit, 0.0, 0.0);
        };
        if below(scale, "COMPU-CONST").is_some() {
            return (1.0, 0.0, unit, 0.0, 0.0);
        }
        let lower = number(scale, "LOWER-LIMIT").unwrap_or_default();
        let upper = number(scale, "UPPER-LIMIT").unwrap_or_default();
        let numerator: Vec<f64> = below(scale, "COMPU-NUMERATOR")
            .into_iter()
            .flat_map(|node| node.children())
            .filter_map(|value| value.text()?.trim().parse().ok())
            .collect();
        let denominator = below(scale, "COMPU-DENOMINATOR")
            .and_then(|node| node.children().next())
            .and_then(|value| value.text()?.trim().parse::<f64>().ok())
            .filter(|value| *value != 0.0)
            .unwrap_or(1.0);
        let offset = numerator.first().copied().unwrap_or_default() / denominator;
        let factor = numerator.get(1).copied().unwrap_or(1.0) / denominator;
        (
            factor,
            offset,
            unit,
            offset + factor * lower,
            offset + factor * upper,
        )
    }

    /// What the reader could not decide, phrased against the finished model.
    fn note_duplicates(&mut self, comm: &Comm) {
        let unmapped = comm
            .pdus
            .iter()
            .filter(|pdu| pdu.signals.is_empty())
            .count();
        if unmapped > 0 {
            self.report(
                Severity::Info,
                "RXA-1111",
                format!("{unmapped} PDU(s) in this file carry no signal."),
                "/",
            );
        }
        let senderless = comm
            .pdus
            .iter()
            .filter(|pdu| pdu.sender == u32::MAX)
            .count();
        if senderless > 0 {
            self.report_action(
                Severity::Warning,
                "RXA-1112",
                format!(
                    "{senderless} PDU(s) are not in any ECU's OUT PDU group, so their sender is unknown."
                ),
                "/",
                "Put these PDUs into an ECU's OUT PDU group, or group interfaces by network instead of by sending ECU.",
            );
        }
    }
}

trait Named {
    fn name_id(&self) -> (&str, u32);
}

impl Named for Network {
    fn name_id(&self) -> (&str, u32) {
        (self.name.as_str(), self.id)
    }
}

impl Named for Ecu {
    fn name_id(&self) -> (&str, u32) {
        (self.name.as_str(), self.id)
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
