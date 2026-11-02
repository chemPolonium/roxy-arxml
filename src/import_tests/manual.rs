//! Documentation and base-type guards over every code the tool raises.

use super::*;
use crate::model;

/// The `RXA-` codes in a report line are how the operator looks an explanation up,
/// so the manual and the code have to name the same set: nothing undocumented in
/// the tool, nothing invented in the manual.
#[test]
fn the_manual_names_exactly_the_codes_the_tool_raises() {
    fn codes_in(text: &str) -> Vec<String> {
        let mut out = vec![];
        let mut from = 0;
        while let Some(found) = text[from..].find("RXA-") {
            let start = from + found + "RXA-".len();
            let digits: String = text[start..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if digits.len() == 4 {
                out.push(format!("RXA-{digits}"));
            }
            from = start;
        }
        out.sort();
        out.dedup();
        out
    }

    let mut raised: Vec<String> = vec![];
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![];
    fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("the source tree is readable") {
            let path = entry.expect("a source entry is readable").path();
            if path.is_dir() {
                collect(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs")
                && !path.to_string_lossy().contains("tests")
            {
                out.push(path);
            }
        }
    }
    collect(&src, &mut files);
    files.sort();
    for path in &files {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("could not read {}: {error}", path.display()));
        // Test modules live in files of their own now, and those are skipped above,
        // so every code left here is one the operator can meet.
        raised.extend(codes_in(&text));
    }
    raised.sort();
    raised.dedup();

    let documented = codes_in(include_str!("../../README.md"));
    let missing: Vec<&String> = raised
        .iter()
        .filter(|code| !documented.contains(code))
        .collect();
    let invented: Vec<&String> = documented
        .iter()
        .filter(|code| !raised.contains(code))
        .collect();
    assert!(
        missing.is_empty() && invented.is_empty(),
        "codes the tool raises but the manual never names: {missing:?}; \
         codes the manual names that nothing raises: {invented:?}"
    );
}

/// The declared encoding is the fact; the short name is only what the author
/// called it. A 32-bit IEEE754 type named `fSingle` is a float, and character
/// data is not a numeric type this tool can write, so it stays a guess.
#[test]
fn a_base_type_is_read_from_its_encoding_not_its_name() {
    let xml = r#"<AUTOSAR>
      <SW-BASE-TYPE><SHORT-NAME>fSingle</SHORT-NAME><CATEGORY>FLOATING_POINT</CATEGORY>
        <BASE-TYPE-SIZE>32</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>IEEE754</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>uint8_8_iso_8859_1</SHORT-NAME><CATEGORY>FIXED_LENGTH</CATEGORY>
        <BASE-TYPE-SIZE>64</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>ISO-8859-1</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>boolean</SHORT-NAME><CATEGORY>FIXED_LENGTH</CATEGORY>
        <BASE-TYPE-ENCODING>BOOLEAN</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>uint16</SHORT-NAME><CATEGORY>FIXED_LENGTH</CATEGORY>
        <BASE-TYPE-SIZE>16</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>NONE</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>BaseType_Uint3_BE</SHORT-NAME>
        <BASE-TYPE-SIZE>3</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>NONE</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>BaseType_Int5_LE</SHORT-NAME>
        <BASE-TYPE-SIZE>5</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>2C</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>BaseType_Uint48_BE</SHORT-NAME>
        <BASE-TYPE-SIZE>48</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>NONE</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>BaseType_Float32_Typo</SHORT-NAME>
        <BASE-TYPE-SIZE>32</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>IEE754</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>Double64</SHORT-NAME>
        <BASE-TYPE-SIZE>64</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>IEE754</BASE-TYPE-ENCODING></SW-BASE-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>TooWide</SHORT-NAME>
        <BASE-TYPE-SIZE>128</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>NONE</BASE-TYPE-ENCODING></SW-BASE-TYPE>
    </AUTOSAR>"#;
    let doc = roxmltree::Document::parse(xml).expect("parse the fragment");
    let read: Vec<Option<String>> = doc
        .descendants()
        .filter(|node| node.has_tag_name("SW-BASE-TYPE"))
        .map(crate::arxml::declared_base)
        .collect();
    assert_eq!(
        read,
        vec![
            Some("float32".to_string()),
            None,
            Some("boolean".to_string()),
            Some("uint16".to_string()),
            // A width the platform does not have is carried by the smallest one
            // that holds it; the declared encoding still decides signedness.
            Some("uint8".to_string()),
            Some("sint8".to_string()),
            Some("uint64".to_string()),
            // OEM matrices write IEEE754 as IEE754; the width still names the type.
            Some("float32".to_string()),
            Some("float64".to_string()),
            None,
        ],
        "each declared type must come out as the platform name, or as nothing to confirm"
    );
}

/// On the real matrix: the numeric base types are declared, so their signals carry
/// a base type; the two character types are not numeric, and those signals are the
/// only ones whose storage type stays a guess.
#[test]
fn the_real_matrix_declares_every_numeric_base_type() {
    let path =
        std::path::Path::new("C:/Users/chemp/source/rust/roxy-dbc/can-arxml-sample/Comfort.arxml");
    if !path.is_file() {
        return;
    }
    let import = parse_files(&[path.to_path_buf()]).expect("read the matrix");
    let declared = import
        .comm
        .signals
        .iter()
        .filter(|signal| signal.base_type.is_some())
        .count();
    let guessed: Vec<&str> = import
        .comm
        .signals
        .iter()
        .filter(|signal| signal.base_type.is_none())
        .map(|signal| signal.name.as_str())
        .collect();
    assert!(
        declared > 0,
        "a Vector matrix names a base type for every signal"
    );
    assert!(
        import
            .comm
            .base_types
            .iter()
            .any(|base| base.name == "uint16" && base.size == 16 && base.encoding == "NONE"),
        "the catalog keeps the declared name, width and encoding"
    );
    assert!(
        import
            .comm
            .base_types
            .iter()
            .all(|base| !base.name.contains("iso_8859")),
        "character arrays are not numeric storage types"
    );
    assert!(
        import.comm.signals.iter().any(|signal| {
            signal
                .base_type
                .and_then(|id| import.comm.base_type(id))
                .and_then(model::BaseType::platform_name)
                .as_deref()
                == Some("uint16")
        }),
        "the 16-bit signals must come back as uint16"
    );
    assert!(
        !guessed.is_empty(),
        "the character signals are the ones left to guess"
    );
    for name in guessed {
        let signal = import
            .comm
            .signals
            .iter()
            .find(|signal| signal.name == name)
            .expect("the signal");
        assert!(
            signal.length > 16,
            "{name} is only a guess because it is a wide character array: {} bits",
            signal.length
        );
    }
    // The guess itself is asked once per data type (RXA-2211, with a button), so
    // naming these signals is a fact the reader merges out, not a problem to solve.
    let asked: Vec<Severity> = import
        .diagnostics
        .iter()
        .filter(|entry| entry.code == "RXA-1106")
        .map(|entry| entry.severity)
        .collect();
    assert!(
        !asked.is_empty() && asked.iter().all(|severity| *severity == Severity::Info),
        "RXA-1106 must state the guess as info, one row per signal: {asked:?}"
    );
}


/// Vector puts the physical scaling on the SYSTEM-SIGNAL, not on the I-SIGNAL. A
/// signal that only refers to such a system signal must still get its factor/offset.
#[test]
fn a_scaling_stated_on_the_system_signal_is_read() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/P/S</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH>
        <SYSTEM-SIGNAL-REF DEST="SYSTEM-SIGNAL">/P/S_S</SYSTEM-SIGNAL-REF>
      </I-SIGNAL>
      <SYSTEM-SIGNAL><SHORT-NAME>S_S</SHORT-NAME>
        <PHYSICAL-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <COMPU-METHOD-REF DEST="COMPU-METHOD">/P/C</COMPU-METHOD-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></PHYSICAL-PROPS>
      </SYSTEM-SIGNAL>
      <COMPU-METHOD><SHORT-NAME>C</SHORT-NAME><CATEGORY>LINEAR</CATEGORY>
        <COMPU-INTERNAL-TO-PHYS><COMPU-SCALES><COMPU-SCALE>
          <LOWER-LIMIT>0</LOWER-LIMIT><UPPER-LIMIT>200</UPPER-LIMIT>
          <COMPU-RATIONAL-COEFFS>
            <COMPU-NUMERATOR><V>-100</V><V>1</V></COMPU-NUMERATOR>
            <COMPU-DENOMINATOR><V>0</V><V>1</V></COMPU-DENOMINATOR>
          </COMPU-RATIONAL-COEFFS>
        </COMPU-SCALE></COMPU-SCALES></COMPU-INTERNAL-TO-PHYS>
      </COMPU-METHOD>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#;
    let dir = std::env::temp_dir().join(format!("roxy-arxml-compu-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("compu.arxml");
    std::fs::write(&path, text).expect("write the matrix");
    let import = parse_files(&[path]).expect("read the matrix");
    let signal = import
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "S")
        .expect("the signal must be read");
    assert_eq!(
        signal.factor, 1.0,
        "factor from the system signal's compu method"
    );
    assert_eq!(
        signal.offset, -100.0,
        "offset from the system signal's compu method"
    );
    assert_eq!(signal.min, Some(-100.0), "physical minimum");
    assert_eq!(signal.max, Some(100.0), "physical maximum");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Some matrices (the <redacted-network> export) never write an OUT PDU group; they say which
/// ECU owns a signal through I-SIGNAL-PORT directions. That must still produce a
/// sender and receivers, or the export cannot be narrowed by ECU at all.
#[test]
fn a_pdu_takes_its_sender_and_receivers_from_the_signal_ports() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>A</SHORT-NAME>
        <ECU-COMM-PORT-INSTANCES>
          <I-SIGNAL-PORT><SHORT-NAME>SP_S_Tx</SHORT-NAME>
            <COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION></I-SIGNAL-PORT>
        </ECU-COMM-PORT-INSTANCES>
      </ECU-INSTANCE>
      <ECU-INSTANCE><SHORT-NAME>B</SHORT-NAME>
        <ECU-COMM-PORT-INSTANCES>
          <I-SIGNAL-PORT><SHORT-NAME>SP_S_Rx</SHORT-NAME>
            <COMMUNICATION-DIRECTION>IN</COMMUNICATION-DIRECTION></I-SIGNAL-PORT>
        </ECU-COMM-PORT-INSTANCES>
      </ECU-INSTANCE>
      <CAN-CLUSTER><SHORT-NAME>C</SHORT-NAME>
        <I-SIGNAL-TRIGGERINGS>
          <I-SIGNAL-TRIGGERING><SHORT-NAME>ST_S</SHORT-NAME>
            <I-SIGNAL-PORT-REFS>
              <I-SIGNAL-PORT-REF DEST="I-SIGNAL-PORT">/P/A/Connector_A/SP_S_Tx</I-SIGNAL-PORT-REF>
              <I-SIGNAL-PORT-REF DEST="I-SIGNAL-PORT">/P/B/Connector_B/SP_S_Rx</I-SIGNAL-PORT-REF>
            </I-SIGNAL-PORT-REFS>
            <I-SIGNAL-REF DEST="I-SIGNAL">/P/S</I-SIGNAL-REF>
          </I-SIGNAL-TRIGGERING>
        </I-SIGNAL-TRIGGERINGS>
      </CAN-CLUSTER>
      <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/P/S</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#;
    let dir = std::env::temp_dir().join(format!("roxy-arxml-ports-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("ports.arxml");
    std::fs::write(&path, text).expect("write the matrix");
    let import = parse_files(&[path]).expect("read the matrix");
    let a = import
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "A")
        .expect("ECU A")
        .id;
    let b = import
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "B")
        .expect("ECU B")
        .id;
    let pdu = import
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "P1")
        .expect("the PDU");
    assert_eq!(
        import.comm.pdu_relation_senders(pdu.id).first().copied(),
        Some(a),
        "the OUT port names the sender"
    );
    assert!(
        import.comm.pdu_relation_receivers(pdu.id).contains(&b),
        "the IN port names the receiver"
    );
    assert!(
        import
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "RXA-1119"),
        "the inference must be reported"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Vector writes the frame id and the cycle on triggerings nested in the cluster,
/// and the cycle as `TIME-PERIOD/VALUE`. Both have to reach the frame the editor
/// shows, not stay at CAN id 0 with no cycle.
#[test]
fn a_nested_triggering_and_pdu_cycle_reach_the_frame() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
      <CAN-CLUSTER><SHORT-NAME>C</SHORT-NAME>
        <CAN-FRAME-TRIGGERINGS>
          <CAN-FRAME-TRIGGERING><SHORT-NAME>FT_F</SHORT-NAME>
            <FRAME-REF DEST="CAN-FRAME">/P/F</FRAME-REF>
            <IDENTIFIER>784</IDENTIFIER>
          </CAN-FRAME-TRIGGERING>
        </CAN-FRAME-TRIGGERINGS>
        <PDU-TRIGGERINGS>
          <PDU-TRIGGERING><SHORT-NAME>PT_P</SHORT-NAME>
            <I-PDU-REF DEST="I-SIGNAL-I-PDU">/P/P1</I-PDU-REF>
            <I-PDU-TIMING-SPECIFICATIONS><I-PDU-TIMING>
              <TRANSMISSION-MODE-TRUE-TIMING>
                <CYCLIC-TIMING>
                  <TIME-PERIOD>
                    <VALUE>0.1</VALUE>
                  </TIME-PERIOD>
                </CYCLIC-TIMING>
              </TRANSMISSION-MODE-TRUE-TIMING>
            </I-PDU-TIMING></I-PDU-TIMING-SPECIFICATIONS>
          </PDU-TRIGGERING>
        </PDU-TRIGGERINGS>
      </CAN-CLUSTER>
      <CAN-FRAME><SHORT-NAME>F</SHORT-NAME><FRAME-LENGTH>8</FRAME-LENGTH>
        <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>PF</SHORT-NAME>
          <PDU-REF DEST="I-SIGNAL-I-PDU">/P/P1</PDU-REF>
        </PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
      </CAN-FRAME>
      <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL-I-PDU>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#;
    let dir = std::env::temp_dir().join(format!("roxy-arxml-cycle-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("cycle.arxml");
    std::fs::write(&path, text).expect("write the matrix");
    let import = parse_files(&[path]).expect("read the matrix");
    let frame = import
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "F")
        .expect("the frame");
    assert_eq!(
        frame.can_id, 784,
        "IDENTIFIER from the nested frame triggering"
    );
    assert_eq!(
        frame.cycle_ms,
        Some(100),
        "the PDU cycle has to reach the frame"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A TEXTTABLE compu method is a meaning, not a scale: the signal keeps its raw
/// integer, the table must survive on the signal, and the reader must say so once.
#[test]
fn a_text_table_is_kept_on_the_signal() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/P/S</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>1</LENGTH>
        <SYSTEM-SIGNAL-REF DEST="SYSTEM-SIGNAL">/P/S_S</SYSTEM-SIGNAL-REF>
      </I-SIGNAL>
      <SYSTEM-SIGNAL><SHORT-NAME>S_S</SHORT-NAME>
        <PHYSICAL-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <COMPU-METHOD-REF DEST="COMPU-METHOD">/P/C</COMPU-METHOD-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></PHYSICAL-PROPS>
      </SYSTEM-SIGNAL>
      <COMPU-METHOD><SHORT-NAME>C</SHORT-NAME><CATEGORY>TEXTTABLE</CATEGORY>
        <COMPU-INTERNAL-TO-PHYS><COMPU-SCALES>
          <COMPU-SCALE><LOWER-LIMIT>0</LOWER-LIMIT><UPPER-LIMIT>0</UPPER-LIMIT>
            <COMPU-CONST><VT>Off</VT></COMPU-CONST></COMPU-SCALE>
          <COMPU-SCALE><LOWER-LIMIT>1</LOWER-LIMIT><UPPER-LIMIT>1</UPPER-LIMIT>
            <COMPU-CONST><VT>On</VT></COMPU-CONST></COMPU-SCALE>
        </COMPU-SCALES></COMPU-INTERNAL-TO-PHYS>
      </COMPU-METHOD>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#;
    let dir = std::env::temp_dir().join(format!("roxy-arxml-enum-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("enum.arxml");
    std::fs::write(&path, text).expect("write the matrix");
    let import = parse_files(&[path]).expect("read the matrix");
    let signal = import
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "S")
        .expect("the signal");
    assert_eq!(
        signal.values,
        vec![(0, "Off".to_string()), (1, "On".to_string())],
        "the text table must be kept in matrix order"
    );
    assert_eq!(signal.factor, 1.0, "a text table is not a scaling");
    assert_eq!(signal.offset, 0.0);
    assert_eq!(
        (signal.min, signal.max),
        (None, None),
        "the first enum value is not a physical range"
    );
    assert!(
        import
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "RXA-1120"),
        "the reader must state how many signals carry a table"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A combined linear + text-table compu method keeps both: the linear scale
/// supplies factor/offset and the text scales supply the labelled raw values.
#[test]
fn a_combined_compu_method_keeps_scaling_and_text() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/P/S</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>8</LENGTH>
        <SYSTEM-SIGNAL-REF DEST="SYSTEM-SIGNAL">/P/S_S</SYSTEM-SIGNAL-REF>
      </I-SIGNAL>
      <SYSTEM-SIGNAL><SHORT-NAME>S_S</SHORT-NAME>
        <PHYSICAL-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <COMPU-METHOD-REF DEST="COMPU-METHOD">/P/C</COMPU-METHOD-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></PHYSICAL-PROPS>
      </SYSTEM-SIGNAL>
      <COMPU-METHOD><SHORT-NAME>C</SHORT-NAME><CATEGORY>SCALE_LINEAR_AND_TEXTTABLE</CATEGORY>
        <COMPU-INTERNAL-TO-PHYS><COMPU-SCALES>
          <COMPU-SCALE><LOWER-LIMIT>0</LOWER-LIMIT><UPPER-LIMIT>0</UPPER-LIMIT>
            <COMPU-CONST><VT>Off</VT></COMPU-CONST></COMPU-SCALE>
          <COMPU-SCALE><LOWER-LIMIT>1</LOWER-LIMIT><UPPER-LIMIT>1</UPPER-LIMIT>
            <COMPU-CONST><VT>On</VT></COMPU-CONST></COMPU-SCALE>
          <COMPU-SCALE><LOWER-LIMIT>2</LOWER-LIMIT><UPPER-LIMIT>10</UPPER-LIMIT>
            <COMPU-RATIONAL-COEFFS>
              <COMPU-NUMERATOR><V>1</V><V>2</V></COMPU-NUMERATOR>
              <COMPU-DENOMINATOR><V>1</V></COMPU-DENOMINATOR>
            </COMPU-RATIONAL-COEFFS>
          </COMPU-SCALE>
        </COMPU-SCALES></COMPU-INTERNAL-TO-PHYS>
      </COMPU-METHOD>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#;
    let import = read(text);
    let signal = import
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "S")
        .expect("the signal");
    assert_eq!(signal.factor, 2.0);
    assert_eq!(signal.offset, 1.0);
    assert_eq!(
        signal.values,
        vec![(0, "Off".to_string()), (1, "On".to_string())]
    );
    assert_eq!(signal.min, Some(5.0));
    assert_eq!(signal.max, Some(21.0));
}

/// The Matrix Log is part of the project: reopening still shows what the last
/// matrix write did and where it went.
#[test]
fn a_matrix_write_report_survives_a_reopen() {
    let mut project = crate::mock::sample(None);
    let (text, mut report) = crate::matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    report.path = Some("C:/tmp/VehiclePlatform_Matrix.arxml".into());
    project.matrix_report = Some(report);

    let dir = std::env::temp_dir().join(format!("roxy-arxml-matrix-report-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("matrix_report.roxyproj");
    crate::project::save(&file, &project).expect("save the project");
    let loaded = crate::project::load(&file).expect("load it back");
    let report = loaded.matrix_report.expect("the matrix report");
    assert_eq!(
        report.path.as_deref(),
        Some("C:/tmp/VehiclePlatform_Matrix.arxml")
    );
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-3300"),
        "the log must still explain what was written"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A pretty-printed `DESC` puts whitespace before `L-2`; the comment is the text
/// of the element, not the first text node in the wrapper.
#[test]
fn a_pretty_printed_description_is_read_as_the_signal_comment() {
    let text = r#"<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES><AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
    <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>8</LENGTH>
      <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
        <I-SIGNAL-REF DEST="I-SIGNAL">/P/S</I-SIGNAL-REF>
        <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
        <START-POSITION>0</START-POSITION>
      </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
    </I-SIGNAL-I-PDU>
    <I-SIGNAL>
      <SHORT-NAME>S</SHORT-NAME>
      <DESC>
        <L-2 L="FOR-ALL">Scaled 0.5, offset -40.</L-2>
      </DESC>
      <LENGTH>8</LENGTH>
    </I-SIGNAL>
  </ELEMENTS></AR-PACKAGE></AR-PACKAGES>
</AUTOSAR>"#;
    let import = read(text);
    assert_eq!(
        import.comm.signals[0].comment.as_deref(),
        Some("Scaled 0.5, offset -40.")
    );
}

/// Signal groups are membership, not encoding: the group must resolve against
/// the signals that made it into the traffic, and a dangling member is a warning
/// rather than a silently shorter group.
#[test]
fn a_signal_group_is_read_as_membership() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS>
          <I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M1</SHORT-NAME>
            <I-SIGNAL-REF DEST="I-SIGNAL">/P/S1</I-SIGNAL-REF>
            <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
            <START-POSITION>0</START-POSITION>
          </I-SIGNAL-TO-I-PDU-MAPPING>
          <I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M2</SHORT-NAME>
            <I-SIGNAL-REF DEST="I-SIGNAL">/P/S2</I-SIGNAL-REF>
            <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
            <START-POSITION>4</START-POSITION>
          </I-SIGNAL-TO-I-PDU-MAPPING>
        </I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL><SHORT-NAME>S1</SHORT-NAME><LENGTH>4</LENGTH></I-SIGNAL>
      <I-SIGNAL><SHORT-NAME>S2</SHORT-NAME><LENGTH>4</LENGTH></I-SIGNAL>
      <I-SIGNAL-GROUP><SHORT-NAME>G</SHORT-NAME>
        <I-SIGNAL-REFS>
          <I-SIGNAL-REF DEST="I-SIGNAL">/P/S2</I-SIGNAL-REF>
          <I-SIGNAL-REF DEST="I-SIGNAL">/P/S1</I-SIGNAL-REF>
          <I-SIGNAL-REF DEST="I-SIGNAL">/P/Missing</I-SIGNAL-REF>
        </I-SIGNAL-REFS>
      </I-SIGNAL-GROUP>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#;
    let import = read(text);
    assert_eq!(import.comm.groups.len(), 1);
    let group = &import.comm.groups[0];
    assert_eq!(group.name, "G");
    let members: Vec<&str> = import
        .comm
        .group_members(group.id)
        .into_iter()
        .map(|id| import.comm.signal(id).expect("the member").name.as_str())
        .collect();
    assert_eq!(members, ["S1", "S2"]);
    let source = import
        .provenance
        .get(&crate::model::Key::new(
            crate::model::Kind::SignalGroup,
            0u32,
        ))
        .expect("a read group must keep its source");
    assert_eq!(source.1, "/P/G");
    assert!(
        import
            .diagnostics
            .iter()
            .any(|entry| entry.code == "RXA-1121" && entry.severity == Severity::Info),
        "reading groups must be stated"
    );
    let missing = import
        .diagnostics
        .iter()
        .find(|entry| entry.code == "RXA-1122")
        .expect("a dangling member must be reported");
    assert_eq!(missing.severity, Severity::Warning);
    assert!(missing.message.contains("Missing"));
    assert!(missing.suggested_action.is_some());
}


#[test]
fn supplier_file_records_survive_a_reopen() {
    let mut project = crate::mock::sample(None);
    project
        .supplier_files
        .push(crate::model::SupplierFileRecord {
            name: "supplier.arxml".into(),
            fingerprint: "0123456789abcdef".into(),
            at: "2026-11-02 12:00".into(),
            added: 1,
            changed: 2,
            missing: 3,
            applied: "2 changed object(s)".into(),
            networks: vec!["Can".into()],
        });

    let dir =
        std::env::temp_dir().join(format!("roxy-arxml-supplier-record-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("supplier.roxyproj");
    crate::project::save(&file, &project).expect("save the project");
    let loaded = crate::project::load(&file).expect("load it back");
    let record = loaded.supplier_files.first().expect("the supplier record");
    assert_eq!(record.name, "supplier.arxml");
    assert_eq!(record.fingerprint, "0123456789abcdef");
    assert_eq!((record.added, record.changed, record.missing), (1, 2, 3));
    assert_eq!(record.applied, "2 changed object(s)");
    assert_eq!(record.networks, vec!["Can".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}
