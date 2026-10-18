//! A hand-made communication matrix, shaped like what Phase 1 will parse.
//!
//! It is not a real import: every screen that can reach this data marks it as
//! sample data, and the counts come from the file below, not from anything on
//! disk. It deliberately keeps rough edges a real matrix has — a signal name
//! used by two ECUs, a duplicated signal, physical scaling that implies an
//! application data type nobody declared — so the conflict, unmapped and
//! needs-review states are reachable without inventing them later.

use crate::model::{
    ByteOrder, Comm, Diagnostic, Ecu, Frame, Network, Pdu, Phase, Project, Rules, Severity, Signal,
    SignalGroup,
};

/// Signals of the sample matrix: `(name, pdu, start, length, signed, intel,
/// factor, offset, min, max, unit)`.
struct Raw<'a> {
    name: &'a str,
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
    comment: Option<&'a str>,
}

const fn sig(name: &str, pdu: u32, start: u32, length: u32) -> Raw<'_> {
    Raw {
        name,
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
        comment: None,
    }
}

impl<'a> Raw<'a> {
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

    const fn comment(mut self, comment: &'a str) -> Self {
        self.comment = Some(comment);
        self
    }
}

const SIGNALS: &[Raw<'_>] = &[
    // P_EngineStatus, sent by EngineControl
    sig("EngineSpeed", 0, 0, 16).unit("rpm").range(0.0, 6500.0),
    sig("EngineTemperature", 0, 16, 8)
        .scale(0.5, -40.0)
        .unit("degC")
        .comment("Scaled 0.5, offset -40 as in the OEM matrix."),
    sig("CoolantLevel", 0, 24, 3),
    sig("EngineRunning", 0, 27, 1),
    sig("TorqueRequestActual", 0, 32, 13)
        .signed()
        .scale(0.1, 0.0)
        .unit("Nm")
        .range(-500.0, 500.0),
    sig("OilPressure", 0, 48, 8).scale(0.2, 0.0).unit("bar"),
    // P_GearboxStatus, sent by TransmissionControl
    sig("GearPosition", 1, 0, 4),
    sig("GearRatio", 1, 4, 16).intel().scale(0.001, 0.0),
    sig("ClutchSlip", 1, 24, 12)
        .signed()
        .scale(0.1, 0.0)
        .unit("rpm"),
    sig("TransmissionMode", 1, 36, 2),
    sig("TransmissionOverTemp", 1, 38, 1),
    // P_TorqueDriverRequest, sent by ClusterDisplay (driver input)
    sig("AcceleratorPedal", 2, 0, 8).scale(0.4, 0.0).unit("%"),
    sig("BrakeSwitch", 2, 8, 1),
    // P_DoorLayout, sent by BodyControl
    sig("DoorLockStatus", 3, 0, 1),
    sig("DriverDoorOpen", 3, 1, 1),
    sig("PassengerDoorOpen", 3, 2, 1),
    sig("RearDoorOpen", 3, 3, 2),
    sig("BonnetOpen", 3, 5, 1),
    // P_LockStatus, also sent by BodyControl on the body CAN
    sig("CentralLockState", 4, 0, 2),
    // Same name as the door layout signal but a different width, so the naming
    // rule really does produce two elements wanting one name inside one interface.
    sig("DoorLockStatus", 4, 2, 2).comment("Same name as the door layout signal; different PDU."),
    // P_TelltaibAggregate, sent by ClusterDisplay
    sig("TelltaibEngine", 5, 0, 2),
    sig("TelltaibAbs", 5, 2, 2),
    sig("TelltaibAirbag", 5, 4, 2),
    // P_WheelSpeed, sent by TransmissionControl
    sig("WheelSpeedFrontLeft", 6, 0, 13)
        .scale(0.056, 0.0)
        .unit("km/h"),
    sig("WheelSpeedFrontRight", 6, 13, 13)
        .scale(0.056, 0.0)
        .unit("km/h"),
    sig("WheelSpeedRearLeft", 6, 26, 13)
        .scale(0.056, 0.0)
        .unit("km/h"),
    // Duplicated definition of EngineSpeed inside the diagnostic PDU.
    sig("EngineSpeed", 7, 0, 8)
        .scale(4.0, 0.0)
        .unit("rpm")
        .comment("Coarse copy used by the diagnostic responder."),
];

pub fn sample(source_file: Option<String>) -> Project {
    let ecus = [
        ("EngineControl", vec![0]),
        ("TransmissionControl", vec![0]),
        ("BodyControl", vec![1]),
        ("ClusterDisplay", vec![0, 1]),
    ]
    .iter()
    .enumerate()
    .map(|(id, (name, networks))| Ecu {
        id: id as u32,
        name: (*name).into(),
        networks: networks.clone(),
    })
    .collect();

    let networks = [
        ("PowertrainCan", "PT1", "CAN", vec![0, 1, 3]),
        ("BodyCan", "BD1", "CAN", vec![2, 3]),
    ]
    .iter()
    .enumerate()
    .map(|(id, (name, cluster, medium, ecus))| Network {
        id: id as u32,
        name: (*name).into(),
        cluster: (*cluster).into(),
        medium: (*medium).into(),
        ecus: ecus.clone(),
    })
    .collect();

    // `(frame name, can-id, network, pdu name, length, cycle, sender, receivers)`
    let pdus: &[(&str, u32, u32, &str, u32, Option<u32>, u32, &[u32])] = &[
        (
            "EngineStatus",
            0x1A0,
            0,
            "P_EngineStatus",
            8,
            Some(10),
            0,
            &[1, 3],
        ),
        (
            "GearboxStatus",
            0x220,
            0,
            "P_GearboxStatus",
            6,
            Some(20),
            1,
            &[0, 3],
        ),
        (
            "TorqueDriverRequest",
            0x0C1,
            0,
            "P_TorqueDriverRequest",
            4,
            Some(10),
            3,
            &[0],
        ),
        (
            "DoorLayout",
            0x310,
            1,
            "P_DoorLayout",
            8,
            Some(100),
            2,
            &[3],
        ),
        (
            "LockStatus",
            0x318,
            1,
            "P_LockStatus",
            2,
            Some(100),
            2,
            &[3],
        ),
        (
            "TelltaibAggregate",
            0x410,
            1,
            "P_TelltaibAggregate",
            8,
            Some(50),
            3,
            &[2],
        ),
        ("WheelSpeed", 0x260, 0, "P_WheelSpeed", 8, Some(20), 1, &[3]),
        (
            "DiagResponse",
            0x7E8,
            1,
            "P_DiagResponse",
            8,
            None,
            0,
            &[2, 3],
        ),
    ];

    let mut frames = vec![];
    let mut pdu_items = vec![];
    for (index, (frame, can_id, network, pdu_name, length, cycle, sender, receivers)) in
        pdus.iter().enumerate()
    {
        let id = index as u32;
        frames.push(Frame {
            id,
            name: (*frame).into(),
            can_id: *can_id,
            network: *network,
            pdu: id,
            length: *length,
            cycle_ms: *cycle,
        });
        pdu_items.push(Pdu {
            id,
            name: (*pdu_name).into(),
            length: *length,
            frame: Some(id),
            sender: *sender,
            receivers: receivers.to_vec(),
            signals: vec![],
        });
    }

    // The last signal duplicates EngineSpeed; the generator skips it by rule.
    let duplicate_of = vec![SIGNALS.len() as u32 - 1];
    let mut signals = vec![];
    for (id, raw) in SIGNALS.iter().enumerate() {
        let id = id as u32;
        signals.push(Signal {
            id,
            name: raw.name.into(),
            pdu: raw.pdu,
            start_bit: raw.start,
            length: raw.length,
            signed: raw.signed,
            byte_order: if raw.intel {
                ByteOrder::LeastSignificantFirst
            } else {
                ByteOrder::MostSignificantFirst
            },
            factor: raw.factor,
            offset: raw.offset,
            min: raw.min,
            max: raw.max,
            unit: raw.unit.map(Into::into),
            // A DBC-style matrix states the bit length and the sign, not the
            // storage type, so every type the sample makes is a choice to confirm.
            base_type: None,
            comment: raw.comment.map(Into::into),
            duplicate_of: duplicate_of.contains(&id).then_some(0),
        });
    }
    for signal in &signals {
        if let Some(pdu) = pdu_items.get_mut(signal.pdu as usize) {
            pdu.signals.push(signal.id);
        }
    }

    let groups = vec![
        SignalGroup {
            id: 0,
            name: "WheelSpeedGroup".into(),
            signals: vec![23, 24, 25],
        },
        SignalGroup {
            id: 1,
            name: "DoorStateGroup".into(),
            signals: vec![13, 14, 15, 16, 17],
        },
    ];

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
            groups,
        },
        model: Default::default(),
        rules: Rules::default(),
        export_ecus: vec![],
        diagnostics: vec![],
        generation: None,
        confirmed_types: vec![],
        provenance: Default::default(),
        export_report: None,
        logs: vec![],
        last_export: None,
        layout: vec![],
        revision: 0,
    };
    project.log(
        Phase::Import,
        "Sample model loaded: 27 signals, 8 PDUs, 8 frames, 4 ECUs, 2 networks.",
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
