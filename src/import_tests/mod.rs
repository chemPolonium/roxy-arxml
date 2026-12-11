//! Tests for the ARXML reader, kept beside the reader's public surface.

use crate::arxml::{parse_all, parse_files};
use crate::model::Severity;

/// A hand-written matrix with one of every object the reader claims to
/// understand, in the shape a Vector export uses.
const MATRIX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://autosar.org/schema/r4.0 AUTOSAR_4-2-1.xsd">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Cluster</SHORT-NAME><ELEMENTS>
      <AR-PACKAGE><SHORT-NAME>C1</SHORT-NAME><ELEMENTS>
        <CAN-CLUSTER><SHORT-NAME>C1</SHORT-NAME><CAN-CLUSTER-VARIANTS><CAN-CLUSTER-CONDITIONAL>
          <BAUDRATE>500000</BAUDRATE>
        </CAN-CLUSTER-CONDITIONAL></CAN-CLUSTER-VARIANTS></CAN-CLUSTER>
        <CAN-FRAME-TRIGGERING><SHORT-NAME>FT_F</SHORT-NAME>
          <FRAME-PORT-REFS><FRAME-PORT-REF DEST="FRAME-PORT">/ECU/E1/CN/FP_Tx</FRAME-PORT-REF></FRAME-PORT-REFS>
          <FRAME-REF DEST="CAN-FRAME">/CanFrame/F</FRAME-REF>
          <IDENTIFIER>291</IDENTIFIER>
        </CAN-FRAME-TRIGGERING>
      </ELEMENTS></AR-PACKAGE>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>CanFrame</SHORT-NAME><ELEMENTS>
      <CAN-FRAME><SHORT-NAME>F</SHORT-NAME><FRAME-LENGTH>4</FRAME-LENGTH>
        <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>PF</SHORT-NAME>
          <PDU-REF DEST="I-SIGNAL-I-PDU">/PDU/P</PDU-REF></PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
      </CAN-FRAME>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>PDU</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>4</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/ISignal/S</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>8</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>G_tx</SHORT-NAME><COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS><I-SIGNAL-I-PDU-REF-CONDITIONAL><I-SIGNAL-I-PDU-REF DEST="I-SIGNAL-I-PDU">/PDU/P</I-SIGNAL-I-PDU-REF></I-SIGNAL-I-PDU-REF-CONDITIONAL></I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ISignal</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>12</LENGTH>
        <NETWORK-REPRESENTATION-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <BASE-TYPE-REF DEST="SW-BASE-TYPE">/DT/sint16</BASE-TYPE-REF>
          <COMPU-METHOD-REF DEST="COMPU-METHOD">/DT/CM</COMPU-METHOD-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></NETWORK-REPRESENTATION-PROPS>
      </I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>DT</SHORT-NAME><ELEMENTS>
      <SW-BASE-TYPE><SHORT-NAME>sint16</SHORT-NAME><CATEGORY>FIXED_LENGTH</CATEGORY><BASE-TYPE-ENCODING>2C</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <COMPU-METHOD><SHORT-NAME>CM</SHORT-NAME><UNIT-REF DEST="UNIT">/DT/U</UNIT-REF>
        <COMPU-INTERNAL-TO-PHYS><COMPU-SCALES><COMPU-SCALE>
          <LOWER-LIMIT>0</LOWER-LIMIT><UPPER-LIMIT>100</UPPER-LIMIT>
          <COMPU-RATIONAL-COEFFS><COMPU-NUMERATOR><V>-10</V><V>0.5</V></COMPU-NUMERATOR><COMPU-DENOMINATOR><V>1</V></COMPU-DENOMINATOR></COMPU-RATIONAL-COEFFS>
        </COMPU-SCALE></COMPU-SCALES></COMPU-INTERNAL-TO-PHYS>
      </COMPU-METHOD>
      <UNIT><SHORT-NAME>U</SHORT-NAME><DISPLAY-NAME>degC</DISPLAY-NAME></UNIT>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECU</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>E1</SHORT-NAME>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/PDU/G_tx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;

fn read(text: &str) -> crate::arxml::Import {
    parse_all(&[("matrix.arxml".to_string(), text.to_string())]).expect("parse")
}

/// A matrix that ships with the repository, so the suite runs on any machine.
pub(crate) fn sample(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("samples")
        .join(name)
}

fn codes(import: &crate::arxml::Import) -> Vec<(String, String)> {
    import
        .diagnostics
        .iter()
        .map(|d| (d.code.clone(), d.message.clone()))
        .collect()
}

/// Vector AUTOSAR Explorer keeps the original `/ECU` instances and adds its
/// own same-name ECUs under `VectorAutosarExplorerGeneratedObjects`; the two
/// describe one ECU and must not become two rows in the matrix.
#[test]
fn duplicate_ecu_instances_with_one_short_name_are_read_as_one_ecu() {
    let marker = "</AR-PACKAGES>";
    let at = MATRIX.rfind(marker).expect("closing package list");
    let generated = r#"<AR-PACKAGE><SHORT-NAME>VectorAutosarExplorerGeneratedObjects</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>E1</SHORT-NAME></ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>"#;
    let mut xml = MATRIX.to_string();
    xml.insert_str(at, generated);
    let import = read(&xml);
    assert_eq!(import.comm.ecus.len(), 1, "{:?}", import.comm.ecus);
    assert_eq!(import.comm.ecus[0].name, "E1");
    assert!(
        codes(&import)
            .iter()
            .any(|(code, message)| code == "RXA-1156" && message.contains("E1")),
        "{:?}",
        codes(&import)
    );
    assert!(
        codes(&import).iter().any(|(code, _)| code == "RXA-1158"),
        "{:?}",
        codes(&import)
    );
}

pub(crate) mod append;
mod container;
mod ethernet;
mod flexray;
mod manual;
mod multiplexed;
mod parse;
mod range;
mod real;
mod reopen;
mod secured;
mod structured;
