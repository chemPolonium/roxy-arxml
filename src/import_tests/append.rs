//! Appending a second ARXML extract to a project that is already open.

use crate::append;
use crate::arxml::parse_all;
use crate::matrix;
use crate::model::{Key, Kind, PduId, Project};

pub(crate) const FIRST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://autosar.org/schema/r4.0 AUTOSAR_4-2-1.xsd">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Cluster</SHORT-NAME><ELEMENTS>
      <CAN-CLUSTER><SHORT-NAME>CanA</SHORT-NAME><CAN-CLUSTER-VARIANTS><CAN-CLUSTER-CONDITIONAL>
        <BAUDRATE>500000</BAUDRATE>
        <CAN-FRAME-TRIGGERINGS><CAN-FRAME-TRIGGERING><SHORT-NAME>FT_A</SHORT-NAME>
          <FRAME-REF DEST="CAN-FRAME">/Frames/FrameA</FRAME-REF>
          <CAN-ADDRESSING-MODE>STANDARD</CAN-ADDRESSING-MODE>
          <IDENTIFIER>256</IDENTIFIER>
        </CAN-FRAME-TRIGGERING></CAN-FRAME-TRIGGERINGS>
      </CAN-CLUSTER-CONDITIONAL></CAN-CLUSTER-VARIANTS></CAN-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Frames</SHORT-NAME><ELEMENTS>
      <CAN-FRAME><SHORT-NAME>FrameA</SHORT-NAME><FRAME-LENGTH>8</FRAME-LENGTH>
        <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>MA</SHORT-NAME>
          <PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/PduA</PDU-REF>
        </PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
      </CAN-FRAME>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Pdus</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>PduA</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>MSA</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/SignalA</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>GroupA_tx</SHORT-NAME><COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS><I-SIGNAL-I-PDU-REF-CONDITIONAL>
          <I-SIGNAL-I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/PduA</I-SIGNAL-I-PDU-REF>
        </I-SIGNAL-I-PDU-REF-CONDITIONAL></I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>SignalA</SHORT-NAME><LENGTH>8</LENGTH>
        <NETWORK-REPRESENTATION-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <BASE-TYPE-REF DEST="SW-BASE-TYPE">/Types/MyU8</BASE-TYPE-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></NETWORK-REPRESENTATION-PROPS>
      </I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Types</SHORT-NAME><ELEMENTS>
      <SW-BASE-TYPE><SHORT-NAME>MyU8</SHORT-NAME><BASE-TYPE-SIZE>8</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>NONE</BASE-TYPE-ENCODING></SW-BASE-TYPE>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>EcuA</SHORT-NAME>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/Pdus/GroupA_tx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;

pub(crate) const SECOND: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://autosar.org/schema/r4.0 AUTOSAR_4-2-1.xsd">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>ClusterB</SHORT-NAME><ELEMENTS>
      <CAN-CLUSTER><SHORT-NAME>CanB</SHORT-NAME><CAN-CLUSTER-VARIANTS><CAN-CLUSTER-CONDITIONAL>
        <BAUDRATE>500000</BAUDRATE>
        <CAN-FRAME-TRIGGERINGS><CAN-FRAME-TRIGGERING><SHORT-NAME>FT_B</SHORT-NAME>
          <FRAME-PORT-REFS><FRAME-PORT-REF DEST="FRAME-PORT">/ECU/EcuB/CanConn/FrameBPort</FRAME-PORT-REF></FRAME-PORT-REFS>
          <FRAME-REF DEST="CAN-FRAME">/FramesB/FrameB</FRAME-REF>
          <CAN-ADDRESSING-MODE>STANDARD</CAN-ADDRESSING-MODE>
          <IDENTIFIER>512</IDENTIFIER>
        </CAN-FRAME-TRIGGERING></CAN-FRAME-TRIGGERINGS>
      </CAN-CLUSTER-CONDITIONAL></CAN-CLUSTER-VARIANTS></CAN-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>FramesB</SHORT-NAME><ELEMENTS>
      <CAN-FRAME><SHORT-NAME>FrameB</SHORT-NAME><FRAME-LENGTH>8</FRAME-LENGTH>
        <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>MB</SHORT-NAME>
          <PDU-REF DEST="I-SIGNAL-I-PDU">/PdusB/PduB</PDU-REF>
        </PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
      </CAN-FRAME>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>PdusB</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>PduB</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>MSB</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/SignalsB/SignalB</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>GroupB_tx</SHORT-NAME><COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS>
          <I-SIGNAL-I-PDU-REF-CONDITIONAL><I-SIGNAL-I-PDU-REF DEST="I-SIGNAL-I-PDU">/PdusB/PduB</I-SIGNAL-I-PDU-REF></I-SIGNAL-I-PDU-REF-CONDITIONAL>
          <I-SIGNAL-I-PDU-REF-CONDITIONAL><I-SIGNAL-I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/PduA</I-SIGNAL-I-PDU-REF></I-SIGNAL-I-PDU-REF-CONDITIONAL>
        </I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>SignalsB</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>SignalB</SHORT-NAME><LENGTH>8</LENGTH>
        <NETWORK-REPRESENTATION-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <BASE-TYPE-REF DEST="SW-BASE-TYPE">/Types/MyU8</BASE-TYPE-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></NETWORK-REPRESENTATION-PROPS>
      </I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECU</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>EcuB</SHORT-NAME>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/PdusB/GroupB_tx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;

fn combined() -> crate::arxml::Import {
    parse_all(&[
        ("comfort.arxml".to_string(), FIRST.to_string()),
        ("body.arxml".to_string(), SECOND.to_string()),
    ])
    .expect("read both files together")
}

fn first_project() -> Project {
    let import = parse_all(&[("comfort.arxml".to_string(), FIRST.to_string())])
        .expect("read the first file");
    Project {
        name: "Append".into(),
        source_file: Some("comfort.arxml".into()),
        comm: import.comm,
        provenance: import.provenance,
        ..Default::default()
    }
}

#[test]
fn appending_keeps_current_objects_and_adds_the_new_ones() {
    let mut project = first_project();
    let pdu_a = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "PduA")
        .expect("PduA")
        .id;
    matrix::rename(&mut project, Key::new(Kind::Pdu, pdu_a), "PduARenamed");
    let rules = project.rules.clone();

    let report = append::append(&mut project, &combined());
    assert_eq!(report.counts.ecus, 1);
    assert_eq!(report.counts.networks, 1);
    assert_eq!(report.counts.frames, 1);
    assert_eq!(report.counts.pdus, 1);
    assert_eq!(report.counts.signals, 1, "only SignalB is new");

    assert!(
        project.comm.pdu(pdu_a).is_some_and(|pdu| pdu.name == "PduARenamed"),
        "the rename survives"
    );
    assert!(project.comm.signals.iter().any(|signal| signal.name == "SignalB"));
    let pdu_b = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "PduB")
        .expect("PduB");
    let signal_b = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "SignalB")
        .expect("SignalB");
    assert_eq!(project.comm.pdu_of(signal_b.id), Some(pdu_b.id));
    assert_eq!(
        project
            .comm
            .signal(signal_b.id)
            .and_then(|signal| signal.base_type)
            .and_then(|id| project.comm.base_type(id))
            .map(|base| base.name.as_str()),
        Some("MyU8")
    );
    let frame_b = project
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "FrameB")
        .expect("FrameB");
    assert_eq!(project.comm.frame_pdu_id(frame_b.id), Some(pdu_b.id));

    let pdu_a_senders = project.comm.pdu_senders(pdu_a);
    assert!(pdu_a_senders.iter().any(|ecu| project.comm.ecu(*ecu).is_some_and(|item| item.name == "EcuB")));

    let appended_ecu = project
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "EcuB")
        .expect("EcuB");
    assert!(
        project
            .comm
            .networks_of_ecu(appended_ecu.id)
            .iter()
            .any(|network| project.comm.network(*network).is_some_and(|item| item.name == "CanB"))
    );
    assert_eq!(project.rules.interface_prefix, rules.interface_prefix);
    assert!(project.dirty);
}

#[test]
fn appending_the_same_files_again_adds_nothing() {
    let mut project = first_project();
    append::append(&mut project, &combined());
    let counts = project.comm.counts();
    let report = append::append(&mut project, &combined());
    assert_eq!(report.counts.objects(), 0, "{}", report.headline());
    assert_eq!(project.comm.counts().signals, counts.signals);
    assert_eq!(project.comm.frames.len(), counts.frames);
    assert_eq!(
        project
            .comm
            .isignal_pdu_mappings
            .iter()
            .filter(|mapping| mapping.isignal.get()
                == project
                    .comm
                    .signals
                    .iter()
                    .find(|signal| signal.name == "SignalB")
                    .unwrap()
                    .id
                    .get())
            .count(),
        1,
        "the mapping is not duplicated"
    );
    let ecu_b = project
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "EcuB")
        .unwrap()
        .id;
    assert_eq!(
        project
            .comm
            .pdu_senders(PduId(
                project
                    .comm
                    .pdus
                    .iter()
                    .find(|pdu| pdu.name == "PduA")
                    .unwrap()
                    .id
                    .get()
            ))
            .iter()
            .filter(|ecu| **ecu == ecu_b)
            .count(),
        1
    );
}

#[test]
fn a_source_object_deleted_here_is_not_brought_back() {
    let mut project = first_project();
    let frame_a = project
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "FrameA")
        .expect("FrameA")
        .id;
    matrix::delete(&mut project, Key::new(Kind::Frame, frame_a));
    assert!(project.comm.frame(frame_a).is_none());

    append::append(&mut project, &combined());
    assert!(
        !project.comm.frames.iter().any(|frame| frame.name == "FrameA"),
        "the deleted source object stays deleted"
    );
    assert!(project.comm.frames.iter().any(|frame| frame.name == "FrameB"));
}
