//! Standard Ethernet frame-type descriptions are visible even though this tool
//! does not model their PDUs or sockets.

use super::read;
use crate::model::{Project, Severity, normalize_mac};

const MATRIX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://autosar.org/schema/r4.0 AUTOSAR_4-2-1.xsd">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Clusters</SHORT-NAME><ELEMENTS>
      <ETHERNET-CLUSTER><SHORT-NAME>Eth</SHORT-NAME>
        <ETHERNET-CLUSTER-VARIANTS><ETHERNET-CLUSTER-CONDITIONAL>
          <PHYSICAL-CHANNELS><ETHERNET-PHYSICAL-CHANNEL>
            <SHORT-NAME>EthChannel</SHORT-NAME>
            <VLAN-CONFIG><VLAN-IDENTIFIER>100</VLAN-IDENTIFIER></VLAN-CONFIG>
            <FRAME-TRIGGERINGS>
              <ETHERNET-FRAME-TRIGGERING><SHORT-NAME>FT_G</SHORT-NAME>
                <FRAME-PORT-REFS>
                  <FRAME-PORT-REF DEST="FRAME-PORT">/ECU/Camera/Connector/Port</FRAME-PORT-REF>
                </FRAME-PORT-REFS>
                <FRAME-REF DEST="GENERIC-ETHERNET-FRAME">/Frames/G</FRAME-REF>
              </ETHERNET-FRAME-TRIGGERING>
              <ETHERNET-FRAME-TRIGGERING><SHORT-NAME>FT_I</SHORT-NAME>
                <FRAME-REF DEST="IEEE-1722-TP-ETHERNET-FRAME">/Frames/I</FRAME-REF>
              </ETHERNET-FRAME-TRIGGERING>
            </FRAME-TRIGGERINGS>
          </ETHERNET-PHYSICAL-CHANNEL></PHYSICAL-CHANNELS>
        </ETHERNET-CLUSTER-CONDITIONAL></ETHERNET-CLUSTER-VARIANTS>
      </ETHERNET-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Frames</SHORT-NAME><ELEMENTS>
      <GENERIC-ETHERNET-FRAME><SHORT-NAME>G</SHORT-NAME>
        <FRAME-LENGTH>64</FRAME-LENGTH>
      </GENERIC-ETHERNET-FRAME>
      <IEEE-1722-TP-ETHERNET-FRAME><SHORT-NAME>I</SHORT-NAME>
        <FRAME-LENGTH>128</FRAME-LENGTH>
        <RELATIVE-REPRESENTATION-TIME>0.5</RELATIVE-REPRESENTATION-TIME>
        <STREAM-IDENTIFIER>1</STREAM-IDENTIFIER>
        <SUB-TYPE>2</SUB-TYPE>
        <VERSION>1</VERSION>
      </IEEE-1722-TP-ETHERNET-FRAME>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Ecus</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>Camera</SHORT-NAME>
        <COMM-CONTROLLERS><ETHERNET-COMMUNICATION-CONTROLLER>
          <SHORT-NAME>CameraEth</SHORT-NAME>
          <COUPLING-PORTS><COUPLING-PORT>
            <SHORT-NAME>CameraPort</SHORT-NAME>
            <PHYSICAL-LAYER-TYPE>100BASE-T1</PHYSICAL-LAYER-TYPE>
          </COUPLING-PORT></COUPLING-PORTS>
          <MAC-UNICAST-ADDRESS>02:00:00:00:00:0A</MAC-UNICAST-ADDRESS>
        </ETHERNET-COMMUNICATION-CONTROLLER></COMM-CONTROLLERS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING>
          <SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/S</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;

/// A real Vector SOME/IP sample carries SocketAddress, ports, services and SoAd
/// PDU routes. This is the shape the inventory parser is built against.
#[test]
fn socket_addresses_and_soad_routes_are_read_from_a_vector_sample() {
    let path = std::path::Path::new(
        "C:/Users/Public/Documents/Vector/CANoe/Sample Configurations 12.0.101/Ethernet/Simulation/SOMEIPBasicAutosar/DB/Network.arxml",
    );
    if !path.is_file() {
        return;
    }
    let import = crate::arxml::parse_files(std::slice::from_ref(&path.to_path_buf()))
        .expect("read the Vector SOME/IP sample");
    assert!(!import.comm.socket_addresses.is_empty());
    assert!(!import.comm.soad_bundles.is_empty());
    let socket = import
        .comm
        .socket_addresses
        .iter()
        .find(|socket| socket.name == "socket_address_camf_adas_aep")
        .expect("the camera socket");
    assert_eq!(socket.transport, "UDP");
    assert_eq!(socket.port, Some(30500));
    assert_eq!(socket.ip_address.as_deref(), Some("192.168.3.6"));
    assert_eq!(socket.network_mask.as_deref(), Some("255.255.255.0"));
    assert_eq!(socket.address_source.as_deref(), Some("FIXED"));
    assert_eq!(socket.default_gateway, None);
    assert!(
        import
            .comm
            .ecus
            .iter()
            .any(|ecu| ecu.name == "ADAS"
                && ecu.ethernet_mac.as_deref() == Some("02:00:00:00:01:04")),
        "a MAC nested in the controller variants is read"
    );
    assert!(
        socket
            .provided_services
            .iter()
            .any(|service| service == "ADASDisplayInfo")
    );
    assert!(socket.ecu.is_some());
    let bundle = import
        .comm
        .soad_bundles
        .iter()
        .find(|bundle| bundle.name == "ID3")
        .expect("the ADAS connection bundle");
    assert!(bundle.client.is_some());
    assert!(bundle.server.is_some());
    assert!(!bundle.pdus.is_empty());
    assert!(
        bundle
            .pdus
            .iter()
            .any(|route| route.header_id == Some(131_137_636))
    );
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|item| item.code == "RXA-1152"),
        "I-PDU-PORT-REFS state the direction, so no fallback is needed"
    );
    let issues = import.comm.soad_diagnostics();
    assert!(issues.is_empty(), "{issues:?}");
    let camf = import
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "CAMF")
        .expect("CAMF")
        .id;
    let adas = import
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "ADAS")
        .expect("ADAS")
        .id;
    let pdu = import
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "TrafficSignDetectionPDU")
        .expect("the routed PDU")
        .id;
    assert!(import.comm.pdu_senders(pdu).contains(&camf));
    assert!(import.comm.pdu_receivers(pdu).contains(&adas));
    let matrix = import.comm.communication_matrix();
    let link = matrix
        .links
        .iter()
        .find(|link| link.sender == camf && link.receiver == adas)
        .expect("the CAMF→ADAS link");
    assert!(
        link.messages
            .iter()
            .any(|message| message.bundle == Some(bundle.id) && message.pdus == vec![pdu])
    );

    let mut project = Project {
        comm: import.comm.clone(),
        ..Default::default()
    };
    project.name = "SOMEIPBasic".into();
    let (written, report) = crate::matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert!(written.contains("<SO-AD-CONFIG>"), "{written}");
    let back = crate::arxml::parse_all(&[("someip.arxml".to_string(), written)])
        .expect("read the written SOME/IP matrix");
    assert_eq!(back.comm.socket_addresses.len(), 2);
    assert_eq!(back.comm.soad_bundles.len(), 1);
    let socket = back
        .comm
        .socket_addresses
        .iter()
        .find(|socket| socket.ip_address.as_deref() == Some("192.168.3.6"))
        .expect("the written camera socket");
    assert_eq!(socket.port, Some(30500));
    assert_eq!(socket.network_mask.as_deref(), Some("255.255.255.0"));
    assert_eq!(socket.address_source.as_deref(), Some("FIXED"));
    assert_eq!(socket.transport, "UDP");
    assert_eq!(socket.vlan_id, Some(3));
    assert!(socket.ecu.is_some());
    assert!(socket.provided_services.is_empty());
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-3315"),
        "the report names what SoAd writeback leaves out"
    );
    let bundle = &back.comm.soad_bundles[0];
    assert_eq!(bundle.name, "ID3");
    assert_eq!(bundle.vlan_id, Some(3));
    assert!(bundle.client.is_some());
    assert!(bundle.server.is_some());
    assert!(
        bundle
            .pdus
            .iter()
            .any(|route| route.header_id == Some(131_137_636))
    );
}

#[test]
fn soad_consistency_diagnostics_name_conflicts_and_missing_endpoints() {
    let text = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Cluster</SHORT-NAME><ELEMENTS>
      <ETHERNET-CLUSTER><SHORT-NAME>Eth</SHORT-NAME>
        <ETHERNET-CLUSTER-VARIANTS><ETHERNET-CLUSTER-CONDITIONAL>
          <PHYSICAL-CHANNELS><ETHERNET-PHYSICAL-CHANNEL>
            <SHORT-NAME>Ch</SHORT-NAME>
            <VLAN-CONFIG><VLAN-IDENTIFIER>100</VLAN-IDENTIFIER></VLAN-CONFIG>
            <NETWORK-ENDPOINTS>
              <NETWORK-ENDPOINT><SHORT-NAME>Nep1</SHORT-NAME>
                <NETWORK-ENDPOINT-ADDRESSES><IPV-4-CONFIGURATION>
                  <IPV-4-ADDRESS>10.0.0.5</IPV-4-ADDRESS>
                  <NETWORK-MASK>255.255.0</NETWORK-MASK>
                </IPV-4-CONFIGURATION></NETWORK-ENDPOINT-ADDRESSES>
              </NETWORK-ENDPOINT>
              <NETWORK-ENDPOINT><SHORT-NAME>Nep2</SHORT-NAME>
                <NETWORK-ENDPOINT-ADDRESSES><IPV-4-CONFIGURATION>
                  <IPV-4-ADDRESS>10.0.0.5</IPV-4-ADDRESS>
                </IPV-4-CONFIGURATION></NETWORK-ENDPOINT-ADDRESSES>
              </NETWORK-ENDPOINT>
            </NETWORK-ENDPOINTS>
            <SO-AD-CONFIG>
              <CONNECTION-BUNDLES>
                <SOCKET-CONNECTION-BUNDLE><SHORT-NAME>B</SHORT-NAME>
                  <BUNDLED-CONNECTIONS><SOCKET-CONNECTION>
                    <CLIENT-PORT-REF DEST="SOCKET-ADDRESS">/Cluster/Eth/Ch/S1</CLIENT-PORT-REF>
                  </SOCKET-CONNECTION></BUNDLED-CONNECTIONS>
                  <PDUS>
                    <SOCKET-CONNECTION-IPDU-IDENTIFIER>
                      <PDU-TRIGGERING-REF DEST="PDU-TRIGGERING">/Cluster/Eth/Ch/T</PDU-TRIGGERING-REF>
                    </SOCKET-CONNECTION-IPDU-IDENTIFIER>
                  </PDUS>
                </SOCKET-CONNECTION-BUNDLE>
              </CONNECTION-BUNDLES>
              <SOCKET-ADDRESSS>
                <SOCKET-ADDRESS><SHORT-NAME>S1</SHORT-NAME>
                  <APPLICATION-ENDPOINT><SHORT-NAME>A1</SHORT-NAME>
                    <NETWORK-ENDPOINT-REF DEST="NETWORK-ENDPOINT">/Cluster/Eth/Ch/Nep1</NETWORK-ENDPOINT-REF>
                    <TP-CONFIGURATION><UDP-TP><UDP-TP-PORT><PORT-NUMBER>5000</PORT-NUMBER></UDP-TP-PORT></UDP-TP></TP-CONFIGURATION>
                  </APPLICATION-ENDPOINT>
                  <CONNECTOR-REF DEST="ETHERNET-COMMUNICATION-CONNECTOR">/ECUs/E1/eth</CONNECTOR-REF>
                </SOCKET-ADDRESS>
                <SOCKET-ADDRESS><SHORT-NAME>S2</SHORT-NAME>
                  <APPLICATION-ENDPOINT><SHORT-NAME>A2</SHORT-NAME>
                    <NETWORK-ENDPOINT-REF DEST="NETWORK-ENDPOINT">/Cluster/Eth/Ch/Nep2</NETWORK-ENDPOINT-REF>
                    <TP-CONFIGURATION><UDP-TP><UDP-TP-PORT><PORT-NUMBER>5000</PORT-NUMBER></UDP-TP-PORT></UDP-TP></TP-CONFIGURATION>
                  </APPLICATION-ENDPOINT>
                  <CONNECTOR-REF DEST="ETHERNET-COMMUNICATION-CONNECTOR">/ECUs/E2/eth</CONNECTOR-REF>
                </SOCKET-ADDRESS>
              </SOCKET-ADDRESSS>
            </SO-AD-CONFIG>
            <PDU-TRIGGERINGS>
              <PDU-TRIGGERING><SHORT-NAME>T</SHORT-NAME>
                <I-PDU-REF DEST="I-SIGNAL-I-PDU">/Signals/P</I-PDU-REF>
              </PDU-TRIGGERING>
            </PDU-TRIGGERINGS>
          </ETHERNET-PHYSICAL-CHANNEL></PHYSICAL-CHANNELS>
        </ETHERNET-CLUSTER-CONDITIONAL></ETHERNET-CLUSTER-VARIANTS>
      </ETHERNET-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>E1</SHORT-NAME></ECU-INSTANCE>
      <ECU-INSTANCE><SHORT-NAME>E2</SHORT-NAME></ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING>
          <SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/S</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;
    let import = read(text);
    let issues = import.comm.soad_diagnostics();
    assert!(
        issues
            .iter()
            .any(|issue| issue.code == "RXA-1153" && issue.message.contains("10.0.0.5")),
        "{issues:?}"
    );
    assert!(
        issues
            .iter()
            .any(|issue| issue.code == "RXA-1153" && issue.message.contains("255.255.0")),
        "{issues:?}"
    );
    assert!(
        issues
            .iter()
            .any(|issue| issue.code == "RXA-1153" && issue.message.contains("Port 5000")),
        "{issues:?}"
    );
    assert!(
        issues
            .iter()
            .any(|issue| issue.code == "RXA-1154" && issue.message.contains("no server socket")),
        "{issues:?}"
    );
}

/// The supported SoAd subset survives a write and a read: channel ownership,
/// IPv4/port, client/server references and PDU routes.
#[test]
fn socket_addresses_and_soad_bundles_are_written_back_to_their_channel() {
    let text = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Cluster</SHORT-NAME><ELEMENTS>
      <ETHERNET-CLUSTER><SHORT-NAME>Eth</SHORT-NAME>
        <ETHERNET-CLUSTER-VARIANTS><ETHERNET-CLUSTER-CONDITIONAL>
          <PHYSICAL-CHANNELS><ETHERNET-PHYSICAL-CHANNEL>
            <SHORT-NAME>Ch3</SHORT-NAME>
            <VLAN><SHORT-NAME>V3</SHORT-NAME><VLAN-IDENTIFIER>3</VLAN-IDENTIFIER></VLAN>
            <NETWORK-ENDPOINTS>
              <NETWORK-ENDPOINT><SHORT-NAME>adasNep</SHORT-NAME>
                <NETWORK-ENDPOINT-ADDRESSES><IPV-4-CONFIGURATION>
                  <IPV-4-ADDRESS>10.0.0.1</IPV-4-ADDRESS>
                  <IPV-4-ADDRESS-SOURCE>DHCPV4</IPV-4-ADDRESS-SOURCE>
                  <NETWORK-MASK>255.255.255.0</NETWORK-MASK>
                  <DEFAULT-GATEWAY>10.0.0.254</DEFAULT-GATEWAY>
                </IPV-4-CONFIGURATION></NETWORK-ENDPOINT-ADDRESSES>
              </NETWORK-ENDPOINT>
              <NETWORK-ENDPOINT><SHORT-NAME>camNep</SHORT-NAME>
                <NETWORK-ENDPOINT-ADDRESSES><IPV-4-CONFIGURATION>
                  <IPV-4-ADDRESS>10.0.0.2</IPV-4-ADDRESS>
                  <IPV-4-ADDRESS-SOURCE>FIXED</IPV-4-ADDRESS-SOURCE>
                </IPV-4-CONFIGURATION></NETWORK-ENDPOINT-ADDRESSES>
              </NETWORK-ENDPOINT>
            </NETWORK-ENDPOINTS>
            <SO-AD-CONFIG>
              <CONNECTION-BUNDLES>
                <SOCKET-CONNECTION-BUNDLE><SHORT-NAME>ID3</SHORT-NAME>
                  <BUNDLED-CONNECTIONS><SOCKET-CONNECTION>
                    <CLIENT-PORT-REF DEST="SOCKET-ADDRESS">/Cluster/Eth/Ch3/adasSock</CLIENT-PORT-REF>
                  </SOCKET-CONNECTION></BUNDLED-CONNECTIONS>
                  <PDUS>
                    <SOCKET-CONNECTION-IPDU-IDENTIFIER>
                      <HEADER-ID>30500</HEADER-ID>
                      <PDU-TRIGGERING-REF DEST="PDU-TRIGGERING">/Cluster/Eth/Ch3/routeTriggering</PDU-TRIGGERING-REF>
                      <ROUTING-GROUP-REFS>
                        <ROUTING-GROUP-REF DEST="SO-AD-ROUTING-GROUP">/Groups/display</ROUTING-GROUP-REF>
                      </ROUTING-GROUP-REFS>
                    </SOCKET-CONNECTION-IPDU-IDENTIFIER>
                  </PDUS>
                  <SERVER-PORT-REF DEST="SOCKET-ADDRESS">/Cluster/Eth/Ch3/camSock</SERVER-PORT-REF>
                </SOCKET-CONNECTION-BUNDLE>
              </CONNECTION-BUNDLES>
              <SOCKET-ADDRESSS>
                <SOCKET-ADDRESS><SHORT-NAME>adasSock</SHORT-NAME>
                  <APPLICATION-ENDPOINT><SHORT-NAME>adasAep</SHORT-NAME>
                    <CONSUMED-SERVICE-INSTANCES>
                      <CONSUMED-SERVICE-INSTANCE><SHORT-NAME>DisplayClient</SHORT-NAME></CONSUMED-SERVICE-INSTANCE>
                    </CONSUMED-SERVICE-INSTANCES>
                    <NETWORK-ENDPOINT-REF DEST="NETWORK-ENDPOINT">/Cluster/Eth/Ch3/adasNep</NETWORK-ENDPOINT-REF>
                    <TP-CONFIGURATION><UDP-TP><UDP-TP-PORT><PORT-NUMBER>30500</PORT-NUMBER></UDP-TP-PORT></UDP-TP></TP-CONFIGURATION>
                  </APPLICATION-ENDPOINT>
                  <CONNECTOR-REF DEST="ETHERNET-COMMUNICATION-CONNECTOR">/ECUs/ADAS/eth</CONNECTOR-REF>
                </SOCKET-ADDRESS>
                <SOCKET-ADDRESS><SHORT-NAME>camSock</SHORT-NAME>
                  <APPLICATION-ENDPOINT><SHORT-NAME>camAep</SHORT-NAME>
                    <PROVIDED-SERVICE-INSTANCES>
                      <PROVIDED-SERVICE-INSTANCE><SHORT-NAME>DisplayServer</SHORT-NAME></PROVIDED-SERVICE-INSTANCE>
                    </PROVIDED-SERVICE-INSTANCES>
                    <NETWORK-ENDPOINT-REF DEST="NETWORK-ENDPOINT">/Cluster/Eth/Ch3/camNep</NETWORK-ENDPOINT-REF>
                    <TP-CONFIGURATION><TCP-TP><TCP-TP-PORT><PORT-NUMBER>30600</PORT-NUMBER></TCP-TP-PORT></TCP-TP></TP-CONFIGURATION>
                  </APPLICATION-ENDPOINT>
                  <CONNECTOR-REF DEST="ETHERNET-COMMUNICATION-CONNECTOR">/ECUs/CAM/eth</CONNECTOR-REF>
                </SOCKET-ADDRESS>
              </SOCKET-ADDRESSS>
            </SO-AD-CONFIG>
            <PDU-TRIGGERINGS>
              <PDU-TRIGGERING><SHORT-NAME>routeTriggering</SHORT-NAME>
                <I-PDU-REF DEST="I-SIGNAL-I-PDU">/Signals/P</I-PDU-REF>
              </PDU-TRIGGERING>
            </PDU-TRIGGERINGS>
          </ETHERNET-PHYSICAL-CHANNEL></PHYSICAL-CHANNELS>
        </ETHERNET-CLUSTER-CONDITIONAL></ETHERNET-CLUSTER-VARIANTS>
      </ETHERNET-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>ADAS</SHORT-NAME>
        <COMM-CONTROLLERS><ETHERNET-COMMUNICATION-CONTROLLER>
          <SHORT-NAME>adasEth</SHORT-NAME><MAC-UNICAST-ADDRESS>02:00:00:00:00:01</MAC-UNICAST-ADDRESS>
        </ETHERNET-COMMUNICATION-CONTROLLER></COMM-CONTROLLERS>
      </ECU-INSTANCE>
      <ECU-INSTANCE><SHORT-NAME>CAM</SHORT-NAME>
        <COMM-CONTROLLERS><ETHERNET-COMMUNICATION-CONTROLLER>
          <SHORT-NAME>camEth</SHORT-NAME><MAC-UNICAST-ADDRESS>02:00:00:00:00:02</MAC-UNICAST-ADDRESS>
        </ETHERNET-COMMUNICATION-CONTROLLER></COMM-CONTROLLERS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING>
          <SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/S</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;
    let import = read(text);
    assert_eq!(
        import.comm.socket_addresses.len(),
        2,
        "{:?}",
        import.diagnostics
    );
    assert_eq!(import.comm.soad_bundles.len(), 1);
    assert_eq!(import.comm.socket_addresses[0].vlan_id, Some(3));
    assert_eq!(import.comm.soad_bundles[0].vlan_id, Some(3));
    let adas_socket = import
        .comm
        .socket_addresses
        .iter()
        .find(|socket| socket.name == "adasSock")
        .expect("the client socket");
    assert_eq!(adas_socket.network_mask.as_deref(), Some("255.255.255.0"));
    assert_eq!(adas_socket.address_source.as_deref(), Some("DHCPV4"));
    assert_eq!(adas_socket.default_gateway.as_deref(), Some("10.0.0.254"));
    assert!(
        import
            .diagnostics
            .iter()
            .any(|item| item.code == "RXA-1152"),
        "the server→client fallback is reported"
    );
    let pdu = import
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "P")
        .expect("PDU P")
        .id;
    let adas = import
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "ADAS")
        .expect("ADAS")
        .id;
    let cam = import
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "CAM")
        .expect("CAM")
        .id;
    assert!(import.comm.pdu_senders(pdu).contains(&cam));
    assert!(import.comm.pdu_receivers(pdu).contains(&adas));
    let matrix = import.comm.communication_matrix();
    let link = matrix
        .links
        .iter()
        .find(|link| link.sender == cam && link.receiver == adas)
        .expect("the server→client link");
    let message = link
        .messages
        .iter()
        .find(|message| message.bundle == Some(import.comm.soad_bundles[0].id))
        .expect("the SoAd bundle in the link");
    assert!(message.frame.is_none());
    assert_eq!(message.pdus, vec![pdu]);
    assert_eq!(message.signals, 1);
    assert!(matrix.soad_without_sender.is_empty());
    assert!(matrix.soad_without_receiver.is_empty());

    let mut project = Project {
        comm: import.comm.clone(),
        ..Default::default()
    };
    project.name = "SoAdRoundtrip".into();
    let (written, report) = crate::matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert!(written.contains("<SO-AD-CONFIG>"), "{written}");
    assert_eq!(written.matches("<SOCKET-ADDRESS>").count(), 2, "{written}");
    assert!(written.contains("<SOCKET-CONNECTION-BUNDLE>"));
    assert_eq!(written.matches("<NETWORK-ENDPOINT>").count(), 2);
    assert!(written.contains("<PDU-TRIGGERING>"));
    assert!(written.contains("<VLAN-IDENTIFIER>3</VLAN-IDENTIFIER>"));
    assert!(written.contains("<IPV-4-ADDRESS-SOURCE>DHCPV4</IPV-4-ADDRESS-SOURCE>"));
    assert!(written.contains("<IPV-4-ADDRESS-SOURCE>FIXED</IPV-4-ADDRESS-SOURCE>"));
    assert!(written.contains("<NETWORK-MASK>255.255.255.0</NETWORK-MASK>"));
    assert!(written.contains("<DEFAULT-GATEWAY>10.0.0.254</DEFAULT-GATEWAY>"));
    assert!(written.contains("<SO-AD-ROUTING-GROUP>"), "{written}");
    assert!(written.contains(">/Matrix/RoutingGroups/display</ROUTING-GROUP-REF>"));
    assert!(written.contains("<COMM-CONNECTORS>"), "{written}");
    assert!(written.contains(">/ECU/ADAS/ADASEthernetConnector</COMMUNICATION-CONNECTOR-REF>"));
    assert!(written.contains("<I-PDU-PORT>"), "{written}");
    assert!(written.contains("<I-PDU-PORT-REFS>"), "{written}");
    assert!(written.contains("<COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION>"));

    let back = crate::arxml::parse_all(&[("soad.arxml".to_string(), written)])
        .expect("read the written SoAd objects");
    assert_eq!(back.comm.socket_addresses.len(), 2);
    let socket = back
        .comm
        .socket_addresses
        .iter()
        .find(|socket| socket.name == "adasSock")
        .expect("the written client socket");
    assert_eq!(socket.ip_address.as_deref(), Some("10.0.0.1"));
    assert_eq!(socket.network_mask.as_deref(), Some("255.255.255.0"));
    assert_eq!(socket.address_source.as_deref(), Some("DHCPV4"));
    assert_eq!(socket.default_gateway.as_deref(), Some("10.0.0.254"));
    assert_eq!(socket.transport, "UDP");
    assert_eq!(socket.port, Some(30500));
    assert_eq!(socket.vlan_id, Some(3));
    assert!(socket.consumed_services.is_empty());
    assert!(socket.ecu.is_some());
    let server = back
        .comm
        .socket_addresses
        .iter()
        .find(|socket| socket.name == "camSock")
        .expect("the written server socket");
    assert_eq!(server.transport, "TCP");
    assert_eq!(server.port, Some(30600));
    assert!(server.provided_services.is_empty());
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-3315"),
        "the report names what SoAd writeback leaves out"
    );
    let bundle = &back.comm.soad_bundles[0];
    assert_eq!(bundle.name, "ID3");
    assert_eq!(bundle.vlan_id, Some(3));
    assert_eq!(bundle.client, Some(socket.id));
    assert_eq!(bundle.server, Some(server.id));
    assert_eq!(bundle.pdus.len(), 1);
    assert_eq!(bundle.pdus[0].header_id, Some(30500));
    assert_eq!(
        bundle.pdus[0].routing_groups,
        vec!["/Matrix/RoutingGroups/display".to_string()]
    );
    let back_pdu = back
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "P")
        .expect("PDU P back")
        .id;
    let back_adas = back
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "ADAS")
        .expect("ADAS back")
        .id;
    let back_cam = back
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "CAM")
        .expect("CAM back")
        .id;
    assert!(
        back.comm.pdu_senders(back_pdu).contains(&back_cam),
        "the written PDU groups keep the sender"
    );
    assert!(
        back.comm.pdu_receivers(back_pdu).contains(&back_adas),
        "the written PDU groups keep the receiver"
    );
    let matrix = back.comm.communication_matrix();
    assert!(
        matrix.links.iter().any(|link| link.sender == back_cam
            && link.receiver == back_adas
            && link
                .messages
                .iter()
                .any(|message| message.bundle == Some(bundle.id))),
        "the SoAd message survives a save and a read"
    );
}

#[test]
fn a_nested_physical_channel_speed_does_not_override_the_ethernet_phy() {
    let nested = MATRIX.replace(
        "<SHORT-NAME>EthChannel</SHORT-NAME>",
        "<SHORT-NAME>EthChannel</SHORT-NAME><SPEED>100</SPEED>",
    );
    let import = read(&nested);
    assert_eq!(import.comm.networks[0].cluster, "Ethernet, 100000000 bit/s");
}

#[test]
fn several_vlans_are_imported_and_written_as_separate_channels() {
    let text = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Cluster</SHORT-NAME><ELEMENTS>
      <ETHERNET-CLUSTER><SHORT-NAME>Multi</SHORT-NAME>
        <ETHERNET-CLUSTER-VARIANTS><ETHERNET-CLUSTER-CONDITIONAL>
          <PHYSICAL-CHANNELS>
            <ETHERNET-PHYSICAL-CHANNEL><SHORT-NAME>Ch100</SHORT-NAME>
              <VLAN-CONFIG><VLAN-IDENTIFIER>100</VLAN-IDENTIFIER></VLAN-CONFIG>
              <FRAME-TRIGGERINGS>
                <ETHERNET-FRAME-TRIGGERING><SHORT-NAME>FT_A</SHORT-NAME>
                  <FRAME-REF DEST="ETHERNET-FRAME">/Frames/A</FRAME-REF>
                </ETHERNET-FRAME-TRIGGERING>
              </FRAME-TRIGGERINGS>
            </ETHERNET-PHYSICAL-CHANNEL>
            <ETHERNET-PHYSICAL-CHANNEL><SHORT-NAME>Ch200</SHORT-NAME>
              <VLAN-CONFIG><VLAN-IDENTIFIER>200</VLAN-IDENTIFIER></VLAN-CONFIG>
              <FRAME-TRIGGERINGS>
                <ETHERNET-FRAME-TRIGGERING><SHORT-NAME>FT_B</SHORT-NAME>
                  <FRAME-REF DEST="ETHERNET-FRAME">/Frames/B</FRAME-REF>
                </ETHERNET-FRAME-TRIGGERING>
              </FRAME-TRIGGERINGS>
            </ETHERNET-PHYSICAL-CHANNEL>
          </PHYSICAL-CHANNELS>
        </ETHERNET-CLUSTER-CONDITIONAL></ETHERNET-CLUSTER-VARIANTS>
      </ETHERNET-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Frames</SHORT-NAME><ELEMENTS>
      <ETHERNET-FRAME><SHORT-NAME>A</SHORT-NAME><FRAME-LENGTH>64</FRAME-LENGTH></ETHERNET-FRAME>
      <ETHERNET-FRAME><SHORT-NAME>B</SHORT-NAME><FRAME-LENGTH>128</FRAME-LENGTH></ETHERNET-FRAME>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING>
          <SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/S</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;
    let import = read(text);
    let network = &import.comm.networks[0];
    assert_eq!(network.vlans, vec![100, 200]);
    let a = import
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "A")
        .expect("frame A");
    let b = import
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "B")
        .expect("frame B");
    assert_eq!((a.vlan_id, b.vlan_id), (Some(100), Some(200)));
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|item| item.code == "RXA-1143"),
        "distinct VLANs are not a defect"
    );

    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    project.name = "MultiVlan".into();
    let (written, report) = crate::matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert_eq!(written.matches("<ETHERNET-PHYSICAL-CHANNEL>").count(), 2);
    assert!(written.contains("<VLAN-IDENTIFIER>100</VLAN-IDENTIFIER>"));
    assert!(written.contains("<VLAN-IDENTIFIER>200</VLAN-IDENTIFIER>"));
    assert!(written.contains("<SHORT-NAME>MultiChannel</SHORT-NAME>"));
    assert!(written.contains("<SHORT-NAME>MultiChannelV200</SHORT-NAME>"));

    let back = crate::arxml::parse_all(&[("multi.arxml".to_string(), written)])
        .expect("read the multi-VLAN file");
    assert_eq!(back.comm.networks[0].vlans, vec![100, 200]);
    let a = back
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "A")
        .expect("frame A back");
    let b = back
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "B")
        .expect("frame B back");
    assert_eq!((a.vlan_id, b.vlan_id), (Some(100), Some(200)));
}

#[test]
fn mac_addresses_are_normalized_and_must_be_unicast() {
    assert_eq!(
        normalize_mac("02-00-00-00-00-0a").as_deref(),
        Ok("02:00:00:00:00:0A")
    );
    assert!(normalize_mac("03-00-00-00-00-0A").is_err());
    assert!(normalize_mac("00-00-00-00-00-00").is_err());
    assert!(normalize_mac("not-a-mac").is_err());
}

#[test]
fn standard_ethernet_frame_kinds_are_imported_for_visibility() {
    let import = read(MATRIX);
    assert_eq!(import.comm.frames.len(), 2);
    let generic = import
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "G")
        .expect("the generic Ethernet frame");
    let ieee = import
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "I")
        .expect("the IEEE1722 frame");
    assert_eq!(
        generic
            .ethernet
            .as_ref()
            .map(|frame| frame.frame_type.as_str()),
        Some("Generic")
    );
    assert_eq!(
        ieee.ethernet
            .as_ref()
            .map(|frame| frame.frame_type.as_str()),
        Some("IEEE1722")
    );
    let ieee_props = ieee.ethernet.as_ref().expect("IEEE1722 properties");
    assert_eq!(ieee_props.relative_representation_time, Some(0.5));
    assert_eq!(ieee_props.stream_identifier, Some(1));
    assert_eq!(ieee_props.sub_type, Some(2));
    assert_eq!(ieee_props.version, Some(1));
    assert!(import.comm.frame_pdu_id(generic.id).is_none());
    assert!(import.comm.frame_pdu_id(ieee.id).is_none());
    assert_eq!(generic.network, import.comm.networks[0].id);
    assert_eq!(ieee.network, import.comm.networks[0].id);
    assert_eq!(import.comm.networks[0].vlans, vec![100]);
    assert_eq!(
        import.comm.networks[0].physical_layer,
        Some(crate::model::EthernetPhysicalLayer::Base100T1)
    );
    assert_eq!(import.comm.networks[0].cluster, "Ethernet, 100000000 bit/s");
    assert_eq!(
        import.comm.ecus[0].ethernet_mac.as_deref(),
        Some("02:00:00:00:00:0A")
    );
    let notes: Vec<&str> = import
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "RXA-1141" && diagnostic.severity == Severity::Info)
        .map(|diagnostic| diagnostic.message.as_str())
        .collect();
    assert!(
        notes.iter().any(|message| message.contains("frame G")),
        "{notes:?}"
    );
    assert!(
        notes.iter().any(|message| message.contains("frame I")),
        "{notes:?}"
    );

    let mut project = Project {
        comm: import.comm.clone(),
        ..Default::default()
    };
    project.name = "EthernetKinds".into();
    let (text, report) = crate::matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert!(text.contains("<GENERIC-ETHERNET-FRAME>"), "{text}");
    assert!(text.contains("<IEEE-1722-TP-ETHERNET-FRAME>"), "{text}");
    assert!(text.contains("<SUB-TYPE>2</SUB-TYPE>"), "{text}");
    assert!(text.contains("<RELATIVE-REPRESENTATION-TIME>0.5</RELATIVE-REPRESENTATION-TIME>"));
    assert!(
        text.contains("FRAME-REF DEST=\"GENERIC-ETHERNET-FRAME\""),
        "{text}"
    );
    assert!(
        text.contains("FRAME-REF DEST=\"IEEE-1722-TP-ETHERNET-FRAME\""),
        "{text}"
    );
    let back = crate::arxml::parse_all(&[("written.arxml".to_string(), text)])
        .expect("read the written Ethernet kinds");
    let back_ieee = back
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "I")
        .and_then(|frame| frame.ethernet.as_ref())
        .expect("the written IEEE1722 frame");
    assert_eq!(back_ieee.frame_type, "IEEE1722");
    assert_eq!(back_ieee.stream_identifier, Some(1));
    assert_eq!(back_ieee.sub_type, Some(2));
}

/// A coupling port states both the VLAN memberships and, optionally, the
/// default VLAN. Membership without a default is valid; the writer must not
/// invent one.
#[test]
fn coupling_port_vlan_memberships_and_default_are_imported_and_written() {
    let text = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Cluster</SHORT-NAME><ELEMENTS>
      <ETHERNET-CLUSTER><SHORT-NAME>Multi</SHORT-NAME>
        <ETHERNET-CLUSTER-VARIANTS><ETHERNET-CLUSTER-CONDITIONAL>
          <PHYSICAL-CHANNELS>
            <ETHERNET-PHYSICAL-CHANNEL><SHORT-NAME>Ch100</SHORT-NAME>
              <VLAN-CONFIG><VLAN-IDENTIFIER>100</VLAN-IDENTIFIER></VLAN-CONFIG>
            </ETHERNET-PHYSICAL-CHANNEL>
            <ETHERNET-PHYSICAL-CHANNEL><SHORT-NAME>Ch200</SHORT-NAME>
              <VLAN><SHORT-NAME>Vlan200</SHORT-NAME><VLAN-IDENTIFIER>200</VLAN-IDENTIFIER></VLAN>
            </ETHERNET-PHYSICAL-CHANNEL>
          </PHYSICAL-CHANNELS>
        </ETHERNET-CLUSTER-CONDITIONAL></ETHERNET-CLUSTER-VARIANTS>
      </ETHERNET-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>Door</SHORT-NAME>
        <COMM-CONTROLLERS>
          <ETHERNET-COMMUNICATION-CONTROLLER><SHORT-NAME>DoorCtrl</SHORT-NAME>
            <ETHERNET-COMMUNICATION-CONTROLLER-VARIANTS>
              <ETHERNET-COMMUNICATION-CONTROLLER-CONDITIONAL>
                <COUPLING-PORTS><COUPLING-PORT><SHORT-NAME>DoorPort</SHORT-NAME>
                  <DEFAULT-VLAN-REF DEST="ETHERNET-PHYSICAL-CHANNEL">/Cluster/Multi/Ch200</DEFAULT-VLAN-REF>
                  <VLAN-MEMBERSHIPS>
                    <VLAN-MEMBERSHIP><DEFAULT-PRIORITY>0</DEFAULT-PRIORITY>
                      <VLAN-REF DEST="ETHERNET-PHYSICAL-CHANNEL">/Cluster/Multi/Ch100</VLAN-REF>
                    </VLAN-MEMBERSHIP>
                    <VLAN-MEMBERSHIP><DEFAULT-PRIORITY>0</DEFAULT-PRIORITY>
                      <VLAN-REF DEST="ETHERNET-PHYSICAL-CHANNEL">/Cluster/Multi/Ch200</VLAN-REF>
                    </VLAN-MEMBERSHIP>
                  </VLAN-MEMBERSHIPS>
                </COUPLING-PORT></COUPLING-PORTS>
              </ETHERNET-COMMUNICATION-CONTROLLER-CONDITIONAL>
            </ETHERNET-COMMUNICATION-CONTROLLER-VARIANTS>
          </ETHERNET-COMMUNICATION-CONTROLLER>
        </COMM-CONTROLLERS>
      </ECU-INSTANCE>
      <ECU-INSTANCE><SHORT-NAME>Gateway</SHORT-NAME>
        <COMM-CONTROLLERS>
          <ETHERNET-COMMUNICATION-CONTROLLER><SHORT-NAME>GatewayCtrl</SHORT-NAME>
            <ETHERNET-COMMUNICATION-CONTROLLER-VARIANTS>
              <ETHERNET-COMMUNICATION-CONTROLLER-CONDITIONAL>
                <COUPLING-PORTS><COUPLING-PORT><SHORT-NAME>GatewayPort</SHORT-NAME>
                  <VLAN-MEMBERSHIPS>
                    <VLAN-MEMBERSHIP><DEFAULT-PRIORITY>3</DEFAULT-PRIORITY>
                      <VLAN-REF DEST="ETHERNET-PHYSICAL-CHANNEL">/Cluster/Multi/Ch100</VLAN-REF>
                    </VLAN-MEMBERSHIP>
                  </VLAN-MEMBERSHIPS>
                </COUPLING-PORT></COUPLING-PORTS>
              </ETHERNET-COMMUNICATION-CONTROLLER-CONDITIONAL>
            </ETHERNET-COMMUNICATION-CONTROLLER-VARIANTS>
          </ETHERNET-COMMUNICATION-CONTROLLER>
        </COMM-CONTROLLERS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING>
          <SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/S</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;
    let import = read(text);
    let network = import.comm.networks[0].id;
    let door = import
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "Door")
        .expect("Door")
        .id;
    let gateway = import
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "Gateway")
        .expect("Gateway")
        .id;
    assert_eq!(
        import.comm.ecu_vlans(door, network),
        vec![100, 200],
        "diagnostics: {:?}",
        import.diagnostics
    );
    assert_eq!(import.comm.default_vlan(door, network), Some(200));
    assert_eq!(import.comm.ecu_vlans(gateway, network), vec![100]);
    assert_eq!(
        import.comm.default_vlan(gateway, network),
        None,
        "an omitted default VLAN must stay absent"
    );

    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    project.name = "CouplingVlan".into();
    let (written, report) = crate::matrix_write::arxml(&project);
    assert!(!report.blocked(), "{}", report.headline());
    assert_eq!(written.matches("<VLAN-MEMBERSHIP>").count(), 3);
    assert_eq!(written.matches("<DEFAULT-VLAN-REF").count(), 1);
    assert!(written.contains(
        "<DEFAULT-VLAN-REF DEST=\"ETHERNET-PHYSICAL-CHANNEL\">/Cluster/Multi/MultiChannelV200</DEFAULT-VLAN-REF>"
    ));

    let back = crate::arxml::parse_all(&[("coupling-vlan.arxml".to_string(), written)])
        .expect("read the written coupling port");
    let network = back.comm.networks[0].id;
    let door = back
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "Door")
        .expect("Door back")
        .id;
    let gateway = back
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "Gateway")
        .expect("Gateway back")
        .id;
    assert_eq!(back.comm.ecu_vlans(door, network), vec![100, 200]);
    assert_eq!(back.comm.default_vlan(door, network), Some(200));
    assert_eq!(back.comm.ecu_vlans(gateway, network), vec![100]);
    assert_eq!(back.comm.default_vlan(gateway, network), None);
}
