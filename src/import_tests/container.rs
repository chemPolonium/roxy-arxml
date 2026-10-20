//! ContainerIPdu parsing: the container references PDU triggerings, and each
//! contained signal PDU states its header ID.

use super::read;
use crate::matrix::{self, ContainedPduEdit, MatrixEdit};
use crate::model::{self, ContainerHeaderType, Key, Kind, PduKind, Project, Severity};

const MATRIX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://autosar.org/schema/r4.0 AUTOSAR_4-2-1.xsd">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Cluster</SHORT-NAME><ELEMENTS>
      <CAN-CLUSTER><SHORT-NAME>CanFd</SHORT-NAME><CAN-CLUSTER-VARIANTS><CAN-CLUSTER-CONDITIONAL>
        <BAUDRATE>500000</BAUDRATE>
        <CAN-FD-BAUDRATE>2000000</CAN-FD-BAUDRATE>
        <CAN-FRAME-TRIGGERINGS>
          <CAN-FRAME-TRIGGERING><SHORT-NAME>FT_F</SHORT-NAME>
            <FRAME-REF DEST="CAN-FRAME">/Frames/F</FRAME-REF>
            <CAN-ADDRESSING-MODE>STANDARD</CAN-ADDRESSING-MODE>
            <IDENTIFIER>256</IDENTIFIER>
            <CAN-FD-FRAME-SUPPORT>true</CAN-FD-FRAME-SUPPORT>
          </CAN-FRAME-TRIGGERING>
        </CAN-FRAME-TRIGGERINGS>
      </CAN-CLUSTER-CONDITIONAL></CAN-CLUSTER-VARIANTS></CAN-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Frames</SHORT-NAME><ELEMENTS>
      <CAN-FRAME><SHORT-NAME>F</SHORT-NAME><FRAME-LENGTH>32</FRAME-LENGTH>
        <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>PF</SHORT-NAME>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <PDU-REF DEST="CONTAINER-I-PDU">/Pdus/Cont</PDU-REF>
          <START-POSITION>0</START-POSITION>
        </PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
      </CAN-FRAME>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Triggers</SHORT-NAME><ELEMENTS>
      <PDU-TRIGGERING><SHORT-NAME>TrigA</SHORT-NAME>
        <I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/PduA</I-PDU-REF>
      </PDU-TRIGGERING>
      <PDU-TRIGGERING><SHORT-NAME>TrigB</SHORT-NAME>
        <I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/PduB</I-PDU-REF>
      </PDU-TRIGGERING>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Pdus</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>PduA</SHORT-NAME><LENGTH>4</LENGTH>
        <CONTAINED-I-PDU-PROPS><COLLECTION-SEMANTICS>LAST-IS-BEST</COLLECTION-SEMANTICS><HEADER-ID-SHORT-HEADER>1</HEADER-ID-SHORT-HEADER></CONTAINED-I-PDU-PROPS>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>MA</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/SigA</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL-I-PDU><SHORT-NAME>PduB</SHORT-NAME><LENGTH>6</LENGTH>
        <CONTAINED-I-PDU-PROPS><COLLECTION-SEMANTICS>LAST-IS-BEST</COLLECTION-SEMANTICS><HEADER-ID-SHORT-HEADER>2</HEADER-ID-SHORT-HEADER></CONTAINED-I-PDU-PROPS>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>MB</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/SigB</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <CONTAINER-I-PDU><SHORT-NAME>Cont</SHORT-NAME><LENGTH>32</LENGTH>
        <CONTAINED-PDU-TRIGGERING-REFS>
          <CONTAINED-PDU-TRIGGERING-REF DEST="PDU-TRIGGERING">/Triggers/TrigA</CONTAINED-PDU-TRIGGERING-REF>
          <CONTAINED-PDU-TRIGGERING-REF DEST="PDU-TRIGGERING">/Triggers/TrigB</CONTAINED-PDU-TRIGGERING-REF>
        </CONTAINED-PDU-TRIGGERING-REFS>
        <HEADER-TYPE>SHORT-HEADER</HEADER-TYPE>
        <RX-ACCEPT-CONTAINED-I-PDU>ACCEPT-CONFIGURED</RX-ACCEPT-CONTAINED-I-PDU>
      </CONTAINER-I-PDU>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>SigA</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL><SHORT-NAME>SigB</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>PduGroups</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>G_tx</SHORT-NAME><COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS><I-SIGNAL-I-PDU-REF-CONDITIONAL>
          <I-SIGNAL-I-PDU-REF DEST="CONTAINER-I-PDU">/Pdus/Cont</I-SIGNAL-I-PDU-REF>
        </I-SIGNAL-I-PDU-REF-CONDITIONAL></I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>G_rx</SHORT-NAME><COMMUNICATION-DIRECTION>IN</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS><I-SIGNAL-I-PDU-REF-CONDITIONAL>
          <I-SIGNAL-I-PDU-REF DEST="CONTAINER-I-PDU">/Pdus/Cont</I-SIGNAL-I-PDU-REF>
        </I-SIGNAL-I-PDU-REF-CONDITIONAL></I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>SenderEcu</SHORT-NAME>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/PduGroups/G_tx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
      </ECU-INSTANCE>
      <ECU-INSTANCE><SHORT-NAME>ReceiverEcu</SHORT-NAME>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/PduGroups/G_rx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;

#[test]
fn a_container_pdu_survives_a_matrix_write_and_read() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm.clone(),
        ..Default::default()
    };
    project.name = "ContainerMatrix".into();
    let (text, report) = crate::matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    assert!(text.contains("<CONTAINER-I-PDU>"));
    assert!(text.contains("<HEADER-ID-SHORT-HEADER>1</HEADER-ID-SHORT-HEADER>"));
    assert!(text.contains("<COLLECTION-SEMANTICS>LAST-IS-BEST</COLLECTION-SEMANTICS>"));
    assert!(text.contains(
        "<RX-ACCEPT-CONTAINED-I-PDU>ACCEPT-CONFIGURED</RX-ACCEPT-CONTAINED-I-PDU>"
    ));
    assert!(text.contains("<PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>"));
    assert!(text.contains("<START-POSITION>0</START-POSITION>"));
    assert!(text.contains("<PDU-TRIGGERING>"));
    assert!(text.contains("<CAN-FD-FRAME-SUPPORT>true</CAN-FD-FRAME-SUPPORT>"));
    let back = crate::arxml::parse_all(&[("written.arxml".to_string(), text)])
        .expect("read the written matrix");
    let container = back
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Cont")
        .expect("the written container");
    assert_eq!(container.kind, PduKind::Container);
    assert_eq!(container.header_type, ContainerHeaderType::Short);
    assert_eq!(back.comm.container_mappings(container.id).len(), 2);
    assert_eq!(back.comm.pdu_signal_ids(container.id).len(), 2);
    let frame = back
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "F")
        .expect("the written frame");
    assert!(frame.can_fd);
    assert_eq!(back.comm.frame_pdu_id(frame.id), Some(container.id));
    let senders: Vec<&str> = back
        .comm
        .frame_senders(frame.id)
        .iter()
        .filter_map(|id| back.comm.ecu(*id).map(|ecu| ecu.name.as_str()))
        .collect();
    let receivers: Vec<&str> = back
        .comm
        .frame_receivers(frame.id)
        .iter()
        .filter_map(|id| back.comm.ecu(*id).map(|ecu| ecu.name.as_str()))
        .collect();
    assert_eq!(senders, ["SenderEcu"]);
    assert_eq!(receivers, ["ReceiverEcu"]);
}

#[test]
fn container_edits_keep_the_container_valid() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    let container = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Cont")
        .expect("the container")
        .id;
    let error = matrix::apply_edit(
        &mut project,
        Key::new(Kind::Pdu, container),
        &MatrixEdit {
            length: Some(10),
            ..Default::default()
        },
    )
    .expect_err("a 10-byte container cannot hold two headers and two PDUs");
    assert!(error.contains("needs at least"), "{error}");

    let child = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "PduA")
        .expect("the contained PDU")
        .id;
    let error = matrix::apply_edit(
        &mut project,
        Key::new(Kind::Pdu, child),
        &MatrixEdit {
            frame: Some(Some(0)),
            ..Default::default()
        },
    )
    .expect_err("a contained PDU cannot be mapped to a frame");
    assert!(error.contains("contained PDU"), "{error}");
}

#[test]
fn a_container_can_be_created_from_unframed_signal_pdus() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    let old = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Cont")
        .expect("the old container")
        .id;
    let frame = project.comm.frames[0].id;
    let a = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "PduA")
        .expect("PduA")
        .id;
    let b = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "PduB")
        .expect("PduB")
        .id;
    matrix::delete(&mut project, Key::new(Kind::Pdu, old));
    assert!(project.comm.frame_pdu_id(frame).is_none());
    assert!(project.comm.pdu_container(a).is_none());

    let id = matrix::create(
        &mut project,
        Kind::Pdu,
        &MatrixEdit {
            name: Some("Cont2".into()),
            length: Some(32),
            pdu_kind: Some(PduKind::Container),
            header_type: Some(ContainerHeaderType::Short),
            contained: Some(vec![
                ContainedPduEdit {
                    pdu: a.get(),
                    header_id: 1,
                    offset: 0,
                },
                ContainedPduEdit {
                    pdu: b.get(),
                    header_id: 2,
                    offset: 0,
                },
            ]),
            frame: Some(Some(frame.get())),
            ..Default::default()
        },
    )
    .expect("create a container from the freed signal PDUs");
    let container = project.comm.pdu(id).expect("the new container");
    assert_eq!(container.kind, PduKind::Container);
    assert_eq!(container.header_type, ContainerHeaderType::Short);
    assert_eq!(project.comm.pdu_frame(model::PduId(id)), Some(frame));
    assert_eq!(project.comm.frame_pdu_id(frame), Some(model::PduId(id)));
    assert_eq!(project.comm.pdu_container(a), Some(model::PduId(id)));
    assert_eq!(project.comm.pdu_container(b), Some(model::PduId(id)));
    assert_eq!(project.comm.pdu_frame(a), None);
}

#[test]
fn a_container_pdu_carries_its_contained_signal_pdus() {
    let import = read(MATRIX);
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "RXA-1140"
                && diagnostic.severity == Severity::Error),
        "{:?}",
        import
            .diagnostics
            .iter()
            .map(|diagnostic| &diagnostic.message)
            .collect::<Vec<_>>()
    );
    let container = import
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Cont")
        .expect("the container");
    assert_eq!(container.kind, PduKind::Container);
    assert_eq!(container.header_type, ContainerHeaderType::Short);
    assert_eq!(container.length, 32);
    let ids: Vec<u32> = import
        .comm
        .container_mappings(container.id)
        .iter()
        .map(|mapping| mapping.header_id)
        .collect();
    assert_eq!(ids, [1, 2]);
    for (name, header_id) in [("PduA", 1), ("PduB", 2)] {
        let child = import
            .comm
            .pdus
            .iter()
            .find(|pdu| pdu.name == name)
            .expect("the contained PDU");
        assert_eq!(import.comm.pdu_container(child.id), Some(container.id));
        assert_eq!(import.comm.pdu_frame(child.id), None);
        assert!(
            import
                .comm
                .container_mappings(container.id)
                .iter()
                .any(|mapping| mapping.pdu == child.id && mapping.header_id == header_id)
        );
    }
    let frame = import
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "F")
        .expect("the frame");
    assert!(frame.can_fd);
    assert_eq!(import.comm.frame_pdu_id(frame.id), Some(container.id));
    assert_eq!(import.comm.pdu_signal_ids(container.id).len(), 2);
    let senders: Vec<&str> = import
        .comm
        .frame_senders(frame.id)
        .iter()
        .filter_map(|id| import.comm.ecu(*id).map(|ecu| ecu.name.as_str()))
        .collect();
    let receivers: Vec<&str> = import
        .comm
        .frame_receivers(frame.id)
        .iter()
        .filter_map(|id| import.comm.ecu(*id).map(|ecu| ecu.name.as_str()))
        .collect();
    assert_eq!(senders, ["SenderEcu"]);
    assert_eq!(receivers, ["ReceiverEcu"]);

    let mut project = Project {
        comm: import.comm.clone(),
        ..Default::default()
    };
    model::apply_generation(&mut project);
    let elements: Vec<&str> = project
        .model
        .elements
        .iter()
        .map(|element| element.name.as_str())
        .collect();
    assert!(elements.contains(&"SigA"), "{elements:?}");
    assert!(elements.contains(&"SigB"), "{elements:?}");
    assert_eq!(
        project
            .model
            .interfaces
            .iter()
            .find(|interface| interface.name.contains('F'))
            .map(|interface| interface.elements.len()),
        Some(2),
        "contained signals group under the container's frame"
    );
}
