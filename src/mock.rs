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
    ByteOrder, Comm, Diagnostic, Ecu, EthernetFrame, Frame, Network, Pdu, Phase, Project, Rules,
    Severity, Signal, SignalGroup, Unit,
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
        .range(-500.0, 500.0),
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
    .map(|(id, (name, networks))| Ecu {
        id: id as u32,
        name: (*name).into(),
        networks: networks.clone(),
        ethernet_mac: match *name {
            "ClusterDisplay" => Some("02:00:00:00:00:03".into()),
            "SafetyController" => Some("02:00:00:00:00:04".into()),
            "CameraSensor" => Some("02:00:00:00:00:05".into()),
            _ => None,
        },
    })
    .collect();

    let networks: Vec<Network> = [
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
        |(id, (name, cluster, medium, can_fd, data_rate, vlan_id, physical_layer, ecus))| Network {
            id: id as u32,
            name: (*name).into(),
            cluster: (*cluster).into(),
            medium: (*medium).into(),
            can_fd: *can_fd,
            data_rate: *data_rate,
            vlan_id: *vlan_id,
            physical_layer: *physical_layer,
            ecus: ecus.clone(),
        },
    )
    .collect();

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
    for (index, (frame, can_id, network, pdu_name, length, cycle, sender, receivers)) in
        pdus.iter().enumerate()
    {
        let id = index as u32;
        let ethernet = networks[*network as usize].medium == "Ethernet";
        frames.push(Frame {
            id,
            name: (*frame).into(),
            can_id: *can_id,
            network: *network,
            length: *length,
            cycle_ms: *cycle,
            extended: !ethernet && *can_id > 0x7FF,
            can_fd: !ethernet && networks[*network as usize].can_fd && *length > 8,
            ethernet: ethernet.then(|| EthernetFrame {
                frame_type: "IEEE802.3".into(),
                ..Default::default()
            }),
            senders: vec![*sender],
        });
        frame_mappings.push(crate::model::FramePduMapping {
            id: index as u32,
            frame: id,
            pdu: id,
            start_position: 0,
            byte_order: ByteOrder::LeastSignificantFirst,
        });
        pdu_items.push(Pdu {
            id,
            name: (*pdu_name).into(),
            length: *length,
            frame: Some(id),
            sender: *sender,
            senders: vec![*sender],
            receivers: receivers.to_vec(),
            signals: vec![],
            kind: Default::default(),
            header_type: Default::default(),
            contained: vec![],
            container: None,
        });
    }
    // A frame may be sent by more than one ECU, and a PDU may name a subset of
    // the frame's senders. These two frames demonstrate that hierarchy.
    pdu_items[5].senders.push(2); // TelltaleAggregate: ClusterDisplay + BodyControl
    pdu_items[6].senders.push(4); // WheelSpeed: TransmissionControl + SafetyController
    for (index, frame) in frames.iter_mut().enumerate() {
        if let Some(pdu) = pdu_items.get(index) {
            frame.senders = pdu.senders.clone();
        }
    }

    let mut signals = vec![];
    let mut signal_mappings = vec![];
    for (id, raw) in SIGNALS.iter().enumerate() {
        let id = id as u32;
        signals.push(Signal {
            id,
            name: raw.name.into(),
            system_signal: None,
            length: raw.length,
            init_value: None,
            signed: raw.signed,
            factor: raw.factor,
            offset: raw.offset,
            min: raw.min,
            max: raw.max,
            unit: raw.unit.map(Into::into),
            compu_method: None,
            values: raw
                .values
                .iter()
                .map(|(value, label)| (*value, (*label).into()))
                .collect(),
            // A real matrix declares the storage type; the sample does too, so
            // generation has no bit-length guess to flag for review.
            base_type: Some(raw.base_type.into()),
            comment: raw.comment.map(Into::into),
            duplicate_of: None,
            senders: vec![],
        });
        signal_mappings.push(crate::model::IsignalPduMapping {
            id,
            isignal: id,
            pdu: raw.pdu,
            start_bit: raw.start,
            byte_order: if raw.intel {
                ByteOrder::LeastSignificantFirst
            } else {
                ByteOrder::MostSignificantFirst
            },
            update_bit: None,
        });
    }
    for mapping in &signal_mappings {
        if let Some(pdu) = pdu_items.get_mut(mapping.pdu as usize) {
            pdu.signals.push(mapping.isignal);
        }
    }

    let id_of = |name: &str| {
        signals
            .iter()
            .find(|signal| signal.name == name)
            .map(|signal| signal.id)
            .expect("the sample group member exists")
    };
    let groups = vec![
        SignalGroup {
            id: 0,
            name: "WheelSpeeds".into(),
            signals: vec![
                id_of("WheelSpeedFrontLeft"),
                id_of("WheelSpeedFrontRight"),
                id_of("WheelSpeedRearLeft"),
                id_of("WheelSpeedRearRight"),
            ],
            senders: vec![1, 4],
        },
        SignalGroup {
            id: 1,
            name: "ClosureStates".into(),
            signals: vec![
                id_of("DriverDoorOpen"),
                id_of("PassengerDoorOpen"),
                id_of("RearDoorOpen"),
                id_of("BonnetOpen"),
                id_of("TrunkOpen"),
                id_of("CentralLockState"),
                id_of("DoorLockState"),
            ],
            senders: vec![2],
        },
        SignalGroup {
            id: 2,
            name: "PowertrainSignals".into(),
            signals: vec![
                id_of("EngineSpeed"),
                id_of("TorqueRequestActual"),
                id_of("GearRatio"),
                id_of("ClutchSlip"),
            ],
            senders: vec![0, 1],
        },
        SignalGroup {
            id: 3,
            name: "CameraObjects".into(),
            signals: vec![
                id_of("ObjectDistance"),
                id_of("ObjectRelativeSpeed"),
                id_of("ObjectConfidence"),
                id_of("ObjectId"),
                id_of("ObjectClass"),
            ],
            senders: vec![5],
        },
    ];
    let grouped: std::collections::HashSet<u32> = groups
        .iter()
        .flat_map(|group| group.signals.iter().copied())
        .collect();
    let pdu_of_signal: std::collections::HashMap<u32, u32> = signal_mappings
        .iter()
        .map(|mapping| (mapping.isignal, mapping.pdu))
        .collect();
    for signal in &mut signals {
        if !grouped.contains(&signal.id)
            && let Some(pdu) = pdu_of_signal
                .get(&signal.id)
                .and_then(|id| pdu_items.get(*id as usize))
        {
            signal.senders = pdu.senders.clone();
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
            id: id as u32,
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
        source_paths: vec![],
        source_stamps: vec![],
        path: None,
        mock: true,
        stage: Default::default(),
        dirty: false,
        matrix_edited: false,
        matrix_origin: vec![],
        comm: Comm {
            ecus,
            networks,
            frames,
            pdus: pdu_items,
            signals,
            frame_pdu_mappings: frame_mappings,
            isignal_pdu_mappings: signal_mappings,
            system_signals: vec![],
            groups,
            units,
            compu_methods: vec![],
        },
        model: Default::default(),
        rules: Rules::default(),
        export_ecus: vec![],
        diagnostics: vec![],
        generation: None,
        confirmed_types: vec![],
        provenance: Default::default(),
        export_report: None,
        matrix_report: None,
        logs: vec![],
        last_export: None,
        layout: vec![],
        revision: 0,
    };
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
        format!("{file} was loaded as the built-in sample model, not parsed as ARXML."),
        Phase::Import,
    );
    note.suggested_action = Some("Use Import ARXML to work on a real matrix.".into());
    note
}
