//! SecuredIPdu parsing: the secured PDU references a payload triggering, keeps
//! its secure communication properties, and generation reads the payload signals.

use super::read;
use crate::model::{self, PduKind, Project, SecuredPduHeader};

const MATRIX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://autosar.org/schema/r4.0 AUTOSAR_4-2-1.xsd">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Cluster</SHORT-NAME><ELEMENTS>
      <CAN-CLUSTER><SHORT-NAME>Can</SHORT-NAME><CAN-CLUSTER-VARIANTS><CAN-CLUSTER-CONDITIONAL>
        <BAUDRATE>500000</BAUDRATE>
        <CAN-FD-BAUDRATE>2000000</CAN-FD-BAUDRATE>
        <CAN-FRAME-TRIGGERINGS>
          <CAN-FRAME-TRIGGERING><SHORT-NAME>FT_Secure</SHORT-NAME>
            <FRAME-PORT-REFS>
              <FRAME-PORT-REF DEST="FRAME-PORT">/ECUs/Sender/SenderConn/SecurePort</FRAME-PORT-REF>
              <FRAME-PORT-REF DEST="FRAME-PORT">/ECUs/Receiver/ReceiverConn/SecurePort</FRAME-PORT-REF>
            </FRAME-PORT-REFS>
            <FRAME-REF DEST="CAN-FRAME">/Frames/SecureFrame</FRAME-REF>
            <CAN-ADDRESSING-MODE>STANDARD</CAN-ADDRESSING-MODE>
            <IDENTIFIER>291</IDENTIFIER>
            <CAN-FD-FRAME-SUPPORT>true</CAN-FD-FRAME-SUPPORT>
          </CAN-FRAME-TRIGGERING>
        </CAN-FRAME-TRIGGERINGS>
      </CAN-CLUSTER-CONDITIONAL></CAN-CLUSTER-VARIANTS></CAN-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Frames</SHORT-NAME><ELEMENTS>
      <CAN-FRAME><SHORT-NAME>SecureFrame</SHORT-NAME><FRAME-LENGTH>16</FRAME-LENGTH>
        <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>PM</SHORT-NAME>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <PDU-REF DEST="SECURED-I-PDU">/Pdus/SecuredMsg</PDU-REF>
          <START-POSITION>0</START-POSITION>
        </PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
      </CAN-FRAME>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Triggers</SHORT-NAME><ELEMENTS>
      <PDU-TRIGGERING><SHORT-NAME>PayloadTrigger</SHORT-NAME>
        <I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/PayloadPdu</I-PDU-REF>
      </PDU-TRIGGERING>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Pdus</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>PayloadPdu</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>MS</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/Speed</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <SECURED-I-PDU><SHORT-NAME>SecuredMsg</SHORT-NAME>
        <LENGTH>12</LENGTH>
        <AUTHENTICATION-PROPS-REF DEST="SECURE-COMMUNICATION-AUTHENTICATION-PROPS">/Secure/AuthProps</AUTHENTICATION-PROPS-REF>
        <FRESHNESS-PROPS-REF DEST="SECURE-COMMUNICATION-FRESHNESS-PROPS">/Secure/FreshProps</FRESHNESS-PROPS-REF>
        <PAYLOAD-REF DEST="PDU-TRIGGERING">/Triggers/PayloadTrigger</PAYLOAD-REF>
        <SECURE-COMMUNICATION-PROPS>
          <AUTH-DATA-FRESHNESS-LENGTH>4</AUTH-DATA-FRESHNESS-LENGTH>
          <AUTH-DATA-FRESHNESS-START-POSITION>64</AUTH-DATA-FRESHNESS-START-POSITION>
          <DATA-ID>291</DATA-ID>
          <FRESHNESS-VALUE-ID>7</FRESHNESS-VALUE-ID>
          <SECURED-AREA-LENGTH>8</SECURED-AREA-LENGTH>
          <SECURED-AREA-OFFSET>0</SECURED-AREA-OFFSET>
        </SECURE-COMMUNICATION-PROPS>
        <USE-AS-CRYPTOGRAPHIC-I-PDU>false</USE-AS-CRYPTOGRAPHIC-I-PDU>
        <USE-SECURED-PDU-HEADER>NO-HEADER</USE-SECURED-PDU-HEADER>
      </SECURED-I-PDU>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Secure</SHORT-NAME><ELEMENTS>
      <SECURE-COMMUNICATION-AUTHENTICATION-PROPS><SHORT-NAME>AuthProps</SHORT-NAME>
        <AUTH-INFO-TX-LENGTH>4</AUTH-INFO-TX-LENGTH>
      </SECURE-COMMUNICATION-AUTHENTICATION-PROPS>
      <SECURE-COMMUNICATION-FRESHNESS-PROPS><SHORT-NAME>FreshProps</SHORT-NAME>
        <FRESHNESS-VALUE-LENGTH>32</FRESHNESS-VALUE-LENGTH>
      </SECURE-COMMUNICATION-FRESHNESS-PROPS>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>Speed</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>PduGroups</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>G_tx</SHORT-NAME><COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS><I-SIGNAL-I-PDU-REF-CONDITIONAL>
          <I-SIGNAL-I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/PayloadPdu</I-SIGNAL-I-PDU-REF>
        </I-SIGNAL-I-PDU-REF-CONDITIONAL></I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>G_rx</SHORT-NAME><COMMUNICATION-DIRECTION>IN</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS><I-SIGNAL-I-PDU-REF-CONDITIONAL>
          <I-SIGNAL-I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/PayloadPdu</I-SIGNAL-I-PDU-REF>
        </I-SIGNAL-I-PDU-REF-CONDITIONAL></I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>Sender</SHORT-NAME>
        <CONNECTORS><CAN-COMMUNICATION-CONNECTOR><SHORT-NAME>SenderConn</SHORT-NAME>
          <ECU-COMM-PORT-INSTANCES><FRAME-PORT><SHORT-NAME>SecurePort</SHORT-NAME></FRAME-PORT></ECU-COMM-PORT-INSTANCES>
        </CAN-COMMUNICATION-CONNECTOR></CONNECTORS>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/PduGroups/G_tx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
      </ECU-INSTANCE>
      <ECU-INSTANCE><SHORT-NAME>Receiver</SHORT-NAME>
        <CONNECTORS><CAN-COMMUNICATION-CONNECTOR><SHORT-NAME>ReceiverConn</SHORT-NAME>
          <ECU-COMM-PORT-INSTANCES><FRAME-PORT><SHORT-NAME>SecurePort</SHORT-NAME></FRAME-PORT></ECU-COMM-PORT-INSTANCES>
        </CAN-COMMUNICATION-CONNECTOR></CONNECTORS>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/PduGroups/G_rx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;

#[test]
fn a_secured_pdu_reads_its_payload_and_secure_properties() {
    let import = read(MATRIX);
    let secured = import
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "SecuredMsg")
        .expect("the secured PDU");
    assert_eq!(secured.kind, PduKind::Secured);
    let props = secured.secured.as_ref().expect("secure properties");
    assert!(!props.use_as_cryptographic_ipdu);
    assert_eq!(props.use_secured_pdu_header, SecuredPduHeader::NoHeader);
    assert_eq!(props.data_id, Some(291));
    assert_eq!(props.freshness_value_id, Some(7));
    assert_eq!(props.auth_data_freshness_length, Some(4));
    assert_eq!(props.auth_data_freshness_start_position, Some(64));
    assert_eq!(props.secured_area_length, Some(8));
    assert_eq!(
        import
            .comm
            .secure_authentication(props.authentication_props.unwrap())
            .unwrap()
            .auth_info_tx_length,
        Some(4)
    );
    assert_eq!(
        import
            .comm
            .secure_freshness(props.freshness_props.unwrap())
            .unwrap()
            .freshness_value_length,
        Some(32)
    );

    let payload = import
        .comm
        .secured_payload(secured.id)
        .and_then(|id| import.comm.pdu(id))
        .expect("the payload PDU");
    assert_eq!(payload.name, "PayloadPdu");
    assert_eq!(import.comm.secured_parent(payload.id), Some(secured.id));
    assert_eq!(import.comm.pdu_signal_ids(secured.id).len(), 1);
    assert!(import.comm.pdu_direct_signal_ids(secured.id).is_empty());

    let frame = import
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "SecureFrame")
        .expect("the frame");
    assert_eq!(import.comm.frame_pdu_id(frame.id), Some(secured.id));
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
    assert_eq!(senders, ["Sender"]);
    assert_eq!(receivers, ["Receiver"]);
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|line| line.code == "RXA-1148"),
        "{:?}",
        import.diagnostics
    );
}

#[test]
fn a_secured_payload_supplies_the_generated_data_elements() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    model::apply_generation(&mut project);
    let names: Vec<&str> = project
        .model
        .elements
        .iter()
        .map(|element| element.name.as_str())
        .collect();
    assert!(names.contains(&"Speed"), "{names:?}");
    assert!(
        project
            .generation
            .as_ref()
            .is_some_and(|report| report.lines.iter().any(|line| line.code == "RXA-2216")),
        "generation must explain the secured PDU"
    );
}

#[test]
fn a_secured_pdu_survives_a_matrix_write_and_read() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    project.name = "SecuredMatrix".into();
    let (text, report) = crate::matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    assert_eq!(crate::export::check_references(&text), Vec::<String>::new());
    assert!(text.contains("<SECURED-I-PDU>"));
    let payload_ref = text
        .split("<PAYLOAD-REF DEST=\"PDU-TRIGGERING\">")
        .nth(1)
        .and_then(|text| text.split("</PAYLOAD-REF>").next())
        .expect("the secured PDU names its payload triggering");
    assert!(
        payload_ref.starts_with("/Cluster/") && payload_ref.contains("/PayloadPdu"),
        "payload triggering stays in the physical channel: {payload_ref}"
    );
    assert!(text.contains("<USE-AS-CRYPTOGRAPHIC-I-PDU>false</USE-AS-CRYPTOGRAPHIC-I-PDU>"));
    assert!(text.contains("<USE-SECURED-PDU-HEADER>NO-HEADER</USE-SECURED-PDU-HEADER>"));
    assert!(text.contains("<AUTH-INFO-TX-LENGTH>4</AUTH-INFO-TX-LENGTH>"));
    assert!(text.contains("<FRESHNESS-VALUE-LENGTH>32</FRESHNESS-VALUE-LENGTH>"));
    assert!(text.contains("<DATA-ID>291</DATA-ID>"));

    let back = crate::arxml::parse_all(&[("written.arxml".to_string(), text)])
        .expect("read the written matrix");
    let secured = back
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "SecuredMsg")
        .expect("the written secured PDU");
    assert_eq!(secured.kind, PduKind::Secured);
    let props = secured.secured.as_ref().expect("secure properties");
    assert_eq!(props.data_id, Some(291));
    assert_eq!(props.freshness_value_id, Some(7));
    assert_eq!(props.auth_data_freshness_length, Some(4));
    let payload = back
        .comm
        .secured_payload(secured.id)
        .and_then(|id| back.comm.pdu(id))
        .expect("the written payload");
    assert_eq!(payload.name, "PayloadPdu");
    assert_eq!(back.comm.pdu_signal_ids(secured.id).len(), 1);
    let frame = back
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "SecureFrame")
        .expect("the written frame");
    assert_eq!(back.comm.frame_pdu_id(frame.id), Some(secured.id));
    assert_eq!(
        back.comm
            .frame_senders(frame.id)
            .iter()
            .filter_map(|id| back.comm.ecu(*id).map(|ecu| ecu.name.as_str()))
            .collect::<Vec<_>>(),
        ["Sender"]
    );
    assert_eq!(
        back.comm
            .frame_receivers(frame.id)
            .iter()
            .filter_map(|id| back.comm.ecu(*id).map(|ecu| ecu.name.as_str()))
            .collect::<Vec<_>>(),
        ["Receiver"]
    );
}

#[test]
fn a_saved_project_keeps_the_secured_payload_and_properties() {
    let import = read(MATRIX);
    let json = serde_json::to_string(&import.comm).expect("serialize the matrix");
    let back: model::Comm = serde_json::from_str(&json).expect("read the matrix back");
    let secured = back
        .pdus
        .iter()
        .find(|pdu| pdu.name == "SecuredMsg")
        .expect("the secured PDU");
    assert_eq!(secured.kind, PduKind::Secured);
    let props = secured.secured.as_ref().expect("secure properties");
    assert_eq!(props.data_id, Some(291));
    assert_eq!(props.use_secured_pdu_header, SecuredPduHeader::NoHeader);
    let payload = back.secured_payload(secured.id).expect("the payload");
    assert_eq!(
        back.pdu(payload).map(|pdu| pdu.name.as_str()),
        Some("PayloadPdu")
    );
    assert_eq!(back.secure_authentication_props.len(), 1);
    assert_eq!(back.secure_freshness_props.len(), 1);
}

#[test]
fn deleting_a_secured_pdu_drops_its_payload_and_property_references() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    let secured = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "SecuredMsg")
        .expect("the secured PDU")
        .id;
    let payload = project.comm.secured_payload(secured).expect("the payload");
    let removal = crate::matrix::delete(&mut project, model::Key::new(model::Kind::Pdu, secured));
    assert!(!removal.is_nothing());
    assert!(project.comm.pdu(secured).is_none());
    assert!(project.comm.pdu(payload).is_some());
    assert!(project.comm.secured_pdu_payloads.is_empty());
    assert!(project.comm.secure_authentication_props.is_empty());
    assert!(project.comm.secure_freshness_props.is_empty());
}

#[test]
fn a_missing_payload_reference_is_reported() {
    let broken = MATRIX.replace(
        "/Triggers/PayloadTrigger</PAYLOAD-REF>",
        "/Triggers/Missing</PAYLOAD-REF>",
    );
    let import = read(&broken);
    assert!(
        import
            .diagnostics
            .iter()
            .any(|line| line.code == "RXA-1148"),
        "{:?}",
        import.diagnostics
    );
    let secured = import
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "SecuredMsg")
        .expect("the secured PDU");
    assert_eq!(import.comm.secured_payload(secured.id), None);
}

#[test]
fn the_cryptographic_form_keeps_payload_signals_out_of_the_secured_pdu() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    let secured = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "SecuredMsg")
        .expect("the secured PDU")
        .id;
    project
        .comm
        .pdu_mut(secured)
        .and_then(|pdu| pdu.secured.as_mut())
        .expect("secure properties")
        .use_as_cryptographic_ipdu = true;
    assert!(project.comm.pdu_signal_ids(secured).is_empty());
    model::apply_generation(&mut project);
    let elements = project
        .model
        .elements
        .iter()
        .filter(|element| element.name == "Speed")
        .count();
    assert_eq!(
        elements, 1,
        "the payload signal is generated once, from its own PDU"
    );
    let note = project
        .generation
        .as_ref()
        .and_then(|report| report.lines.iter().find(|line| line.code == "RXA-2216"))
        .expect("the secured note");
    assert!(note.reason.contains("separate message"), "{}", note.reason);

    let (text, report) = crate::matrix_write::arxml(&project);
    assert!(
        text.is_empty(),
        "writing must be blocked: {}",
        report.headline()
    );
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3314" && line.reason.contains("own frame")),
        "{:?}",
        report.lines
    );
}

#[test]
fn secured_properties_can_be_edited() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    let secured = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "SecuredMsg")
        .expect("the secured PDU")
        .id;
    let payload = project.comm.secured_payload(secured).expect("the payload");
    let edit = crate::matrix::MatrixEdit {
        name: Some("ProtectedMsg".into()),
        secured: Some(crate::matrix::SecuredPduEdit {
            payload: payload.get(),
            use_as_cryptographic_ipdu: false,
            use_secured_pdu_header: SecuredPduHeader::Header08,
            dynamic_runtime_length_handling: true,
            data_id: Some(300),
            freshness_value_id: Some(9),
        }),
        ..Default::default()
    };
    crate::matrix::apply_edit(
        &mut project,
        model::Key::new(model::Kind::Pdu, secured),
        &edit,
    )
    .expect("edit the secured PDU");
    let saved = project.comm.pdu(secured).expect("the secured PDU");
    assert_eq!(saved.name, "ProtectedMsg");
    let props = saved.secured.as_ref().expect("secure properties");
    assert_eq!(props.use_secured_pdu_header, SecuredPduHeader::Header08);
    assert!(props.dynamic_runtime_length_handling);
    assert_eq!(props.data_id, Some(300));
    assert_eq!(props.freshness_value_id, Some(9));
    assert_eq!(props.auth_data_freshness_length, Some(4));
    assert_eq!(project.comm.secured_payload(secured), Some(payload));

    let invalid = crate::matrix::MatrixEdit {
        secured: Some(crate::matrix::SecuredPduEdit {
            payload: secured.get(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let error = crate::matrix::apply_edit(
        &mut project,
        model::Key::new(model::Kind::Pdu, secured),
        &invalid,
    )
    .expect_err("a secured PDU cannot protect itself");
    assert!(error.contains("itself"), "{error}");
}
