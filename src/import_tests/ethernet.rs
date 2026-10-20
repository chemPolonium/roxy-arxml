//! Standard Ethernet frame-type descriptions are visible even though this tool
//! does not model their PDUs or sockets.

use super::read;
use crate::model::{Severity, normalize_mac};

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
                <FRAME-REF DEST="IEEE1722-TP-ETHERNET-FRAME">/Frames/I</FRAME-REF>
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
      <IEEE1722-TP-ETHERNET-FRAME><SHORT-NAME>I</SHORT-NAME>
        <FRAME-LENGTH>128</FRAME-LENGTH>
        <STREAM-IDENTIFIER>1</STREAM-IDENTIFIER>
        <SUBTYPE>2</SUBTYPE>
        <VERSION>1</VERSION>
      </IEEE1722-TP-ETHERNET-FRAME>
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
    assert_eq!(generic.pdu, u32::MAX);
    assert_eq!(ieee.pdu, u32::MAX);
    assert_eq!(generic.network, import.comm.networks[0].id);
    assert_eq!(ieee.network, import.comm.networks[0].id);
    assert_eq!(import.comm.networks[0].vlan_id, Some(100));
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
}
