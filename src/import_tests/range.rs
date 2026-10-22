//! Physical ranges stated by DATA-CONSTR, including interval types and
//! unbounded sides.

use super::read;

const MATRIX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://autosar.org/schema/r4.0 AUTOSAR_4-2-1.xsd">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/P/S</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH>
        <NETWORK-REPRESENTATION-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <COMPU-METHOD-REF DEST="COMPU-METHOD">/P/C</COMPU-METHOD-REF>
          <DATA-CONSTR-REF DEST="DATA-CONSTR">/P/DC_Signal</DATA-CONSTR-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></NETWORK-REPRESENTATION-PROPS>
        <SYSTEM-SIGNAL-REF DEST="SYSTEM-SIGNAL">/P/S_S</SYSTEM-SIGNAL-REF>
      </I-SIGNAL>
      <SYSTEM-SIGNAL><SHORT-NAME>S_S</SHORT-NAME>
        <PHYSICAL-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <DATA-CONSTR-REF DEST="DATA-CONSTR">/P/DC_System</DATA-CONSTR-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></PHYSICAL-PROPS>
      </SYSTEM-SIGNAL>
      <COMPU-METHOD><SHORT-NAME>C</SHORT-NAME><CATEGORY>LINEAR</CATEGORY>
        <COMPU-INTERNAL-TO-PHYS><COMPU-SCALES><COMPU-SCALE>
          <LOWER-LIMIT>0</LOWER-LIMIT><UPPER-LIMIT>255</UPPER-LIMIT>
          <COMPU-RATIONAL-COEFFS>
            <COMPU-NUMERATOR><V>10</V><V>0.5</V></COMPU-NUMERATOR>
            <COMPU-DENOMINATOR><V>1</V></COMPU-DENOMINATOR>
          </COMPU-RATIONAL-COEFFS>
        </COMPU-SCALE></COMPU-SCALES></COMPU-INTERNAL-TO-PHYS>
      </COMPU-METHOD>
      <DATA-CONSTR><SHORT-NAME>DC_Signal</SHORT-NAME>
        <DATA-CONSTR-RULES><DATA-CONSTR-RULE><PHYS-CONSTRS>
          <LOWER-LIMIT INTERVAL-TYPE="CLOSED">0</LOWER-LIMIT>
          <UPPER-LIMIT INTERVAL-TYPE="OPEN">100</UPPER-LIMIT>
        </PHYS-CONSTRS></DATA-CONSTR-RULE></DATA-CONSTR-RULES>
      </DATA-CONSTR>
      <DATA-CONSTR><SHORT-NAME>DC_System</SHORT-NAME>
        <DATA-CONSTR-RULES><DATA-CONSTR-RULE><PHYS-CONSTRS>
          <LOWER-LIMIT INTERVAL-TYPE="CLOSED">-INF</LOWER-LIMIT>
          <UPPER-LIMIT INTERVAL-TYPE="OPEN">50</UPPER-LIMIT>
        </PHYS-CONSTRS></DATA-CONSTR-RULE></DATA-CONSTR-RULES>
      </DATA-CONSTR>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;

#[test]
fn a_signal_data_constraint_wins_over_the_compu_method_and_the_system_signal() {
    let import = read(MATRIX);
    let signal = &import.comm.signals[0];
    assert_eq!(signal.factor, 0.5);
    assert_eq!(signal.offset, 10.0);
    assert_eq!(
        (signal.min, signal.max),
        (Some(0.0), Some(100.0)),
        "the explicit DATA-CONSTR overrides the compu scale limits"
    );
    assert!(!signal.min_open);
    assert!(signal.max_open);
}

#[test]
fn the_system_signal_constraint_is_used_when_the_i_signal_has_none() {
    let without_signal_constraint = MATRIX.replace(
        "          <DATA-CONSTR-REF DEST=\"DATA-CONSTR\">/P/DC_Signal</DATA-CONSTR-REF>\n",
        "",
    );
    let import = read(&without_signal_constraint);
    let signal = &import.comm.signals[0];
    assert_eq!(signal.min, None, "-INF is unbounded");
    assert_eq!(signal.max, Some(50.0));
    assert!(!signal.min_open);
    assert!(signal.max_open);
}

#[test]
fn a_bounded_side_next_to_infinity_survives() {
    let all_unbounded = MATRIX.replace(
        "<LOWER-LIMIT INTERVAL-TYPE=\"CLOSED\">0</LOWER-LIMIT>\n          <UPPER-LIMIT INTERVAL-TYPE=\"OPEN\">100</UPPER-LIMIT>",
        "<LOWER-LIMIT INTERVAL-TYPE=\"CLOSED\">-INF</LOWER-LIMIT>\n          <UPPER-LIMIT INTERVAL-TYPE=\"CLOSED\">INF</UPPER-LIMIT>",
    );
    let import = read(&all_unbounded);
    let signal = &import.comm.signals[0];
    assert_eq!((signal.min, signal.max), (None, None));
    assert!(!signal.min_open);
    assert!(!signal.max_open);
}
