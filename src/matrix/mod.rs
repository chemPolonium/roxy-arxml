//! Editing the communication matrix itself, not the interface model generated from it.
//!
//! The matrix a read produced used to be something the operator could only look at, and
//! the app said "go fix it in the source file". That is wrong when the source is a
//! vendor export you must not touch: the mistake is usually one signal in the wrong PDU
//! or a bit length that does not fit, and it has to be corrected here and regenerated
//! from. So this module owns three things: identity (a new object needs an id that no
//! other object holds), deletion (every matrix reference is an id, so removing an object
//! must repair the objects that pointed at it), and the blast radius of a deletion,
//! which is counted *before* anything is removed so the operator can be told what they
//! are about to lose.
//!
//! What this module deliberately does **not** do is report a problem about a bad value:
//! that belongs with the edit surface, because a suggested action has to name a field the
//! operator can actually reach.

use std::collections::BTreeSet;

pub use crate::model::Key;
use crate::model::{ByteOrder, Comm, Ecu, Frame, Kind, Network, Pdu, Project, Signal, SignalGroup};

/// The matrix object kinds, named the way the operator sees them.
pub fn label(kind: Kind) -> &'static str {
    match kind {
        Kind::Ecu => "ECU",
        Kind::Network => "network",
        Kind::Frame => "frame",
        Kind::Pdu => "PDU",
        Kind::Signal => "signal",
        Kind::SignalGroup => "signal group",
        _ => "object",
    }
}

fn next_id<T>(items: &[T], id: impl Fn(&T) -> u32) -> u32 {
    items.iter().map(id).max().map(|high| high + 1).unwrap_or(0)
}

/// Whether the matrix already holds an object of this kind under this name. A matrix
/// writes one ARXML name per object, so two objects of a kind cannot share one name,
/// and an empty one cannot be written at all.
pub fn name_taken(comm: &Comm, kind: Kind, name: &str, except: u32) -> bool {
    let name = name.trim();
    let taken = |id: u32, other: &str| id != except && other.trim() == name;
    match kind {
        Kind::Ecu => comm.ecus.iter().any(|e| taken(e.id, &e.name)),
        Kind::Network => comm.networks.iter().any(|n| taken(n.id, &n.name)),
        Kind::Frame => comm.frames.iter().any(|f| taken(f.id, &f.name)),
        Kind::Pdu => comm.pdus.iter().any(|p| taken(p.id, &p.name)),
        Kind::Signal => comm.signals.iter().any(|s| taken(s.id, &s.name)),
        Kind::SignalGroup => comm.groups.iter().any(|g| taken(g.id, &g.name)),
        _ => false,
    }
}

/// A name a new object may actually be written under. Refusing here is what keeps a
/// hand-added object from turning into an ARXML file the importer will not open.
fn usable_name(comm: &Comm, kind: Kind, name: &str) -> bool {
    !name.trim().is_empty() && !name_taken(comm, kind, name, u32::MAX)
}

/// What one deletion takes with it, counted before the deletion happens.
#[derive(Clone, Debug)]
pub struct Removal {
    /// The object that was deleted, named while it still existed.
    pub name: String,
    pub kind: Kind,
    /// Signals that go with a deleted PDU, not counting the object named above.
    pub signals: usize,
    pub pdus: usize,
    pub frames: usize,
    /// Data elements in the current model that came from a signal that no longer exists.
    pub elements: usize,
    /// Objects other than the above that lost a reference: `["frame DoorLock no longer
    /// belongs to a network"]`.
    pub notes: Vec<String>,
}

impl Removal {
    /// A removal that removed nothing, which is also what an unknown id answers.
    fn empty(kind: Kind) -> Self {
        Self {
            name: String::new(),
            kind,
            signals: 0,
            pdus: 0,
            frames: 0,
            elements: 0,
            notes: vec![],
        }
    }

    /// True when nothing was removed, which is also what an unknown id returns.
    pub fn is_nothing(&self) -> bool {
        self.name.is_empty()
    }

    /// One sentence naming every count, for the confirmation dialog. A delete that
    /// takes three objects has to say so before it happens, not after.
    pub fn sentence(&self) -> String {
        if self.is_nothing() {
            return "That object is no longer in the matrix.".into();
        }
        let mut text = format!("Removes the {} {}.", label(self.kind), self.name);
        if self.signals > 0 {
            text.push_str(&if self.signals == 1 {
                " Takes with it 1 other signal.".to_string()
            } else {
                format!(" Takes with it {} other signals.", self.signals)
            });
        }
        if self.frames > 0 {
            text.push_str(&if self.frames == 1 {
                " 1 frame will have no network.".to_string()
            } else {
                format!(" {} frames will have no network.", self.frames)
            });
        }
        if self.elements > 0 {
            text.push_str(&if self.elements == 1 {
                " 1 data element loses its source signal.".to_string()
            } else {
                format!(" {} data elements lose their source signal.", self.elements)
            });
        }
        text
    }
}

/// The name of the object this key points at, for a page or a dialog that has only
/// the key in hand.
pub fn object_name(comm: &Comm, key: Key) -> Option<String> {
    match key.kind {
        Kind::Ecu => comm.ecu(key.id).map(|ecu| ecu.name.clone()),
        Kind::Network => comm.network(key.id).map(|network| network.name.clone()),
        Kind::Frame => comm.frame(key.id).map(|frame| frame.name.clone()),
        Kind::Pdu => comm.pdu(key.id).map(|pdu| pdu.name.clone()),
        Kind::Signal => comm.signal(key.id).map(|signal| signal.name.clone()),
        Kind::SignalGroup => comm.group(key.id).map(|group| group.name.clone()),
        _ => None,
    }
}

/// The signals a delete will leave without a PDU, so they go with it.
fn doomed_signals(comm: &Comm, key: Key) -> Vec<u32> {
    let mut ids: Vec<u32> = vec![];
    match key.kind {
        Kind::Signal => ids.push(key.id),
        Kind::Pdu => ids.extend(
            comm.signals
                .iter()
                .filter(|signal| comm.pdu_of(signal.id) == Some(key.id))
                .map(|signal| signal.id),
        ),
        _ => {}
    }
    // A signal can be named twice across frames; the copy follows the one deleted.
    let gone: BTreeSet<u32> = ids.iter().copied().collect();
    ids.extend(
        comm.signals
            .iter()
            .filter(|signal| signal.duplicate_of.is_some_and(|dupe| gone.contains(&dupe)))
            .map(|signal| signal.id),
    );
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// What deleting this object would take away. Nothing is changed.
pub fn delete_impact(project: &Project, key: Key) -> Removal {
    let mut removal = Removal::empty(key.kind);
    removal.name = object_name(&project.comm, key).unwrap_or_default();
    if removal.is_nothing() {
        return removal;
    }
    let gone = doomed_signals(&project.comm, key);
    removal.signals = gone.len() - usize::from(key.kind == Kind::Signal);
    removal.pdus = usize::from(key.kind == Kind::Pdu);
    if key.kind == Kind::Network {
        removal.frames = project
            .comm
            .frames
            .iter()
            .filter(|frame| frame.network == key.id)
            .count();
    }
    removal.elements = project
        .model
        .elements
        .iter()
        .filter(|element| element.source_signal.is_some_and(|id| gone.contains(&id)))
        .count();
    removal
}

/// Delete a matrix object and repair every reference that pointed at it. Returns what
/// went, including the objects that only lost a reference. A key that is not a matrix
/// object, or an id that is no longer in the matrix, removes nothing.
pub fn delete(project: &mut Project, key: Key) -> Removal {
    let mut removal = delete_impact(project, key);
    if removal.is_nothing() {
        return removal;
    }
    let comm = &mut project.comm;
    match key.kind {
        Kind::Ecu => comm.ecus.retain(|ecu| ecu.id != key.id),
        Kind::Network => comm.networks.retain(|network| network.id != key.id),
        Kind::Frame => comm.frames.retain(|frame| frame.id != key.id),
        Kind::Pdu => comm.pdus.retain(|pdu| pdu.id != key.id),
        Kind::Signal => comm.signals.retain(|signal| signal.id != key.id),
        Kind::SignalGroup => comm.groups.retain(|group| group.id != key.id),
        _ => return Removal::empty(key.kind),
    }
    // The signals that lost their PDU above go with it; `repair` is the single place
    // that decides what an orphaned reference means, so the rule cannot drift.
    project.matrix_edited = true;
    removal.notes = repair(project);
    project.touch();
    removal
}

/// Drop every reference that no longer points at an object, and name what lost one.
/// Runs after a delete and after any edit that moved an object between parents; a
/// signal whose PDU is gone goes with it, because nothing can reach a signal except
/// through the PDU that carries it.
pub fn repair(project: &mut Project) -> Vec<String> {
    let mut notes = vec![];
    let pdu_ids: BTreeSet<u32> = project.comm.pdus.iter().map(|pdu| pdu.id).collect();
    let dangling: Vec<u32> = project
        .comm
        .signals
        .iter()
        .filter(|signal| project.comm.pdu_of(signal.id).is_none_or(|pdu| !pdu_ids.contains(&pdu)))
        .map(|signal| signal.id)
        .collect();
    for id in &dangling {
        notes.push(format!(
            "signal {} had no PDU left to sit in, so it is gone",
            project
                .comm
                .signal(*id)
                .map(|signal| signal.name.clone())
                .unwrap_or_default()
        ));
    }
    if !dangling.is_empty() {
        project
            .comm
            .signals
            .retain(|signal| !dangling.contains(&signal.id));
    }

    let ecu_ids: BTreeSet<u32> = project.comm.ecus.iter().map(|ecu| ecu.id).collect();
    let network_ids: BTreeSet<u32> = project.comm.networks.iter().map(|n| n.id).collect();
    let frame_ids: BTreeSet<u32> = project.comm.frames.iter().map(|f| f.id).collect();
    let group_ids: BTreeSet<u32> = project.comm.groups.iter().map(|g| g.id).collect();
    let signal_ids: BTreeSet<u32> = project.comm.signals.iter().map(|s| s.id).collect();

    let comm = &mut project.comm;
    for ecu in &mut comm.ecus {
        let before = ecu.networks.len();
        ecu.networks.retain(|id| network_ids.contains(id));
        if ecu.networks.len() != before {
            notes.push(format!(
                "ECU {} is no longer on each network it listed",
                ecu.name
            ));
        }
    }
    for network in &mut comm.networks {
        network.ecus.retain(|id| ecu_ids.contains(id));
    }
    let contained_ids: BTreeSet<u32> = comm
        .pdus
        .iter()
        .flat_map(|container| container.contained.iter().map(|mapping| mapping.pdu))
        .collect();
    for frame in &mut comm.frames {
        if frame.network != u32::MAX && !network_ids.contains(&frame.network) {
            notes.push(format!(
                "frame {} no longer belongs to a network",
                frame.name
            ));
            frame.network = u32::MAX;
        }
    }
    for pdu in &mut comm.pdus {
        if pdu.frame.is_some_and(|id| !frame_ids.contains(&id)) {
            notes.push(format!("PDU {} is no longer carried by a frame", pdu.name));
            pdu.frame = None;
        }
        if pdu.sender != u32::MAX && !ecu_ids.contains(&pdu.sender) {
            notes.push(format!("PDU {} no longer has a sending ECU", pdu.name));
            pdu.sender = u32::MAX;
        }
        let before = pdu.contained.len();
        pdu.contained
            .retain(|mapping| mapping.pdu != pdu.id && pdu_ids.contains(&mapping.pdu));
        if pdu.contained.len() != before {
            notes.push(format!("container {} dropped a missing PDU", pdu.name));
        }
        if pdu.container.is_some_and(|id| !pdu_ids.contains(&id)) {
            notes.push(format!("PDU {} is no longer contained", pdu.name));
            pdu.container = None;
        }
        if pdu.container.is_some() && pdu.frame.is_some() {
            notes.push(format!(
                "contained PDU {} lost its direct frame mapping",
                pdu.name
            ));
            pdu.frame = None;
        }
        pdu.receivers.retain(|id| ecu_ids.contains(id));
        pdu.signals.retain(|id| signal_ids.contains(id));
    }
    comm.frame_pdu_mappings.retain(|mapping| {
        frame_ids.contains(&mapping.frame)
            && pdu_ids.contains(&mapping.pdu)
            && !contained_ids.contains(&mapping.pdu)
    });
    for pdu in &mut comm.pdus {
        pdu.frame = None;
    }
    for mapping in &comm.frame_pdu_mappings {
        if let Some(pdu) = comm.pdus.iter_mut().find(|pdu| pdu.id == mapping.pdu) {
            pdu.frame = Some(mapping.frame);
        }
    }
    comm.isignal_pdu_mappings.retain(|mapping| {
        signal_ids.contains(&mapping.isignal) && pdu_ids.contains(&mapping.pdu)
    });
    let listed: BTreeSet<(u32, u32)> = comm
        .pdus
        .iter()
        .flat_map(|container| {
            container
                .contained
                .iter()
                .map(move |mapping| (container.id, mapping.pdu))
        })
        .collect();
    for pdu in &mut comm.pdus {
        if let Some(container) = pdu.container
            && !listed.contains(&(container, pdu.id))
        {
            notes.push(format!(
                "PDU {} no longer belongs to its container",
                pdu.name
            ));
            pdu.container = None;
        }
    }
    for group in &mut comm.groups {
        let before = group.signals.len();
        group.signals.retain(|id| signal_ids.contains(id));
        if group.signals.len() != before {
            notes.push(format!(
                "signal group {} keeps {} of its {} signals",
                group.name,
                group.signals.len(),
                before
            ));
        }
    }
    // A signal whose duplicate it deleted is no longer a duplicate of anything.
    for signal in &mut comm.signals {
        if signal
            .duplicate_of
            .is_some_and(|dupe| !signal_ids.contains(&dupe))
        {
            signal.duplicate_of = None;
        }
    }
    let system_ids: BTreeSet<u32> = comm.system_signals.iter().map(|system| system.id).collect();
    for signal in &mut comm.signals {
        if signal
            .system_signal
            .is_some_and(|id| !system_ids.contains(&id))
        {
            signal.system_signal = None;
        }
    }
    let used_systems: BTreeSet<u32> = comm
        .signals
        .iter()
        .filter_map(|signal| signal.system_signal)
        .collect();
    comm.system_signals
        .retain(|system| used_systems.contains(&system.id));

    project
        .rules
        .excluded_pdus
        .retain(|id| pdu_ids.contains(id));
    project.export_ecus.retain(|id| ecu_ids.contains(id));
    // A recorded source name belongs to the object that held it. Once the object is
    // gone the entry would attach itself to whatever takes its id next.
    project.matrix_origin.retain(|(kind, id, _)| match kind {
        Kind::Ecu => ecu_ids.contains(id),
        Kind::Network => network_ids.contains(id),
        Kind::Frame => frame_ids.contains(id),
        Kind::Pdu => pdu_ids.contains(id),
        Kind::Signal => signal_ids.contains(id),
        Kind::SignalGroup => group_ids.contains(id),
        _ => false,
    });
    notes
}

/// A new object needs an id nothing else holds, and a name the matrix does not already
/// use. The reader hands out dense ids, so an added object sits above every id in the
/// matrix and nothing has to be renumbered.
pub fn add_ecu(project: &mut Project, name: &str) -> Option<u32> {
    if !usable_name(&project.comm, Kind::Ecu, name) {
        return None;
    }
    let id = next_id(&project.comm.ecus, |ecu| ecu.id);
    project.comm.ecus.push(Ecu {
        id,
        name: name.trim().to_string(),
        networks: vec![],
        ethernet_mac: None,
    });
    project.matrix_edited = true;
    project.touch();
    Some(id)
}

pub fn add_network(project: &mut Project, name: &str) -> Option<u32> {
    if !usable_name(&project.comm, Kind::Network, name) {
        return None;
    }
    let id = next_id(&project.comm.networks, |network| network.id);
    project.comm.networks.push(Network {
        id,
        name: name.trim().to_string(),
        cluster: name.trim().to_string(),
        medium: "CAN".into(),
        can_fd: false,
        data_rate: None,
        vlan_id: None,
        physical_layer: None,
        ecus: vec![],
    });
    project.matrix_edited = true;
    project.touch();
    Some(id)
}

/// Add a frame. `network` must be a network in the matrix; pass `u32::MAX` for a frame
/// that is not triggered yet, which grouping then reads as unassigned.
pub fn add_frame(project: &mut Project, name: &str, network: u32) -> Option<u32> {
    if !usable_name(&project.comm, Kind::Frame, name)
        || (network != u32::MAX && project.comm.network(network).is_none())
    {
        return None;
    }
    let id = next_id(&project.comm.frames, |frame| frame.id);
    project.comm.frames.push(Frame {
        id,
        name: name.trim().to_string(),
        can_id: 0,
        network,
        length: 8,
        cycle_ms: None,
        extended: false,
        can_fd: false,
        ethernet: None,
        senders: vec![],
    });
    project.matrix_edited = true;
    project.touch();
    Some(id)
}

pub fn add_pdu(project: &mut Project, name: &str) -> Option<u32> {
    if !usable_name(&project.comm, Kind::Pdu, name) {
        return None;
    }
    let id = next_id(&project.comm.pdus, |pdu| pdu.id);
    project.comm.pdus.push(Pdu {
        id,
        name: name.trim().to_string(),
        length: 8,
        frame: None,
        sender: u32::MAX,
        senders: vec![],
        receivers: vec![],
        signals: vec![],
        kind: Default::default(),
        header_type: Default::default(),
        contained: vec![],
        container: None,
    });
    project.matrix_edited = true;
    project.touch();
    Some(id)
}

/// Add a signal into an existing PDU. A signal with nowhere to sit is refused: every
/// later step reaches a signal through its PDU.
pub fn add_signal(
    project: &mut Project,
    name: &str,
    pdu: u32,
    start_bit: u32,
    length: u32,
) -> Option<u32> {
    if !usable_name(&project.comm, Kind::Signal, name) || project.comm.pdu(pdu).is_none() {
        return None;
    }
    let id = next_id(&project.comm.signals, |signal| signal.id);
    project.comm.signals.push(Signal {
        id,
        name: name.trim().to_string(),
        system_signal: None,
        length,
        init_value: None,
        signed: false,
        factor: 1.0,
        offset: 0.0,
        min: 0.0,
        max: 0.0,
        unit: None,
        compu_method: None,
        values: vec![],
        base_type: None,
        comment: None,
        duplicate_of: None,
        senders: vec![],
    });
    project.comm.isignal_pdu_mappings.push(crate::model::IsignalPduMapping {
        id: project.comm.isignal_pdu_mappings.len() as u32,
        isignal: id,
        pdu,
        start_bit,
        byte_order: ByteOrder::default(),
        update_bit: None,
    });
    project.comm.pdus.iter_mut().for_each(|carried| {
        if carried.id == pdu && !carried.signals.contains(&id) {
            carried.signals.push(id);
        }
    });
    project.matrix_edited = true;
    project.touch();
    Some(id)
}

pub fn add_group(project: &mut Project, name: &str) -> Option<u32> {
    if !usable_name(&project.comm, Kind::SignalGroup, name) {
        return None;
    }
    let id = next_id(&project.comm.groups, |group| group.id);
    project.comm.groups.push(SignalGroup {
        id,
        name: name.trim().to_string(),
        signals: vec![],
        senders: vec![],
    });
    project.matrix_edited = true;
    project.touch();
    Some(id)
}

/// Rename a matrix object. A name another object of the same kind answers to is
/// refused, because the written matrix would then hold two objects under one name.
pub fn rename(project: &mut Project, key: Key, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || name_taken(&project.comm, key.kind, name, key.id) {
        return false;
    }
    let comm = &mut project.comm;
    let slot = match key.kind {
        Kind::Ecu => comm.ecu_mut(key.id).map(|ecu| &mut ecu.name),
        Kind::Network => comm.network_mut(key.id).map(|network| &mut network.name),
        Kind::Frame => comm.frame_mut(key.id).map(|frame| &mut frame.name),
        Kind::Pdu => comm.pdu_mut(key.id).map(|pdu| &mut pdu.name),
        Kind::Signal => comm.signal_mut(key.id).map(|signal| &mut signal.name),
        Kind::SignalGroup => comm.group_mut(key.id).map(|group| &mut group.name),
        _ => None,
    };
    let Some(current) = slot else {
        return false;
    };
    let before = current.clone();
    *current = name.to_string();
    // The first name is what `Reset` goes back to, so a second rename keeps it.
    project.note_origin(key, &before);
    project.touch();
    true
}

/// Move a signal to another PDU, keeping its bit position. Refused when the target is
/// not in the matrix, because the signal would be dropped by [`repair`].
pub fn move_signal(project: &mut Project, signal: u32, pdu: u32) -> bool {
    if project.comm.pdu(pdu).is_none() || project.comm.signal(signal).is_none() {
        return false;
    }
    let old = project.comm.pdu_of(signal);
    for carried in &mut project.comm.pdus {
        if Some(carried.id) == old {
            carried.signals.retain(|id| *id != signal);
        }
        if carried.id == pdu && !carried.signals.contains(&signal) {
            carried.signals.push(signal);
        }
    }
    if let Some(mapping) = project.comm.isignal_pdu_mapping_mut(signal) {
        mapping.pdu = pdu;
    }
    project.matrix_edited = true;
    project.touch();
    true
}

/// Attach or detach a PDU from a frame, both ways of the link kept in step.
pub fn link_pdu_frame(project: &mut Project, pdu: u32, frame: Option<u32>) -> bool {
    if project.comm.pdu(pdu).is_none() {
        return false;
    }
    if let Some(id) = frame
        && project.comm.frame(id).is_none()
    {
        return false;
    }
    project
        .comm
        .frame_pdu_mappings
        .retain(|mapping| mapping.pdu != pdu);
    if let Some(item) = project.comm.pdu_mut(pdu) {
        item.frame = frame;
    }
    if let Some(frame_id) = frame {
        let mapping_id = project.comm.frame_pdu_mappings.len() as u32;
        project.comm.frame_pdu_mappings.push(crate::model::FramePduMapping {
            id: mapping_id,
            frame: frame_id,
            pdu,
            start_position: 0,
            byte_order: crate::model::ByteOrder::LeastSignificantFirst,
        });
    }
    project.matrix_edited = true;
    project.touch();
    true
}

/// Set which ECU sends a PDU and which receive it. `sender` may be `u32::MAX` for no
/// sender, which grouping reports rather than guesses.
pub fn set_pdu_ecus(project: &mut Project, pdu: u32, sender: u32, receivers: &[u32]) -> bool {
    let ecu_ids: BTreeSet<u32> = project.comm.ecus.iter().map(|ecu| ecu.id).collect();
    if project.comm.pdu(pdu).is_none()
        || (sender != u32::MAX && !ecu_ids.contains(&sender))
        || receivers.iter().any(|id| !ecu_ids.contains(id))
        || (sender != u32::MAX && receivers.contains(&sender))
    {
        return false;
    }
    if let Some(carried) = project.comm.pdu_mut(pdu) {
        carried.sender = sender;
        carried.receivers = receivers.to_vec();
    }
    project.matrix_edited = true;
    project.touch();
    true
}

mod edit;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub use edit::ContainedPduEdit;
pub use edit::{MatrixEdit, apply_edit, create};
