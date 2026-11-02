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

pub(crate) const SOAD: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>ClusterEth</SHORT-NAME><ELEMENTS>
      <ETHERNET-CLUSTER><SHORT-NAME>EthB</SHORT-NAME>
        <ETHERNET-CLUSTER-VARIANTS><ETHERNET-CLUSTER-CONDITIONAL>
          <PHYSICAL-CHANNELS><ETHERNET-PHYSICAL-CHANNEL>
            <SHORT-NAME>Ch4</SHORT-NAME>
            <VLAN-CONFIG><VLAN-IDENTIFIER>4</VLAN-IDENTIFIER></VLAN-CONFIG>
            <PDU-TRIGGERINGS>
              <PDU-TRIGGERING><SHORT-NAME>T</SHORT-NAME>
                <I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/PduA</I-PDU-REF>
              </PDU-TRIGGERING>
            </PDU-TRIGGERINGS>
            <NETWORK-ENDPOINTS>
              <NETWORK-ENDPOINT><SHORT-NAME>clientNep</SHORT-NAME>
                <NETWORK-ENDPOINT-ADDRESSES><IPV-4-CONFIGURATION>
                  <IPV-4-ADDRESS>10.1.0.1</IPV-4-ADDRESS>
                </IPV-4-CONFIGURATION></NETWORK-ENDPOINT-ADDRESSES>
              </NETWORK-ENDPOINT>
              <NETWORK-ENDPOINT><SHORT-NAME>serverNep</SHORT-NAME>
                <NETWORK-ENDPOINT-ADDRESSES><IPV-4-CONFIGURATION>
                  <IPV-4-ADDRESS>10.1.0.2</IPV-4-ADDRESS>
                </IPV-4-CONFIGURATION></NETWORK-ENDPOINT-ADDRESSES>
              </NETWORK-ENDPOINT>
            </NETWORK-ENDPOINTS>
            <SO-AD-CONFIG>
              <CONNECTION-BUNDLES>
                <SOCKET-CONNECTION-BUNDLE><SHORT-NAME>B1</SHORT-NAME>
                  <BUNDLED-CONNECTIONS><SOCKET-CONNECTION>
                    <CLIENT-PORT-REF DEST="SOCKET-ADDRESS">/ClusterEth/EthB/Ch4/clientSock</CLIENT-PORT-REF>
                  </SOCKET-CONNECTION></BUNDLED-CONNECTIONS>
                  <PDUS>
                    <SOCKET-CONNECTION-IPDU-IDENTIFIER>
                      <HEADER-ID>7</HEADER-ID>
                      <PDU-TRIGGERING-REF DEST="PDU-TRIGGERING">/ClusterEth/EthB/Ch4/T</PDU-TRIGGERING-REF>
                      <ROUTING-GROUP-REFS>
                        <ROUTING-GROUP-REF DEST="SO-AD-ROUTING-GROUP">/Groups/G</ROUTING-GROUP-REF>
                      </ROUTING-GROUP-REFS>
                    </SOCKET-CONNECTION-IPDU-IDENTIFIER>
                  </PDUS>
                  <SERVER-PORT-REF DEST="SOCKET-ADDRESS">/ClusterEth/EthB/Ch4/serverSock</SERVER-PORT-REF>
                </SOCKET-CONNECTION-BUNDLE>
              </CONNECTION-BUNDLES>
              <SOCKET-ADDRESSS>
                <SOCKET-ADDRESS><SHORT-NAME>clientSock</SHORT-NAME>
                  <APPLICATION-ENDPOINT><SHORT-NAME>clientAep</SHORT-NAME>
                    <NETWORK-ENDPOINT-REF DEST="NETWORK-ENDPOINT">/ClusterEth/EthB/Ch4/clientNep</NETWORK-ENDPOINT-REF>
                    <TP-CONFIGURATION><UDP-TP><UDP-TP-PORT><PORT-NUMBER>40000</PORT-NUMBER></UDP-TP-PORT></UDP-TP></TP-CONFIGURATION>
                  </APPLICATION-ENDPOINT>
                  <CONNECTOR-REF DEST="ETHERNET-COMMUNICATION-CONNECTOR">/ECUs/Cam/eth</CONNECTOR-REF>
                </SOCKET-ADDRESS>
                <SOCKET-ADDRESS><SHORT-NAME>serverSock</SHORT-NAME>
                  <APPLICATION-ENDPOINT><SHORT-NAME>serverAep</SHORT-NAME>
                    <NETWORK-ENDPOINT-REF DEST="NETWORK-ENDPOINT">/ClusterEth/EthB/Ch4/serverNep</NETWORK-ENDPOINT-REF>
                    <TP-CONFIGURATION><TCP-TP><TCP-TP-PORT><PORT-NUMBER>40001</PORT-NUMBER></TCP-TP-PORT></TCP-TP></TP-CONFIGURATION>
                  </APPLICATION-ENDPOINT>
                  <CONNECTOR-REF DEST="ETHERNET-COMMUNICATION-CONNECTOR">/ECUs/Cam/eth</CONNECTOR-REF>
                </SOCKET-ADDRESS>
              </SOCKET-ADDRESSS>
            </SO-AD-CONFIG>
          </ETHERNET-PHYSICAL-CHANNEL></PHYSICAL-CHANNELS>
        </ETHERNET-CLUSTER-CONDITIONAL></ETHERNET-CLUSTER-VARIANTS>
      </ETHERNET-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>Cam</SHORT-NAME>
        <COMM-CONTROLLERS><ETHERNET-COMMUNICATION-CONTROLLER>
          <SHORT-NAME>camEth</SHORT-NAME>
          <MAC-UNICAST-ADDRESS>02:00:00:00:00:0A</MAC-UNICAST-ADDRESS>
        </ETHERNET-COMMUNICATION-CONTROLLER></COMM-CONTROLLERS>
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
        project
            .comm
            .pdu(pdu_a)
            .is_some_and(|pdu| pdu.name == "PduARenamed"),
        "the rename survives"
    );
    assert!(
        project
            .comm
            .signals
            .iter()
            .any(|signal| signal.name == "SignalB")
    );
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
    assert!(pdu_a_senders.iter().any(|ecu| {
        project
            .comm
            .ecu(*ecu)
            .is_some_and(|item| item.name == "EcuB")
    }));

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
            .any(|network| project
                .comm
                .network(*network)
                .is_some_and(|item| item.name == "CanB"))
    );
    assert_eq!(project.rules.interface_prefix, rules.interface_prefix);
    assert!(project.dirty);
}

#[test]
fn appending_carries_socket_addresses_and_soad_routes_onto_current_ids() {
    let imported = parse_all(&[
        ("comfort.arxml".to_string(), FIRST.to_string()),
        ("soad.arxml".to_string(), SOAD.to_string()),
    ])
    .expect("read the first file and the SoAd extract");
    let mut project = first_project();
    let report = append::append(&mut project, &imported);
    assert_eq!(report.counts.socket_addresses, 2);
    assert_eq!(report.counts.soad_bundles, 1);

    let pdu_a = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "PduA")
        .expect("PduA")
        .id;
    let eth = project
        .comm
        .networks
        .iter()
        .find(|network| network.name == "EthB")
        .expect("EthB")
        .id;
    let cam = project
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "Cam")
        .expect("Cam")
        .id;
    let client = project
        .comm
        .socket_addresses
        .iter()
        .find(|socket| socket.name == "clientSock")
        .expect("clientSock");
    assert_eq!(client.network, Some(eth));
    assert_eq!(client.ecu, Some(cam));
    assert_eq!(client.vlan_id, Some(4));
    assert_eq!(client.port, Some(40000));
    let server = project
        .comm
        .socket_addresses
        .iter()
        .find(|socket| socket.name == "serverSock")
        .expect("serverSock");
    let bundle = project
        .comm
        .soad_bundles
        .iter()
        .find(|bundle| bundle.name == "B1")
        .expect("B1");
    assert_eq!(bundle.network, Some(eth));
    assert_eq!(bundle.vlan_id, Some(4));
    assert_eq!(bundle.client, Some(client.id));
    assert_eq!(bundle.server, Some(server.id));
    assert_eq!(bundle.pdus.len(), 1);
    assert_eq!(bundle.pdus[0].pdu, pdu_a);
    assert_eq!(bundle.pdus[0].header_id, Some(7));
    assert_eq!(bundle.pdus[0].routing_groups, vec!["/Groups/G".to_string()]);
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
        !project
            .comm
            .frames
            .iter()
            .any(|frame| frame.name == "FrameA"),
        "the deleted source object stays deleted"
    );
    assert!(
        project
            .comm
            .frames
            .iter()
            .any(|frame| frame.name == "FrameB")
    );
}
