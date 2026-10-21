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
        generic.ethernet.as_ref().map(|frame| frame.frame_type.as_str()),
        Some("Generic")
    );
    assert_eq!(
        ieee.ethernet.as_ref().map(|frame| frame.frame_type.as_str()),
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
    assert_eq!(
        import.comm.networks[0].cluster,
        "Ethernet, 100000000 bit/s"
    );
    assert_eq!(
        import.comm.ecus[0].ethernet_mac.as_deref(),
        Some("02:00:00:00:00:0A")
    );
    let notes: Vec<&str> = import
        .diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic.code == "RXA-1141" && diagnostic.severity == Severity::Info
        })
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
