//! Tests for the matrix writer: the written file must read back as the same
//! matrix, and anything that could not be carried over must be reported.

use crate::matrix_write;
use crate::model;
use crate::model::ByteOrder;
use crate::{arxml, mock};

fn sample() -> model::Project {
    let mut project = mock::sample(Some("VehiclePlatform_Communication.arxml".into()));
    model::apply_generation(&mut project);
    project
}

fn read_back(project: &model::Project) -> arxml::Import {
    let (text, report) = matrix_write::arxml(project);
    assert!(
        !text.is_empty(),
        "the sample matrix must write: {} {:?}",
        report.headline(),
        report.lines
    );
    assert!(!report.blocked(), "{}", report.headline());
    assert_eq!(
        crate::export::check_references(&text),
        Vec::<String>::new(),
        "every reference in the written matrix must resolve inside it"
    );
    arxml::parse_all(&[("written_matrix.arxml".to_string(), text)])
        .expect("read the written matrix")
}

/// One row per signal: the written matrix must still say the same name, place,
/// encoding and meaning. Matching on the tuple is what makes this work with the
/// sample's repeated signal names.
fn signal_shape(signal: &model::Signal, comm: &model::Comm) -> String {
    format!(
        "{}|{}|{}|{}|{:?}|{}|{}|{}|{}|{:?}|{:?}|{:?}",
        signal.name,
        comm.pdu_of(signal.id)
            .and_then(|id| comm.pdu(id))
            .map(|pdu| pdu.name.as_str())
            .unwrap_or("?"),
        comm.signal_start_bit(signal.id).unwrap_or(0),
        signal.length,
        comm.signal_byte_order(signal.id),
        signal.signed,
        signal.factor,
        signal.offset,
        signal.unit.clone().unwrap_or_default(),
        signal.values,
        expected_base(comm, signal),
        signal.comment
    )
}

/// The base type the file must state: the declared one, or the one the writer
/// chooses from width and sign for a signal that stated none.
fn expected_base(comm: &model::Comm, signal: &model::Signal) -> String {
    if let Some(base) = signal.base_type.and_then(|id| comm.base_type(id)) {
        return base.name.clone();
    }
    if signal.length <= 1 {
        return "boolean".into();
    }
    let width = if signal.length <= 8 {
        8
    } else if signal.length <= 16 {
        16
    } else if signal.length <= 32 {
        32
    } else {
        64
    };
    format!("{}{width}", if signal.signed { "sint" } else { "uint" })
}

fn sorted_shapes(comm: &model::Comm) -> Vec<String> {
    let mut shapes: Vec<String> = comm
        .signals
        .iter()
        .map(|signal| signal_shape(signal, comm))
        .collect();
    shapes.sort();
    shapes
}

#[test]
fn the_written_matrix_does_not_invent_system_signals() {
    let project = sample();
    let back = read_back(&project);
    for signal in &project.comm.signals {
        let pdu = project
            .comm
            .pdu_of(signal.id)
            .and_then(|id| project.comm.pdu(id))
            .map(|pdu| pdu.name.clone());
        let start = project.comm.signal_start_bit(signal.id);
        let restored_signal = back
            .comm
            .signals
            .iter()
            .find(|candidate| {
                candidate.name == signal.name
                    && back
                        .comm
                        .pdu_of(candidate.id)
                        .and_then(|id| back.comm.pdu(id))
                        .map(|pdu| pdu.name.clone())
                        == pdu
                    && back.comm.signal_start_bit(candidate.id) == start
            })
            .unwrap_or_else(|| panic!("signal {} was not read back", signal.name));
        assert_eq!(
            restored_signal.system_signal.is_some(),
            signal.system_signal.is_some(),
            "signal {} must keep whether it has a system signal",
            signal.name
        );
    }
}

#[test]
fn the_written_matrix_keeps_its_compu_method_names() {
    let project = sample();
    let back = read_back(&project);
    let mut restored = model::Project {
        comm: back.comm,
        ..Default::default()
    };
    model::sync_encoding_catalog(&mut restored);

    fn method_name(comm: &model::Comm, signal: &model::Signal) -> Option<String> {
        signal
            .compu_method
            .and_then(|id| comm.compu_methods.iter().find(|method| method.id == id))
            .map(|method| method.name.clone())
    }

    for signal in &project.comm.signals {
        let pdu = project
            .comm
            .pdu_of(signal.id)
            .and_then(|id| project.comm.pdu(id))
            .map(|pdu| pdu.name.clone());
        let start = project.comm.signal_start_bit(signal.id);
        let restored_signal = restored
            .comm
            .signals
            .iter()
            .find(|candidate| {
                candidate.name == signal.name
                    && restored
                        .comm
                        .pdu_of(candidate.id)
                        .and_then(|id| restored.comm.pdu(id))
                        .map(|pdu| pdu.name.clone())
                        == pdu
                    && restored.comm.signal_start_bit(candidate.id) == start
            })
            .unwrap_or_else(|| panic!("signal {} was not read back", signal.name));
        assert_eq!(
            method_name(&restored.comm, restored_signal),
            method_name(&project.comm, signal),
            "signal {} must keep the COMPU-METHOD name it was written with",
            signal.name
        );
    }
}

#[test]
fn signal_triggerings_and_ports_reach_the_vector_signal_views() {
    let project = sample();
    let (text, report) = matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert!(text.contains("<I-SIGNAL-TRIGGERINGS>"), "{text}");
    assert!(
        text.contains("<SHORT-NAME>EngineSpeedSignalTriggering</SHORT-NAME>"),
        "{text}"
    );
    assert!(
        text.contains("<I-SIGNAL-PORT-REF DEST=\"I-SIGNAL-PORT\">/ECU/EngineControl/EngineControlConnector/EngineSpeedOut</I-SIGNAL-PORT-REF>"),
        "{text}"
    );
    assert!(
        text.contains("<I-SIGNAL-PORT-REF DEST=\"I-SIGNAL-PORT\">/ECU/TransmissionControl/TransmissionControlConnector/EngineSpeedIn</I-SIGNAL-PORT-REF>"),
        "{text}"
    );
    assert!(text.contains("<I-SIGNAL-PORT>"), "{text}");
    assert!(
        text.contains("<DATA-TYPE-POLICY>OVERRIDE</DATA-TYPE-POLICY>"),
        "{text}"
    );
    assert!(!text.contains("<I-SIGNAL-TYPE>"), "{text}");
    assert!(!text.contains("<TRANSFER-PROPERTY>"), "{text}");
    assert!(!text.contains("<DYNAMIC-LENGTH>"), "{text}");
    assert!(
        text.contains(
            "<FIBEX-ELEMENT-REF DEST=\"I-SIGNAL\">/Matrix/Signals/EngineStatus/EngineSpeed</FIBEX-ELEMENT-REF>"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "<I-SIGNAL-TRIGGERING-REF DEST=\"I-SIGNAL-TRIGGERING\">/Cluster/CanPt/CanPtChannel/EngineTemperatureSignalTriggering</I-SIGNAL-TRIGGERING-REF>"
        ),
        "{text}"
    );
    assert!(
        text.contains("<SHORT-NAME>WheelSpeeds</SHORT-NAME>"),
        "{text}"
    );
    assert!(
        text.contains(
            "<SYSTEM-SIGNAL-REF DEST=\"SYSTEM-SIGNAL\">/Matrix/SystemSignals/WheelSpeed/WheelSpeedFrontLeft</SYSTEM-SIGNAL-REF>"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "<FIBEX-ELEMENT-REF DEST=\"I-SIGNAL-GROUP\">/Matrix/SignalGroups/WheelSpeed/WheelSpeeds</FIBEX-ELEMENT-REF>"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "<SYSTEM-SIGNAL-GROUP-REF DEST=\"SYSTEM-SIGNAL-GROUP\">/Matrix/SystemSignalGroups/WheelSpeeds</SYSTEM-SIGNAL-GROUP-REF>"
        ),
        "{text}"
    );
    assert!(
        text.contains("<SHORT-NAME>WheelSpeedsSignalGroupTriggering</SHORT-NAME>"),
        "{text}"
    );
    assert!(
        text.contains("<I-SIGNAL-GROUP-REF DEST=\"I-SIGNAL-GROUP\">/Matrix/SignalGroups/WheelSpeed/WheelSpeeds</I-SIGNAL-GROUP-REF>"),
        "{text}"
    );
    assert!(
        text.contains("<I-SIGNAL-GROUP-REF DEST=\"I-SIGNAL-GROUP\">/Matrix/SignalGroups/EngineStatus/PowertrainSignals</I-SIGNAL-GROUP-REF>"),
        "{text}"
    );
    assert!(
        text.contains("<I-SIGNAL-GROUP-REF DEST=\"I-SIGNAL-GROUP\">/Matrix/SignalGroups/GearboxStatus/PowertrainSignals</I-SIGNAL-GROUP-REF>"),
        "{text}"
    );
    assert!(text.contains("<SHORT-NAME>System</SHORT-NAME>"), "{text}");
    assert!(text.contains("<FIBEX-ELEMENTS>"), "{text}");
    assert!(
        text.contains("<FIBEX-ELEMENT-REF DEST=\"CAN-CLUSTER\">/Cluster/CanPt</FIBEX-ELEMENT-REF>"),
        "{text}"
    );
}

#[test]
fn the_matrix_declares_a_schema_the_old_vector_editor_supports() {
    let project = sample();
    let (text, _) = matrix_write::arxml(&project);
    assert!(text.contains("AUTOSAR_00050.xsd"), "{text}");
}

#[test]
fn every_can_channel_lists_its_ecus_as_comm_connectors() {
    let project = sample();
    let (text, report) = matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    let canpt = text
        .split("<CAN-CLUSTER>")
        .find(|part| part.contains("<SHORT-NAME>CanPt</SHORT-NAME>"))
        .expect("CanPt cluster");
    assert!(canpt.contains("<COMM-CONNECTORS>"), "{canpt}");
    assert!(
        canpt.contains(
            "DEST=\"CAN-COMMUNICATION-CONNECTOR\">/ECU/EngineControl/EngineControlConnector"
        ),
        "{canpt}"
    );
    assert!(
        canpt.contains("<PDU-TRIGGERING-REF DEST=\"PDU-TRIGGERING\">/Cluster/CanPt/CanPtChannel/EngineStatusPduTriggering</PDU-TRIGGERING-REF>"),
        "{canpt}"
    );
}

#[test]
fn a_can_fd_frame_writes_its_frame_support() {
    let project = sample();
    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    assert!(
        text.contains("<CAN-FD-FRAME-SUPPORT>true</CAN-FD-FRAME-SUPPORT>"),
        "a CAN FD frame must state its per-frame support"
    );
    let triggering = text
        .split("<CAN-FRAME-TRIGGERING>")
        .find(|part| part.contains("<SHORT-NAME>HighVoltageStatus</SHORT-NAME>"))
        .expect("HighVoltageStatus triggering");
    let support = triggering
        .find("<CAN-FD-FRAME-SUPPORT>")
        .expect("CAN FD support");
    let identifier = triggering.find("<IDENTIFIER>").expect("identifier");
    assert!(
        support < identifier,
        "CAN-FD-FRAME-SUPPORT must precede IDENTIFIER"
    );
    let back = read_back(&project);
    let status = back
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "HighVoltageStatus")
        .expect("HighVoltageStatus");
    assert!(status.can_fd, "the CAN FD frame reads back as FD");
    assert_eq!(status.length, 24);
    let engine = back
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "EngineStatus")
        .expect("EngineStatus");
    assert!(!engine.can_fd, "a classic CAN frame stays classic");
}

#[test]
fn a_declared_base_type_keeps_its_name_and_shape_on_the_way_back() {
    let mut project = sample();
    let id = project
        .comm
        .ensure_base_type("BaseType_Uint3_BE", 3, "NONE");
    let signal_id = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.length <= 3)
        .expect("the sample has a narrow signal")
        .id;
    let signal_name = project
        .comm
        .signal(signal_id)
        .expect("the signal")
        .name
        .clone();
    project
        .comm
        .signal_mut(signal_id)
        .expect("the signal")
        .base_type = Some(id);

    let (text, report) = matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert!(
        text.contains("<SHORT-NAME>BaseType_Uint3_BE</SHORT-NAME>"),
        "{text}"
    );
    assert!(
        text.contains("<BASE-TYPE-SIZE>3</BASE-TYPE-SIZE>"),
        "{text}"
    );
    assert!(
        text.contains(
            "<BASE-TYPE-REF DEST=\"SW-BASE-TYPE\">/Matrix/BaseTypes/BaseType_Uint3_BE</BASE-TYPE-REF>"
        ),
        "{text}"
    );

    let back = arxml::parse_all(&[("written.arxml".to_string(), text)]).expect("read it back");
    let base = back
        .comm
        .base_types
        .iter()
        .find(|base| base.name == "BaseType_Uint3_BE")
        .expect("the declared base type");
    assert_eq!((base.size, base.encoding.as_str()), (3, "NONE"));
    let signal = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == signal_name)
        .expect("the signal");
    assert_eq!(signal.base_type, Some(base.id));
}

#[test]
fn the_sample_matrix_survives_a_write_and_a_read() {
    let project = sample();
    let back = read_back(&project);
    assert_eq!(
        back.comm.signals.len(),
        project.comm.signals.len(),
        "signal count"
    );
    assert_eq!(back.comm.ecus.len(), project.comm.ecus.len());
    assert_eq!(back.comm.networks.len(), project.comm.networks.len());
    assert_eq!(back.comm.frames.len(), project.comm.frames.len());
    assert_eq!(back.comm.pdus.len(), project.comm.pdus.len());
    assert_eq!(back.comm.groups.len(), project.comm.groups.len());
    assert_eq!(
        sorted_shapes(&back.comm),
        sorted_shapes(&project.comm),
        "every signal must come back with the same place and meaning"
    );

    for pdu in &project.comm.pdus {
        let written = back
            .comm
            .pdus
            .iter()
            .find(|other| other.name == pdu.name)
            .unwrap_or_else(|| panic!("PDU {} missing", pdu.name));
        assert_eq!(written.length, pdu.length, "PDU {}", pdu.name);
        let mut expected_senders: Vec<&str> = project
            .comm
            .pdu_senders(pdu.id)
            .into_iter()
            .filter_map(|id| project.comm.ecu(id).map(|ecu| ecu.name.as_str()))
            .collect();
        let mut written_senders: Vec<&str> = back
            .comm
            .pdu_senders(written.id)
            .into_iter()
            .filter_map(|id| back.comm.ecu(id).map(|ecu| ecu.name.as_str()))
            .collect();
        expected_senders.sort();
        written_senders.sort();
        assert_eq!(
            written_senders, expected_senders,
            "senders of PDU {}",
            pdu.name
        );
        let mut receivers: Vec<&str> = back
            .comm
            .pdu_receivers(written.id)
            .into_iter()
            .filter_map(|id| back.comm.ecu(id).map(|ecu| ecu.name.as_str()))
            .collect();
        let mut expected: Vec<&str> = project
            .comm
            .pdu_receivers(pdu.id)
            .into_iter()
            .filter_map(|id| project.comm.ecu(id).map(|ecu| ecu.name.as_str()))
            .collect();
        receivers.sort();
        expected.sort();
        assert_eq!(receivers, expected, "receivers of PDU {}", pdu.name);
    }

    for frame in &project.comm.frames {
        let written = back
            .comm
            .frames
            .iter()
            .find(|other| other.name == frame.name)
            .unwrap_or_else(|| panic!("frame {} missing", frame.name));
        assert_eq!(written.can_id, frame.can_id, "CAN id of {}", frame.name);
        assert_eq!(written.length, frame.length, "length of {}", frame.name);
        let signal_root = project
            .comm
            .frame_pdu_id(frame.id)
            .and_then(|id| project.comm.pdu(id))
            .is_some_and(|pdu| pdu.kind == model::PduKind::Signal);
        if signal_root {
            assert_eq!(written.cycle_ms, frame.cycle_ms, "cycle of {}", frame.name);
        } else {
            assert_eq!(
                written.cycle_ms, None,
                "AUTOSAR carries no timing on the non-signal root of {}",
                frame.name
            );
        }
        assert_eq!(written.can_fd, frame.can_fd, "CAN FD of {}", frame.name);
        assert_eq!(
            project.comm.network(frame.network).map(|net| &net.name),
            back.comm.network(written.network).map(|net| &net.name),
            "network of {}",
            frame.name
        );
        assert_eq!(
            project
                .comm
                .frame_pdu_id(frame.id)
                .and_then(|id| project.comm.pdu(id))
                .map(|pdu| &pdu.name),
            back.comm
                .frame_pdu_id(written.id)
                .and_then(|id| back.comm.pdu(id))
                .map(|pdu| &pdu.name),
            "PDU of {}",
            frame.name
        );
    }

    for network in &project.comm.networks {
        let written = back
            .comm
            .networks
            .iter()
            .find(|other| other.name == network.name)
            .unwrap_or_else(|| panic!("network {} missing", network.name));
        assert_eq!(written.can_fd, network.can_fd, "CAN FD of {}", network.name);
        assert_eq!(
            written.data_rate, network.data_rate,
            "data rate of {}",
            network.name
        );
    }

    for ecu in &project.comm.ecus {
        let written = back
            .comm
            .ecus
            .iter()
            .find(|other| other.name == ecu.name)
            .unwrap_or_else(|| panic!("ECU {} missing", ecu.name));
        let mut expected: Vec<&str> = project
            .comm
            .networks_of_ecu(ecu.id)
            .iter()
            .filter_map(|id| project.comm.network(*id).map(|net| net.name.as_str()))
            .collect();
        let mut got: Vec<&str> = back
            .comm
            .networks_of_ecu(written.id)
            .iter()
            .filter_map(|id| back.comm.network(*id).map(|net| net.name.as_str()))
            .collect();
        expected.sort();
        got.sort();
        assert_eq!(got, expected, "networks of ECU {}", ecu.name);
    }

    for group in &project.comm.groups {
        let written = back
            .comm
            .groups
            .iter()
            .find(|other| other.name == group.name)
            .unwrap_or_else(|| panic!("signal group {} missing", group.name));
        let members = |group: &model::SignalGroup, comm: &model::Comm| {
            let mut names: Vec<String> = comm
                .group_members(group.id)
                .into_iter()
                .filter_map(|id| comm.signal(id))
                .map(|signal| {
                    format!(
                        "{}.{}",
                        comm.pdu_of(signal.id)
                            .and_then(|id| comm.pdu(id))
                            .map(|pdu| pdu.name.as_str())
                            .unwrap_or("?"),
                        signal.name
                    )
                })
                .collect();
            names.sort();
            names
        };
        assert_eq!(
            members(written, &back.comm),
            members(group, &project.comm),
            "members of signal group {}",
            group.name
        );
    }
}

/// Meaning that is not a number must survive the file: a text table, a unit and
/// a scaling all have to read back on the signal.
#[test]
fn a_text_table_a_unit_and_a_scaling_come_back() {
    let mut project = sample();
    let gear = project
        .comm
        .signals
        .iter_mut()
        .find(|signal| signal.name == "GearPosition")
        .expect("the gear signal");
    gear.values = vec![(0, "Park".into()), (1, "Drive".into())];
    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(text.contains("<CATEGORY>TEXTTABLE</CATEGORY>"));
    assert!(text.contains("<VT>Park</VT>"));
    assert!(
        text.contains("<UNIT-REF DEST=\"UNIT\">/Matrix/Units/Rpm</UNIT-REF>"),
        "a unit has to be written and referenced"
    );
    let back = arxml::parse_all(&[("written.arxml".into(), text)]).expect("read back");
    let written = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "GearPosition")
        .expect("the gear signal");
    assert_eq!(
        written.values,
        vec![(0, "Park".to_string()), (1, "Drive".to_string())]
    );
    let temperature = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineTemperature")
        .expect("the temperature signal");
    assert_eq!(temperature.factor, 0.5);
    assert_eq!(temperature.offset, -40.0);
    assert_eq!(temperature.unit.as_deref(), Some("degC"));
    assert!(temperature.comment.is_some(), "a comment must survive too");
}

/// A text table and a scaling are both written, as a combined compu method.
#[test]
fn a_text_table_and_a_scaling_are_written_together() {
    let mut project = sample();
    let gear = project
        .comm
        .signals
        .iter_mut()
        .find(|signal| signal.name == "GearPosition")
        .expect("the gear signal");
    gear.values = vec![(0, "Off".into()), (1, "On".into())];
    gear.factor = 2.0;
    gear.offset = 1.0;
    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        text.contains("<CATEGORY>SCALE_LINEAR_AND_TEXTTABLE</CATEGORY>"),
        "{text}"
    );
    assert!(text.contains("<COMPU-RATIONAL-COEFFS>"), "{text}");
    assert!(text.contains("<VT>Off</VT>"), "{text}");
    assert!(
        !report.lines.iter().any(|line| line.code == "RXA-3304"),
        "the combined method keeps both meanings"
    );
    let back = arxml::parse_all(&[("written.arxml".into(), text)]).expect("read back");
    let written = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "GearPosition")
        .expect("the gear signal");
    assert_eq!(written.factor, 2.0);
    assert_eq!(written.offset, 1.0);
    assert_eq!(written.values.len(), 2);
}

/// A frame the editor left without a PDU is still written, and the report says
/// the file will read back with no signals in it.
#[test]
fn a_frame_without_a_pdu_is_written_and_reported() {
    let mut project = sample();
    let frame = project.comm.frames[0].id;
    let carried = project.comm.frame_pdu_id(frame).expect("the frame mapping");
    crate::matrix::link_pdu_frame(&mut project, carried.get(), None);

    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3306" && line.action.is_some()),
        "the empty frame must be reported with an action"
    );
    let back = arxml::parse_all(&[("written.arxml".into(), text)]).expect("read back");
    let written = back
        .comm
        .frames
        .iter()
        .find(|other| other.name == project.comm.frames[0].name)
        .expect("the frame");
    assert!(back.comm.frame_pdu_id(written.id).is_none());
}

/// An Ethernet matrix is written as an ETHERNET-CLUSTER/ETHERNET-FRAME and
/// reads back with the same network medium, frame size and PDU.
#[test]
fn an_ethernet_matrix_survives_a_write_and_a_read() {
    use model::{ByteOrder, Ecu, EthernetFrame, Frame, Network, Pdu, Signal};

    let mut project = model::Project::default();
    project.name = "EthernetDemo".into();
    project.comm.ecus = vec![
        Ecu {
            id: model::EcuId(0),
            name: "Adas".into(),
            ethernet_mac: Some("02-00-00-00-00-01".into()),
        },
        Ecu {
            id: model::EcuId(1),
            name: "Gateway".into(),
            ethernet_mac: Some("02-00-00-00-00-02".into()),
        },
    ];
    project.comm.networks = vec![Network {
        id: model::NetworkId(0),
        name: "EthBackbone".into(),
        cluster: "Ethernet, 100000000 bit/s".into(),
        medium: "Ethernet".into(),
        can_fd: false,
        data_rate: None,
        vlans: vec![42],
        physical_layer: Some(model::EthernetPhysicalLayer::Base100T1),
        flexray: None,
    }];
    project.comm.ecu_network_relations = vec![
        model::EcuNetworkRelation {
            id: model::EcuNetworkRelationId(0),
            ecu: model::EcuId(0),
            network: model::NetworkId(0),
            connector_type: model::EcuConnectorType::Ethernet,
            default_vlan: Some(42),
        },
        model::EcuNetworkRelation {
            id: model::EcuNetworkRelationId(1),
            ecu: model::EcuId(1),
            network: model::NetworkId(0),
            connector_type: model::EcuConnectorType::Ethernet,
            default_vlan: Some(42),
        },
    ];
    project.comm.ecu_vlan_memberships = vec![
        model::EcuVlanMembership {
            id: model::EcuVlanMembershipId(0),
            ecu: model::EcuId(0),
            network: model::NetworkId(0),
            vlan: 42,
        },
        model::EcuVlanMembership {
            id: model::EcuVlanMembershipId(1),
            ecu: model::EcuId(1),
            network: model::NetworkId(0),
            vlan: 42,
        },
    ];
    project.comm.frames = vec![Frame {
        id: model::FrameId(0),
        name: "CameraStatus".into(),
        can_id: 0,
        network: model::NetworkId(0),
        length: 64,
        cycle_ms: Some(10),
        extended: false,
        can_fd: false,
        ethernet: Some(EthernetFrame {
            frame_type: "IEEE802.3".into(),
            ..Default::default()
        }),
        flexray: None,
        vlan_id: Some(42),
    }];
    project.comm.pdus = vec![Pdu {
        id: model::PduId(0),
        name: "CameraStatusPdu".into(),
        length: 64,
        kind: Default::default(),
        header_type: Default::default(),
        selector: None,
        secured: None,
    }];
    project.comm.signals = vec![Signal {
        id: model::IsignalId(0),
        name: "CameraFps".into(),
        system_signal: None,
        length: 8,
        init_value: None,
        signed: false,
        factor: 1.0,
        offset: 0.0,
        min: Some(0.0),
        max: Some(255.0),
        min_open: false,
        max_open: false,
        unit: Some("fps".into()),
        compu_method: None,
        values: vec![],
        base_type: Some(model::BaseTypeId(2)),
        structured_type: None,
        comment: None,
        duplicate_of: None,
    }];
    project.comm.frame_pdu_mappings = vec![model::FramePduMapping {
        id: model::FramePduMappingId(0),
        frame: model::FrameId(0),
        pdu: model::PduId(0),
        start_position: 0,
        byte_order: ByteOrder::LeastSignificantFirst,
    }];
    project.comm.isignal_pdu_mappings = vec![model::IsignalPduMapping {
        id: model::IsignalPduMappingId(0),
        isignal: model::IsignalId(0),
        pdu: model::PduId(0),
        start_bit: 0,
        byte_order: ByteOrder::LeastSignificantFirst,
        update_bit: None,
    }];
    project.comm.frame_ecu_relations = vec![model::FrameEcuRelation {
        id: model::FrameEcuRelationId(0),
        frame: model::FrameId(0),
        ecu: model::EcuId(0),
        role: model::RelationRole::Sender,
    }];
    project.comm.pdu_ecu_relations = vec![
        model::PduEcuRelation {
            id: model::PduEcuRelationId(0),
            pdu: model::PduId(0),
            ecu: model::EcuId(0),
            role: model::RelationRole::Sender,
        },
        model::PduEcuRelation {
            id: model::PduEcuRelationId(1),
            pdu: model::PduId(0),
            ecu: model::EcuId(1),
            role: model::RelationRole::Receiver,
        },
    ];

    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    assert!(text.contains("<ETHERNET-CLUSTER>"), "{text}");
    assert!(text.contains("<ETHERNET-FRAME>"), "{text}");
    assert!(text.contains("<ETHERNET-FRAME-TRIGGERING>"), "{text}");
    assert!(text.contains("<VLAN>"), "{text}");
    assert!(
        text.contains("<VLAN-IDENTIFIER>42</VLAN-IDENTIFIER>"),
        "{text}"
    );
    assert!(text.contains("<COUPLING-PORT>"), "{text}");
    assert_eq!(text.matches("<VLAN-MEMBERSHIP>").count(), 2, "{text}");
    assert!(
        text.contains("<DEFAULT-PRIORITY>0</DEFAULT-PRIORITY>"),
        "{text}"
    );
    assert!(
        text.contains("<VLAN-REF DEST=\"ETHERNET-PHYSICAL-CHANNEL\">/Cluster/EthBackbone/EthBackboneChannel</VLAN-REF>"),
        "{text}"
    );
    assert!(
        text.contains("<DEFAULT-VLAN-REF DEST=\"ETHERNET-PHYSICAL-CHANNEL\">/Cluster/EthBackbone/EthBackboneChannel</DEFAULT-VLAN-REF>"),
        "{text}"
    );
    assert!(
        text.contains("<PHYSICAL-LAYER-TYPE>100BASE-T1</PHYSICAL-LAYER-TYPE>"),
        "{text}"
    );
    assert!(
        text.contains("<MAC-UNICAST-ADDRESS>02:00:00:00:00:01</MAC-UNICAST-ADDRESS>"),
        "{text}"
    );
    assert!(!text.contains("<FRAME-TYPE>"), "{text}");
    assert!(!text.contains("<SPEED>"), "{text}");
    assert_eq!(crate::export::check_references(&text), Vec::<String>::new());

    let back = arxml::parse_all(&[("ethernet_matrix.arxml".into(), text)]).expect("read back");
    assert_eq!(back.comm.networks[0].medium, "Ethernet");
    assert_eq!(back.comm.networks[0].cluster, "Ethernet, 100000000 bit/s");
    assert_eq!(back.comm.networks[0].vlans, vec![42]);
    assert_eq!(back.comm.frames[0].vlan_id, Some(42));
    assert_eq!(
        back.comm.networks[0].physical_layer,
        Some(model::EthernetPhysicalLayer::Base100T1)
    );
    assert_eq!(
        back.comm.ecus[0].ethernet_mac.as_deref(),
        Some("02:00:00:00:00:01")
    );
    assert_eq!(back.comm.frames.len(), 1);
    assert_eq!(back.comm.frames[0].length, 64);
    assert!(back.comm.frames[0].ethernet.is_some());
    for ecu in &back.comm.ecus {
        assert_eq!(back.comm.ecu_vlans(ecu.id, model::NetworkId(0)), vec![42]);
        assert_eq!(
            back.comm.default_vlan(ecu.id, model::NetworkId(0)),
            Some(42)
        );
    }
    assert_eq!(
        back.comm.frame_pdu_id(back.comm.frames[0].id),
        Some(model::PduId(0))
    );
    assert_eq!(
        back.comm.pdu_senders(back.comm.pdus[0].id),
        vec![model::EcuId(0)]
    );
    assert_eq!(
        back.comm.pdu_receivers(back.comm.pdus[0].id),
        vec![model::EcuId(1)]
    );
}

/// A frame sender or receiver must be a member of the VLAN that carries the
/// frame; otherwise the file would define traffic on a port that cannot see it.
#[test]
fn an_ecu_outside_the_frame_vlan_stops_the_write() {
    let mut project = sample();
    let (frame_id, network, vlan) = project
        .comm
        .frames
        .iter()
        .find(|frame| frame.vlan_id.is_some())
        .map(|frame| {
            (
                frame.id,
                frame.network,
                frame.vlan_id.expect("the frame VLAN"),
            )
        })
        .expect("the sample has an Ethernet frame");
    let ecu = project
        .comm
        .frame_senders(frame_id)
        .into_iter()
        .find(|ecu| project.comm.ecu_vlans(*ecu, network).contains(&vlan))
        .expect("a sender in the frame VLAN");
    project.comm.set_ecu_vlans(ecu, network, &[]);
    project.comm.set_default_vlan(ecu, network, None);

    let (text, report) = matrix_write::arxml(&project);
    assert!(text.is_empty(), "the file must not be written");
    assert!(
        report.lines.iter().any(|line| {
            line.code == "RXA-3313"
                && line.kind == model::ReportKind::Blocked
                && line.object == Some(model::Key::new(model::Kind::Frame, frame_id))
        }),
        "the blocking row must name the frame: {:?}",
        report.lines
    );
}

/// An object the matrix points at but no longer contains must stop the write
/// instead of producing a file that is short of that object.
#[test]
fn a_dangling_reference_stops_the_write() {
    let mut project = sample();
    let pdu = project.comm.pdus[0].id;
    let next_id = project
        .comm
        .isignal_pdu_mappings
        .iter()
        .map(|mapping| mapping.id.get())
        .max()
        .unwrap_or(0)
        + 1;
    project
        .comm
        .isignal_pdu_mappings
        .push(model::IsignalPduMapping {
            id: model::IsignalPduMappingId(next_id),
            isignal: model::IsignalId(999),
            pdu,
            start_bit: 0,
            byte_order: ByteOrder::LeastSignificantFirst,
            update_bit: None,
        });
    let (text, report) = matrix_write::arxml(&project);
    assert!(text.is_empty(), "nothing may be written with a dangling id");
    assert!(report.blocked());
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3302" && line.kind == model::ReportKind::Blocked)
    );
}


/// Two signals of one PDU cannot share a short name inside one package; the
/// later one is renamed and the report says so, instead of dropping it.
#[test]
fn a_name_taken_inside_one_pdu_is_made_unique_and_reported() {
    let mut project = sample();
    let first = project.comm.signals[0].id;
    let pdu = project
        .comm
        .signal_pdu_id(first)
        .expect("the signal mapping");
    let first_name = project
        .comm
        .signal(first)
        .expect("the first signal")
        .name
        .clone();
    let second_index = project
        .comm
        .signals
        .iter()
        .position(|signal| project.comm.pdu_of(signal.id) == Some(pdu) && signal.id != first)
        .expect("a second signal in the same PDU");
    let second = &mut project.comm.signals[second_index];
    let id = second.id;
    second.name = first_name.clone();

    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3301" && line.object.map(|key| key.id) == Some(id.get())),
        "the rename must name the signal"
    );
    let back = arxml::parse_all(&[("written.arxml".into(), text)]).expect("read back");
    assert_eq!(back.comm.signals.len(), project.comm.signals.len());
    let mut seen: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
    for signal in &back.comm.signals {
        let pdu = back
            .comm
            .pdu_of(signal.id)
            .and_then(|id| back.comm.pdu(id))
            .map(|pdu| pdu.name.clone())
            .unwrap_or_default();
        assert!(
            seen.insert((pdu.clone(), signal.name.clone())),
            "two signals in PDU {pdu} were written with the same name"
        );
    }
    assert!(
        seen.iter()
            .any(|(_, name)| name.starts_with(first_name.as_str())),
        "the renamed signal must keep its original name as the stem"
    );
}

/// AUTOSAR compares SHORT-NAME uniqueness case-insensitively; the matrix writer
/// must not emit `ECU` and `ecu` into one `/ECU` package.
#[test]
fn names_that_differ_only_by_case_get_unique_short_names() {
    let mut project = sample();
    let first = project.comm.ecus[0].name.clone();
    project.comm.ecus[1].name = first.to_lowercase();
    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        report
            .lines
            .iter()
            .any(|line| { line.code == "RXA-3301" && line.severity() == model::Severity::Info }),
        "the case-only collision must be reported as Info"
    );
    assert_eq!(
        crate::export::check_references(&text),
        Vec::<String>::new(),
        "every reference in the written matrix must resolve inside it"
    );

    let back = arxml::parse_all(&[("written.arxml".into(), text)]).expect("read back");
    let mut names = std::collections::HashSet::new();
    for ecu in &back.comm.ecus {
        assert!(
            names.insert(ecu.name.to_ascii_lowercase()),
            "two ECUs were written with the same case-insensitive name: {}",
            ecu.name
        );
    }
}

/// The `COMPU-METHOD` the written matrix gives one signal, found through the
/// signal's `SYSTEM-SIGNAL` reference rather than by guessing its short name.
fn compu_method<'a, 'input>(
    doc: &'a roxmltree::Document<'input>,
    signal: &str,
) -> roxmltree::Node<'a, 'input> {
    let system = doc
        .descendants()
        .find(|node| {
            node.has_tag_name("SYSTEM-SIGNAL")
                && node
                    .children()
                    .any(|child| child.has_tag_name("SHORT-NAME") && child.text() == Some(signal))
        })
        .unwrap_or_else(|| panic!("SYSTEM-SIGNAL {signal}"));
    let path = system
        .descendants()
        .find(|node| node.has_tag_name("COMPU-METHOD-REF"))
        .and_then(|node| node.text())
        .unwrap_or_else(|| panic!("{signal} has no compu method"));
    let short = path.rsplit('/').next().unwrap_or_default();
    doc.descendants()
        .find(|node| {
            node.has_tag_name("COMPU-METHOD")
                && node
                    .children()
                    .any(|child| child.has_tag_name("SHORT-NAME") && child.text() == Some(short))
        })
        .unwrap_or_else(|| panic!("COMPU-METHOD {short}"))
}

/// A signal with no stated range must not be written as a single raw value:
/// `None` is the model's "no range", not a point at physical 0.
#[test]
fn an_unstated_range_does_not_become_a_raw_point() {
    let project = sample();
    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    let doc = roxmltree::Document::parse(&text).expect("matrix");
    let temperature = compu_method(&doc, "EngineTemperature");
    assert!(
        !temperature
            .descendants()
            .any(|node| node.has_tag_name("LOWER-LIMIT")),
        "no stated range must leave the scale open"
    );
    assert!(
        !temperature
            .descendants()
            .any(|node| node.has_tag_name("UPPER-LIMIT")),
        "no stated range must leave the scale open"
    );

    let coolant = compu_method(&doc, "CoolantLevel");
    let limits: Vec<f64> = coolant
        .descendants()
        .filter(|node| node.has_tag_name("LOWER-LIMIT") || node.has_tag_name("UPPER-LIMIT"))
        .filter_map(|node| node.text()?.trim().parse().ok())
        .collect();
    assert_eq!(
        limits,
        vec![0.0, 250.0],
        "physical 0..100 % at factor 0.4 is raw 0..250"
    );
}

/// A signal without a stated physical range writes an open compu scale; the
/// offset must not be mistaken for a lower or upper limit.
#[test]
fn an_unstated_range_writes_no_limits() {
    let mut project = sample();
    {
        let signal = project
            .comm
            .signals
            .iter_mut()
            .find(|signal| signal.name == "EngineTemperature")
            .expect("the temperature signal");
        signal.min = None;
        signal.max = None;
    }
    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    let doc = roxmltree::Document::parse(&text).expect("matrix");
    let compu = compu_method(&doc, "EngineTemperature");
    assert!(
        compu
            .descendants()
            .all(|node| !node.has_tag_name("LOWER-LIMIT") && !node.has_tag_name("UPPER-LIMIT")),
        "an unspecified range must stay open"
    );
}

/// Open and unbounded bounds survive a matrix write and read.
#[test]
fn an_open_unbounded_range_survives_a_matrix_write_and_read() {
    let mut project = sample();
    {
        let signal = project
            .comm
            .signals
            .iter_mut()
            .find(|signal| signal.name == "EngineTemperature")
            .expect("the temperature signal");
        signal.factor = 1.0;
        signal.offset = 0.0;
        signal.min = Some(10.0);
        signal.max = None;
        signal.min_open = true;
        signal.max_open = false;
    }
    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        text.contains("<LOWER-LIMIT INTERVAL-TYPE=\"OPEN\">10</LOWER-LIMIT>"),
        "an open lower bound must retain its interval type"
    );
    assert!(
        text.contains("<UPPER-LIMIT>INF</UPPER-LIMIT>"),
        "an unbounded upper side must be written as INF"
    );
    let back = arxml::parse_all(&[("written.arxml".into(), text)]).expect("read back");
    let written = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineTemperature")
        .expect("the temperature signal");
    assert_eq!((written.min, written.max), (Some(10.0), None));
    assert!(written.min_open);
    assert!(!written.max_open);
}

/// A computed raw limit must not carry binary noise into the file.
#[test]
fn computed_raw_limits_lose_binary_noise() {
    let mut project = sample();
    {
        let signal = project
            .comm
            .signals
            .iter_mut()
            .find(|signal| signal.name == "EngineTemperature")
            .expect("the temperature signal");
        signal.factor = 0.1;
        signal.offset = 0.0;
        signal.min = Some(0.0);
        signal.max = Some(102.30000000000001);
    }
    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        text.contains("<UPPER-LIMIT>1023</UPPER-LIMIT>"),
        "a computed raw limit must be written cleanly"
    );
    assert!(
        !text.contains("1023.0000000000001"),
        "binary noise must not reach the matrix file"
    );
}

/// A negative factor reverses the raw limits. The file must keep lower below
/// upper, and the reader must give back the physical range in the same order.
#[test]
fn a_negative_factor_keeps_raw_limits_ordered_and_reads_back() {
    let mut project = sample();
    {
        let signal = project
            .comm
            .signals
            .iter_mut()
            .find(|signal| signal.name == "EngineTemperature")
            .expect("the temperature signal");
        signal.factor = -0.5;
        signal.offset = 100.0;
        signal.min = Some(10.0);
        signal.max = Some(50.0);
    }
    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    let doc = roxmltree::Document::parse(&text).expect("matrix");
    let compu = compu_method(&doc, "EngineTemperature");
    let limit = |name: &str| -> f64 {
        compu
            .descendants()
            .find(|node| node.has_tag_name(name))
            .and_then(|node| node.text())
            .unwrap_or_else(|| panic!("{name}"))
            .trim()
            .parse()
            .expect("a number")
    };
    let (lower, upper) = (limit("LOWER-LIMIT"), limit("UPPER-LIMIT"));
    assert!(
        lower < upper,
        "a negative factor must not reverse the raw limits: {lower}..{upper}"
    );
    assert_eq!((lower, upper), (100.0, 180.0));
    drop(doc);

    let back = arxml::parse_all(&[("written.arxml".into(), text)]).expect("read back");
    let written = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineTemperature")
        .expect("the temperature signal");
    assert_eq!(written.factor, -0.5);
    assert_eq!(written.offset, 100.0);
    assert!(
        written.min.is_some_and(|min| (min - 10.0).abs() < 1e-9)
            && written.max.is_some_and(|max| (max - 50.0).abs() < 1e-9),
        "the physical range must come back in order: {:?}..{:?}",
        written.min,
        written.max
    );
}

/// A fan-out SystemSignal is written once and referenced by both I-Signals;
/// INIT-VALUE, the update bit and the PDU mapping fields survive the round trip.
#[test]
fn system_signal_fanout_and_mapping_properties_survive_a_write() {
    use model::ByteOrder;
    let mut project = model::Project::default();
    project.comm = model::Comm {
        ecus: vec![model::Ecu {
            id: model::EcuId(0),
            name: "Sender".into(),
            ethernet_mac: None,
        }],
        networks: vec![model::Network {
            id: model::NetworkId(0),
            name: "Bus".into(),
            cluster: "CAN, 500000 bit/s".into(),
            medium: "CAN".into(),
            can_fd: false,
            data_rate: None,
            vlans: vec![],
            physical_layer: None,
            flexray: None,
        }],
        frames: vec![
            model::Frame {
                id: model::FrameId(0),
                name: "F1".into(),
                can_id: 0x100,
                network: model::NetworkId(0),
                length: 8,
                cycle_ms: Some(10),
                extended: false,
                can_fd: false,
                ethernet: None,
                flexray: None,
                vlan_id: None,
            },
            model::Frame {
                id: model::FrameId(1),
                name: "F2".into(),
                can_id: 0x101,
                network: model::NetworkId(0),
                length: 8,
                cycle_ms: Some(10),
                extended: false,
                can_fd: false,
                ethernet: None,
                flexray: None,
                vlan_id: None,
            },
        ],
        pdus: vec![
            model::Pdu {
                id: model::PduId(0),
                name: "P1".into(),
                length: 2,
                kind: Default::default(),
                header_type: Default::default(),
                selector: None,
                secured: None,
            },
            model::Pdu {
                id: model::PduId(1),
                name: "P2".into(),
                length: 2,
                kind: Default::default(),
                header_type: Default::default(),
                selector: None,
                secured: None,
            },
        ],
        signals: vec![
            model::Signal {
                id: model::IsignalId(0),
                name: "Speed".into(),
                system_signal: Some(model::SystemSignalId(0)),
                length: 8,
                init_value: Some(3.0),
                signed: false,
                factor: 1.0,
                offset: 0.0,
                min: Some(0.0),
                max: Some(255.0),
                min_open: false,
                max_open: false,
                unit: None,
                compu_method: None,
                values: vec![],
                base_type: Some(model::BaseTypeId(2)),
                structured_type: None,
                comment: None,
                duplicate_of: None,
            },
            model::Signal {
                id: model::IsignalId(1),
                name: "SpeedCopy".into(),
                system_signal: Some(model::SystemSignalId(0)),
                length: 8,
                init_value: None,
                signed: false,
                factor: 1.0,
                offset: 0.0,
                min: Some(0.0),
                max: Some(255.0),
                min_open: false,
                max_open: false,
                unit: None,
                compu_method: None,
                values: vec![],
                base_type: Some(model::BaseTypeId(2)),
                structured_type: None,
                comment: None,
                duplicate_of: None,
            },
        ],
        frame_pdu_mappings: vec![
            model::FramePduMapping {
                id: model::FramePduMappingId(0),
                frame: model::FrameId(0),
                pdu: model::PduId(0),
                start_position: 0,
                byte_order: ByteOrder::MostSignificantFirst,
            },
            model::FramePduMapping {
                id: model::FramePduMappingId(1),
                frame: model::FrameId(1),
                pdu: model::PduId(1),
                start_position: 8,
                byte_order: ByteOrder::LeastSignificantFirst,
            },
        ],
        contained_pdu_mappings: vec![],
        multiplexed_pdu_parts: vec![],
        secured_pdu_payloads: vec![],
        secure_authentication_props: vec![],
        secure_freshness_props: vec![],
        base_types: model::BaseType::platform_catalog(),
        isignal_pdu_mappings: vec![
            model::IsignalPduMapping {
                id: model::IsignalPduMappingId(0),
                isignal: model::IsignalId(0),
                pdu: model::PduId(0),
                start_bit: 0,
                byte_order: ByteOrder::MostSignificantFirst,
                update_bit: Some(15),
            },
            model::IsignalPduMapping {
                id: model::IsignalPduMappingId(1),
                isignal: model::IsignalId(1),
                pdu: model::PduId(1),
                start_bit: 8,
                byte_order: ByteOrder::LeastSignificantFirst,
                update_bit: None,
            },
        ],
        system_signals: vec![model::SystemSignal {
            id: model::SystemSignalId(0),
            name: "SharedSpeed".into(),
        }],
        ecu_network_relations: vec![model::EcuNetworkRelation {
            id: model::EcuNetworkRelationId(0),
            ecu: model::EcuId(0),
            network: model::NetworkId(0),
            connector_type: model::EcuConnectorType::Can,
            default_vlan: None,
        }],
        ecu_vlan_memberships: vec![],
        descriptions: vec![],
        frame_ecu_relations: vec![
            model::FrameEcuRelation {
                id: model::FrameEcuRelationId(0),
                frame: model::FrameId(0),
                ecu: model::EcuId(0),
                role: model::RelationRole::Sender,
            },
            model::FrameEcuRelation {
                id: model::FrameEcuRelationId(1),
                frame: model::FrameId(1),
                ecu: model::EcuId(0),
                role: model::RelationRole::Sender,
            },
        ],
        pdu_ecu_relations: vec![
            model::PduEcuRelation {
                id: model::PduEcuRelationId(0),
                pdu: model::PduId(0),
                ecu: model::EcuId(0),
                role: model::RelationRole::Sender,
            },
            model::PduEcuRelation {
                id: model::PduEcuRelationId(1),
                pdu: model::PduId(1),
                ecu: model::EcuId(0),
                role: model::RelationRole::Sender,
            },
        ],
        signal_ecu_relations: vec![],
        signal_group_members: vec![],
        signal_group_ecu_relations: vec![],
        groups: vec![],
        units: vec![],
        compu_methods: vec![],
        socket_addresses: vec![],
        soad_bundles: vec![],
        gateway_routes: vec![],
        someip_services: vec![],
    };

    let (text, report) = matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert_eq!(text.matches("<SYSTEM-SIGNAL>").count(), 1, "{text}");
    assert_eq!(text.matches("<I-SIGNAL>").count(), 2, "{text}");
    assert!(text.contains("<INIT-VALUE>"), "{text}");
    assert!(text.contains("<VALUE>3</VALUE>"), "{text}");
    assert!(
        text.contains("<UPDATE-INDICATION-BIT-POSITION>15</UPDATE-INDICATION-BIT-POSITION>"),
        "{text}"
    );
    assert!(
        text.contains("<START-POSITION>8</START-POSITION>"),
        "{text}"
    );
    assert!(
        text.contains("<PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-FIRST</PACKING-BYTE-ORDER>"),
        "{text}"
    );

    let back = arxml::parse_all(&[("written.arxml".into(), text)]).expect("read back");
    assert_eq!(back.comm.system_signals.len(), 1);
    let speed = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "Speed")
        .expect("the first instance");
    let copy = back
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "SpeedCopy")
        .expect("the second instance");
    assert_eq!(speed.system_signal, Some(model::SystemSignalId(0)));
    assert_eq!(copy.system_signal, Some(model::SystemSignalId(0)));
    assert_eq!(speed.init_value, Some(3.0));
    assert_eq!(back.comm.signal_update_bit(speed.id), Some(15));
    assert_eq!(back.comm.signal_start_bit(copy.id), Some(8));
    assert_eq!(
        back.comm.signal_byte_order(speed.id),
        Some(ByteOrder::MostSignificantFirst)
    );
    let second = back
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "F2")
        .expect("the second frame");
    assert_eq!(
        back.comm
            .frame_pdu_mapping(second.id)
            .unwrap()
            .start_position,
        8
    );
}

/// DESC is the human-readable explanation of a matrix object. Every supported
/// object kind must carry it through the matrix writer and reader.
#[test]
fn descriptions_survive_a_matrix_write_and_read() {
    use model::{Key, Kind};

    let mut project = sample();
    let network = project.comm.networks[0].id;
    let frame = project.comm.frames[0].id;
    let pdu = project.comm.pdus[0].id;
    let ecu = project.comm.ecus[0].id;
    let group = project.comm.groups[0].id;
    let signal = project.comm.signals[0].id;
    project
        .comm
        .set_description(Key::new(Kind::Network, network), Some("Backbone bus"));
    project.comm.set_description(
        Key::new(Kind::Frame, frame),
        Some("Frame described by hand"),
    );
    project
        .comm
        .set_description(Key::new(Kind::Pdu, pdu), Some("PDU description"));
    project
        .comm
        .set_description(Key::new(Kind::Ecu, ecu), Some("Gateway ECU"));
    project.comm.set_description(
        Key::new(Kind::SignalGroup, group),
        Some("Wheel speed group"),
    );
    project.comm.signal_mut(signal).unwrap().comment = Some("Wheel speed".into());

    let network_name = project.comm.network(network).unwrap().name.clone();
    let frame_name = project.comm.frame(frame).unwrap().name.clone();
    let pdu_name = project.comm.pdu(pdu).unwrap().name.clone();
    let ecu_name = project.comm.ecu(ecu).unwrap().name.clone();
    let group_name = project.comm.group(group).unwrap().name.clone();
    let signal_name = project.comm.signal(signal).unwrap().name.clone();

    let (text, report) = matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    let back = arxml::parse_all(&[("descriptions.arxml".to_string(), text)])
        .expect("read the written descriptions");
    assert_eq!(
        back.comm
            .network(
                back.comm
                    .networks
                    .iter()
                    .find(|item| item.name == network_name)
                    .unwrap()
                    .id
            )
            .and_then(|_| back.comm.description(Key::new(
                Kind::Network,
                back.comm
                    .networks
                    .iter()
                    .find(|item| item.name == network_name)
                    .unwrap()
                    .id
            ))),
        Some("Backbone bus")
    );
    assert_eq!(
        back.comm
            .frame(
                back.comm
                    .frames
                    .iter()
                    .find(|item| item.name == frame_name)
                    .unwrap()
                    .id
            )
            .and_then(|_| back.comm.description(Key::new(
                Kind::Frame,
                back.comm
                    .frames
                    .iter()
                    .find(|item| item.name == frame_name)
                    .unwrap()
                    .id
            ))),
        Some("Frame described by hand")
    );
    assert_eq!(
        back.comm
            .pdu(
                back.comm
                    .pdus
                    .iter()
                    .find(|item| item.name == pdu_name)
                    .unwrap()
                    .id
            )
            .and_then(|_| back.comm.description(Key::new(
                Kind::Pdu,
                back.comm
                    .pdus
                    .iter()
                    .find(|item| item.name == pdu_name)
                    .unwrap()
                    .id
            ))),
        Some("PDU description")
    );
    assert_eq!(
        back.comm
            .ecu(
                back.comm
                    .ecus
                    .iter()
                    .find(|item| item.name == ecu_name)
                    .unwrap()
                    .id
            )
            .and_then(|_| back.comm.description(Key::new(
                Kind::Ecu,
                back.comm
                    .ecus
                    .iter()
                    .find(|item| item.name == ecu_name)
                    .unwrap()
                    .id
            ))),
        Some("Gateway ECU")
    );
    assert_eq!(
        back.comm
            .signal(
                back.comm
                    .signals
                    .iter()
                    .find(|item| item.name == signal_name)
                    .unwrap()
                    .id
            )
            .and_then(|signal| signal.comment.as_deref()),
        Some("Wheel speed")
    );
    assert_eq!(
        back.comm
            .group(
                back.comm
                    .groups
                    .iter()
                    .find(|item| item.name == group_name)
                    .unwrap()
                    .id
            )
            .and_then(|_| back.comm.description(Key::new(
                Kind::SignalGroup,
                back.comm
                    .groups
                    .iter()
                    .find(|item| item.name == group_name)
                    .unwrap()
                    .id
            ))),
        Some("Wheel speed group")
    );
}

/// R23-11 SystemTemplate has no portable SOME/IP service instance element, so
/// the matrix ARXML omits the deployment; the project and interface export
/// still carry it.
#[test]
fn someip_services_stay_out_of_the_matrix_arxml() {
    let project = sample();
    let (text, report) = matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert!(
        !text.contains("SOMEIP-SERVICE-INSTANCE-DEPLOYMENT"),
        "{text}"
    );
    assert!(
        !text.contains("SOMEIP-SERVICE-INTERFACE-DEPLOYMENT"),
        "{text}"
    );
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3320" && line.reason.contains("does not carry")),
        "the report names the omitted service deployment"
    );
    assert_eq!(project.comm.someip_services.len(), 2);
    let back = read_back(&project);
    assert!(back.comm.someip_services.is_empty());
}
