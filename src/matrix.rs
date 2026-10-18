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
use crate::model::{
    ByteOrder, Comm, Ecu, Frame, Kind, Network, Pdu, Project, Signal, SignalGroup,
};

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
                format!(
                    " {} data elements lose their source signal.",
                    self.elements
                )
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
                .filter(|s| s.pdu == key.id)
                .map(|s| s.id),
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
        .filter(|signal| !pdu_ids.contains(&signal.pdu))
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
    for frame in &mut comm.frames {
        if frame.network != u32::MAX && !network_ids.contains(&frame.network) {
            notes.push(format!(
                "frame {} no longer belongs to a network",
                frame.name
            ));
            frame.network = u32::MAX;
        }
        if !pdu_ids.contains(&frame.pdu) {
            frame.pdu = u32::MAX;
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
        pdu.receivers.retain(|id| ecu_ids.contains(id));
        pdu.signals.retain(|id| signal_ids.contains(id));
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
        pdu: u32::MAX,
        length: 8,
        cycle_ms: None,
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
        receivers: vec![],
        signals: vec![],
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
        pdu,
        start_bit,
        length,
        signed: false,
        byte_order: ByteOrder::default(),
        factor: 1.0,
        offset: 0.0,
        min: 0.0,
        max: 0.0,
        unit: None,
        base_type: None,
        comment: None,
        duplicate_of: None,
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
    let old = project.comm.signal(signal).map(|item| item.pdu);
    for carried in &mut project.comm.pdus {
        if Some(carried.id) == old {
            carried.signals.retain(|id| *id != signal);
        }
        if carried.id == pdu && !carried.signals.contains(&signal) {
            carried.signals.push(signal);
        }
    }
    if let Some(item) = project.comm.signal_mut(signal) {
        item.pdu = pdu;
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
    let old = project.comm.pdu(pdu).and_then(|item| item.frame);
    if let Some(id) = old.filter(|id| Some(*id) != frame) {
        if let Some(carried) = project.comm.frame_mut(id) {
            carried.pdu = u32::MAX;
        }
    }
    if let Some(item) = project.comm.pdu_mut(pdu) {
        item.frame = frame;
    }
    if let Some(id) = frame {
        if let Some(carried) = project.comm.frame_mut(id) {
            carried.pdu = pdu;
        }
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

/// The fields the matrix form can change. Only the ones the edited kind uses are set,
/// so one form serves every kind and the model decides what a field means.
#[derive(Clone, Debug, Default)]
pub struct MatrixEdit {
    pub name: Option<String>,
    pub pdu: Option<u32>,
    pub start_bit: Option<u32>,
    pub length: Option<u32>,
    pub signed: Option<bool>,
    pub byte_order: Option<ByteOrder>,
    pub factor: Option<f64>,
    pub offset: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// `Some(None)` clears the unit; `None` leaves it alone.
    pub unit: Option<Option<String>>,
    /// `Some(None)` detaches the PDU from its frame.
    pub frame: Option<Option<u32>>,
    pub sender: Option<u32>,
    pub network: Option<u32>,
    pub can_id: Option<u32>,
    /// `Some(None)` clears the cycle time.
    pub cycle_ms: Option<Option<u32>>,
    pub cluster: Option<String>,
    pub medium: Option<String>,
}

/// Create an object from the form and apply the rest of the fields. The object exists
/// only when every value is acceptable: a half-written one would be harder to undo
/// than a refused one is to retype.
pub fn create(project: &mut Project, kind: Kind, edit: &MatrixEdit) -> Result<u32, String> {
    let was_edited = project.matrix_edited;
    let name = edit.name.clone().unwrap_or_default();
    let id = match kind {
        Kind::Ecu => add_ecu(project, &name),
        Kind::Network => add_network(project, &name),
        Kind::Frame => add_frame(project, &name, edit.network.unwrap_or(u32::MAX)),
        Kind::Pdu => add_pdu(project, &name),
        Kind::Signal => match edit.pdu {
            Some(pdu) => add_signal(
                project,
                &name,
                pdu,
                edit.start_bit.unwrap_or(0),
                edit.length.unwrap_or(8),
            ),
            None => return Err("A signal needs a PDU to sit in.".into()),
        },
        Kind::SignalGroup => add_group(project, &name),
        _ => return Err("That kind is not part of the communication matrix.".into()),
    }
    .ok_or_else(|| {
        if name.trim().is_empty() {
            format!("A {} needs a name.", label(kind))
        } else {
            format!(
                "{} is already used by another {}.",
                name.trim(),
                label(kind)
            )
        }
    })?;
    let key = Key::new(kind, id);
    if let Err(error) = apply_edit(project, key, edit) {
        // The form is all-or-nothing: undo the half-made object and the edited flag.
        delete(project, key);
        project.matrix_edited = was_edited;
        return Err(error);
    }
    Ok(id)
}

/// Change the fields the form offered. Every value is checked against the matrix as it
/// is now; the error text names the field so the form can say why it refused.
pub fn apply_edit(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    match key.kind {
        Kind::Signal => edit_signal(project, key, edit),
        Kind::Pdu => edit_pdu(project, key, edit),
        Kind::Frame => edit_frame(project, key, edit),
        Kind::Network => edit_network(project, key, edit),
        Kind::Ecu => {
            if let Some(name) = &edit.name {
                rename_or_refuse(project, key, name)?;
            }
            Ok(())
        }
        Kind::SignalGroup => {
            if let Some(name) = &edit.name {
                rename_or_refuse(project, key, name)?;
            }
            Ok(())
        }
        _ => Err("That kind is not part of the communication matrix.".into()),
    }
}

fn rename_or_refuse(project: &mut Project, key: Key, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err(format!("A {} needs a name.", label(key.kind)));
    }
    if name_taken(&project.comm, key.kind, name, key.id) {
        return Err(format!(
            "{} is already used by another {}.",
            name.trim(),
            label(key.kind)
        ));
    }
    rename(project, key, name);
    Ok(())
}

fn edit_signal(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(signal) = project.comm.signal(key.id).cloned() else {
        return Err("That signal is no longer in the matrix.".into());
    };
    let length = edit.length.unwrap_or(signal.length);
    if length == 0 || length > 64 {
        return Err("A signal is 1 to 64 bits long.".into());
    }
    let start_bit = edit.start_bit.unwrap_or(signal.start_bit);
    if let Some(pdu) = edit.pdu
        && project.comm.pdu(pdu).is_none()
    {
        return Err("That PDU is not in the matrix.".into());
    }
    let target = edit.pdu.unwrap_or(signal.pdu);
    if let Some(pdu) = project.comm.pdu(target)
        && pdu.length > 0
        && u64::from(start_bit) + u64::from(length) > u64::from(pdu.length) * 8
    {
        return Err(format!(
            "Bits {}..{} do not fit PDU {}, which is {} byte(s) long.",
            start_bit,
            start_bit + length,
            pdu.name,
            pdu.length
        ));
    }
    let factor = edit.factor.unwrap_or(signal.factor);
    if factor == 0.0 {
        return Err("A factor of 0 would make every physical value the offset.".into());
    }
    let min = edit.min.unwrap_or(signal.min);
    let max = edit.max.unwrap_or(signal.max);
    if min > max {
        return Err(format!("The minimum {min} is above the maximum {max}."));
    }
    if let Some(name) = &edit.name {
        rename_or_refuse(project, key, name)?;
    }
    if let Some(pdu) = edit.pdu
        && pdu != signal.pdu
    {
        move_signal(project, key.id, pdu);
    }
    if let Some(item) = project.comm.signal_mut(key.id) {
        item.start_bit = start_bit;
        item.length = length;
        if let Some(signed) = edit.signed {
            item.signed = signed;
        }
        if let Some(order) = edit.byte_order {
            item.byte_order = order;
        }
        item.factor = factor;
        item.offset = edit.offset.unwrap_or(signal.offset);
        item.min = min;
        item.max = max;
        if let Some(unit) = &edit.unit {
            item.unit = unit.clone().map(|text| text.trim().to_string()).filter(|text| !text.is_empty());
        }
    }
    project.matrix_edited = true;
    project.touch();
    Ok(())
}

fn edit_pdu(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(pdu) = project.comm.pdu(key.id).cloned() else {
        return Err("That PDU is no longer in the matrix.".into());
    };
    let length = edit.length.unwrap_or(pdu.length);
    if length == 0 || length > 64 {
        return Err("A PDU is 1 to 64 bytes long.".into());
    }
    if let Some(signal) = project
        .comm
        .signals
        .iter()
        .filter(|signal| signal.pdu == key.id)
        .find(|signal| u64::from(signal.start_bit) + u64::from(signal.length) > u64::from(length) * 8)
    {
        return Err(format!(
            "Signal {} ends at bit {}, so the PDU needs at least {} byte(s).",
            signal.name,
            signal.start_bit + signal.length,
            (u64::from(signal.start_bit) + u64::from(signal.length)).div_ceil(8)
        ));
    }
    if let Some(frame) = edit.frame
        && frame.is_some_and(|id| project.comm.frame(id).is_none())
    {
        return Err("That frame is not in the matrix.".into());
    }
    if let Some(sender) = edit.sender
        && sender != u32::MAX
        && project.comm.ecu(sender).is_none()
    {
        return Err("That ECU is not in the matrix.".into());
    }
    if let Some(sender) = edit.sender
        && sender != u32::MAX
        && pdu.receivers.contains(&sender)
    {
        return Err("The sending ECU cannot also receive this PDU.".into());
    }
    if let Some(name) = &edit.name {
        rename_or_refuse(project, key, name)?;
    }
    if let Some(frame) = edit.frame
        && pdu.frame != frame
    {
        link_pdu_frame(project, key.id, frame);
    }
    if let Some(sender) = edit.sender
        && sender != pdu.sender
    {
        let receivers = pdu.receivers.clone();
        let _ = set_pdu_ecus(project, key.id, sender, &receivers);
    }
    if let Some(item) = project.comm.pdu_mut(key.id) {
        item.length = length;
    }
    project.matrix_edited = true;
    project.touch();
    Ok(())
}

fn edit_frame(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    let Some(frame) = project.comm.frame(key.id).cloned() else {
        return Err("That frame is no longer in the matrix.".into());
    };
    let can_id = edit.can_id.unwrap_or(frame.can_id);
    if can_id > 0x1FFF_FFFF {
        return Err("A CAN identifier is at most 0x1FFFFFFF.".into());
    }
    let length = edit.length.unwrap_or(frame.length);
    if length == 0 || length > 64 {
        return Err("A frame is 1 to 64 bytes long.".into());
    }
    let network = edit.network.unwrap_or(frame.network);
    if network != u32::MAX && project.comm.network(network).is_none() {
        return Err("That network is not in the matrix.".into());
    }
    if let Some(twin) = project.comm.frames.iter().find(|other| {
        other.id != key.id
            && other.network == network
            && other.can_id == can_id
            && can_id != 0
    }) {
        return Err(format!(
            "0x{can_id:X} is already used by frame {} on that network.",
            twin.name
        ));
    }
    if let Some(name) = &edit.name {
        rename_or_refuse(project, key, name)?;
    }
    let cycle = match edit.cycle_ms {
        Some(cycle) => cycle.filter(|ms| *ms > 0),
        None => frame.cycle_ms,
    };
    if let Some(item) = project.comm.frame_mut(key.id) {
        item.can_id = can_id;
        item.length = length;
        item.network = network;
        item.cycle_ms = cycle;
    }
    project.matrix_edited = true;
    project.touch();
    Ok(())
}

fn edit_network(project: &mut Project, key: Key, edit: &MatrixEdit) -> Result<(), String> {
    if project.comm.network(key.id).is_none() {
        return Err("That network is no longer in the matrix.".into());
    }
    if let Some(name) = &edit.name {
        rename_or_refuse(project, key, name)?;
    }
    if let Some(item) = project.comm.network_mut(key.id) {
        if let Some(cluster) = &edit.cluster {
            item.cluster = cluster.trim().to_string();
        }
        if let Some(medium) = &edit.medium {
            item.medium = medium.trim().to_string();
        }
    }
    project.matrix_edited = true;
    project.touch();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model;

    fn project() -> Project {
        let mut project = crate::mock::sample(None);
        model::apply_generation(&mut project);
        project
    }

    #[test]
    fn an_added_object_takes_an_id_nothing_else_holds() {
        let mut project = project();
        let pdu = project.comm.pdus[0].id;
        let first = add_signal(&mut project, "AddedSignal", pdu, 0, 8).expect("the PDU is there");
        let second = add_signal(&mut project, "AddedAgain", pdu, 8, 8).expect("the PDU is there");
        assert!(
            second > first,
            "ids must climb above what the matrix already used"
        );
        let ids: BTreeSet<u32> = project.comm.signals.iter().map(|s| s.id).collect();
        assert_eq!(
            ids.len(),
            project.comm.signals.len(),
            "two signals share one id"
        );
        assert!(
            project
                .comm
                .pdus
                .iter()
                .find(|carried| carried.id == pdu)
                .is_some_and(|carried| carried.signals.contains(&second)),
            "an added signal must sit in its PDU's list too, or generation never sees it"
        );
    }

    /// Deleting a PDU has to take its signals; a signal with no PDU cannot be reached
    /// by any later step, so leaving it behind would be inventing an object.
    #[test]
    fn deleting_a_pdu_takes_its_signals_and_leaves_no_reference_behind() {
        let mut project = project();
        let pdu = project
            .comm
            .pdus
            .iter()
            .find(|carried| !carried.signals.is_empty())
            .map(|carried| Key::new(Kind::Pdu, carried.id))
            .expect("the sample has a PDU with signals");
        let impact = delete_impact(&project, pdu);
        assert_eq!(impact.pdus, 1);
        assert!(
            impact.signals > 0,
            "the dialog must count the signals: {impact:?}"
        );

        let removal = delete(&mut project, pdu);
        assert_eq!(removal.signals, impact.signals);
        assert_eq!(
            project.comm.pdus.iter().filter(|c| c.id == pdu.id).count(),
            0,
            "the PDU must be gone"
        );
        assert!(
            project
                .comm
                .signals
                .iter()
                .all(|signal| project.comm.pdu(signal.pdu).is_some()),
            "a signal was left pointing at the deleted PDU"
        );
        assert!(
            project.comm.pdus.iter().all(|carried| carried
                .signals
                .iter()
                .all(|id| project.comm.signal(*id).is_some())),
            "a PDU still lists a signal that is gone"
        );
        assert!(
            project.comm.groups.iter().all(|group| group
                .signals
                .iter()
                .all(|id| project.comm.signal(*id).is_some())),
            "a signal group still lists a signal that is gone"
        );
    }

    #[test]
    fn a_removal_names_everything_it_takes() {
        let project = project();
        let frame = project.comm.frames[0].name.clone();
        let impact = delete_impact(&project, Key::new(Kind::Frame, project.comm.frames[0].id));
        let sentence = impact.sentence();
        assert!(
            sentence.contains(&frame) && sentence.contains("frame"),
            "the sentence must name the object: {sentence}"
        );
        let gone = delete_impact(
            &project,
            Key::new(Kind::Network, project.comm.networks[0].id),
        );
        assert!(
            gone.frames > 0,
            "a network delete must count the frames that lose it"
        );
        let ghost = delete_impact(&project, Key::new(Kind::Signal, u32::MAX - 3));
        assert!(
            ghost.is_nothing() && ghost.sentence().contains("no longer in the matrix"),
            "an id that is not in the matrix must say so, not count zero of everything: {}",
            ghost.sentence()
        );
    }

    /// Deleting the last ECU of a PDU must not leave a sender id that nothing answers.
    #[test]
    fn deleting_an_ecu_clears_the_relations_it_was_in() {
        let mut project = project();
        let sender = project
            .comm
            .pdus
            .iter()
            .find(|carried| carried.sender != u32::MAX && !carried.receivers.is_empty())
            .cloned()
            .expect("the sample has a PDU with a sender and receivers");
        let ecu = Key::new(Kind::Ecu, sender.sender);
        let removal = delete(&mut project, ecu);
        assert!(!removal.is_nothing());
        let after = project.comm.pdu(sender.id).expect("the PDU is still there");
        assert_eq!(
            after.sender,
            u32::MAX,
            "the deleted ECU is still the sender"
        );
        assert!(
            after
                .receivers
                .iter()
                .all(|id| project.comm.ecu(*id).is_some()),
            "a receiver points at the deleted ECU"
        );
        assert!(
            project.comm.networks.iter().all(|network| network
                .ecus
                .iter()
                .all(|id| project.comm.ecu(*id).is_some())),
            "a network still lists the deleted ECU"
        );
        assert!(
            !project.export_ecus.contains(&ecu.id),
            "the export scope still ticks an ECU that is gone"
        );
    }

    /// Regeneration after a delete is what proves the matrix is still consistent: it
    /// must neither panic nor lose a signal that is still there.
    #[test]
    fn the_matrix_still_generates_after_a_delete() {
        let mut project = project();
        let signal = project.comm.signals[2].id;
        delete(&mut project, Key::new(Kind::Signal, signal));
        let report = model::apply_generation(&mut project);
        let remaining = project.comm.signals.len();
        assert_eq!(
            project
                .model
                .elements
                .iter()
                .filter(|element| element
                    .source_signal
                    .is_some_and(|id| project.comm.signal(id).is_some()))
                .count(),
            project
                .model
                .elements
                .iter()
                .filter(|element| element.source_signal.is_some())
                .count(),
            "a data element traces to a signal the matrix no longer has"
        );
        assert!(remaining > 0, "the delete must not empty the matrix");
        assert!(
            report
                .lines
                .iter()
                .any(|line| line.kind == model::ReportKind::Removed
                    || line.kind == model::ReportKind::Skipped),
            "generation owes a line for what the delete took away: {:?}",
            report.headline()
        );
    }

    #[test]
    fn a_relation_is_only_moved_when_both_ends_exist() {
        let mut project = project();
        let signal = project.comm.signals[0].id;
        assert!(
            !move_signal(&mut project, signal, u32::MAX - 7),
            "moving a signal into a PDU that is not in the matrix must be refused"
        );
        let target = project
            .comm
            .pdus
            .iter()
            .find(|carried| carried.id != project.comm.signal(signal).unwrap().pdu)
            .map(|carried| carried.id)
            .expect("the sample has more than one PDU");
        assert!(move_signal(&mut project, signal, target));
        assert_eq!(project.comm.signal(signal).unwrap().pdu, target);
        assert!(
            project
                .comm
                .pdu(target)
                .is_some_and(|carried| carried.signals.contains(&signal)),
            "the new PDU must list the signal it now carries"
        );
        assert!(
            project
                .comm
                .pdus
                .iter()
                .filter(|carried| carried.id != target)
                .all(|carried| !carried.signals.contains(&signal)),
            "the old PDU still lists the moved signal"
        );
    }

    /// Two objects of one kind cannot share an ARXML name, and an empty one cannot be
    /// written at all, so a new object is refused rather than made un-writable.
    /// The point of adding matrix objects is that generation sees them, so this checks
    /// every kind reaches the interface model, and that a name a sibling already holds
    /// cannot be taken.
    #[test]
    fn each_kind_can_be_added_renamed_and_generated_from() {
        let mut project = project();
        let ecu = add_ecu(&mut project, "TrailerController").expect("a fresh name");
        let network = add_network(&mut project, "TrailerBus").expect("a fresh name");
        let frame =
            add_frame(&mut project, "TrailerStatus", network).expect("the network is there");
        let pdu = add_pdu(&mut project, "TrailerData").expect("a fresh name");
        let signal = add_signal(&mut project, "TrailerLamp", pdu, 0, 8).expect("the PDU is there");
        let group = add_group(&mut project, "TrailerLamps").expect("a fresh name");
        assert!(
            add_frame(&mut project, "Orphan", 777_777).is_none(),
            "no such network"
        );

        assert!(link_pdu_frame(&mut project, pdu, Some(frame)));
        assert!(set_pdu_ecus(&mut project, pdu, ecu, &[]));
        let before = project.model.elements.len();
        let report = model::apply_generation(&mut project);
        assert_eq!(
            project.model.elements.len(),
            before + 1,
            "the new signal must add one data element, and no other: {}",
            report.headline()
        );
        let made = project
            .model
            .elements
            .iter()
            .find(|element| element.source_signal == Some(signal))
            .expect("the new signal must produce a data element");
        let interface = project
            .model
            .interface(made.interface_id)
            .expect("its interface");
        assert_eq!(
            interface.name, "If_TrailerStatus",
            "a frame added to the matrix must group its signals the same way"
        );

        let sibling = project
            .comm
            .ecus
            .iter()
            .find(|other| other.id != ecu)
            .map(|other| other.name.clone())
            .expect("the sample has other ECUs");
        assert!(
            !rename(&mut project, Key::new(Kind::Ecu, ecu), &sibling),
            "two ECUs cannot answer to {sibling}"
        );
        assert_eq!(project.comm.ecu(ecu).unwrap().name, "TrailerController");
        assert!(rename(
            &mut project,
            Key::new(Kind::Ecu, ecu),
            "  TractorUnit  "
        ));
        assert_eq!(project.comm.ecu(ecu).unwrap().name, "TractorUnit");
        assert!(
            !rename(&mut project, Key::new(Kind::SignalGroup, group), " "),
            "an empty name cannot be written"
        );
        assert_eq!(
            project.comm.groups.len(),
            3,
            "the sample's two groups plus the new one"
        );
    }

    #[test]
    fn an_added_object_must_have_a_name_the_matrix_does_not_already_use() {
        let mut project = project();
        let taken = project.comm.pdus[0].name.clone();
        assert!(
            add_pdu(&mut project, &taken).is_none(),
            "a second PDU called {taken:?} must be refused"
        );
        assert!(
            add_pdu(&mut project, "   ").is_none(),
            "a PDU with no name must be refused"
        );
        assert_eq!(
            add_pdu(&mut project, " NewOne ").expect("a fresh name is accepted"),
            project
                .comm
                .pdus
                .iter()
                .map(|carried| carried.id)
                .max()
                .unwrap_or(0),
            "the accepted PDU must be the last one in the matrix"
        );
        assert_eq!(
            project
                .comm
                .pdus
                .last()
                .map(|carried| carried.name.as_str()),
            Some("NewOne"),
            "the name must be written without the padding"
        );
        assert_eq!(
            project
                .comm
                .pdus
                .iter()
                .filter(|carried| carried.name == taken)
                .count(),
            1,
            "the refused add must not have created a second {taken}"
        );
    }

    /// Deleting a signal is only half the story: the data element it produced must not
    /// go on claiming a signal the matrix no longer holds.
    #[test]
    fn a_deleted_signal_leaves_a_named_orphan_behind() {
        let mut project = project();
        let signal = project
            .model
            .elements
            .iter()
            .find_map(|element| element.source_signal)
            .expect("the sample maps signals into elements");
        let removal = delete(&mut project, Key::new(Kind::Signal, signal));
        assert!(!removal.is_nothing());
        assert!(
            removal.elements > 0,
            "the dialog must count the elements that lose their signal: {removal:?}"
        );
        let report = model::apply_generation(&mut project);
        let removed: Vec<&model::ReportLine> = report
            .lines
            .iter()
            .filter(|line| line.kind == model::ReportKind::Removed)
            .collect();
        assert!(
            !removed.is_empty()
                && removed
                    .iter()
                    .all(|line| line.reason.contains("no longer in the imported matrix")),
            "generation must name the element it drops with the signal: {:?}",
            removed.iter().map(|line| &line.reason).collect::<Vec<_>>()
        );
        assert!(
            project.model.elements.iter().all(|element| element
                .source_signal
                .is_none_or(|id| project.comm.signal(id).is_some())),
            "an element was left tracing to a signal the matrix no longer has"
        );
    }

    /// A delete frees an id, and the next object added takes the highest id back. If a
    /// tick list still holds the dead id, the new object is silently pre-ticked.
    #[test]
    fn a_deleted_object_frees_its_id_from_every_list_that_holds_ids() {
        let mut project = project();
        let ecu = project
            .comm
            .ecus
            .iter()
            .map(|other| other.id)
            .max()
            .expect("ECUs");
        let pdu = project
            .comm
            .pdus
            .iter()
            .map(|other| other.id)
            .max()
            .expect("PDUs");
        project.export_ecus = project.comm.ecus.iter().map(|other| other.id).collect();
        project.rules.excluded_pdus.push(pdu);

        delete(&mut project, Key::new(Kind::Ecu, ecu));
        delete(&mut project, Key::new(Kind::Pdu, pdu));
        assert!(
            !project.export_ecus.contains(&ecu),
            "a dead ECU is still ticked"
        );
        assert!(
            !project.rules.excluded_pdus.contains(&pdu),
            "a dead PDU is still excluded"
        );

        let again = add_ecu(&mut project, "ReusedSlot").expect("a fresh name");
        assert_eq!(again, ecu, "the freed id is handed out again");
        assert!(
            !project.export_ecus.contains(&again),
            "a brand new ECU must not inherit the tick list of the one it replaced"
        );
        let pdu_again = add_pdu(&mut project, "ReusedPdu").expect("a fresh name");
        assert_eq!(pdu_again, pdu);
        assert!(
            !project.rules.excluded_pdus.contains(&pdu_again),
            "a brand new PDU must not inherit the exclusions of the one it replaced"
        );
    }

    #[test]
    fn a_frame_and_its_pdu_agree_in_both_directions() {
        let mut project = project();
        let pdu = project.comm.pdus[0].id;
        let frame = project.comm.frames[0].id;
        assert!(link_pdu_frame(&mut project, pdu, Some(frame)));
        assert_eq!(project.comm.pdu(pdu).unwrap().frame, Some(frame));
        assert_eq!(project.comm.frame(frame).unwrap().pdu, pdu);
        // Moving the PDU to another frame must release the first one.
        let other = project.comm.frames[1].id;
        assert!(link_pdu_frame(&mut project, pdu, Some(other)));
        assert_eq!(
            project.comm.frame(frame).unwrap().pdu,
            u32::MAX,
            "the frame the PDU left still points at it"
        );
        assert!(link_pdu_frame(&mut project, pdu, None));
        assert!(project.comm.frames.iter().all(|f| f.pdu != pdu));
    }

    /// A new object is only worth having if generation sees it, so the form's create
    /// path is checked through to the interface model.
    #[test]
    fn a_new_signal_lands_in_its_pdu_and_generates() {
        let mut project = project();
        let pdu = project
            .comm
            .pdus
            .iter()
            .find(|pdu| !pdu.signals.is_empty())
            .map(|pdu| pdu.id)
            .expect("a PDU with signals");
        let id = create(
            &mut project,
            Kind::Signal,
            &MatrixEdit {
                name: Some("BrakeLamp".into()),
                pdu: Some(pdu),
                start_bit: Some(0),
                length: Some(1),
                ..Default::default()
            },
        )
        .expect("a fresh signal");
        assert!(project.comm.signal(id).is_some());
        assert!(
            project.comm.pdu(pdu).unwrap().signals.contains(&id),
            "the PDU must list the signal it now carries"
        );
        assert!(project.matrix_edited);
        model::apply_generation(&mut project);
        assert!(
            project
                .model
                .elements
                .iter()
                .any(|element| element.source_signal == Some(id)),
            "the new signal must produce a data element"
        );
    }

    #[test]
    fn an_edit_that_does_not_fit_is_refused_and_writes_nothing() {
        let mut project = project();
        let signal = project.comm.signals[0].clone();
        let error = apply_edit(
            &mut project,
            Key::new(Kind::Signal, signal.id),
            &MatrixEdit {
                start_bit: Some(60),
                length: Some(8),
                ..Default::default()
            },
        )
        .expect_err("8 bits at bit 60 cannot fit an 8-byte PDU");
        assert!(error.contains("do not fit"), "{error}");
        let after = project.comm.signal(signal.id).unwrap();
        assert_eq!(
            (after.start_bit, after.length),
            (signal.start_bit, signal.length),
            "the refused edit must leave the signal as it was"
        );
        assert!(!project.matrix_edited, "a refused edit is not an edit");
    }

    #[test]
    fn a_pdu_cannot_shrink_over_the_signals_it_carries() {
        let mut project = project();
        let pdu = project
            .comm
            .pdus
            .iter()
            .find(|pdu| {
                pdu.signals.iter().any(|id| {
                    project
                        .comm
                        .signal(*id)
                        .is_some_and(|signal| signal.start_bit + signal.length > 8)
                })
            })
            .cloned()
            .expect("the sample has a PDU whose signals need more than one byte");
        let error = apply_edit(
            &mut project,
            Key::new(Kind::Pdu, pdu.id),
            &MatrixEdit {
                length: Some(1),
                ..Default::default()
            },
        )
        .expect_err("one byte cannot hold signals that end past bit 8");
        assert!(error.contains("needs at least"), "{error}");
        assert_eq!(
            project.comm.pdu(pdu.id).unwrap().length,
            pdu.length,
            "the refused length must not be written"
        );
    }

    #[test]
    fn two_frames_on_one_network_cannot_share_a_can_identifier() {
        let mut project = project();
        let first = project
            .comm
            .frames
            .iter()
            .find(|frame| frame.can_id != 0)
            .cloned()
            .expect("a frame with an identifier");
        let second = project
            .comm
            .frames
            .iter()
            .find(|frame| frame.id != first.id && frame.network == first.network)
            .map(|frame| frame.id)
            .expect("two frames on one network");
        let error = apply_edit(
            &mut project,
            Key::new(Kind::Frame, second),
            &MatrixEdit {
                can_id: Some(first.can_id),
                ..Default::default()
            },
        )
        .expect_err("two frames on one network cannot answer to one identifier");
        assert!(error.contains("already used"), "{error}");
    }

    #[test]
    fn a_refused_create_leaves_no_object_behind() {
        let mut project = project();
        let count = project.comm.signals.len();
        let pdu = project.comm.pdus[0].id;
        let error = create(
            &mut project,
            Kind::Signal,
            &MatrixEdit {
                name: Some("TooWide".into()),
                pdu: Some(pdu),
                start_bit: Some(0),
                length: Some(65),
                ..Default::default()
            },
        )
        .expect_err("a 65-bit signal is not a thing");
        assert!(error.contains("1 to 64"), "{error}");
        assert_eq!(project.comm.signals.len(), count);
        assert!(
            !project
                .comm
                .signals
                .iter()
                .any(|signal| signal.name == "TooWide"),
            "the refused object must be rolled back, not left half-made"
        );
        assert!(!project.matrix_edited);
    }
}
