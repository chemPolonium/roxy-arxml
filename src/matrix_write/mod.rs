//! Writing the in-memory communication matrix out as AUTOSAR ARXML.
//!
//! This writer never edits the imported files. It writes a new, self-contained
//! System Description in the shape the reader already understands: `/Matrix` for
//! signals, PDUs, frames and groups, `/ECU` for the ECU instances, and
//! `/Cluster/<network>` for the clusters and frame triggerings. Everything the
//! model does not carry is named in the report instead of being invented.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use crate::export::{enum_label, escape, identifier};
use crate::model::{
    ByteOrder, Comm, ContainerHeaderType, Key, Kind, Pdu, PduKind, Project, ReportKind, ReportLine,
    Signal,
};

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
    used_bases: BTreeSet<String>,
    units: BTreeMap<String, String>,
    unit_names: Names,
    pdu_names: Names,
    frame_names: Names,
    ecu_names: Names,
    network_names: Names,
    group_names: Names,
    compu_names: Names,
    system_names: Names,
    system_short: HashMap<u32, String>,
    pdu_group_names: Names,
    signal_names: HashMap<u32, Names>,
    trigger_names: HashMap<u32, Names>,
    port_names: HashMap<u32, Names>,
    pdu_short: HashMap<u32, String>,
    pdu_paths: HashMap<u32, String>,
    /// The PDU-TRIGGERING path for a PDU contained in a ContainerIPdu.
    pdu_trigger_short: HashMap<u32, String>,
    pdu_trigger_paths: HashMap<u32, String>,
    signal_short: HashMap<u32, String>,
    signal_paths: HashMap<u32, String>,
    system_paths: HashMap<u32, String>,
    signal_pdu: HashMap<u32, u32>,
    signal_start: HashMap<u32, u32>,
    signal_order: HashMap<u32, ByteOrder>,
    signal_update: HashMap<u32, Option<u32>>,
    frame_pdu: HashMap<u32, u32>,
    frame_start: HashMap<u32, u32>,
    frame_order: HashMap<u32, ByteOrder>,
    frame_short: HashMap<u32, String>,
    frame_paths: HashMap<u32, String>,
    trigger_short: HashMap<u32, String>,
    group_short: HashMap<u32, String>,
    ecu_short: HashMap<u32, String>,
    ecu_paths: HashMap<u32, String>,
    network_short: HashMap<u32, String>,
    /// The frame ports one ECU carries, in frame order.
    ecu_ports: HashMap<u32, Vec<(u32, String)>>,
    /// The outgoing and incoming PDU groups one ECU owns.
    ecu_groups: HashMap<u32, (Option<String>, Option<String>)>,
}

mod signals;
mod support;
mod writer;

use support::*;


