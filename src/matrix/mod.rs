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
    BaseTypeId, ByteOrder, Comm, Ecu, EcuId, Frame, FrameId, FramePduMappingId, IsignalId,
    IsignalPduMappingId, Kind, Network, NetworkId, Pdu, PduId, Project,
    SecureAuthenticationPropsId, SecureFreshnessPropsId, Signal, SignalGroup, SignalGroupId,
    SystemSignalId,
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
        Kind::Ecu => comm.ecus.iter().any(|e| taken(e.id.get(), &e.name)),
        Kind::Network => comm.networks.iter().any(|n| taken(n.id.get(), &n.name)),
        Kind::Frame => comm.frames.iter().any(|f| taken(f.id.get(), &f.name)),
        Kind::Pdu => comm.pdus.iter().any(|p| taken(p.id.get(), &p.name)),
        Kind::Signal => comm.signals.iter().any(|s| taken(s.id.get(), &s.name)),
        Kind::SignalGroup => comm.groups.iter().any(|g| taken(g.id.get(), &g.name)),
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
                .filter(|signal| comm.pdu_of(signal.id) == Some(PduId(key.id)))
                .map(|signal| signal.id.get()),
        ),
        _ => {}
    }
    // A signal can be named twice across frames; the copy follows the one deleted.
    let gone: BTreeSet<u32> = ids.iter().copied().collect();
    ids.extend(
        comm.signals
            .iter()
            .filter(|signal| {
                signal
                    .duplicate_of
                    .is_some_and(|dupe| gone.contains(&dupe.get()))
            })
            .map(|signal| signal.id.get()),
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
            .filter(|frame| frame.network == NetworkId(key.id))
            .count();
    }
    removal.elements = project
        .model
        .elements
        .iter()
        .filter(|element| {
            element
                .source_signal
                .is_some_and(|id| gone.contains(&id.get()))
        })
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
        Kind::Ecu => comm.ecus.retain(|ecu| ecu.id.get() != key.id),
        Kind::Network => comm.networks.retain(|network| network.id.get() != key.id),
        Kind::Frame => comm.frames.retain(|frame| frame.id.get() != key.id),
        Kind::Pdu => comm.pdus.retain(|pdu| pdu.id.get() != key.id),
        Kind::Signal => comm.signals.retain(|signal| signal.id.get() != key.id),
        Kind::SignalGroup => comm.groups.retain(|group| group.id.get() != key.id),
        _ => return Removal::empty(key.kind),
    }
    // The signals that lost their PDU above go with it; `repair` is the single place
    // that decides what an orphaned reference means, so the rule cannot drift.
    project.matrix_edited = true;
    removal.notes = repair(project);
    crate::model::prune_signal_range_diagnostics(project);
    project.touch();
    removal
}

/// Drop every reference that no longer points at an object, and name what lost one.
/// Runs after a delete and after any edit that moved an object between parents; a
/// signal whose PDU is gone goes with it, because nothing can reach a signal except
/// through the PDU that carries it.
pub fn repair(project: &mut Project) -> Vec<String> {
    let mut notes = vec![];
    let pdu_ids: BTreeSet<PduId> = project.comm.pdus.iter().map(|pdu| pdu.id).collect();
    let dangling: Vec<IsignalId> = project
        .comm
        .signals
        .iter()
        .filter(|signal| {
            project
                .comm
                .pdu_of(signal.id)
                .is_none_or(|pdu| !pdu_ids.contains(&pdu))
        })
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

    let ecu_ids: BTreeSet<EcuId> = project.comm.ecus.iter().map(|ecu| ecu.id).collect();
    let network_ids: BTreeSet<NetworkId> = project.comm.networks.iter().map(|n| n.id).collect();
    let frame_ids: BTreeSet<FrameId> = project.comm.frames.iter().map(|f| f.id).collect();
    let group_ids: BTreeSet<SignalGroupId> = project.comm.groups.iter().map(|g| g.id).collect();
    let signal_ids: BTreeSet<IsignalId> = project.comm.signals.iter().map(|s| s.id).collect();
    let base_type_ids: BTreeSet<BaseTypeId> =
        project.comm.base_types.iter().map(|b| b.id).collect();

    let comm = &mut project.comm;
    comm.ecu_network_relations.retain(|relation| {
        ecu_ids.contains(&relation.ecu) && network_ids.contains(&relation.network)
    });
    let mut contained_children = BTreeSet::new();
    let contained_before = comm.contained_pdu_mappings.len();
    comm.contained_pdu_mappings.retain(|mapping| {
        pdu_ids.contains(&mapping.container)
            && pdu_ids.contains(&mapping.pdu)
            && mapping.container != mapping.pdu
            && contained_children.insert(mapping.pdu)
    });
    if comm.contained_pdu_mappings.len() != contained_before {
        notes.push("a container reference no longer pointed at a PDU, so it was dropped".into());
    }
    let contained_ids: BTreeSet<PduId> = comm
        .contained_pdu_mappings
        .iter()
        .map(|mapping| mapping.pdu)
        .collect();
    let mut multiplexed_children = BTreeSet::new();
    let multiplexed_before = comm.multiplexed_pdu_parts.len();
    comm.multiplexed_pdu_parts.retain(|part| {
        pdu_ids.contains(&part.pdu)
            && pdu_ids.contains(&part.part)
            && part.pdu != part.part
            && multiplexed_children.insert(part.part)
    });
    if comm.multiplexed_pdu_parts.len() != multiplexed_before {
        notes.push("a multiplexed part no longer pointed at a PDU, so it was dropped".into());
    }
    let secured_before = comm.secured_pdu_payloads.len();
    comm.secured_pdu_payloads.retain(|mapping| {
        pdu_ids.contains(&mapping.secured)
            && pdu_ids.contains(&mapping.payload)
            && mapping.secured != mapping.payload
    });
    if comm.secured_pdu_payloads.len() != secured_before {
        notes.push(
            "a secured payload reference no longer pointed at a PDU, so it was dropped".into(),
        );
    }
    let used_auth: BTreeSet<SecureAuthenticationPropsId> = comm
        .pdus
        .iter()
        .filter_map(|pdu| pdu.secured.as_ref())
        .filter_map(|secured| secured.authentication_props)
        .collect();
    comm.secure_authentication_props
        .retain(|props| used_auth.contains(&props.id));
    let used_freshness: BTreeSet<SecureFreshnessPropsId> = comm
        .pdus
        .iter()
        .filter_map(|pdu| pdu.secured.as_ref())
        .filter_map(|secured| secured.freshness_props)
        .collect();
    comm.secure_freshness_props
        .retain(|props| used_freshness.contains(&props.id));
    let multiplexed_part_ids: BTreeSet<PduId> = comm
        .multiplexed_pdu_parts
        .iter()
        .map(|part| part.part)
        .collect();
    for frame in &mut comm.frames {
        if !frame.network.is_none() && !network_ids.contains(&frame.network) {
            notes.push(format!(
                "frame {} no longer belongs to a network",
                frame.name
            ));
            frame.network = NetworkId::NONE;
        }
    }
    comm.frame_ecu_relations
        .retain(|relation| frame_ids.contains(&relation.frame) && ecu_ids.contains(&relation.ecu));
    comm.pdu_ecu_relations
        .retain(|relation| pdu_ids.contains(&relation.pdu) && ecu_ids.contains(&relation.ecu));
    comm.signal_ecu_relations.retain(|relation| {
        signal_ids.contains(&relation.isignal) && ecu_ids.contains(&relation.ecu)
    });
    comm.signal_group_ecu_relations
        .retain(|relation| group_ids.contains(&relation.group) && ecu_ids.contains(&relation.ecu));
    let mut dropped_frame_mappings = vec![];
    comm.frame_pdu_mappings.retain(|mapping| {
        let keep = frame_ids.contains(&mapping.frame)
            && pdu_ids.contains(&mapping.pdu)
            && !contained_ids.contains(&mapping.pdu)
            && !multiplexed_part_ids.contains(&mapping.pdu);
        if !keep {
            dropped_frame_mappings.push(mapping.pdu);
        }
        keep
    });
    for pdu_id in dropped_frame_mappings {
        let name = comm
            .pdu(pdu_id)
            .map(|pdu| pdu.name.clone())
            .unwrap_or_else(|| format!("#{pdu_id}"));
        notes.push(format!("PDU {name} lost its frame mapping"));
    }
    comm.isignal_pdu_mappings
        .retain(|mapping| signal_ids.contains(&mapping.isignal) && pdu_ids.contains(&mapping.pdu));
    comm.signal_group_members
        .retain(|member| signal_ids.contains(&member.isignal));
    for signal in &mut comm.signals {
        if signal
            .base_type
            .is_some_and(|id| !base_type_ids.contains(&id))
        {
            notes.push(format!(
                "signal {} no longer points at a base type",
                signal.name
            ));
            signal.base_type = None;
        }
    }
    for pdu in &mut comm.pdus {
        if let Some(selector) = &mut pdu.selector
            && selector
                .signal
                .is_some_and(|signal| !signal_ids.contains(&signal))
        {
            notes.push(format!(
                "multiplexed PDU {} no longer points at a selector signal",
                pdu.name
            ));
            selector.signal = None;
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
    let system_ids: BTreeSet<SystemSignalId> =
        comm.system_signals.iter().map(|system| system.id).collect();
    for signal in &mut comm.signals {
        if signal
            .system_signal
            .is_some_and(|id| !system_ids.contains(&id))
        {
            signal.system_signal = None;
        }
    }
    let used_systems: BTreeSet<SystemSignalId> = comm
        .signals
        .iter()
        .filter_map(|signal| signal.system_signal)
        .collect();
    comm.system_signals
        .retain(|system| used_systems.contains(&system.id));

    let gateway_before = comm.gateway_routes.len();
    comm.gateway_routes.retain(|route| {
        ecu_ids.contains(&route.gateway)
            && network_ids.contains(&route.source_network)
            && network_ids.contains(&route.target_network)
            && pdu_ids.contains(&route.source_pdu)
            && pdu_ids.contains(&route.target_pdu)
    });
    if comm.gateway_routes.len() != gateway_before {
        notes.push(
            "a gateway route no longer pointed at an ECU, network or PDU, so it was dropped".into(),
        );
    }

    project
        .rules
        .excluded_pdus
        .retain(|id| pdu_ids.contains(id));
    project.export_ecus.retain(|id| ecu_ids.contains(id));
    // A recorded source name belongs to the object that held it. Once the object is
    // gone the entry would attach itself to whatever takes its id next.
    project.matrix_origin.retain(|(kind, id, _)| match kind {
        Kind::Ecu => ecu_ids.contains(&EcuId(*id)),
        Kind::Network => network_ids.contains(&NetworkId(*id)),
        Kind::Frame => frame_ids.contains(&FrameId(*id)),
        Kind::Pdu => pdu_ids.contains(&PduId(*id)),
        Kind::Signal => signal_ids.contains(&IsignalId(*id)),
        Kind::SignalGroup => group_ids.contains(&SignalGroupId(*id)),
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
    let id = next_id(&project.comm.ecus, |ecu| ecu.id.get());
    project.comm.ecus.push(Ecu {
        id: EcuId(id),
        name: name.trim().to_string(),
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
    let id = next_id(&project.comm.networks, |network| network.id.get());
    project.comm.networks.push(Network {
        id: NetworkId(id),
        name: name.trim().to_string(),
        cluster: name.trim().to_string(),
        medium: "CAN".into(),
        can_fd: false,
        data_rate: None,
        vlans: vec![],
        physical_layer: None,
        flexray: None,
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
    let id = next_id(&project.comm.frames, |frame| frame.id.get());
    let flexray = project
        .comm
        .network(network)
        .filter(|network| network.medium.eq_ignore_ascii_case("FlexRay"))
        .map(|network| crate::model::FlexRayFrame {
            slot_id: 1,
            base_cycle: 0,
            cycle_repetition: 1,
            channel: network
                .flexray
                .as_ref()
                .map(|cluster| cluster.channels)
                .unwrap_or_default(),
            payload_preamble: false,
            message_id: None,
        });
    project.comm.frames.push(Frame {
        id: FrameId(id),
        name: name.trim().to_string(),
        can_id: 0,
        network: NetworkId(network),
        length: flexray
            .as_ref()
            .and_then(|_| project.comm.network(network))
            .and_then(|network| network.flexray.as_ref())
            .map(|cluster| u32::from(cluster.payload_length_static) * 2)
            .unwrap_or(8),
        cycle_ms: None,
        extended: false,
        can_fd: false,
        ethernet: None,
        flexray,
        vlan_id: None,
    });
    project.matrix_edited = true;
    project.touch();
    Some(id)
}

pub fn add_pdu(project: &mut Project, name: &str) -> Option<u32> {
    if !usable_name(&project.comm, Kind::Pdu, name) {
        return None;
    }
    let id = next_id(&project.comm.pdus, |pdu| pdu.id.get());
    project.comm.pdus.push(Pdu {
        id: PduId(id),
        name: name.trim().to_string(),
        length: 8,
        kind: Default::default(),
        header_type: Default::default(),
        selector: None,
        secured: None,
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
    let id = next_id(&project.comm.signals, |signal| signal.id.get());
    project.comm.signals.push(Signal {
        id: IsignalId(id),
        name: name.trim().to_string(),
        system_signal: None,
        length,
        init_value: None,
        signed: false,
        factor: 1.0,
        offset: 0.0,
        min: None,
        max: None,
        min_open: false,
        max_open: false,
        unit: None,
        compu_method: None,
        values: vec![],
        base_type: None,
        structured_type: None,
        comment: None,
        duplicate_of: None,
    });
    project
        .comm
        .isignal_pdu_mappings
        .push(crate::model::IsignalPduMapping {
            id: IsignalPduMappingId(project.comm.isignal_pdu_mappings.len() as u32),
            isignal: IsignalId(id),
            pdu: PduId(pdu),
            start_bit,
            byte_order: ByteOrder::default(),
            update_bit: None,
        });
    project.matrix_edited = true;
    project.touch();
    Some(id)
}

pub fn add_group(project: &mut Project, name: &str) -> Option<u32> {
    if !usable_name(&project.comm, Kind::SignalGroup, name) {
        return None;
    }
    let id = next_id(&project.comm.groups, |group| group.id.get());
    project.comm.groups.push(SignalGroup {
        id: SignalGroupId(id),
        name: name.trim().to_string(),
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
    if let Some(mapping) = project.comm.isignal_pdu_mapping_mut(signal) {
        mapping.pdu = PduId(pdu);
    }
    let _ = old;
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
        .retain(|mapping| mapping.pdu != PduId(pdu));
    if let Some(frame_id) = frame {
        let mapping_id = FramePduMappingId(project.comm.frame_pdu_mappings.len() as u32);
        project
            .comm
            .frame_pdu_mappings
            .push(crate::model::FramePduMapping {
                id: mapping_id,
                frame: FrameId(frame_id),
                pdu: PduId(pdu),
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
    let ecu_ids: BTreeSet<EcuId> = project.comm.ecus.iter().map(|ecu| ecu.id).collect();
    if project.comm.pdu(pdu).is_none()
        || (sender != u32::MAX && !ecu_ids.contains(&EcuId(sender)))
        || receivers.iter().any(|id| !ecu_ids.contains(&EcuId(*id)))
        || (sender != u32::MAX && receivers.contains(&sender))
    {
        return false;
    }
    project.comm.replace_pdu_ecus(
        PduId(pdu),
        &(sender != u32::MAX)
            .then_some(vec![EcuId(sender)])
            .unwrap_or_default(),
        &receivers.iter().map(|id| EcuId(*id)).collect::<Vec<_>>(),
    );
    project.matrix_edited = true;
    project.touch();
    true
}

mod edit;
mod gateway;
mod soad;
mod someip;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub use edit::{ContainedPduEdit, EcuVlanConfigEdit, MultiplexedPartEdit, SecuredPduEdit};
pub use edit::{MatrixEdit, apply_edit, create};
#[cfg(test)]
pub use gateway::GatewaySignalEdit;
pub use gateway::{GatewayEdit, delete_gateway, save_gateway};
pub use soad::{
    SoAdBundleEdit, SoAdRouteEdit, SoAdSocketEdit, delete_bundle, delete_routing_group,
    delete_socket, rename_routing_group, save_bundle, save_socket,
};
#[cfg(test)]
pub use someip::{
    SomeIpArgumentEdit, SomeIpConsumerEdit, SomeIpEventEdit, SomeIpEventGroupEdit, SomeIpFieldEdit,
    SomeIpMethodEdit, SomeIpSdConfigEdit,
};
pub use someip::{SomeIpServiceEdit, delete_service, save_service};
