//! Writing the in-memory communication matrix out as AUTOSAR ARXML.
//!
//! This writer never edits the imported files. It writes a new, self-contained
//! System Description in the shape the reader already understands: `/Matrix` for
//! signals, PDUs, frames and groups, `/ECU` for the ECU instances, and
//! `/Cluster/<network>` for the clusters and frame triggerings. Everything the
//! model does not carry is named in the report instead of being invented.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use crate::export::{enum_label, escape, identifier, identifier_ok};
use crate::model::{
    ByteOrder, Comm, ContainedPduMapping, ContainerHeaderType, EcuId, Frame, FrameId, IsignalId,
    Key, Kind, Network, NetworkId, Pdu, PduId, PduKind, Project, ReportKind, ReportLine,
    SecureAuthenticationPropsId, SecureFreshnessPropsId, Signal, SignalGroupId, SoAdBundle,
    SoAdBundleId, SocketAddressId, SystemSignalId,
};

/// A `DESC` paragraph at the given indentation. The matrix text is free-form;
/// `FOR-ALL` states that it is not tied to one language.
pub(super) fn description_xml(text: &str, indent: &str) -> String {
    format!(
        "{indent}<DESC>\n{indent}  <L-2 L=\"FOR-ALL\">{}</L-2>\n{indent}</DESC>\n",
        escape(text)
    )
}

/// What one matrix write produced.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MatrixReport {
    pub stamp: String,
    /// Path the text was written to, when it was written.
    pub path: Option<String>,
    pub ecus: usize,
    pub networks: usize,
    pub frames: usize,
    pub pdus: usize,
    pub signals: usize,
    pub groups: usize,
    pub lines: Vec<ReportLine>,
}

impl MatrixReport {
    pub fn headline(&self) -> String {
        if self.blocked() {
            let count = self
                .lines
                .iter()
                .filter(|line| line.kind == ReportKind::Blocked)
                .count();
            return format!("Matrix not written: {count} blocking problem(s).");
        }
        format!(
            "Wrote {} ECU(s), {} network(s), {} frame(s), {} PDU(s), {} signal(s) and {} signal group(s)",
            self.ecus, self.networks, self.frames, self.pdus, self.signals, self.groups
        )
    }

    pub fn blocked(&self) -> bool {
        self.lines
            .iter()
            .any(|line| line.kind == ReportKind::Blocked)
    }
}

/// Absolute paths the matrix writer uses for each ECU instance.
pub fn ecu_paths(project: &Project) -> BTreeMap<EcuId, String> {
    let mut writer = MatrixWriter::new(project);
    writer.run();
    writer.ecu_paths.into_iter().collect()
}

/// Absolute paths the matrix writer uses for each logical SystemSignal.
pub fn system_signal_paths(project: &Project) -> BTreeMap<SystemSignalId, String> {
    let mut writer = MatrixWriter::new(project);
    writer.run();
    writer
        .system_short
        .into_iter()
        .map(|(id, short)| (id, format!("/Matrix/SystemSignals/{short}")))
        .collect()
}

/// The file name the save dialog offers.
pub fn default_name(project: &str) -> String {
    format!("{}_Matrix.arxml", identifier(project))
}

/// Build the ARXML text for the whole matrix, plus the report of what was
/// written and what could not be carried over. Empty text means a blocker and
/// nothing may be written.
pub fn arxml(project: &Project) -> (String, MatrixReport) {
    let mut writer = MatrixWriter::new(project);
    writer.run();
    let text = if writer.blocked {
        String::new()
    } else {
        writer.render()
    };
    let report = MatrixReport {
        stamp: crate::stamp(),
        path: None,
        ecus: writer.comm.ecus.len(),
        networks: writer.comm.networks.len(),
        frames: writer.comm.frames.len(),
        pdus: writer.comm.pdus.len(),
        signals: writer.comm.signals.len(),
        groups: writer.written_groups,
        lines: std::mem::take(&mut writer.lines),
    };
    (text, report)
}

/// One AR-PACKAGE tree; elements are complete objects, children are packages.
#[derive(Default)]
struct Tree {
    elements: Vec<String>,
    children: BTreeMap<String, Tree>,
}

impl Tree {
    fn package(&mut self, path: &[&str]) -> &mut Tree {
        match path.split_first() {
            None => self,
            Some((head, rest)) => self
                .children
                .entry((*head).to_string())
                .or_default()
                .package(rest),
        }
    }

    fn push(&mut self, path: &[&str], element: String) {
        self.package(path).elements.push(element);
    }
}

/// Names that must be unique inside one ARXML package.
#[derive(Default)]
struct Names {
    taken: HashSet<String>,
}

impl Names {
    /// Keep an already valid ARXML identifier unchanged when it is still free.
    fn reserve(&mut self, wanted: &str) -> bool {
        self.taken.insert(wanted.to_ascii_lowercase())
    }

    /// `wanted` made into an ARXML identifier; when that name is already taken,
    /// `hint` (usually the object id) and then a counter keep them apart.
    fn unique(&mut self, wanted: &str, hint: &str) -> String {
        let base = identifier(wanted);
        if self.taken.insert(base.to_ascii_lowercase()) {
            return base;
        }
        let stem = &base[..base.len().min(100)];
        let hint = identifier(hint);
        let hint = &hint[..hint.len().min(20)];
        let mut suffix = 2;
        loop {
            let candidate = if suffix == 2 {
                identifier(&format!("{stem}_{hint}"))
            } else {
                identifier(&format!("{stem}_{hint}_{suffix}"))
            };
            if self.taken.insert(candidate.to_ascii_lowercase()) {
                return candidate;
            }
            suffix += 1;
        }
    }
}

struct MatrixWriter<'a> {
    project: &'a Project,
    comm: &'a Comm,
    tree: Tree,
    lines: Vec<ReportLine>,
    blocked: bool,
    written_groups: usize,
    used_bases: BTreeSet<BaseKey>,
    base_names: Names,
    base_short: HashMap<BaseKey, String>,
    units: BTreeMap<String, String>,
    unit_names: Names,
    pdu_names: Names,
    frame_names: Names,
    ecu_names: Names,
    network_names: Names,
    group_names: Names,
    compu_names: Names,
    /// Path of a written COMPU-METHOD, keyed by method id and physical range:
    /// the same encoding with a different range is a separate method.
    compu_paths: HashMap<String, String>,
    system_names: Names,
    system_short: HashMap<SystemSignalId, String>,
    pdu_group_names: Names,
    signal_names: HashMap<PduId, Names>,
    trigger_names: HashMap<NetworkId, Names>,
    port_names: HashMap<EcuId, Names>,
    pdu_short: HashMap<PduId, String>,
    pdu_paths: HashMap<PduId, String>,
    /// The PDU-TRIGGERING path for a PDU contained in a ContainerIPdu.
    pdu_trigger_short: HashMap<PduId, String>,
    pdu_trigger_paths: HashMap<PduId, String>,
    /// Triggering of a SecuredIPdu's payload, keyed by the secured PDU.
    secured_trigger_short: HashMap<PduId, String>,
    secured_trigger_paths: HashMap<PduId, String>,
    secure_names: Names,
    secure_auth_short: HashMap<SecureAuthenticationPropsId, String>,
    secure_auth_paths: HashMap<SecureAuthenticationPropsId, String>,
    secure_fresh_short: HashMap<SecureFreshnessPropsId, String>,
    secure_fresh_paths: HashMap<SecureFreshnessPropsId, String>,
    signal_short: HashMap<IsignalId, String>,
    signal_paths: HashMap<IsignalId, String>,
    /// The path of the I-SIGNAL-TRIGGERING written for the channel being built.
    signal_trigger_paths: HashMap<IsignalId, String>,
    /// The path of each per-PDU I-SIGNAL-GROUP triggering on that channel.
    group_trigger_paths: HashMap<(SignalGroupId, PduId), String>,
    system_paths: HashMap<IsignalId, String>,
    signal_pdu: HashMap<IsignalId, PduId>,
    signal_start: HashMap<IsignalId, u32>,
    signal_order: HashMap<IsignalId, ByteOrder>,
    signal_update: HashMap<IsignalId, Option<u32>>,
    frame_pdu: HashMap<FrameId, PduId>,
    frame_start: HashMap<FrameId, u32>,
    frame_order: HashMap<FrameId, ByteOrder>,
    frame_short: HashMap<FrameId, String>,
    frame_paths: HashMap<FrameId, String>,
    trigger_short: HashMap<FrameId, String>,
    group_short: HashMap<SignalGroupId, String>,
    ecu_short: HashMap<EcuId, String>,
    ecu_paths: HashMap<EcuId, String>,
    network_short: HashMap<NetworkId, String>,
    /// The frame ports one ECU carries, in frame order.
    ecu_ports: HashMap<EcuId, Vec<(FrameId, String)>>,
    /// The outgoing and incoming PDU groups one ECU owns.
    ecu_groups: HashMap<EcuId, (Option<String>, Option<String>)>,
    socket_names: Names,
    socket_short: HashMap<SocketAddressId, String>,
    socket_paths: HashMap<SocketAddressId, String>,
    socket_endpoint_short: HashMap<SocketAddressId, String>,
    network_endpoint_names: Names,
    network_endpoint_short: HashMap<SocketAddressId, String>,
    network_endpoint_paths: HashMap<SocketAddressId, String>,
    bundle_names: Names,
    bundle_short: HashMap<SoAdBundleId, String>,
    bundle_paths: HashMap<SoAdBundleId, String>,
    soad_trigger_names: Names,
    soad_trigger_short: HashMap<PduId, String>,
    soad_trigger_paths: HashMap<PduId, String>,
    routing_group_names: Names,
    /// Original routing-group reference to the path this writer defines.
    routing_group_paths: BTreeMap<String, String>,
    /// `I-PDU-PORT` instances per ECU for frame roots and SoAd-routed PDUs,
    /// in name order; the last flag says whether the port is on Ethernet.
    pdu_ports: BTreeMap<EcuId, Vec<(PduId, String, bool, bool)>>,
    /// `I-SIGNAL-PORT` instances per ECU; the last flag says Ethernet.
    signal_ports: BTreeMap<EcuId, Vec<(IsignalId, String, bool, bool)>>,
}

mod signals;
mod support;
mod writer;

use support::*;
