//! A hand-made communication matrix, shaped like what Phase 1 will parse.
//!
//! The names follow the conventions the Help page recommends rather than the
//! minimum the schema allows: frames and PDUs share one content stem, all names
//! are English CamelCase without underscores or kind prefixes, and signals keep
//! the physical field name (`EngineSpeed`) so the generated data elements do not
//! inherit an instance prefix. Every signal also declares its storage type, as a
//! real matrix does, so generation has no type guess to review. Signal names are
//! unique across the whole sample; that is what AUTOSAR's flat signal namespace
//! expects and what the compliant matrix must demonstrate.
//!
//! The sample deliberately covers the whole feature surface: standard, extended
//! and CAN FD frames, an Ethernet frame, linear and text-table encodings, signal
//! groups, reusable Units and computation methods, several networks and ECUs.

use crate::model::{
    BaseType, ByteOrder, Comm, ContainedPduMapping, ContainerHeaderType, Diagnostic, Ecu,
    EthernetFrame, Frame, MultiplexedPduPart, Network, Pdu, PduKind, Phase, Project, Rules,
    SecureAuthenticationProps, SecureFreshnessProps, SecuredPdu, SecuredPduHeader,
    SecuredPduPayload, SelectorField, Severity, Signal, SignalGroup, SoAdBundle, SoAdPduRoute,
    SocketAddress, SomeIpArgument, SomeIpArgumentDirection, SomeIpConsumer, SomeIpEvent,
    SomeIpEventGroup, SomeIpField, SomeIpMethod, SomeIpSdConfig, SomeIpService, Unit,
};

/// Signals of the sample matrix: `(name, pdu, start, length, signed, intel,
/// factor, offset, min, max, unit)`.
struct Raw<'a> {
    name: &'a str,
    base_type: &'a str,
    pdu: u32,
    start: u32,
    length: u32,
    signed: bool,
    intel: bool,
    factor: f64,
    offset: f64,
    range: bool,
    min: f64,
    max: f64,
    unit: Option<&'a str>,
    values: &'a [(i64, &'a str)],
    comment: Option<&'a str>,
}

const fn sig(name: &str, pdu: u32, start: u32, length: u32) -> Raw<'_> {
    Raw {
        name,
        base_type: "uint8",
        pdu,
        start,
        length,
        signed: false,
        intel: false,
        factor: 1.0,
        offset: 0.0,
        range: false,
        min: 0.0,
        max: 0.0,
        unit: None,
        values: &[],
        comment: None,
    }
}

impl<'a> Raw<'a> {
    const fn base(mut self, base_type: &'a str) -> Self {
        self.base_type = base_type;
        self
    }

    const fn signed(mut self) -> Self {
        self.signed = true;
        self
    }

    const fn intel(mut self) -> Self {
        self.intel = true;
        self
    }

    const fn scale(mut self, factor: f64, offset: f64) -> Self {
        self.factor = factor;
        self.offset = offset;
        self
    }

    const fn range(mut self, min: f64, max: f64) -> Self {
        self.range = true;
        self.min = min;
        self.max = max;
        self
    }

    const fn unit(mut self, unit: &'a str) -> Self {
        self.unit = Some(unit);
        self
    }

    const fn values(mut self, values: &'a [(i64, &'a str)]) -> Self {
        self.values = values;
        self
    }

    const fn comment(mut self, comment: &'a str) -> Self {
        self.comment = Some(comment);
        self
    }
}

const SIGNALS: &[Raw<'_>] = &[
    // EngineStatus, sent by EngineControl
    sig("EngineSpeed", 0, 0, 16)
        .base("uint16")
        .unit("rpm")
        .range(0.0, 6500.0),
    sig("EngineTemperature", 0, 16, 8)
        .base("uint8")
        .scale(0.5, -40.0)
        .unit("degC")
        .comment("Scaled 0.5, offset -40 as in the OEM matrix."),
    sig("CoolantLevel", 0, 24, 8)
        .base("uint8")
        .scale(0.4, 0.0)
        .unit("%")
        .range(0.0, 100.0),
    sig("EngineRunning", 0, 32, 1)
        .base("boolean")
        .values(&[(0, "Stopped"), (1, "Running")]),
    sig("TorqueRequestActual", 0, 33, 13)
        .base("sint16")
        .signed()
        .scale(0.1, 0.0)
        .unit("Nm")
        .range(-400.0, 400.0),
    sig("OilPressure", 0, 48, 8)
        .base("uint8")
        .scale(0.2, 0.0)
        .unit("bar"),
    // GearboxStatus, sent by TransmissionControl
    sig("GearPosition", 1, 0, 4).base("uint8").values(&[
        (0, "Park"),
        (1, "Reverse"),
        (2, "Neutral"),
        (3, "Drive"),
    ]),
    sig("GearRatio", 1, 4, 16)
        .base("uint16")
        .intel()
        .scale(0.001, 0.0),
    sig("ClutchSlip", 1, 24, 12)
        .base("sint16")
        .signed()
        .scale(0.1, 0.0)
        .unit("rpm"),
    sig("TransmissionMode", 1, 36, 2).base("uint8").values(&[
        (0, "Comfort"),
        (1, "Sport"),
        (2, "Eco"),
        (3, "Manual"),
    ]),
    sig("TransmissionOverTemp", 1, 38, 1).base("boolean"),
    // TorqueDriverRequest, sent by ClusterDisplay (driver input)
    sig("AcceleratorPedal", 2, 0, 8)
        .base("uint8")
        .scale(0.4, 0.0)
        .unit("%"),
    sig("BrakeSwitch", 2, 8, 1).base("boolean"),
    // DoorLayout, sent by BodyControl
    sig("DriverDoorOpen", 3, 0, 1).base("boolean"),
    sig("PassengerDoorOpen", 3, 1, 1).base("boolean"),
    sig("RearDoorOpen", 3, 2, 2).base("uint8"),
    sig("BonnetOpen", 3, 4, 1).base("boolean"),
    sig("TrunkOpen", 3, 5, 1).base("boolean"),
    // LockStatus, also sent by BodyControl on the body CAN
    sig("CentralLockState", 4, 0, 2).base("uint8").values(&[
        (0, "Unlocked"),
        (1, "Locked"),
        (2, "DoubleLocked"),
    ]),
    sig("DoorLockState", 4, 2, 2).base("uint8").values(&[
        (0, "Unlocked"),
        (1, "Locked"),
        (2, "ChildLock"),
    ]),
    // TelltaleAggregate, sent by ClusterDisplay
    sig("TelltaleEngine", 5, 0, 2)
        .base("uint8")
        .values(&[(0, "Off"), (1, "On"), (2, "Fault")]),
    sig("TelltaleAbs", 5, 2, 2)
        .base("uint8")
        .values(&[(0, "Off"), (1, "On"), (2, "Fault")]),
    sig("TelltaleAirbag", 5, 4, 2)
        .base("uint8")
        .values(&[(0, "Off"), (1, "On"), (2, "Fault")]),
    sig("TelltaleBrake", 5, 6, 2)
        .base("uint8")
        .values(&[(0, "Off"), (1, "On"), (2, "Fault")]),
    sig("TelltaleEsp", 5, 8, 2)
        .base("uint8")
        .values(&[(0, "Off"), (1, "On"), (2, "Fault")]),
    // WheelSpeed, sent by TransmissionControl
    sig("WheelSpeedFrontLeft", 6, 0, 13)
        .base("uint16")
        .scale(0.056, 0.0)
        .unit("km/h"),
    sig("WheelSpeedFrontRight", 6, 13, 13)
        .base("uint16")
        .scale(0.056, 0.0)
        .unit("km/h"),
    sig("WheelSpeedRearLeft", 6, 26, 13)
        .base("uint16")
        .scale(0.056, 0.0)
        .unit("km/h"),
    sig("WheelSpeedRearRight", 6, 39, 13)
        .base("uint16")
        .scale(0.056, 0.0)
        .unit("km/h"),
    // DiagResponse, extended identifier
    sig("DiagEngineSpeed", 7, 0, 8)
        .base("uint8")
        .scale(4.0, 0.0)
        .unit("rpm"),
    sig("DiagFuelLevel", 7, 8, 8)
        .base("uint8")
        .scale(0.4, 0.0)
        .unit("%"),
    sig("DiagBatteryVoltage", 7, 16, 8)
        .base("uint8")
        .scale(0.1, 0.0)
        .unit("V"),
    sig("DiagCoolantTemperature", 7, 24, 8)
        .base("uint8")
        .scale(0.5, -40.0)
        .unit("degC"),
    // HighVoltageStatus, a CAN FD frame with a 24-byte payload
    sig("BatteryVoltage", 8, 0, 16)
        .base("uint16")
        .scale(0.01, 0.0)
        .unit("V"),
    sig("BatteryCurrent", 8, 16, 16)
        .base("sint16")
        .signed()
        .scale(0.1, 0.0)
        .unit("A"),
    sig("BatteryTemperature", 8, 32, 8)
        .base("uint8")
        .scale(0.5, -40.0)
        .unit("degC"),
    sig("StateOfCharge", 8, 40, 8)
        .base("uint8")
        .scale(0.4, 0.0)
        .unit("%"),
    sig("HighVoltageActive", 8, 48, 1).base("boolean"),
    // CameraStatus, an Ethernet signal frame
    sig("ObjectDistance", 9, 0, 16)
        .base("uint16")
        .scale(0.01, 0.0)
        .unit("m"),
    sig("ObjectRelativeSpeed", 9, 16, 16)
        .base("sint16")
        .signed()
        .scale(0.01, 0.0)
        .unit("m/s"),
    sig("ObjectConfidence", 9, 32, 8)
        .base("uint8")
        .scale(0.4, 0.0)
        .unit("%"),
    sig("ObjectId", 9, 40, 8).base("uint8"),
    sig("ObjectClass", 9, 48, 3).base("uint8").values(&[
        (0, "Unknown"),
        (1, "Car"),
        (2, "Truck"),
        (3, "Pedestrian"),
        (4, "Cyclist"),
    ]),
    sig("CameraFrameValid", 9, 51, 1).base("boolean"),
    // RadarStatus, contained in SensorContainer
    sig("RadarLongitudinalDistance", 10, 0, 16)
        .base("uint16")
        .scale(0.01, 0.0)
        .unit("m")
        .range(0.0, 250.0),
    sig("RadarLateralDistance", 10, 16, 16)
        .base("sint16")
        .signed()
        .scale(0.01, 0.0)
        .unit("m")
        .range(-50.0, 50.0),
    // UltrasonicStatus, contained in SensorContainer
    sig("UltrasonicFrontDistance", 11, 0, 8)
        .base("uint8")
        .scale(0.05, 0.0)
        .unit("m")
        .range(0.0, 5.0),
    sig("UltrasonicRearDistance", 11, 8, 8)
        .base("uint8")
        .scale(0.05, 0.0)
        .unit("m")
        .range(0.0, 5.0),
    // BodyCommand selector and its static/dynamic branches
    sig("BodyCommandSelector", 15, 0, 8).base("uint8").values(&[
        (0, "None"),
        (1, "Door"),
        (2, "Light"),
    ]),
    sig("BodyCommandCounter", 14, 0, 8).base("uint8"),
    sig("DoorCommandTarget", 15, 8, 8)
        .base("uint8")
        .values(&[(0, "Close"), (1, "Open")]),
    sig("LightCommandTarget", 16, 8, 8).base("uint8").values(&[
        (0, "Off"),
        (1, "On"),
        (2, "Flash"),
    ]),
    // PowertrainStatus is protected by SecurePowertrain
    sig("MotorTorque", 17, 0, 16)
        .base("sint16")
        .signed()
        .scale(0.1, 0.0)
        .unit("Nm")
        .range(-300.0, 300.0),
    sig("MotorSpeed", 17, 16, 16)
        .base("uint16")
        .unit("rpm")
        .range(0.0, 16000.0),
    // ObjectList travels only through SoAd, not in a frame
    sig("ObjectCount", 19, 0, 8).base("uint8"),
];

pub fn sample(source_file: Option<String>) -> Project {
    let ecus = [
        ("EngineControl", vec![0, 2]),
        ("TransmissionControl", vec![0, 2]),
        ("BodyControl", vec![1]),
        ("ClusterDisplay", vec![0, 1, 3]),
        ("SafetyController", vec![2, 3]),
        ("CameraSensor", vec![3]),
    ]
    .iter()
    .enumerate()
    .map(|(id, (name, _networks))| Ecu {
        id: crate::model::EcuId(id as u32),
        name: (*name).into(),
        ethernet_mac: match *name {
            "ClusterDisplay" => Some("02:00:00:00:00:03".into()),
            "SafetyController" => Some("02:00:00:00:00:04".into()),
            "CameraSensor" => Some("02:00:00:00:00:05".into()),
            _ => None,
        },
    })
    .collect();

    let mut networks: Vec<Network> = [
        (
            "CanPt",
            "CAN, 500000 bit/s",
            "CAN",
            false,
            None,
            None,
            None,
            vec![0, 1, 3],
        ),
        (
            "CanBd",
            "CAN, 125000 bit/s",
            "CAN",
            false,
            None,
            None,
            None,
            vec![2, 3],
        ),
        (
            "CanFd",
            "CAN, 500000 bit/s",
            "CAN",
            true,
            Some(2_000_000),
            None,
            None,
            vec![0, 1, 4],
        ),
        (
            "EthBackbone",
            "Ethernet, 100000000 bit/s",
            "Ethernet",
            false,
            None,
            Some(100),
            Some(crate::model::EthernetPhysicalLayer::Base100T1),
            vec![3, 4, 5],
        ),
    ]
    .iter()
    .enumerate()
    .map(
        |(id, (name, cluster, medium, can_fd, data_rate, vlan_id, physical_layer, _ecus))| {
            Network {
                id: crate::model::NetworkId(id as u32),
                name: (*name).into(),
                cluster: (*cluster).into(),
                medium: (*medium).into(),
                can_fd: *can_fd,
                data_rate: *data_rate,
                vlans: vlan_id.iter().copied().collect(),
                physical_layer: *physical_layer,
                flexray: None,
            }
        },
    )
    .collect();
    // Two VLANs on the backbone: the sample shows a tagged service VLAN beside
    // the default one, and every attached ECU joins both.
    networks[3].vlans = vec![100, 200];

    // `(frame name, can-id, network, pdu name, length, cycle, sender, receivers)`.
    // Frame and PDU carry the same content stem; no instance or kind prefix is
    // needed, and the names stay CamelCase without underscores.
    let pdus: &[(&str, u32, u32, &str, u32, Option<u32>, u32, &[u32])] = &[
        (
            "EngineStatus",
            0x1A0,
            0,
            "EngineStatus",
            8,
            Some(10),
            0,
            &[1, 3],
        ),
        (
            "GearboxStatus",
            0x220,
            0,
            "GearboxStatus",
            6,
            Some(20),
            1,
            &[0, 3],
        ),
        (
            "TorqueDriverRequest",
            0x0C1,
            0,
            "TorqueDriverRequest",
            4,
            Some(10),
            3,
            &[0],
        ),
        ("DoorLayout", 0x310, 1, "DoorLayout", 8, Some(100), 2, &[3]),
        ("LockStatus", 0x318, 1, "LockStatus", 2, Some(100), 2, &[3]),
        (
            "TelltaleAggregate",
            0x410,
            1,
            "TelltaleAggregate",
            8,
            Some(50),
            3,
            &[2],
        ),
        ("WheelSpeed", 0x260, 0, "WheelSpeed", 8, Some(20), 1, &[3]),
        (
            "DiagResponse",
            0x18DAF110,
            1,
            "DiagResponse",
            8,
            None,
            0,
            &[2, 3],
        ),
        (
            "HighVoltageStatus",
            0x18FF50E5,
            2,
            "HighVoltageStatus",
            24,
            Some(20),
            4,
            &[0, 3],
        ),
        ("CameraStatus", 0, 3, "CameraStatus", 64, Some(10), 5, &[3]),
    ];

    let mut frames = vec![];
    let mut pdu_items = vec![];
    let mut frame_mappings = vec![];
    let mut pdu_ecu_relations = vec![];
    let mut frame_ecu_relations = vec![];
    for (index, (frame, can_id, network, pdu_name, length, cycle, sender, receivers)) in
        pdus.iter().enumerate()
    {
        let id = index as u32;
        let ethernet = networks[*network as usize].medium == "Ethernet";
        frames.push(Frame {
            id: crate::model::FrameId(id),
            name: (*frame).into(),
            can_id: *can_id,
            network: crate::model::NetworkId(*network),
            length: *length,
            cycle_ms: *cycle,
            extended: !ethernet && *can_id > 0x7FF,
            can_fd: !ethernet && networks[*network as usize].can_fd && *length > 8,
            ethernet: ethernet.then(|| EthernetFrame {
                frame_type: "IEEE802.3".into(),
                ..Default::default()
            }),
            flexray: None,
            vlan_id: ethernet
                .then(|| networks[*network as usize].vlans.first().copied())
                .flatten(),
        });
        frame_mappings.push(crate::model::FramePduMapping {
            id: crate::model::FramePduMappingId(index as u32),
            frame: crate::model::FrameId(id),
            pdu: crate::model::PduId(id),
            start_position: 0,
            byte_order: ByteOrder::LeastSignificantFirst,
        });
        pdu_items.push(Pdu {
            id: crate::model::PduId(id),
            name: (*pdu_name).into(),
            length: *length,
            kind: Default::default(),
            header_type: Default::default(),
            selector: None,
            secured: None,
        });
        pdu_ecu_relations.push(crate::model::PduEcuRelation {
            id: crate::model::PduEcuRelationId(pdu_ecu_relations.len() as u32),
            pdu: crate::model::PduId(id),
            ecu: crate::model::EcuId(*sender),
            role: crate::model::RelationRole::Sender,
        });
        for receiver in *receivers {
            pdu_ecu_relations.push(crate::model::PduEcuRelation {
                id: crate::model::PduEcuRelationId(pdu_ecu_relations.len() as u32),
                pdu: crate::model::PduId(id),
                ecu: crate::model::EcuId(*receiver),
                role: crate::model::RelationRole::Receiver,
            });
        }
    }
    // A frame may be sent by more than one ECU, and a PDU may name a subset of
    // the frame's senders. These two frames demonstrate that hierarchy.
    for (pdu, ecu) in [(5, 2), (6, 4)] {
        pdu_ecu_relations.push(crate::model::PduEcuRelation {
            id: crate::model::PduEcuRelationId(pdu_ecu_relations.len() as u32),
            pdu: crate::model::PduId(pdu),
            ecu: crate::model::EcuId(ecu),
            role: crate::model::RelationRole::Sender,
        });
    }
    for frame in &frames {
        for relation in pdu_ecu_relations.iter().filter(|relation| {
            relation.pdu.get() == frame.id.get()
                && relation.role == crate::model::RelationRole::Sender
        }) {
            frame_ecu_relations.push(crate::model::FrameEcuRelation {
                id: crate::model::FrameEcuRelationId(frame_ecu_relations.len() as u32),
                frame: frame.id,
                ecu: relation.ecu,
                role: crate::model::RelationRole::Sender,
            });
        }
    }

    // Container, multiplexed and secured roots, plus a PDU that only travels
    // through SoAd. Child PDUs are carried by their root and get no frame.
    pdu_items.extend([
        Pdu {
            id: crate::model::PduId(10),
            name: "RadarStatus".into(),
            length: 4,
            kind: PduKind::Signal,
            header_type: Default::default(),
            selector: None,
            secured: None,
        },
        Pdu {
            id: crate::model::PduId(11),
            name: "UltrasonicStatus".into(),
            length: 2,
            kind: PduKind::Signal,
            header_type: Default::default(),
            selector: None,
            secured: None,
        },
        Pdu {
            id: crate::model::PduId(12),
            name: "SensorContainer".into(),
            length: 16,
            kind: PduKind::Container,
            header_type: ContainerHeaderType::Short,
            selector: None,
            secured: None,
        },
        Pdu {
            id: crate::model::PduId(13),
            name: "BodyCommand".into(),
            length: 8,
            kind: PduKind::Multiplexed,
            header_type: Default::default(),
            selector: None,
            secured: None,
        },
        Pdu {
            id: crate::model::PduId(14),
            name: "BodyCommandStatus".into(),
            length: 1,
            kind: PduKind::Signal,
            header_type: Default::default(),
            selector: None,
            secured: None,
        },
        Pdu {
            id: crate::model::PduId(15),
            name: "DoorCommand".into(),
            length: 2,
            kind: PduKind::Signal,
            header_type: Default::default(),
            selector: None,
            secured: None,
        },
        Pdu {
            id: crate::model::PduId(16),
            name: "LightCommand".into(),
            length: 2,
            kind: PduKind::Signal,
            header_type: Default::default(),
            selector: None,
            secured: None,
        },
        Pdu {
            id: crate::model::PduId(17),
            name: "PowertrainStatus".into(),
            length: 4,
            kind: PduKind::Signal,
            header_type: Default::default(),
            selector: None,
            secured: None,
        },
        Pdu {
            id: crate::model::PduId(18),
            name: "SecurePowertrain".into(),
            length: 32,
            kind: PduKind::Secured,
            header_type: Default::default(),
            selector: None,
            secured: Some(SecuredPdu {
                use_as_cryptographic_ipdu: false,
                use_secured_pdu_header: SecuredPduHeader::Header16,
                data_id: Some(0x1234),
                freshness_value_id: Some(0x5678),
                secured_area_offset: Some(4),
                secured_area_length: Some(24),
                authentication_props: Some(crate::model::SecureAuthenticationPropsId(0)),
                freshness_props: Some(crate::model::SecureFreshnessPropsId(0)),
                ..Default::default()
            }),
        },
        Pdu {
            id: crate::model::PduId(19),
            name: "ObjectList".into(),
            length: 128,
            kind: PduKind::Signal,
            header_type: Default::default(),
            selector: None,
            secured: None,
        },
    ]);
    for (id, name, pdu, can_id, network, length, cycle) in [
        (10, "SensorContainer", 12, 0x5A0, 2, 16, Some(20)),
        (11, "BodyCommand", 13, 0x320, 1, 8, Some(100)),
        (12, "SecurePowertrain", 18, 0x5B0, 2, 32, Some(20)),
    ] {
        let can_fd = networks[network].can_fd;
        frames.push(Frame {
            id: crate::model::FrameId(id),
            name: name.into(),
            can_id,
            network: crate::model::NetworkId(network as u32),
            length,
            cycle_ms: cycle,
            extended: false,
            can_fd: can_fd && length > 8,
            ethernet: None,
            flexray: None,
            vlan_id: None,
        });
        frame_mappings.push(crate::model::FramePduMapping {
            id: crate::model::FramePduMappingId(frame_mappings.len() as u32),
            frame: crate::model::FrameId(id),
            pdu: crate::model::PduId(pdu),
            start_position: 0,
            byte_order: ByteOrder::LeastSignificantFirst,
        });
    }
    for (pdu, sender, receivers) in [
        (12, 4, &[0, 3][..]),
        (13, 2, &[3][..]),
        (18, 1, &[0, 3, 4][..]),
        (19, 5, &[4][..]),
    ] {
        for (index, ecu) in std::iter::once(sender)
            .chain(receivers.iter().copied())
            .enumerate()
        {
            pdu_ecu_relations.push(crate::model::PduEcuRelation {
                id: crate::model::PduEcuRelationId(pdu_ecu_relations.len() as u32),
                pdu: crate::model::PduId(pdu),
                ecu: crate::model::EcuId(ecu),
                role: if index == 0 {
                    crate::model::RelationRole::Sender
                } else {
                    crate::model::RelationRole::Receiver
                },
            });
        }
    }
    for (frame, sender) in [(10, 4), (11, 2), (12, 1)] {
        frame_ecu_relations.push(crate::model::FrameEcuRelation {
            id: crate::model::FrameEcuRelationId(frame_ecu_relations.len() as u32),
            frame: crate::model::FrameId(frame),
            ecu: crate::model::EcuId(sender),
            role: crate::model::RelationRole::Sender,
        });
    }
    let contained_pdu_mappings = vec![
        ContainedPduMapping {
            id: crate::model::ContainedPduMappingId(0),
            container: crate::model::PduId(12),
            pdu: crate::model::PduId(10),
            header_id: 1,
            offset: 0,
        },
        ContainedPduMapping {
            id: crate::model::ContainedPduMappingId(1),
            container: crate::model::PduId(12),
            pdu: crate::model::PduId(11),
            header_id: 2,
            offset: 0,
        },
    ];
    let multiplexed_pdu_parts = vec![
        MultiplexedPduPart {
            id: crate::model::MultiplexedPduPartId(0),
            pdu: crate::model::PduId(13),
            part: crate::model::PduId(14),
            selector_code: None,
            initial: true,
        },
        MultiplexedPduPart {
            id: crate::model::MultiplexedPduPartId(1),
            pdu: crate::model::PduId(13),
            part: crate::model::PduId(15),
            selector_code: Some(1),
            initial: false,
        },
        MultiplexedPduPart {
            id: crate::model::MultiplexedPduPartId(2),
            pdu: crate::model::PduId(13),
            part: crate::model::PduId(16),
            selector_code: Some(2),
            initial: false,
        },
    ];
    let secured_pdu_payloads = vec![SecuredPduPayload {
        id: crate::model::SecuredPduPayloadId(0),
        secured: crate::model::PduId(18),
        payload: crate::model::PduId(17),
    }];
    let secure_authentication_props = vec![SecureAuthenticationProps {
        id: crate::model::SecureAuthenticationPropsId(0),
        name: "SecOCAuth".into(),
        auth_info_tx_length: Some(8),
    }];
    let secure_freshness_props = vec![SecureFreshnessProps {
        id: crate::model::SecureFreshnessPropsId(0),
        name: "SecOCFreshness".into(),
        freshness_value_length: Some(4),
        freshness_value_tx_length: Some(4),
        freshness_counter_sync_attempts: Some(3),
        freshness_timestamp_time_period_factor: Some(1),
        use_freshness_timestamp: false,
    }];

    let mut signals = vec![];
    let mut signal_mappings = vec![];
    let base_types = BaseType::platform_catalog();
    let base_ids: std::collections::HashMap<&str, crate::model::BaseTypeId> = base_types
        .iter()
        .map(|base| (base.name.as_str(), base.id))
        .collect();
    for (id, raw) in SIGNALS.iter().enumerate() {
        let id = id as u32;
        signals.push(Signal {
            id: crate::model::IsignalId(id),
            name: raw.name.into(),
            system_signal: None,
            length: raw.length,
            init_value: None,
            signed: raw.signed,
            factor: raw.factor,
            offset: raw.offset,
            min: raw.range.then_some(raw.min),
            max: raw.range.then_some(raw.max),
            min_open: false,
            max_open: false,
            unit: raw.unit.map(Into::into),
            compu_method: None,
            values: raw
                .values
                .iter()
                .map(|(value, label)| (*value, (*label).into()))
                .collect(),
            // A real matrix declares the storage type; the sample does too, so
            // generation has no bit-length guess to flag for review.
            base_type: Some(*base_ids.get(raw.base_type).unwrap_or_else(|| {
                panic!(
                    "the sample's base type {} is not a platform type",
                    raw.base_type
                )
            })),
            structured_type: None,
            comment: raw.comment.map(Into::into),
            duplicate_of: None,
        });
        signal_mappings.push(crate::model::IsignalPduMapping {
            id: crate::model::IsignalPduMappingId(id),
            isignal: crate::model::IsignalId(id),
            pdu: crate::model::PduId(raw.pdu),
            start_bit: raw.start,
            byte_order: if raw.intel {
                ByteOrder::LeastSignificantFirst
            } else {
                ByteOrder::MostSignificantFirst
            },
            update_bit: None,
        });
    }
    let id_of = |name: &str| {
        signals
            .iter()
            .find(|signal| signal.name == name)
            .map(|signal| signal.id)
            .expect("the sample group member exists")
    };
    if let Some(pdu) = pdu_items.iter_mut().find(|pdu| pdu.id.get() == 13) {
        pdu.selector = Some(SelectorField {
            start_bit: 0,
            length: 8,
            byte_order: ByteOrder::LeastSignificantFirst,
            signal: Some(id_of("BodyCommandSelector")),
        });
    }
    let group_members = [
        vec![
            id_of("WheelSpeedFrontLeft"),
            id_of("WheelSpeedFrontRight"),
            id_of("WheelSpeedRearLeft"),
            id_of("WheelSpeedRearRight"),
        ],
        vec![
            id_of("DriverDoorOpen"),
            id_of("PassengerDoorOpen"),
            id_of("RearDoorOpen"),
            id_of("BonnetOpen"),
            id_of("TrunkOpen"),
            id_of("CentralLockState"),
            id_of("DoorLockState"),
        ],
        vec![
            id_of("EngineSpeed"),
            id_of("TorqueRequestActual"),
            id_of("GearRatio"),
            id_of("ClutchSlip"),
        ],
        vec![
            id_of("ObjectDistance"),
            id_of("ObjectRelativeSpeed"),
            id_of("ObjectConfidence"),
            id_of("ObjectId"),
            id_of("ObjectClass"),
        ],
        vec![
            id_of("BodyCommandSelector"),
            id_of("BodyCommandCounter"),
            id_of("DoorCommandTarget"),
            id_of("LightCommandTarget"),
        ],
    ];
    let groups: Vec<SignalGroup> = [
        "WheelSpeeds",
        "ClosureStates",
        "PowertrainSignals",
        "CameraObjects",
        "BodyCommands",
    ]
    .iter()
    .enumerate()
    .map(|(id, name)| SignalGroup {
        id: crate::model::SignalGroupId(id as u32),
        name: (*name).into(),
    })
    .collect();
    let mut signal_group_members = vec![];
    for (group, members) in group_members.iter().enumerate() {
        for signal in members {
            signal_group_members.push(crate::model::SignalGroupMember {
                id: crate::model::SignalGroupMemberId(signal_group_members.len() as u32),
                group: crate::model::SignalGroupId(group as u32),
                isignal: *signal,
            });
        }
    }
    let mut signal_group_ecu_relations = vec![];
    for (index, senders) in [&[1, 4][..], &[2][..], &[0, 1][..], &[5][..], &[2][..]]
        .into_iter()
        .enumerate()
    {
        for ecu in senders {
            signal_group_ecu_relations.push(crate::model::SignalGroupEcuRelation {
                id: crate::model::SignalGroupEcuRelationId(signal_group_ecu_relations.len() as u32),
                group: crate::model::SignalGroupId(index as u32),
                ecu: crate::model::EcuId(*ecu),
            });
        }
    }
    let mut ecu_network_relations = vec![];
    for (ecu, attached) in [
        (0, &[0, 2][..]),
        (1, &[0, 2][..]),
        (2, &[1][..]),
        (3, &[0, 1, 3][..]),
        (4, &[2, 3][..]),
        (5, &[3][..]),
    ] {
        for network in attached {
            let connector_type = if networks[*network].medium.eq_ignore_ascii_case("Ethernet") {
                crate::model::EcuConnectorType::Ethernet
            } else {
                crate::model::EcuConnectorType::Can
            };
            ecu_network_relations.push(crate::model::EcuNetworkRelation {
                id: crate::model::EcuNetworkRelationId(ecu_network_relations.len() as u32),
                ecu: crate::model::EcuId(ecu as u32),
                network: crate::model::NetworkId(*network as u32),
                connector_type,
                default_vlan: None,
            });
        }
    }

    let units = [
        ("Rpm", "Revolutions per minute", "rpm", 1.0, 0.0),
        ("DegC", "Degree Celsius", "degC", 1.0, 0.0),
        ("Pct", "Percent", "%", 1.0, 0.0),
        ("Nm", "Newton metre", "Nm", 1.0, 0.0),
        ("Bar", "Bar", "bar", 1.0, 0.0),
        ("Kph", "Kilometres per hour", "km/h", 3.6, 0.0),
        ("Volt", "Volt", "V", 1.0, 0.0),
        ("Amp", "Ampere", "A", 1.0, 0.0),
        ("Meter", "Metre", "m", 1.0, 0.0),
        ("Mps", "Metre per second", "m/s", 1.0, 0.0),
    ]
    .iter()
    .enumerate()
    .map(
        |(id, (short_name, long_name, display_name, factor, offset))| Unit {
            id: crate::model::UnitId(id as u32),
            short_name: (*short_name).into(),
            long_name: (*long_name).into(),
            display_name: (*display_name).into(),
            factor_si_to_unit: *factor,
            offset_si_to_unit: *offset,
        },
    )
    .collect();

    let mut project = Project {
        name: "VehiclePlatform".into(),
        source_file,
        source_documents: vec![],
        source_paths: vec![],
        source_stamps: vec![],
        path: None,
        mock: true,
        stage: Default::default(),
        dirty: false,
        matrix_edited: false,
        matrix_origin: vec![],
        schema: Default::default(),
        comm: Comm {
            ecus,
            networks,
            ecu_network_relations,
            ecu_vlan_memberships: vec![],
            descriptions: vec![],
            frames,
            pdus: pdu_items,
            signals,
            base_types,
            frame_pdu_mappings: frame_mappings,
            isignal_pdu_mappings: signal_mappings,
            contained_pdu_mappings,
            multiplexed_pdu_parts,
            secured_pdu_payloads,
            secure_authentication_props,
            secure_freshness_props,
            system_signals: vec![],
            groups,
            signal_group_members,
            frame_ecu_relations,
            pdu_ecu_relations,
            signal_ecu_relations: vec![],
            signal_group_ecu_relations,
            units,
            compu_methods: vec![],
            socket_addresses: vec![],
            soad_bundles: vec![],
            gateway_routes: vec![],
            someip_services: vec![],
        },
        model: Default::default(),
        domains: Default::default(),
        mapping_baseline: None,
        rules: Rules::default(),
        export_ecus: vec![],
        diagnostics: vec![],
        generation: None,
        confirmed_types: vec![],
        provenance: Default::default(),
        export_report: None,
        matrix_report: None,
        supplier_files: vec![],
        logs: vec![],
        last_export: None,
        layout: vec![],
        revision: 0,
    };
    project.comm.socket_addresses = vec![
        SocketAddress {
            id: crate::model::SocketAddressId(0),
            name: "CameraSensorService".into(),
            network: Some(crate::model::NetworkId(3)),
            vlan_id: Some(100),
            ecu: Some(crate::model::EcuId(5)),
            endpoint: Some("camAep".into()),
            ip_address: Some("192.168.100.5".into()),
            network_mask: Some("255.255.255.0".into()),
            address_source: Some("FIXED".into()),
            default_gateway: Some("192.168.100.1".into()),
            transport: "UDP".into(),
            port: Some(30501),
            provided_services: vec!["CameraService".into()],
            consumed_services: vec![],
        },
        SocketAddress {
            id: crate::model::SocketAddressId(1),
            name: "SafetyControllerClient".into(),
            network: Some(crate::model::NetworkId(3)),
            vlan_id: Some(100),
            ecu: Some(crate::model::EcuId(4)),
            endpoint: Some("safetyAep".into()),
            ip_address: Some("192.168.100.4".into()),
            network_mask: Some("255.255.255.0".into()),
            address_source: Some("FIXED".into()),
            default_gateway: Some("192.168.100.1".into()),
            transport: "UDP".into(),
            port: Some(30502),
            provided_services: vec![],
            consumed_services: vec!["CameraService".into()],
        },
    ];
    project.comm.soad_bundles = vec![SoAdBundle {
        id: crate::model::SoAdBundleId(0),
        name: "CameraObjectBundle".into(),
        network: Some(crate::model::NetworkId(3)),
        vlan_id: Some(100),
        client: Some(crate::model::SocketAddressId(1)),
        server: Some(crate::model::SocketAddressId(0)),
        pdus: vec![SoAdPduRoute {
            pdu: crate::model::PduId(19),
            header_id: Some(7),
            routing_groups: vec!["/Vehicle/Adas".into()],
        }],
    }];
    let object_count = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "ObjectCount")
        .map(|signal| signal.id);
    let engine_speed = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineSpeed")
        .map(|signal| signal.id);
    project.comm.someip_services = vec![
        SomeIpService {
            id: crate::model::SomeIpServiceId(0),
            name: "CameraService".into(),
            network: Some(crate::model::NetworkId(3)),
            provider: Some(crate::model::EcuId(5)),
            service_id: 0x1001,
            instance_id: 1,
            major_version: 1,
            minor_version: 0,
            event_groups: vec![SomeIpEventGroup {
                id: 1,
                name: "CameraEvents".into(),
                events: vec![SomeIpEvent {
                    id: 0x8001,
                    name: "CameraObjectList".into(),
                    signal: object_count,
                }],
            }],
            methods: vec![SomeIpMethod {
                id: 1,
                name: "GetCameraStatus".into(),
                arguments: vec![SomeIpArgument {
                    name: "ObjectCount".into(),
                    signal: object_count,
                    direction: SomeIpArgumentDirection::In,
                }],
            }],
            fields: vec![SomeIpField {
                id: 1,
                name: "ObjectCount".into(),
                signal: object_count,
                getter_id: Some(1),
                setter_id: Some(2),
                notifier_id: Some(0x8001),
            }],
            consumers: vec![SomeIpConsumer {
                ecu: crate::model::EcuId(4),
                socket: Some(crate::model::SocketAddressId(1)),
                event_groups: vec![1],
            }],
            sd: SomeIpSdConfig {
                multicast_address: Some("239.0.0.1".into()),
                multicast_port: Some(30490),
                ttl: Some(3),
                initial_delay_min: Some(10),
                initial_delay_max: Some(100),
                repetition_base: Some(200),
                repetition_max: Some(3),
                cyclic_offer_delay: Some(1000),
            },
        },
        SomeIpService {
            id: crate::model::SomeIpServiceId(1),
            name: "VehicleSpeedService".into(),
            network: Some(crate::model::NetworkId(3)),
            provider: Some(crate::model::EcuId(3)),
            service_id: 0x1002,
            instance_id: 1,
            major_version: 1,
            minor_version: 2,
            event_groups: vec![SomeIpEventGroup {
                id: 2,
                name: "VehicleSpeedEvents".into(),
                events: vec![SomeIpEvent {
                    id: 0x8002,
                    name: "EngineSpeedEvent".into(),
                    signal: engine_speed,
                }],
            }],
            methods: vec![SomeIpMethod {
                id: 2,
                name: "GetVehicleSpeed".into(),
                arguments: vec![SomeIpArgument {
                    name: "EngineSpeed".into(),
                    signal: engine_speed,
                    direction: SomeIpArgumentDirection::Out,
                }],
            }],
            fields: vec![SomeIpField {
                id: 2,
                name: "EngineSpeed".into(),
                signal: engine_speed,
                getter_id: Some(3),
                setter_id: None,
                notifier_id: Some(0x8002),
            }],
            consumers: vec![SomeIpConsumer {
                ecu: crate::model::EcuId(0),
                socket: None,
                event_groups: vec![2],
            }],
            sd: SomeIpSdConfig {
                multicast_address: Some("239.0.0.1".into()),
                multicast_port: Some(30490),
                ttl: Some(3),
                initial_delay_min: Some(10),
                initial_delay_max: Some(100),
                repetition_base: Some(200),
                repetition_max: Some(3),
                cyclic_offer_delay: Some(1000),
            },
        },
    ];

    for relation in project.comm.ecu_network_relations.clone() {
        let Some(network) = project.comm.network(relation.network) else {
            continue;
        };
        if !network.medium.eq_ignore_ascii_case("Ethernet") {
            continue;
        }
        let vlans = network.vlans.clone();
        project
            .comm
            .set_ecu_vlans(relation.ecu, relation.network, &vlans);
        project
            .comm
            .set_default_vlan(relation.ecu, relation.network, vlans.first().copied());
    }
    if let (Some(gateway), Some(source), Some(target)) = (
        project
            .comm
            .ecus
            .iter()
            .find(|ecu| ecu.name == "ClusterDisplay")
            .map(|ecu| ecu.id),
        project
            .comm
            .pdus
            .iter()
            .find(|pdu| pdu.name == "EngineStatus")
            .map(|pdu| pdu.id),
        project
            .comm
            .pdus
            .iter()
            .find(|pdu| pdu.name == "CameraStatus")
            .map(|pdu| pdu.id),
    ) {
        project
            .comm
            .gateway_routes
            .push(crate::model::GatewayRoute {
                id: crate::model::GatewayRouteId(0),
                gateway,
                source_network: crate::model::NetworkId(0),
                source_pdu: source,
                target_network: crate::model::NetworkId(3),
                target_pdu: target,
                signal_mappings: vec![],
            });
    }
    crate::model::sync_encoding_catalog(&mut project);
    project.log(
        Phase::Import,
        format!(
            "Sample model loaded: {} signals, {} PDUs, {} frames, {} ECUs, {} networks.",
            project.comm.signals.len(),
            project.comm.pdus.len(),
            project.comm.frames.len(),
            project.comm.ecus.len(),
            project.comm.networks.len()
        ),
    );
    project.log(
        Phase::Import,
        "Sample also covers a ContainerIPdu, a Multiplexed I-PDU, a Secured I-PDU, SoAd sockets/bundles, two Ethernet VLANs and a cross-bus gateway route.",
    );
    project.log(
        Phase::Import,
        "No AUTOSAR version attribute in a hand-made sample; version checks are skipped.",
    );
    project
        .diagnostics
        .push(import_note(project.source_file.as_deref()));
    project
}

/// The one thing that must never be faked: where the data actually came from.
pub fn import_note(file: Option<&str>) -> Diagnostic {
    let file = file.unwrap_or("sample model");
    let mut note = Diagnostic::new(
        Severity::Info,
        "RXA-1000",
        format!("{file} 作为内置示例模型载入，不是解析的 ARXML。"),
        Phase::Import,
    );
    note.suggested_action = Some("请使用「导入矩阵」处理真实矩阵。".into());
    note
}
