//! Copy a project down to one or more networks for a scoped matrix export.

use std::collections::BTreeSet;

use crate::model::{EcuId, Key, Kind, NetworkId, Project};

pub fn for_networks(project: &Project, networks: &[NetworkId]) -> Project {
    let mut scoped = project.clone();
    let network_set: BTreeSet<NetworkId> = networks.iter().copied().collect();
    let comm = &mut scoped.comm;

    comm.networks
        .retain(|network| network_set.contains(&network.id));
    comm.frames
        .retain(|frame| network_set.contains(&frame.network));
    let frame_set: BTreeSet<u32> = comm.frames.iter().map(|frame| frame.id.get()).collect();
    comm.frame_pdu_mappings
        .retain(|mapping| frame_set.contains(&mapping.frame.get()));
    comm.frame_ecu_relations
        .retain(|relation| frame_set.contains(&relation.frame.get()));

    let mut pdu_set: BTreeSet<u32> = comm
        .frame_pdu_mappings
        .iter()
        .map(|mapping| mapping.pdu.get())
        .collect();
    for bundle in &comm.soad_bundles {
        if bundle.network.is_some_and(|id| network_set.contains(&id)) {
            pdu_set.extend(bundle.pdus.iter().map(|route| route.pdu.get()));
        }
    }
    loop {
        let before = pdu_set.len();
        for mapping in &comm.contained_pdu_mappings {
            if pdu_set.contains(&mapping.container.get()) {
                pdu_set.insert(mapping.pdu.get());
            }
        }
        for part in &comm.multiplexed_pdu_parts {
            if pdu_set.contains(&part.pdu.get()) {
                pdu_set.insert(part.part.get());
            }
        }
        for payload in &comm.secured_pdu_payloads {
            if pdu_set.contains(&payload.secured.get()) {
                pdu_set.insert(payload.payload.get());
            }
        }
        if pdu_set.len() == before {
            break;
        }
    }
    comm.pdus.retain(|pdu| pdu_set.contains(&pdu.id.get()));
    comm.contained_pdu_mappings
        .retain(|mapping| pdu_set.contains(&mapping.container.get()));
    comm.multiplexed_pdu_parts
        .retain(|part| pdu_set.contains(&part.pdu.get()));
    comm.secured_pdu_payloads
        .retain(|payload| pdu_set.contains(&payload.secured.get()));
    comm.pdu_ecu_relations
        .retain(|relation| pdu_set.contains(&relation.pdu.get()));

    comm.isignal_pdu_mappings
        .retain(|mapping| pdu_set.contains(&mapping.pdu.get()));
    let signal_set: BTreeSet<u32> = comm
        .isignal_pdu_mappings
        .iter()
        .map(|mapping| mapping.isignal.get())
        .collect();
    comm.signals
        .retain(|signal| signal_set.contains(&signal.id.get()));
    comm.signal_ecu_relations
        .retain(|relation| signal_set.contains(&relation.isignal.get()));

    let mut group_set: BTreeSet<u32> = BTreeSet::new();
    for member in &comm.signal_group_members {
        if signal_set.contains(&member.isignal.get()) {
            group_set.insert(member.group.get());
        }
    }
    comm.groups
        .retain(|group| group_set.contains(&group.id.get()));
    comm.signal_group_members
        .retain(|member| group_set.contains(&member.group.get()));
    comm.signal_group_ecu_relations
        .retain(|relation| group_set.contains(&relation.group.get()));

    let used_systems: BTreeSet<u32> = comm
        .signals
        .iter()
        .filter_map(|signal| signal.system_signal.map(|id| id.get()))
        .collect();
    comm.system_signals
        .retain(|system| used_systems.contains(&system.id.get()));

    comm.socket_addresses
        .retain(|socket| socket.network.is_some_and(|id| network_set.contains(&id)));
    let socket_set: BTreeSet<u32> = comm
        .socket_addresses
        .iter()
        .map(|socket| socket.id.get())
        .collect();
    comm.soad_bundles
        .retain(|bundle| bundle.network.is_some_and(|id| network_set.contains(&id)));
    for bundle in &mut comm.soad_bundles {
        bundle
            .pdus
            .retain(|route| pdu_set.contains(&route.pdu.get()));
        bundle.client = bundle.client.filter(|id| socket_set.contains(&id.get()));
        bundle.server = bundle.server.filter(|id| socket_set.contains(&id.get()));
    }

    comm.ecu_network_relations
        .retain(|relation| network_set.contains(&relation.network));
    let mut ecu_set: BTreeSet<u32> = comm
        .ecu_network_relations
        .iter()
        .map(|relation| relation.ecu.get())
        .chain(
            comm.frame_ecu_relations
                .iter()
                .map(|relation| relation.ecu.get()),
        )
        .chain(
            comm.pdu_ecu_relations
                .iter()
                .map(|relation| relation.ecu.get()),
        )
        .chain(
            comm.signal_ecu_relations
                .iter()
                .map(|relation| relation.ecu.get()),
        )
        .chain(
            comm.signal_group_ecu_relations
                .iter()
                .map(|relation| relation.ecu.get()),
        )
        .collect();
    for socket in &comm.socket_addresses {
        if let Some(ecu) = socket.ecu {
            ecu_set.insert(ecu.get());
        }
    }
    for bundle in &comm.soad_bundles {
        for id in [bundle.client, bundle.server].into_iter().flatten() {
            if let Some(socket) = comm.socket_address(id)
                && let Some(ecu) = socket.ecu
            {
                ecu_set.insert(ecu.get());
            }
        }
    }
    comm.ecus.retain(|ecu| ecu_set.contains(&ecu.id.get()));
    comm.ecu_network_relations
        .retain(|relation| ecu_set.contains(&relation.ecu.get()));
    let ethernet_ecus: BTreeSet<u32> = comm
        .networks
        .iter()
        .filter(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
        .flat_map(|network| {
            comm.ecu_network_relations
                .iter()
                .filter(move |relation| relation.network == network.id)
                .map(|relation| relation.ecu.get())
        })
        .collect();
    for ecu in &mut comm.ecus {
        if !ethernet_ecus.contains(&ecu.id.get()) {
            ecu.ethernet_mac = None;
        }
    }
    comm.ecu_vlan_memberships.retain(|membership| {
        network_set.contains(&membership.network) && ecu_set.contains(&membership.ecu.get())
    });
    comm.gateway_routes.retain(|route| {
        network_set.contains(&route.source_network)
            && network_set.contains(&route.target_network)
            && pdu_set.contains(&route.source_pdu.get())
            && pdu_set.contains(&route.target_pdu.get())
            && ecu_set.contains(&route.gateway.get())
    });

    let descriptions = std::mem::take(&mut comm.descriptions);
    comm.descriptions = descriptions
        .into_iter()
        .filter(|description| key_present(comm, description.object))
        .collect();
    let provenance = std::mem::take(&mut scoped.provenance);
    scoped.provenance = provenance
        .into_iter()
        .filter(|(key, _)| key_present(comm, *key))
        .collect();
    scoped.model = Default::default();
    scoped.generation = None;
    scoped.export_report = None;
    scoped.matrix_report = None;
    scoped.mapping_baseline = None;
    scoped.confirmed_types.clear();
    scoped.matrix_edited = true;
    scoped.touch();
    scoped
}

/// Copy a project down to one ECU's communication for an ECU Extract.
///
/// The target ECU, its networks and every peer it actually communicates with
/// are kept. Frames, PDUs, signals, SoAd, SOME/IP and gateway routes that do
/// not touch the ECU are dropped, so the file is suitable as the communication
/// subset handed to DaVinci Configurator.
pub fn for_ecu(project: &Project, ecu: EcuId) -> Project {
    let mut scoped = project.clone();
    let network_set: BTreeSet<NetworkId> = project.comm.networks_of_ecu(ecu).into_iter().collect();
    let frame_set: BTreeSet<u32> = project
        .comm
        .frames
        .iter()
        .filter(|frame| network_set.contains(&frame.network))
        .filter(|frame| {
            project.comm.frame_relation_senders(frame.id).contains(&ecu)
                || project
                    .comm
                    .frame_pdu_mappings
                    .iter()
                    .filter(|mapping| mapping.frame == frame.id)
                    .any(|mapping| {
                        project
                            .comm
                            .pdu_relation_senders(mapping.pdu)
                            .contains(&ecu)
                            || project
                                .comm
                                .pdu_relation_receivers(mapping.pdu)
                                .contains(&ecu)
                    })
        })
        .map(|frame| frame.id.get())
        .collect();
    let socket_ecu = |id: Option<crate::model::SocketAddressId>| {
        id.and_then(|id| project.comm.socket_address(id))
            .and_then(|socket| socket.ecu)
    };
    let bundle_touches_ecu = |bundle: &crate::model::SoAdBundle| {
        bundle
            .network
            .is_some_and(|network| network_set.contains(&network))
            && (socket_ecu(bundle.client) == Some(ecu)
                || socket_ecu(bundle.server) == Some(ecu)
                || bundle.pdus.iter().any(|route| {
                    project.comm.pdu_relation_senders(route.pdu).contains(&ecu)
                        || project
                            .comm
                            .pdu_relation_receivers(route.pdu)
                            .contains(&ecu)
                }))
    };
    let comm = &mut scoped.comm;
    comm.networks
        .retain(|network| network_set.contains(&network.id));
    comm.frames
        .retain(|frame| frame_set.contains(&frame.id.get()));
    comm.frame_pdu_mappings
        .retain(|mapping| frame_set.contains(&mapping.frame.get()));
    comm.frame_ecu_relations
        .retain(|relation| frame_set.contains(&relation.frame.get()));

    let mut pdu_set: BTreeSet<u32> = comm
        .frame_pdu_mappings
        .iter()
        .map(|mapping| mapping.pdu.get())
        .collect();
    for bundle in &comm.soad_bundles {
        if bundle_touches_ecu(bundle) {
            pdu_set.extend(bundle.pdus.iter().map(|route| route.pdu.get()));
        }
    }
    loop {
        let before = pdu_set.len();
        for mapping in &comm.contained_pdu_mappings {
            if pdu_set.contains(&mapping.container.get()) {
                pdu_set.insert(mapping.pdu.get());
            }
        }
        for part in &comm.multiplexed_pdu_parts {
            if pdu_set.contains(&part.pdu.get()) {
                pdu_set.insert(part.part.get());
            }
        }
        for payload in &comm.secured_pdu_payloads {
            if pdu_set.contains(&payload.secured.get()) {
                pdu_set.insert(payload.payload.get());
            }
        }
        if pdu_set.len() == before {
            break;
        }
    }
    comm.pdus.retain(|pdu| pdu_set.contains(&pdu.id.get()));
    comm.contained_pdu_mappings
        .retain(|mapping| pdu_set.contains(&mapping.container.get()));
    comm.multiplexed_pdu_parts
        .retain(|part| pdu_set.contains(&part.pdu.get()));
    comm.secured_pdu_payloads
        .retain(|payload| pdu_set.contains(&payload.secured.get()));
    comm.pdu_ecu_relations
        .retain(|relation| pdu_set.contains(&relation.pdu.get()));

    comm.isignal_pdu_mappings
        .retain(|mapping| pdu_set.contains(&mapping.pdu.get()));
    let signal_set: BTreeSet<u32> = comm
        .isignal_pdu_mappings
        .iter()
        .map(|mapping| mapping.isignal.get())
        .collect();
    comm.signals
        .retain(|signal| signal_set.contains(&signal.id.get()));
    comm.signal_ecu_relations
        .retain(|relation| signal_set.contains(&relation.isignal.get()));

    let mut group_set: BTreeSet<u32> = BTreeSet::new();
    for member in &comm.signal_group_members {
        if signal_set.contains(&member.isignal.get()) {
            group_set.insert(member.group.get());
        }
    }
    comm.groups
        .retain(|group| group_set.contains(&group.id.get()));
    comm.signal_group_members
        .retain(|member| group_set.contains(&member.group.get()));
    comm.signal_group_ecu_relations
        .retain(|relation| group_set.contains(&relation.group.get()));

    let used_systems: BTreeSet<u32> = comm
        .signals
        .iter()
        .filter_map(|signal| signal.system_signal.map(|id| id.get()))
        .collect();
    comm.system_signals
        .retain(|system| used_systems.contains(&system.id.get()));

    comm.socket_addresses
        .retain(|socket| socket.network.is_some_and(|id| network_set.contains(&id)));
    let socket_set: BTreeSet<u32> = comm
        .socket_addresses
        .iter()
        .map(|socket| socket.id.get())
        .collect();
    comm.soad_bundles.retain(bundle_touches_ecu);
    for bundle in &mut comm.soad_bundles {
        bundle
            .pdus
            .retain(|route| pdu_set.contains(&route.pdu.get()));
        bundle.client = bundle.client.filter(|id| socket_set.contains(&id.get()));
        bundle.server = bundle.server.filter(|id| socket_set.contains(&id.get()));
    }
    comm.someip_services.retain(|service| {
        service.provider == Some(ecu)
            || service.consumers.iter().any(|consumer| consumer.ecu == ecu)
    });

    comm.ecu_network_relations
        .retain(|relation| network_set.contains(&relation.network));
    let mut ecu_set: BTreeSet<u32> = BTreeSet::new();
    ecu_set.insert(ecu.get());
    ecu_set.extend(
        comm.frame_ecu_relations
            .iter()
            .map(|relation| relation.ecu.get()),
    );
    ecu_set.extend(
        comm.pdu_ecu_relations
            .iter()
            .map(|relation| relation.ecu.get()),
    );
    ecu_set.extend(
        comm.signal_ecu_relations
            .iter()
            .map(|relation| relation.ecu.get()),
    );
    ecu_set.extend(
        comm.signal_group_ecu_relations
            .iter()
            .map(|relation| relation.ecu.get()),
    );
    ecu_set.extend(
        comm.socket_addresses
            .iter()
            .filter_map(|socket| socket.ecu.map(|id| id.get())),
    );
    for bundle in &comm.soad_bundles {
        for id in [bundle.client, bundle.server].into_iter().flatten() {
            if let Some(socket) = comm.socket_address(id)
                && let Some(ecu) = socket.ecu
            {
                ecu_set.insert(ecu.get());
            }
        }
    }
    for service in &comm.someip_services {
        if let Some(provider) = service.provider {
            ecu_set.insert(provider.get());
        }
        ecu_set.extend(service.consumers.iter().map(|consumer| consumer.ecu.get()));
    }
    comm.ecus.retain(|ecu| ecu_set.contains(&ecu.id.get()));
    comm.ecu_network_relations
        .retain(|relation| ecu_set.contains(&relation.ecu.get()));
    let ethernet_ecus: BTreeSet<u32> = comm
        .networks
        .iter()
        .filter(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
        .flat_map(|network| {
            comm.ecu_network_relations
                .iter()
                .filter(move |relation| relation.network == network.id)
                .map(|relation| relation.ecu.get())
        })
        .collect();
    for ecu in &mut comm.ecus {
        if !ethernet_ecus.contains(&ecu.id.get()) {
            ecu.ethernet_mac = None;
        }
    }
    comm.ecu_vlan_memberships.retain(|membership| {
        network_set.contains(&membership.network) && ecu_set.contains(&membership.ecu.get())
    });
    comm.gateway_routes.retain(|route| {
        route.gateway == ecu
            && network_set.contains(&route.source_network)
            && network_set.contains(&route.target_network)
            && pdu_set.contains(&route.source_pdu.get())
            && pdu_set.contains(&route.target_pdu.get())
    });

    let descriptions = std::mem::take(&mut comm.descriptions);
    comm.descriptions = descriptions
        .into_iter()
        .filter(|description| key_present(comm, description.object))
        .collect();
    let provenance = std::mem::take(&mut scoped.provenance);
    scoped.provenance = provenance
        .into_iter()
        .filter(|(key, _)| key_present(comm, *key))
        .collect();
    scoped.model = Default::default();
    scoped.generation = None;
    scoped.export_report = None;
    scoped.matrix_report = None;
    scoped.mapping_baseline = None;
    scoped.confirmed_types.clear();
    scoped.matrix_edited = true;
    scoped.touch();
    scoped
}

fn key_present(comm: &crate::model::Comm, key: Key) -> bool {
    match key.kind {
        Kind::Ecu => comm.ecu(key.id).is_some(),
        Kind::Network => comm.network(key.id).is_some(),
        Kind::Frame => comm.frame(key.id).is_some(),
        Kind::Pdu => comm.pdu(key.id).is_some(),
        Kind::Signal => comm.signal(key.id).is_some(),
        Kind::SignalGroup => comm.group(key.id).is_some(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_network_scope_writes_only_that_network_and_its_signals() {
        let project = crate::mock::sample(None);
        let network = project
            .comm
            .networks
            .iter()
            .find(|network| {
                !network.medium.eq_ignore_ascii_case("Ethernet")
                    && project
                        .comm
                        .frames
                        .iter()
                        .any(|frame| frame.network == network.id)
            })
            .expect("a CAN network with frames");
        let scoped = for_networks(&project, &[network.id]);
        assert_eq!(scoped.comm.networks.len(), 1);
        assert!(
            scoped
                .comm
                .frames
                .iter()
                .all(|frame| frame.network == network.id)
        );
        assert!(!scoped.comm.signals.is_empty());

        let (text, report) = crate::matrix_write::arxml(&scoped);
        assert!(
            !report.blocked(),
            "{} {:?}",
            report.headline(),
            report.lines
        );
        let back = crate::arxml::parse_all(&[("scope.arxml".to_string(), text)])
            .expect("read the scoped matrix");
        assert_eq!(back.comm.networks.len(), 1);
        assert_eq!(back.comm.networks[0].name, network.name);
    }

    #[test]
    fn an_ecu_scope_keeps_only_the_ecu_communication() {
        let project = crate::mock::sample(None);
        let target = project
            .comm
            .ecus
            .iter()
            .find(|ecu| ecu.name == "EngineControl")
            .expect("EngineControl");
        let scoped = for_ecu(&project, target.id);
        assert!(
            scoped.comm.ecus.iter().any(|ecu| ecu.id == target.id),
            "the target ECU must stay"
        );
        assert!(
            scoped
                .comm
                .networks
                .iter()
                .all(|network| network.id != crate::model::NetworkId(1)),
            "the body CAN network is not connected to EngineControl"
        );
        assert!(
            scoped
                .comm
                .frames
                .iter()
                .all(|frame| project.comm.frame(frame.id).is_some()),
            "frames are a subset of the source matrix"
        );
        assert!(!scoped.comm.frames.is_empty());
        let (text, report) = crate::matrix_write::arxml(&scoped);
        assert!(
            !report.blocked(),
            "{} {:?}",
            report.headline(),
            report.lines
        );
        let back = crate::arxml::parse_all(&[("ecu_extract.arxml".to_string(), text)])
            .expect("read the ECU extract");
        assert!(
            back.comm.ecus.iter().any(|ecu| ecu.name == target.name),
            "the target ECU survives a write and read"
        );
    }
}
