//! A read-only, ARXML-shaped view of the editor model plus reverse indices.
//!
//! The editor keeps many relations as convenient vectors so the UI can edit a
//! matrix cheaply. This module builds the normalized tables the rest of the
//! program queries: typed IDs, association records, and reverse indices. It is
//! rebuilt from `Comm` whenever a snapshot is taken, so the two cannot drift.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::*;

macro_rules! typed_id {
    ($name:ident) => {
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub u32);

        impl $name {
            pub fn new(id: u32) -> Self {
                Self(id)
            }
            pub fn get(self) -> u32 {
                self.0
            }
        }

        impl From<u32> for $name {
            fn from(id: u32) -> Self {
                Self(id)
            }
        }

        impl From<$name> for u32 {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(out, "{}#{}", stringify!($name), self.0)
            }
        }
    };
}

typed_id!(ClusterId);
typed_id!(NetworkId);
typed_id!(EcuId);
typed_id!(FrameId);
typed_id!(PduId);
typed_id!(IsignalId);
typed_id!(SystemSignalId);
typed_id!(CompuMethodId);
typed_id!(BaseTypeId);
typed_id!(UnitId);
typed_id!(ApplicationDataTypeId);
typed_id!(ImplementationDataTypeId);
typed_id!(DataTypeMapId);
typed_id!(SignalGroupId);
typed_id!(InterfaceId);
typed_id!(DataElementId);
typed_id!(EcuNetworkRelationId);
typed_id!(FrameEcuRelationId);
typed_id!(FramePduMappingId);
typed_id!(IsignalPduMappingId);
typed_id!(SignalGroupMemberId);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BusProtocol {
    Can,
    CanFd,
    Lin,
    FlexRay,
    Ethernet,
}

impl BusProtocol {
    fn of(network: &Network) -> Self {
        if network.medium.eq_ignore_ascii_case("Ethernet") {
            Self::Ethernet
        } else if network.medium.contains("LIN") {
            Self::Lin
        } else if network.medium.contains("Flex") {
            Self::FlexRay
        } else if network.can_fd {
            Self::CanFd
        } else {
            Self::Can
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectorType {
    Can,
    Ethernet,
    Lin,
    FlexRay,
}

impl ConnectorType {
    fn of(network: &Network) -> Self {
        match BusProtocol::of(network) {
            BusProtocol::Ethernet => Self::Ethernet,
            BusProtocol::Lin => Self::Lin,
            BusProtocol::FlexRay => Self::FlexRay,
            BusProtocol::Can | BusProtocol::CanFd => Self::Can,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EcuRole {
    Sender,
    Receiver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignalDirection {
    Sender,
    Receiver,
    Both,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cluster {
    pub id: ClusterId,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NetworkRecord {
    pub id: NetworkId,
    pub name: String,
    pub protocol: BusProtocol,
    pub baudrate: Option<u64>,
    pub cluster: ClusterId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcuRecord {
    pub id: EcuId,
    pub name: String,
    pub ethernet_mac: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrameRecord {
    pub id: FrameId,
    pub name: String,
    pub length: u32,
    pub network: NetworkId,
    /// `STANDARD`, `EXTENDED`, `CANFD` or `ETHERNET`.
    pub frame_type: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PduRecord {
    pub id: PduId,
    pub name: String,
    pub length: u32,
    /// `I-SIGNAL-I-PDU` or `CONTAINER-I-PDU`.
    pub pdu_type: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IsignalRecord {
    pub id: IsignalId,
    pub name: String,
    pub length: u32,
    pub init_value: Option<f64>,
    pub factor: f64,
    pub offset: f64,
    pub system_signal: SystemSignalId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SystemSignalRecord {
    pub id: SystemSignalId,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompuMethodRecord {
    pub id: CompuMethodId,
    pub name: String,
    pub category: CompuMethodCategory,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaseTypeRecord {
    pub id: BaseTypeId,
    pub name: String,
    pub size_bits: u32,
    pub encoding: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnitRecord {
    pub id: UnitId,
    pub short_name: String,
    pub display_name: String,
    pub factor_si_to_unit: f64,
    pub offset_si_to_unit: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApplicationDataTypeRecord {
    pub id: ApplicationDataTypeId,
    pub name: String,
    pub category: String,
    pub min_phys: Option<f64>,
    pub max_phys: Option<f64>,
    pub unit: Option<UnitId>,
    pub compu_method: Option<CompuMethodId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImplementationDataTypeRecord {
    pub id: ImplementationDataTypeId,
    pub name: String,
    pub category: String,
    pub base_type: Option<BaseTypeId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcuNetworkRelation {
    pub id: EcuNetworkRelationId,
    pub ecu: EcuId,
    pub network: NetworkId,
    pub connector_type: ConnectorType,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrameEcuRelation {
    pub id: FrameEcuRelationId,
    pub frame: FrameId,
    pub ecu: EcuId,
    pub role: EcuRole,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FramePduMappingRecord {
    pub id: FramePduMappingId,
    pub frame: FrameId,
    pub pdu: PduId,
    pub start_position: u32,
    pub byte_order: ByteOrder,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IsignalPduMappingRecord {
    pub id: IsignalPduMappingId,
    pub isignal: IsignalId,
    pub pdu: PduId,
    pub start_bit: u32,
    pub byte_order: ByteOrder,
    pub update_bit: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalGroupMember {
    pub id: SignalGroupMemberId,
    pub group: SignalGroupId,
    pub isignal: IsignalId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataTypeMap {
    pub id: DataTypeMapId,
    pub system_signal: SystemSignalId,
    pub application_type: ApplicationDataTypeId,
    pub implementation_type: ImplementationDataTypeId,
}

/// One I-Signal as seen from an ECU, which is what the ECU query returns.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalOnEcu {
    pub isignal: IsignalId,
    pub name: String,
    pub pdu: PduId,
    pub pdu_name: String,
    pub network: Option<NetworkId>,
    pub network_name: Option<String>,
    pub system_signal: SystemSignalId,
    pub system_signal_name: String,
    pub direction: SignalDirection,
    pub data_element: Option<DataElementId>,
    pub application_type: Option<String>,
    pub unit: Option<String>,
}

/// A signal joined to the application data type and unit it is exported with.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalPhysicalInfo {
    pub isignal: IsignalId,
    pub name: String,
    pub pdu: PduId,
    pub network: NetworkId,
    pub system_signal: SystemSignalId,
    pub system_signal_name: String,
    pub data_element: Option<DataElementId>,
    pub application_type: Option<String>,
    pub implementation_type: Option<String>,
    pub unit: Option<String>,
    pub factor: f64,
    pub offset: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// The normalized, read-only model plus the indices queries are allowed to use.
#[derive(Clone, Debug, Default)]
pub struct AutosarModel {
    pub clusters: HashMap<ClusterId, Cluster>,
    pub networks: HashMap<NetworkId, NetworkRecord>,
    pub ecus: HashMap<EcuId, EcuRecord>,
    pub frames: HashMap<FrameId, FrameRecord>,
    pub pdus: HashMap<PduId, PduRecord>,
    pub isignals: HashMap<IsignalId, IsignalRecord>,
    pub system_signals: HashMap<SystemSignalId, SystemSignalRecord>,
    pub compu_methods: HashMap<CompuMethodId, CompuMethodRecord>,
    pub base_types: HashMap<BaseTypeId, BaseTypeRecord>,
    pub units: HashMap<UnitId, UnitRecord>,
    pub application_types: HashMap<ApplicationDataTypeId, ApplicationDataTypeRecord>,
    pub implementation_types: HashMap<ImplementationDataTypeId, ImplementationDataTypeRecord>,
    pub ecu_networks: Vec<EcuNetworkRelation>,
    pub frame_ecus: Vec<FrameEcuRelation>,
    pub frame_pdus: Vec<FramePduMappingRecord>,
    pub isignal_pdus: Vec<IsignalPduMappingRecord>,
    pub group_members: Vec<SignalGroupMember>,
    pub data_type_maps: Vec<DataTypeMap>,
    /// A data element belongs to an interface and may map a SystemSignal.
    pub element_of_isignal: HashMap<IsignalId, DataElementId>,
    /// Data element to the generated data type it uses.
    pub type_of_element: HashMap<DataElementId, u32>,

    pub frames_by_network: HashMap<NetworkId, Vec<FrameId>>,
    pub ecus_by_network: HashMap<NetworkId, Vec<EcuId>>,
    pub networks_by_ecu: HashMap<EcuId, Vec<NetworkId>>,
    pub pdus_by_frame: HashMap<FrameId, Vec<PduId>>,
    pub frame_of_pdu: HashMap<PduId, FrameId>,
    pub isignals_by_pdu: HashMap<PduId, Vec<IsignalId>>,
    pub pdu_of_isignal: HashMap<IsignalId, PduId>,
    pub isignals_by_system_signal: HashMap<SystemSignalId, Vec<IsignalId>>,
    pub isignals_by_ecu: HashMap<EcuId, Vec<(IsignalId, SignalDirection)>>,
    pub isignals_by_network: HashMap<NetworkId, Vec<IsignalId>>,
}

impl AutosarModel {
    /// Build every table and index in one pass. Queries below only read these
    /// maps, never the editor vectors.
    pub fn build(comm: &Comm, model: &IfModel) -> Self {
        let mut store = Self::default();
        let mut system_id_by_signal: HashMap<u32, SystemSignalId> = HashMap::new();
        let mut next_system = comm
            .system_signals
            .iter()
            .map(|system| system.id)
            .max()
            .map(|high| high + 1)
            .unwrap_or(0);

        for system in &comm.system_signals {
            store.system_signals.insert(
                SystemSignalId(system.id),
                SystemSignalRecord {
                    id: SystemSignalId(system.id),
                    name: system.name.clone(),
                },
            );
        }
        for signal in &comm.signals {
            let id = match signal.system_signal {
                Some(id) if store.system_signals.contains_key(&SystemSignalId(id)) => {
                    SystemSignalId(id)
                }
                _ => {
                    let id = SystemSignalId(next_system);
                    next_system += 1;
                    store.system_signals.insert(
                        id,
                        SystemSignalRecord {
                            id,
                            name: signal.name.clone(),
                        },
                    );
                    id
                }
            };
            system_id_by_signal.insert(signal.id, id);
        }

        for network in &comm.networks {
            let cluster = ClusterId(network.id);
            store.clusters.insert(
                cluster,
                Cluster {
                    id: cluster,
                    name: network.name.clone(),
                },
            );
            store.networks.insert(
                NetworkId(network.id),
                NetworkRecord {
                    id: NetworkId(network.id),
                    name: network.name.clone(),
                    protocol: BusProtocol::of(network),
                    baudrate: parse_rate(&network.cluster),
                    cluster,
                },
            );
            for ecu in &network.ecus {
                store
                    .ecus_by_network
                    .entry(NetworkId(network.id))
                    .or_default()
                    .push(EcuId(*ecu));
            }
        }
        for ecu in &comm.ecus {
            store.ecus.insert(
                EcuId(ecu.id),
                EcuRecord {
                    id: EcuId(ecu.id),
                    name: ecu.name.clone(),
                    ethernet_mac: ecu.ethernet_mac.clone(),
                },
            );
            for network in &ecu.networks {
                store
                    .networks_by_ecu
                    .entry(EcuId(ecu.id))
                    .or_default()
                    .push(NetworkId(*network));
                let relation_id = store.ecu_networks.len() as u32;
                store.ecu_networks.push(EcuNetworkRelation {
                    id: EcuNetworkRelationId(relation_id),
                    ecu: EcuId(ecu.id),
                    network: NetworkId(*network),
                    connector_type: comm
                        .network(*network)
                        .map(ConnectorType::of)
                        .unwrap_or(ConnectorType::Can),
                });
            }
        }
        for frame in &comm.frames {
            let network = NetworkId(frame.network);
            let frame_type = match &frame.ethernet {
                Some(_) => "ETHERNET".to_string(),
                None if frame.can_fd => "CANFD".to_string(),
                None if frame.extended => "EXTENDED".to_string(),
                None => "STANDARD".to_string(),
            };
            store.frames.insert(
                FrameId(frame.id),
                FrameRecord {
                    id: FrameId(frame.id),
                    name: frame.name.clone(),
                    length: frame.length,
                    network,
                    frame_type,
                },
            );
            store
                .frames_by_network
                .entry(network)
                .or_default()
                .push(FrameId(frame.id));
            for mapping in comm
                .frame_pdu_mappings
                .iter()
                .filter(|mapping| mapping.frame == frame.id)
            {
                let id = store.frame_pdus.len() as u32;
                store.frame_pdus.push(FramePduMappingRecord {
                    id: FramePduMappingId(id),
                    frame: FrameId(frame.id),
                    pdu: PduId(mapping.pdu),
                    start_position: mapping.start_position,
                    byte_order: mapping.byte_order,
                });
            }
        }
        for pdu in &comm.pdus {
            store.pdus.insert(
                PduId(pdu.id),
                PduRecord {
                    id: PduId(pdu.id),
                    name: pdu.name.clone(),
                    length: pdu.length,
                    pdu_type: if pdu.kind == PduKind::Container {
                        "CONTAINER-I-PDU".into()
                    } else {
                        "I-SIGNAL-I-PDU".into()
                    },
                },
            );
        }
        // A frame carries its mapped PDU and, for a container, every child PDU.
        for mapping in comm.frame_pdu_mappings.iter() {
            let frame = FrameId(mapping.frame);
            let list = store.pdus_by_frame.entry(frame).or_default();
            if !list.contains(&PduId(mapping.pdu)) {
                list.push(PduId(mapping.pdu));
            }
            store.frame_of_pdu.insert(PduId(mapping.pdu), frame);
            if let Some(container) = comm.pdu(mapping.pdu) {
                for child in &container.contained {
                    let child = PduId(child.pdu);
                    if !list.contains(&child) {
                        list.push(child);
                    }
                    store.frame_of_pdu.entry(child).or_insert(frame);
                }
            }
        }
        for signal in &comm.signals {
            let system = system_id_by_signal[&signal.id];
            store.isignals.insert(
                IsignalId(signal.id),
                IsignalRecord {
                    id: IsignalId(signal.id),
                    name: signal.name.clone(),
                    length: signal.length,
                    init_value: signal.init_value,
                    factor: signal.factor,
                    offset: signal.offset,
                    system_signal: system,
                },
            );
            store
                .isignals_by_system_signal
                .entry(system)
                .or_default()
                .push(IsignalId(signal.id));
            if let Some(mapping) = comm.isignal_pdu_mapping(signal.id) {
                let id = store.isignal_pdus.len() as u32;
                store.isignal_pdus.push(IsignalPduMappingRecord {
                    id: IsignalPduMappingId(id),
                    isignal: IsignalId(signal.id),
                    pdu: PduId(mapping.pdu),
                    start_bit: mapping.start_bit,
                    byte_order: mapping.byte_order,
                    update_bit: mapping.update_bit,
                });
                store.pdu_of_isignal.insert(IsignalId(signal.id), PduId(mapping.pdu));
                store
                    .isignals_by_pdu
                    .entry(PduId(mapping.pdu))
                    .or_default()
                    .push(IsignalId(signal.id));
                if let Some(frame) = comm.carrying_frame(mapping.pdu)
                    && let Some(network) = comm.frame(frame).map(|frame| frame.network)
                {
                    store
                        .isignals_by_network
                        .entry(NetworkId(network))
                        .or_default()
                        .push(IsignalId(signal.id));
                }
            }
        }
        for group in &comm.groups {
            for signal in &group.signals {
                let id = store.group_members.len() as u32;
                store.group_members.push(SignalGroupMember {
                    id: SignalGroupMemberId(id),
                    group: SignalGroupId(group.id),
                    isignal: IsignalId(*signal),
                });
            }
        }
        for method in &comm.compu_methods {
            store.compu_methods.insert(
                CompuMethodId(method.id),
                CompuMethodRecord {
                    id: CompuMethodId(method.id),
                    name: method.name.clone(),
                    category: method.category,
                },
            );
        }
        for unit in &comm.units {
            store.units.insert(
                UnitId(unit.id),
                UnitRecord {
                    id: UnitId(unit.id),
                    short_name: unit.short_name.clone(),
                    display_name: unit.display_name.clone(),
                    factor_si_to_unit: unit.factor_si_to_unit,
                    offset_si_to_unit: unit.offset_si_to_unit,
                },
            );
        }

        let mut base_id: HashMap<String, BaseTypeId> = HashMap::new();
        let base_names: BTreeMap<String, ()> = comm
            .signals
            .iter()
            .filter_map(|signal| signal.base_type.clone())
            .chain(model.types.iter().map(|data_type| data_type.impl_type.clone()))
            .map(|name| (name, ()))
            .collect();
        for name in base_names.keys() {
            ensure_base(&mut store, &mut base_id, name);
        }
        for data_type in &model.types {
            let unit = data_type.unit.as_deref().and_then(|display| {
                comm.units
                    .iter()
                    .find(|unit| unit.display_name == display)
                    .map(|unit| UnitId(unit.id))
            });
            let mapped: Vec<&Signal> = model
                .elements
                .iter()
                .filter(|element| element.data_type == Some(data_type.id))
                .filter_map(|element| element.source_signal)
                .filter_map(|id| comm.signal(id))
                .collect();
            let (min_phys, max_phys) = physical_range(&mapped);
            let category = if data_type.values.len() == 2
                && data_type
                    .values
                    .iter()
                    .all(|(value, _)| matches!(value, 0 | 1))
            {
                "BOOLEAN"
            } else {
                "VALUE"
            };
            store.application_types.insert(
                ApplicationDataTypeId(data_type.id),
                ApplicationDataTypeRecord {
                    id: ApplicationDataTypeId(data_type.id),
                    name: data_type.name.clone(),
                    category: category.into(),
                    min_phys,
                    max_phys,
                    unit,
                    compu_method: data_type.compu_method.map(CompuMethodId),
                },
            );
            store.implementation_types.insert(
                ImplementationDataTypeId(data_type.id),
                ImplementationDataTypeRecord {
                    id: ImplementationDataTypeId(data_type.id),
                    name: data_type.name.clone(),
                    category: "VALUE".into(),
                    base_type: base_id.get(&data_type.impl_type).copied(),
                },
            );
        }
        let mut mapped_pairs: HashSet<(SystemSignalId, u32)> = HashSet::new();
        for element in &model.elements {
            if let Some(data_type) = element.data_type {
                store
                    .type_of_element
                    .insert(DataElementId(element.id), data_type);
            }
            let (Some(signal), Some(data_type)) = (element.source_signal, element.data_type) else {
                continue;
            };
            let Some(system) = system_id_by_signal.get(&signal) else {
                continue;
            };
            if !mapped_pairs.insert((*system, data_type)) {
                continue;
            }
            store.element_of_isignal.insert(IsignalId(signal), DataElementId(element.id));
            store.data_type_maps.push(DataTypeMap {
                id: DataTypeMapId(store.data_type_maps.len() as u32),
                system_signal: *system,
                application_type: ApplicationDataTypeId(data_type),
                implementation_type: ImplementationDataTypeId(data_type),
            });
        }

        for frame in &comm.frames {
            let senders = comm.frame_senders(frame.id);
            let receivers = comm.frame_receivers(frame.id);
            for ecu in senders {
                let id = store.frame_ecus.len() as u32;
                store.frame_ecus.push(FrameEcuRelation {
                    id: FrameEcuRelationId(id),
                    frame: FrameId(frame.id),
                    ecu: EcuId(ecu),
                    role: EcuRole::Sender,
                });
            }
            for ecu in receivers {
                let id = store.frame_ecus.len() as u32;
                store.frame_ecus.push(FrameEcuRelation {
                    id: FrameEcuRelationId(id),
                    frame: FrameId(frame.id),
                    ecu: EcuId(ecu),
                    role: EcuRole::Receiver,
                });
            }
        }
        for signal in &comm.signals {
            let id = IsignalId(signal.id);
            let senders: HashSet<u32> = comm.signal_senders(signal.id).into_iter().collect();
            let receivers: HashSet<u32> = comm.signal_receivers(signal.id).into_iter().collect();
            for ecu in senders.union(&receivers) {
                let direction = match (senders.contains(ecu), receivers.contains(ecu)) {
                    (true, true) => SignalDirection::Both,
                    (true, false) => SignalDirection::Sender,
                    _ => SignalDirection::Receiver,
                };
                store
                    .isignals_by_ecu
                    .entry(EcuId(*ecu))
                    .or_default()
                    .push((id, direction));
            }
        }
        store
    }

    /// Every I-Signal an ECU sends, receives, or both. Uses only
    /// `isignals_by_ecu`; no table scan.
    pub fn get_signals_by_ecu(&self, ecu: EcuId) -> Vec<SignalOnEcu> {
        let Some(entries) = self.isignals_by_ecu.get(&ecu) else {
            return vec![];
        };
        let mut out: Vec<SignalOnEcu> = entries
            .iter()
            .filter_map(|(id, direction)| {
                let signal = self.isignals.get(id)?;
                let pdu = self.pdu_of_isignal.get(id)?;
                let network = self.network_of_pdu(*pdu);
                let system = self.system_signals.get(&signal.system_signal)?;
                let application_type = self
                    .element_of_isignal
                    .get(id)
                    .and_then(|element| self.application_type_of_element(*element));
                Some(SignalOnEcu {
                    isignal: *id,
                    name: signal.name.clone(),
                    pdu: *pdu,
                    pdu_name: self.pdus.get(pdu).map(|pdu| pdu.name.clone()).unwrap_or_default(),
                    network,
                    network_name: network
                        .and_then(|network| self.networks.get(&network))
                        .map(|network| network.name.clone()),
                    system_signal: signal.system_signal,
                    system_signal_name: system.name.clone(),
                    direction: *direction,
                    data_element: self.element_of_isignal.get(id).copied(),
                    application_type,
                    unit: self
                        .element_of_isignal
                        .get(id)
                        .and_then(|element| self.unit_of_element(*element)),
                })
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Every signal on a network, joined to its application type and unit.
    /// The reverse index `isignals_by_network` supplies the candidates.
    pub fn get_physical_signals_by_network(&self, network: NetworkId) -> Vec<SignalPhysicalInfo> {
        let Some(signals) = self.isignals_by_network.get(&network) else {
            return vec![];
        };
        let mut out: Vec<SignalPhysicalInfo> = signals
            .iter()
            .filter_map(|id| {
                let signal = self.isignals.get(id)?;
                let pdu = self.pdu_of_isignal.get(id)?;
                let system = self.system_signals.get(&signal.system_signal)?;
                let element = self.element_of_isignal.get(id).copied();
                let data_type = element.and_then(|element| self.type_of_element(element));
                let application_type = data_type
                    .and_then(|id| self.application_types.get(&ApplicationDataTypeId(id)))
                    .map(|data_type| data_type.name.clone());
                let implementation_type = data_type
                    .and_then(|id| self.implementation_types.get(&ImplementationDataTypeId(id)))
                    .map(|data_type| data_type.name.clone());
                let unit = data_type
                    .and_then(|id| self.application_types.get(&ApplicationDataTypeId(id)))
                    .and_then(|data_type| data_type.unit)
                    .and_then(|unit| self.units.get(&unit))
                    .map(|unit| unit.display_name.clone());
                let (min, max) = element
                    .and_then(|element| self.type_of_element.get(&element).copied())
                    .and_then(|id| self.application_types.get(&ApplicationDataTypeId(id)))
                    .map(|data_type| (data_type.min_phys, data_type.max_phys))
                    .unwrap_or((None, None));
                Some(SignalPhysicalInfo {
                    isignal: *id,
                    name: signal.name.clone(),
                    pdu: *pdu,
                    network,
                    system_signal: signal.system_signal,
                    system_signal_name: system.name.clone(),
                    data_element: element,
                    application_type,
                    implementation_type,
                    unit,
                    factor: signal.factor,
                    offset: signal.offset,
                    min,
                    max,
                })
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    fn network_of_pdu(&self, pdu: PduId) -> Option<NetworkId> {
        self.frame_of_pdu
            .get(&pdu)
            .and_then(|frame| self.frames.get(frame))
            .map(|frame| frame.network)
    }

    fn type_of_element(&self, element: DataElementId) -> Option<u32> {
        self.type_of_element.get(&element).copied()
    }

    fn application_type_of_element(&self, element: DataElementId) -> Option<String> {
        self.type_of_element(element)
            .and_then(|id| self.application_types.get(&ApplicationDataTypeId(id)))
            .map(|data_type| data_type.name.clone())
    }

    fn unit_of_element(&self, element: DataElementId) -> Option<String> {
        self.type_of_element(element)
            .and_then(|id| self.application_types.get(&ApplicationDataTypeId(id)))
            .and_then(|data_type| data_type.unit)
            .and_then(|unit| self.units.get(&unit))
            .map(|unit| unit.display_name.clone())
    }
}

fn ensure_base(
    store: &mut AutosarModel,
    base_id: &mut HashMap<String, BaseTypeId>,
    name: &str,
) -> BaseTypeId {
    if let Some(id) = base_id.get(name) {
        return *id;
    }
    let id = BaseTypeId(store.base_types.len() as u32);
    let (size_bits, encoding) = base_shape(name);
    store.base_types.insert(
        id,
        BaseTypeRecord {
            id,
            name: name.to_string(),
            size_bits,
            encoding,
        },
    );
    base_id.insert(name.to_string(), id);
    id
}

fn parse_rate(cluster: &str) -> Option<u64> {    let mut words = cluster.split_whitespace();
    while let Some(word) = words.next() {
        if let Ok(rate) = word.trim_matches(',').parse::<u64>()
            && words.next().is_some_and(|unit| unit == "bit/s")
        {
            return Some(rate);
        }
    }
    None
}

fn base_shape(name: &str) -> (u32, String) {
    let (prefix, bits) = if let Some(bits) = name.strip_prefix("uint") {
        ("NONE", bits)
    } else if let Some(bits) = name.strip_prefix("sint") {
        ("2C", bits)
    } else {
        return match name {
            "boolean" => (1, "BOOLEAN".into()),
            "float32" => (32, "IEEE754".into()),
            "float64" => (64, "IEEE754".into()),
            _ => (0, "NONE".into()),
        };
    };
    (bits.parse().unwrap_or(0), prefix.into())
}

fn physical_range(signals: &[&Signal]) -> (Option<f64>, Option<f64>) {
    if signals.is_empty() || signals.iter().any(|signal| signal.min == signal.max) {
        return (None, None);
    }
    let min = signals
        .iter()
        .map(|signal| signal.min)
        .fold(f64::INFINITY, f64::min);
    let max = signals
        .iter()
        .map(|signal| signal.max)
        .fold(f64::NEG_INFINITY, f64::max);
    (Some(min), Some(max))
}
