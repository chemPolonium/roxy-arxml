//! Appending another ARXML extract to the project that is already open.
//!
//! The current project is authoritative: its objects, hand edits and
//! relationships are never rewritten. The appended files contribute the
//! objects the current matrix does not have yet. References from those new
//! objects to existing ones are resolved through the parse of all source files
//! together, then remapped onto the current ids.

use std::collections::{HashMap, HashSet};

use crate::arxml::Import;
use crate::model::*;

const MAIN_KINDS: [Kind; 6] = [
    Kind::Ecu,
    Kind::Network,
    Kind::Frame,
    Kind::Pdu,
    Kind::Signal,
    Kind::SignalGroup,
];

#[derive(Clone, Debug, Default)]
pub struct AppendCounts {
    pub ecus: usize,
    pub networks: usize,
    pub frames: usize,
    pub pdus: usize,
    pub signals: usize,
    pub groups: usize,
    pub base_types: usize,
    pub units: usize,
    pub compu_methods: usize,
    pub system_signals: usize,
    pub socket_addresses: usize,
    pub soad_bundles: usize,
}

impl AppendCounts {
    pub fn objects(&self) -> usize {
        self.ecus
            + self.networks
            + self.frames
            + self.pdus
            + self.signals
            + self.groups
            + self.base_types
            + self.units
            + self.compu_methods
            + self.system_signals
            + self.socket_addresses
            + self.soad_bundles
    }
}

#[derive(Clone, Debug, Default)]
pub struct AppendReport {
    pub counts: AppendCounts,
}

impl AppendReport {
    pub fn headline(&self) -> String {
        let counts = &self.counts;
        let soad = if counts.socket_addresses > 0 || counts.soad_bundles > 0 {
            format!(
                " {} SocketAddress(es), {} SoAd bundle(s).",
                counts.socket_addresses, counts.soad_bundles
            )
        } else {
            String::new()
        };
        format!(
            "Added {} object(s): {} ECU(s), {} network(s), {} frame(s), {} PDU(s), {} signal(s), {} group(s).{soad}",
            counts.objects(),
            counts.ecus,
            counts.networks,
            counts.frames,
            counts.pdus,
            counts.signals,
            counts.groups,
        )
    }
}

fn ids_of(comm: &Comm, kind: Kind) -> Vec<u32> {
    match kind {
        Kind::Ecu => comm.ecus.iter().map(|item| item.id.get()).collect(),
        Kind::Network => comm.networks.iter().map(|item| item.id.get()).collect(),
        Kind::Frame => comm.frames.iter().map(|item| item.id.get()).collect(),
        Kind::Pdu => comm.pdus.iter().map(|item| item.id.get()).collect(),
        Kind::Signal => comm.signals.iter().map(|item| item.id.get()).collect(),
        Kind::SignalGroup => comm.groups.iter().map(|item| item.id.get()).collect(),
        _ => vec![],
    }
}

fn name_of(comm: &Comm, key: Key) -> Option<&str> {
    match key.kind {
        Kind::Ecu => comm.ecu(key.id).map(|item| item.name.as_str()),
        Kind::Network => comm.network(key.id).map(|item| item.name.as_str()),
        Kind::Frame => comm.frame(key.id).map(|item| item.name.as_str()),
        Kind::Pdu => comm.pdu(key.id).map(|item| item.name.as_str()),
        Kind::Signal => comm.signal(key.id).map(|item| item.name.as_str()),
        Kind::SignalGroup => comm.group(key.id).map(|item| item.name.as_str()),
        _ => None,
    }
}

fn exists(comm: &Comm, key: Key) -> bool {
    match key.kind {
        Kind::Ecu => comm.ecu(key.id).is_some(),
        Kind::Network => comm.network(key.id).is_some(),
        Kind::Frame => comm.frame(key.id).is_some(),
        Kind::Pdu => comm.pdu(key.id).is_some(),
        Kind::Signal => comm.signal(key.id).is_some(),
        Kind::SignalGroup => comm.group(key.id).is_some(),
        _ => false,
    }
}

fn next_id<T>(items: impl Iterator<Item = T>, get: impl Fn(T) -> u32) -> u32 {
    items.map(get).max().map(|high| high + 1).unwrap_or(0)
}

fn current_id(mapped: &HashMap<Key, Key>, kind: Kind, id: u32) -> Option<u32> {
    mapped.get(&Key::new(kind, id)).map(|key| key.id)
}

fn is_new(new_keys: &HashSet<Key>, kind: Kind, id: u32) -> bool {
    new_keys.contains(&Key::new(kind, id))
}

/// Merge the objects of a fresh parse of all sources into the current project.
pub fn append(project: &mut Project, imported: &Import) -> AppendReport {
    let mut report = AppendReport::default();
    let current_paths: HashMap<String, Key> = project
        .provenance
        .iter()
        .map(|(key, (_, path))| (path.clone(), *key))
        .collect();
    let mut names: HashMap<(Kind, String), Key> = HashMap::new();
    for kind in MAIN_KINDS {
        for id in ids_of(&project.comm, kind) {
            let key = Key::new(kind, id);
            if let Some(name) = name_of(&project.comm, key) {
                names.insert((kind, name.to_string()), key);
            }
        }
    }

    let mut next: HashMap<Kind, u32> = MAIN_KINDS
        .iter()
        .map(|kind| {
            (
                *kind,
                next_id(ids_of(&project.comm, *kind).into_iter(), |id| id),
            )
        })
        .collect();
    let mut mapped: HashMap<Key, Key> = HashMap::new();
    let mut new_keys: HashSet<Key> = HashSet::new();
    for kind in MAIN_KINDS {
        for fresh_id in ids_of(&imported.comm, kind) {
            let fresh_key = Key::new(kind, fresh_id);
            let fresh_name = name_of(&imported.comm, fresh_key)
                .unwrap_or_default()
                .to_string();
            let path = imported
                .provenance
                .get(&fresh_key)
                .map(|(_, path)| path.clone());
            if let Some(path) = &path
                && let Some(current) = current_paths.get(path)
            {
                // The path came from a source that is already open. If its
                // object was deleted on purpose, do not bring it back.
                if current.kind == kind && exists(&project.comm, *current) {
                    mapped.insert(fresh_key, *current);
                }
                continue;
            }
            if let Some(current) = names.get(&(kind, fresh_name)) {
                mapped.insert(fresh_key, *current);
                continue;
            }
            let current_id = next.entry(kind).or_insert(0);
            let current_key = Key::new(kind, *current_id);
            *current_id += 1;
            mapped.insert(fresh_key, current_key);
            new_keys.insert(fresh_key);
        }
    }

    merge_catalogs(project, imported, &mut report);

    // Main objects: only the ones that have no current counterpart are copied.
    for ecu in &imported.comm.ecus {
        let fresh = Key::new(Kind::Ecu, ecu.id.get());
        if !is_new(&new_keys, Kind::Ecu, ecu.id.get()) {
            continue;
        }
        let Some(current) = mapped.get(&fresh) else {
            continue;
        };
        project.comm.ecus.push(Ecu {
            id: EcuId(current.id),
            name: ecu.name.clone(),
            ethernet_mac: ecu.ethernet_mac.clone(),
        });
        report.counts.ecus += 1;
    }
    for network in &imported.comm.networks {
        let fresh = Key::new(Kind::Network, network.id.get());
        if !is_new(&new_keys, Kind::Network, network.id.get()) {
            continue;
        }
        let Some(current) = mapped.get(&fresh) else {
            continue;
        };
        let mut copy = network.clone();
        copy.id = NetworkId(current.id);
        project.comm.networks.push(copy);
        report.counts.networks += 1;
    }
    for frame in &imported.comm.frames {
        let fresh = Key::new(Kind::Frame, frame.id.get());
        if !is_new(&new_keys, Kind::Frame, frame.id.get()) {
            continue;
        }
        let Some(current) = mapped.get(&fresh) else {
            continue;
        };
        let Some(network) = current_id(&mapped, Kind::Network, frame.network.get()) else {
            continue;
        };
        let mut copy = frame.clone();
        copy.id = FrameId(current.id);
        copy.network = NetworkId(network);
        project.comm.frames.push(copy);
        report.counts.frames += 1;
    }
    for pdu in &imported.comm.pdus {
        let fresh = Key::new(Kind::Pdu, pdu.id.get());
        if !is_new(&new_keys, Kind::Pdu, pdu.id.get()) {
            continue;
        }
        let Some(current) = mapped.get(&fresh) else {
            continue;
        };
        let mut copy = pdu.clone();
        copy.id = PduId(current.id);
        if let Some(selector) = &mut copy.selector {
            selector.signal = selector
                .signal
                .and_then(|id| current_id(&mapped, Kind::Signal, id.get()).map(IsignalId));
        }
        if let Some(secured) = &mut copy.secured {
            secured.authentication_props = secured.authentication_props.and_then(|id| {
                imported
                    .comm
                    .secure_authentication(id)
                    .and_then(|props| {
                        project
                            .comm
                            .secure_authentication_props
                            .iter()
                            .find(|item| item.name == props.name)
                    })
                    .map(|props| props.id)
            });
            secured.freshness_props = secured.freshness_props.and_then(|id| {
                imported
                    .comm
                    .secure_freshness(id)
                    .and_then(|props| {
                        project
                            .comm
                            .secure_freshness_props
                            .iter()
                            .find(|item| item.name == props.name)
                    })
                    .map(|props| props.id)
            });
        }
        project.comm.pdus.push(copy);
        report.counts.pdus += 1;
    }
    for signal in &imported.comm.signals {
        let fresh = Key::new(Kind::Signal, signal.id.get());
        if !is_new(&new_keys, Kind::Signal, signal.id.get()) {
            continue;
        }
        let Some(current) = mapped.get(&fresh) else {
            continue;
        };
        let mut copy = signal.clone();
        copy.id = IsignalId(current.id);
        copy.system_signal = signal.system_signal.and_then(|id| {
            imported
                .comm
                .system_signal(id)
                .and_then(|system| project.comm.system_signal_by_name(&system.name))
                .map(|system| system.id)
        });
        copy.base_type = signal.base_type.and_then(|id| {
            imported
                .comm
                .base_type(id)
                .and_then(|base| project.comm.base_type_by_name(&base.name))
                .map(|base| base.id)
        });
        copy.compu_method = signal.compu_method.and_then(|id| {
            imported
                .comm
                .compu_methods
                .iter()
                .find(|method| method.id == id)
                .and_then(|method| {
                    project
                        .comm
                        .compu_methods
                        .iter()
                        .find(|item| item.name == method.name)
                })
                .map(|method| method.id)
        });
        copy.duplicate_of = signal
            .duplicate_of
            .and_then(|id| current_id(&mapped, Kind::Signal, id.get()).map(IsignalId));
        project.comm.signals.push(copy);
        report.counts.signals += 1;
    }
    for group in &imported.comm.groups {
        let fresh = Key::new(Kind::SignalGroup, group.id.get());
        if !is_new(&new_keys, Kind::SignalGroup, group.id.get()) {
            continue;
        }
        let Some(current) = mapped.get(&fresh) else {
            continue;
        };
        project.comm.groups.push(SignalGroup {
            id: SignalGroupId(current.id),
            name: group.name.clone(),
        });
        report.counts.groups += 1;
    }

    merge_soad(project, imported, &mapped, &mut report);
    append_associations(project, imported, &mapped, &new_keys);

    for (fresh, current) in &mapped {
        if !new_keys.contains(fresh) {
            continue;
        }
        if let Some((file, path)) = imported.provenance.get(fresh) {
            project
                .provenance
                .insert(*current, (file.clone(), path.clone()));
        }
    }
    project.dirty = true;
    project.stage = Stage::Imported;
    project.generation = None;
    project.export_report = None;
    project.matrix_report = None;
    project.last_export = None;
    project.touch();
    report
}

/// SocketAddress and SoAd bundles reference objects by id, so their references
/// are remapped onto the current matrix the same way frames and PDUs are.
fn merge_soad(
    project: &mut Project,
    imported: &Import,
    mapped: &HashMap<Key, Key>,
    report: &mut AppendReport,
) {
    let mut sockets: HashMap<SocketAddressId, SocketAddressId> = HashMap::new();
    let mut next_socket = next_id(project.comm.socket_addresses.iter(), |socket| {
        socket.id.get()
    });
    for socket in &imported.comm.socket_addresses {
        if let Some(existing) = project
            .comm
            .socket_addresses
            .iter()
            .find(|item| item.name == socket.name)
        {
            sockets.insert(socket.id, existing.id);
            continue;
        }
        let id = SocketAddressId(next_socket);
        next_socket += 1;
        let mut copy = socket.clone();
        copy.id = id;
        copy.network = socket
            .network
            .and_then(|id| current_id(mapped, Kind::Network, id.get()).map(NetworkId));
        copy.ecu = socket
            .ecu
            .and_then(|id| current_id(mapped, Kind::Ecu, id.get()).map(EcuId));
        project.comm.socket_addresses.push(copy);
        sockets.insert(socket.id, id);
        report.counts.socket_addresses += 1;
    }

    let mut next_bundle = next_id(project.comm.soad_bundles.iter(), |bundle| bundle.id.get());
    for bundle in &imported.comm.soad_bundles {
        if project
            .comm
            .soad_bundles
            .iter()
            .any(|item| item.name == bundle.name)
        {
            continue;
        }
        let id = SoAdBundleId(next_bundle);
        next_bundle += 1;
        let mut routes = vec![];
        for route in &bundle.pdus {
            let Some(pdu) = current_id(mapped, Kind::Pdu, route.pdu.get()) else {
                continue;
            };
            let mut copy = route.clone();
            copy.pdu = PduId(pdu);
            routes.push(copy);
        }
        project.comm.soad_bundles.push(SoAdBundle {
            id,
            name: bundle.name.clone(),
            network: bundle
                .network
                .and_then(|id| current_id(mapped, Kind::Network, id.get()).map(NetworkId)),
            vlan_id: bundle.vlan_id,
            client: bundle.client.and_then(|id| sockets.get(&id).copied()),
            server: bundle.server.and_then(|id| sockets.get(&id).copied()),
            pdus: routes,
        });
        report.counts.soad_bundles += 1;
    }
}

fn merge_catalogs(project: &mut Project, imported: &Import, report: &mut AppendReport) {
    let mut unit_map: HashMap<UnitId, UnitId> = HashMap::new();
    let mut next_unit = next_id(project.comm.units.iter(), |unit| unit.id.get());
    for unit in &imported.comm.units {
        if let Some(existing) = project.comm.units.iter().find(|item| {
            item.short_name == unit.short_name || item.display_name == unit.display_name
        }) {
            unit_map.insert(unit.id, existing.id);
            continue;
        }
        let id = UnitId(next_unit);
        next_unit += 1;
        let mut copy = unit.clone();
        copy.id = id;
        project.comm.units.push(copy);
        unit_map.insert(unit.id, id);
        report.counts.units += 1;
    }

    let mut next_compu = next_id(project.comm.compu_methods.iter(), |method| method.id.get());
    for method in &imported.comm.compu_methods {
        if project
            .comm
            .compu_methods
            .iter()
            .any(|item| item.name == method.name)
        {
            continue;
        }
        let id = CompuMethodId(next_compu);
        next_compu += 1;
        let mut copy = method.clone();
        copy.id = id;
        copy.unit = method.unit.and_then(|unit| unit_map.get(&unit).copied());
        project.comm.compu_methods.push(copy);
        report.counts.compu_methods += 1;
    }

    let mut next_base = next_id(project.comm.base_types.iter(), |base| base.id.get());
    for base in &imported.comm.base_types {
        if project
            .comm
            .base_types
            .iter()
            .any(|item| item.name == base.name)
        {
            continue;
        }
        let id = BaseTypeId(next_base);
        next_base += 1;
        let mut copy = base.clone();
        copy.id = id;
        project.comm.base_types.push(copy);
        report.counts.base_types += 1;
    }

    let mut next_system = next_id(project.comm.system_signals.iter(), |system| system.id.get());
    for system in &imported.comm.system_signals {
        if project.comm.system_signal_by_name(&system.name).is_some() {
            continue;
        }
        let id = SystemSignalId(next_system);
        next_system += 1;
        project.comm.system_signals.push(SystemSignal {
            id,
            name: system.name.clone(),
        });
        report.counts.system_signals += 1;
    }

    for props in &imported.comm.secure_authentication_props {
        if project
            .comm
            .secure_authentication_props
            .iter()
            .any(|item| item.name == props.name)
        {
            continue;
        }
        let id = SecureAuthenticationPropsId(
            project
                .comm
                .secure_authentication_props
                .iter()
                .map(|item| item.id.get())
                .max()
                .map(|high| high + 1)
                .unwrap_or(0),
        );
        let mut copy = props.clone();
        copy.id = id;
        project.comm.secure_authentication_props.push(copy);
    }
    for props in &imported.comm.secure_freshness_props {
        if project
            .comm
            .secure_freshness_props
            .iter()
            .any(|item| item.name == props.name)
        {
            continue;
        }
        let id = SecureFreshnessPropsId(
            project
                .comm
                .secure_freshness_props
                .iter()
                .map(|item| item.id.get())
                .max()
                .map(|high| high + 1)
                .unwrap_or(0),
        );
        let mut copy = props.clone();
        copy.id = id;
        project.comm.secure_freshness_props.push(copy);
    }
}

fn append_associations(
    project: &mut Project,
    imported: &Import,
    mapped: &HashMap<Key, Key>,
    new_keys: &HashSet<Key>,
) {
    let mut mapping_id = next_id(project.comm.frame_pdu_mappings.iter(), |item| item.id.get());
    for mapping in &imported.comm.frame_pdu_mappings {
        let (Some(frame), Some(pdu)) = (
            current_id(mapped, Kind::Frame, mapping.frame.get()),
            current_id(mapped, Kind::Pdu, mapping.pdu.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Frame, mapping.frame.get())
            && !is_new(new_keys, Kind::Pdu, mapping.pdu.get())
        {
            continue;
        }
        if project
            .comm
            .frame_pdu_mappings
            .iter()
            .any(|item| item.frame.get() == frame || item.pdu.get() == pdu)
        {
            continue;
        }
        project.comm.frame_pdu_mappings.push(FramePduMapping {
            id: FramePduMappingId(mapping_id),
            frame: FrameId(frame),
            pdu: PduId(pdu),
            start_position: mapping.start_position,
            byte_order: mapping.byte_order,
        });
        mapping_id += 1;
    }

    let mut signal_mapping_id = next_id(project.comm.isignal_pdu_mappings.iter(), |item| {
        item.id.get()
    });
    for mapping in &imported.comm.isignal_pdu_mappings {
        let (Some(signal), Some(pdu)) = (
            current_id(mapped, Kind::Signal, mapping.isignal.get()),
            current_id(mapped, Kind::Pdu, mapping.pdu.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Signal, mapping.isignal.get())
            && !is_new(new_keys, Kind::Pdu, mapping.pdu.get())
        {
            continue;
        }
        if project
            .comm
            .isignal_pdu_mappings
            .iter()
            .any(|item| item.isignal.get() == signal)
        {
            continue;
        }
        project.comm.isignal_pdu_mappings.push(IsignalPduMapping {
            id: IsignalPduMappingId(signal_mapping_id),
            isignal: IsignalId(signal),
            pdu: PduId(pdu),
            start_bit: mapping.start_bit,
            byte_order: mapping.byte_order,
            update_bit: mapping.update_bit,
        });
        signal_mapping_id += 1;
    }

    let mut contained_id = next_id(project.comm.contained_pdu_mappings.iter(), |item| {
        item.id.get()
    });
    for mapping in &imported.comm.contained_pdu_mappings {
        let (Some(container), Some(pdu)) = (
            current_id(mapped, Kind::Pdu, mapping.container.get()),
            current_id(mapped, Kind::Pdu, mapping.pdu.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Pdu, mapping.container.get())
            && !is_new(new_keys, Kind::Pdu, mapping.pdu.get())
        {
            continue;
        }
        if project
            .comm
            .contained_pdu_mappings
            .iter()
            .any(|item| item.pdu.get() == pdu)
        {
            continue;
        }
        project
            .comm
            .contained_pdu_mappings
            .push(ContainedPduMapping {
                id: ContainedPduMappingId(contained_id),
                container: PduId(container),
                pdu: PduId(pdu),
                header_id: mapping.header_id,
                offset: mapping.offset,
            });
        contained_id += 1;
    }

    let mut mux_id = next_id(project.comm.multiplexed_pdu_parts.iter(), |item| {
        item.id.get()
    });
    for part in &imported.comm.multiplexed_pdu_parts {
        let (Some(parent), Some(child)) = (
            current_id(mapped, Kind::Pdu, part.pdu.get()),
            current_id(mapped, Kind::Pdu, part.part.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Pdu, part.pdu.get())
            && !is_new(new_keys, Kind::Pdu, part.part.get())
        {
            continue;
        }
        if project
            .comm
            .multiplexed_pdu_parts
            .iter()
            .any(|item| item.part.get() == child)
        {
            continue;
        }
        project.comm.multiplexed_pdu_parts.push(MultiplexedPduPart {
            id: MultiplexedPduPartId(mux_id),
            pdu: PduId(parent),
            part: PduId(child),
            selector_code: part.selector_code,
            initial: part.initial,
        });
        mux_id += 1;
    }

    let mut secured_id = next_id(project.comm.secured_pdu_payloads.iter(), |item| {
        item.id.get()
    });
    for payload in &imported.comm.secured_pdu_payloads {
        let (Some(secured), Some(pdu)) = (
            current_id(mapped, Kind::Pdu, payload.secured.get()),
            current_id(mapped, Kind::Pdu, payload.payload.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Pdu, payload.secured.get())
            && !is_new(new_keys, Kind::Pdu, payload.payload.get())
        {
            continue;
        }
        if project.comm.secured_payload(PduId(secured)).is_some()
            || project.comm.secured_parent(PduId(pdu)).is_some()
        {
            continue;
        }
        project.comm.secured_pdu_payloads.push(SecuredPduPayload {
            id: SecuredPduPayloadId(secured_id),
            secured: PduId(secured),
            payload: PduId(pdu),
        });
        secured_id += 1;
    }

    let mut network_relation_id = next_id(project.comm.ecu_network_relations.iter(), |item| {
        item.id.get()
    });
    for relation in &imported.comm.ecu_network_relations {
        let (Some(ecu), Some(network)) = (
            current_id(mapped, Kind::Ecu, relation.ecu.get()),
            current_id(mapped, Kind::Network, relation.network.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Ecu, relation.ecu.get())
            && !is_new(new_keys, Kind::Network, relation.network.get())
        {
            continue;
        }
        if project
            .comm
            .ecu_network_relations
            .iter()
            .any(|item| item.ecu.get() == ecu && item.network.get() == network)
        {
            continue;
        }
        project.comm.ecu_network_relations.push(EcuNetworkRelation {
            id: EcuNetworkRelationId(network_relation_id),
            ecu: EcuId(ecu),
            network: NetworkId(network),
            connector_type: relation.connector_type,
            default_vlan: relation.default_vlan,
        });
        network_relation_id += 1;
    }

    let mut vlan_id = next_id(project.comm.ecu_vlan_memberships.iter(), |item| {
        item.id.get()
    });
    for membership in &imported.comm.ecu_vlan_memberships {
        let (Some(ecu), Some(network)) = (
            current_id(mapped, Kind::Ecu, membership.ecu.get()),
            current_id(mapped, Kind::Network, membership.network.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Ecu, membership.ecu.get())
            && !is_new(new_keys, Kind::Network, membership.network.get())
        {
            continue;
        }
        if project.comm.ecu_vlan_memberships.iter().any(|item| {
            item.ecu.get() == ecu && item.network.get() == network && item.vlan == membership.vlan
        }) {
            continue;
        }
        project.comm.ecu_vlan_memberships.push(EcuVlanMembership {
            id: EcuVlanMembershipId(vlan_id),
            ecu: EcuId(ecu),
            network: NetworkId(network),
            vlan: membership.vlan,
        });
        vlan_id += 1;
    }

    let mut frame_relation_id = next_id(project.comm.frame_ecu_relations.iter(), |item| {
        item.id.get()
    });
    for relation in &imported.comm.frame_ecu_relations {
        let (Some(frame), Some(ecu)) = (
            current_id(mapped, Kind::Frame, relation.frame.get()),
            current_id(mapped, Kind::Ecu, relation.ecu.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Frame, relation.frame.get())
            && !is_new(new_keys, Kind::Ecu, relation.ecu.get())
        {
            continue;
        }
        if project.comm.frame_ecu_relations.iter().any(|item| {
            item.frame.get() == frame && item.ecu.get() == ecu && item.role == relation.role
        }) {
            continue;
        }
        project.comm.frame_ecu_relations.push(FrameEcuRelation {
            id: FrameEcuRelationId(frame_relation_id),
            frame: FrameId(frame),
            ecu: EcuId(ecu),
            role: relation.role,
        });
        frame_relation_id += 1;
    }

    let mut pdu_relation_id = next_id(project.comm.pdu_ecu_relations.iter(), |item| item.id.get());
    for relation in &imported.comm.pdu_ecu_relations {
        let (Some(pdu), Some(ecu)) = (
            current_id(mapped, Kind::Pdu, relation.pdu.get()),
            current_id(mapped, Kind::Ecu, relation.ecu.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Pdu, relation.pdu.get())
            && !is_new(new_keys, Kind::Ecu, relation.ecu.get())
        {
            continue;
        }
        if project.comm.pdu_ecu_relations.iter().any(|item| {
            item.pdu.get() == pdu && item.ecu.get() == ecu && item.role == relation.role
        }) {
            continue;
        }
        project.comm.pdu_ecu_relations.push(PduEcuRelation {
            id: PduEcuRelationId(pdu_relation_id),
            pdu: PduId(pdu),
            ecu: EcuId(ecu),
            role: relation.role,
        });
        pdu_relation_id += 1;
    }

    let mut signal_relation_id = next_id(project.comm.signal_ecu_relations.iter(), |item| {
        item.id.get()
    });
    for relation in &imported.comm.signal_ecu_relations {
        let (Some(signal), Some(ecu)) = (
            current_id(mapped, Kind::Signal, relation.isignal.get()),
            current_id(mapped, Kind::Ecu, relation.ecu.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::Signal, relation.isignal.get())
            && !is_new(new_keys, Kind::Ecu, relation.ecu.get())
        {
            continue;
        }
        if project
            .comm
            .signal_ecu_relations
            .iter()
            .any(|item| item.isignal.get() == signal && item.ecu.get() == ecu)
        {
            continue;
        }
        project.comm.signal_ecu_relations.push(SignalEcuRelation {
            id: SignalEcuRelationId(signal_relation_id),
            isignal: IsignalId(signal),
            ecu: EcuId(ecu),
        });
        signal_relation_id += 1;
    }

    let mut group_relation_id = next_id(project.comm.signal_group_ecu_relations.iter(), |item| {
        item.id.get()
    });
    for relation in &imported.comm.signal_group_ecu_relations {
        let (Some(group), Some(ecu)) = (
            current_id(mapped, Kind::SignalGroup, relation.group.get()),
            current_id(mapped, Kind::Ecu, relation.ecu.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::SignalGroup, relation.group.get())
            && !is_new(new_keys, Kind::Ecu, relation.ecu.get())
        {
            continue;
        }
        if project
            .comm
            .signal_group_ecu_relations
            .iter()
            .any(|item| item.group.get() == group && item.ecu.get() == ecu)
        {
            continue;
        }
        project
            .comm
            .signal_group_ecu_relations
            .push(SignalGroupEcuRelation {
                id: SignalGroupEcuRelationId(group_relation_id),
                group: SignalGroupId(group),
                ecu: EcuId(ecu),
            });
        group_relation_id += 1;
    }

    let mut member_id = next_id(project.comm.signal_group_members.iter(), |item| {
        item.id.get()
    });
    for member in &imported.comm.signal_group_members {
        let (Some(group), Some(signal)) = (
            current_id(mapped, Kind::SignalGroup, member.group.get()),
            current_id(mapped, Kind::Signal, member.isignal.get()),
        ) else {
            continue;
        };
        if !is_new(new_keys, Kind::SignalGroup, member.group.get())
            && !is_new(new_keys, Kind::Signal, member.isignal.get())
        {
            continue;
        }
        if project
            .comm
            .signal_group_members
            .iter()
            .any(|item| item.group.get() == group && item.isignal.get() == signal)
        {
            continue;
        }
        project.comm.signal_group_members.push(SignalGroupMember {
            id: SignalGroupMemberId(member_id),
            group: SignalGroupId(group),
            isignal: IsignalId(signal),
        });
        member_id += 1;
    }

    for description in &imported.comm.descriptions {
        let Some(current) = mapped.get(&description.object) else {
            continue;
        };
        if !new_keys.contains(&description.object) {
            continue;
        }
        if project
            .comm
            .descriptions
            .iter()
            .any(|item| item.object == *current)
        {
            continue;
        }
        project.comm.descriptions.push(Description {
            object: *current,
            text: description.text.clone(),
        });
    }
}
