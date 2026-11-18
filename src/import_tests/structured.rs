//! Structured data types (array, record, union) are reported instead of being
//! flattened into a primitive scalar by the bit-width guess.

use super::read;

/// One matrix with two signals' worth of room; `in_signal` and `system_signal`
/// carry the type reference, `types` defines the type it names.
fn matrix(in_signal: &str, system_signal: &str, types: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://autosar.org/schema/r4.0 AUTOSAR_4-2-1.xsd">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/P/S</I-SIGNAL-REF>
          <START-POSITION>0</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>32</LENGTH>
        {in_signal}
        <SYSTEM-SIGNAL-REF DEST="SYSTEM-SIGNAL">/P/S_S</SYSTEM-SIGNAL-REF>
      </I-SIGNAL>
      <SYSTEM-SIGNAL><SHORT-NAME>S_S</SHORT-NAME>{system_signal}</SYSTEM-SIGNAL>
      {types}
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#
    )
}

const ARRAY: &str = r#"
      <APPLICATION-ARRAY-DATA-TYPE><SHORT-NAME>Arr</SHORT-NAME><CATEGORY>ARRAY</CATEGORY>
        <ELEMENT><SHORT-NAME>Element</SHORT-NAME>
          <TYPE-TREF DEST="APPLICATION-PRIMITIVE-DATA-TYPE">/P/Byte</TYPE-TREF>
          <ARRAY-SIZE-SEMANTICS>FIXED-SIZE</ARRAY-SIZE-SEMANTICS>
          <MAX-NUMBER-OF-ELEMENTS>4</MAX-NUMBER-OF-ELEMENTS>
        </ELEMENT>
      </APPLICATION-ARRAY-DATA-TYPE>
      <APPLICATION-PRIMITIVE-DATA-TYPE><SHORT-NAME>Byte</SHORT-NAME><CATEGORY>VALUE</CATEGORY>
        <SW-DATA-DEF-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <BASE-TYPE-REF DEST="SW-BASE-TYPE">/P/uint8</BASE-TYPE-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></SW-DATA-DEF-PROPS>
      </APPLICATION-PRIMITIVE-DATA-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>uint8</SHORT-NAME><CATEGORY>FIXED_LENGTH</CATEGORY>
        <BASE-TYPE-SIZE>8</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>NONE</BASE-TYPE-ENCODING>
      </SW-BASE-TYPE>
"#;

const RECORD: &str = r#"
      <APPLICATION-RECORD-DATA-TYPE><SHORT-NAME>Rec</SHORT-NAME><CATEGORY>STRUCTURE</CATEGORY>
        <SUB-ELEMENTS><APPLICATION-RECORD-ELEMENT><SHORT-NAME>Speed</SHORT-NAME>
          <TYPE-TREF DEST="APPLICATION-PRIMITIVE-DATA-TYPE">/P/Value</TYPE-TREF>
        </APPLICATION-RECORD-ELEMENT></SUB-ELEMENTS>
      </APPLICATION-RECORD-DATA-TYPE>
      <APPLICATION-PRIMITIVE-DATA-TYPE><SHORT-NAME>Value</SHORT-NAME><CATEGORY>VALUE</CATEGORY>
        <SW-DATA-DEF-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <BASE-TYPE-REF DEST="SW-BASE-TYPE">/P/uint32</BASE-TYPE-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></SW-DATA-DEF-PROPS>
      </APPLICATION-PRIMITIVE-DATA-TYPE>
      <SW-BASE-TYPE><SHORT-NAME>uint32</SHORT-NAME><CATEGORY>FIXED_LENGTH</CATEGORY>
        <BASE-TYPE-SIZE>32</BASE-TYPE-SIZE><BASE-TYPE-ENCODING>NONE</BASE-TYPE-ENCODING>
      </SW-BASE-TYPE>
"#;

const IMPLEMENTATION_STRUCTURE: &str = r#"
      <IMPLEMENTATION-DATA-TYPE><SHORT-NAME>IdtStruct</SHORT-NAME><CATEGORY>STRUCTURE</CATEGORY>
        <SUB-ELEMENTS><IMPLEMENTATION-DATA-TYPE-ELEMENT><SHORT-NAME>Speed</SHORT-NAME>
          <CATEGORY>VALUE</CATEGORY>
        </IMPLEMENTATION-DATA-TYPE-ELEMENT></SUB-ELEMENTS>
      </IMPLEMENTATION-DATA-TYPE>
"#;

fn structured(import: &crate::arxml::Import) -> Vec<&crate::model::Diagnostic> {
    import
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "RXA-1162")
        .collect()
}

#[test]
fn an_array_type_on_the_system_signal_is_reported() {
    let xml = matrix(
        "",
        r#"<PHYSICAL-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <APPLICATION-DATA-TYPE-REF DEST="APPLICATION-ARRAY-DATA-TYPE">/P/Arr</APPLICATION-DATA-TYPE-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></PHYSICAL-PROPS>"#,
        ARRAY,
    );
    let import = read(&xml);
    let rows = structured(&import);
    assert_eq!(rows.len(), 1, "{:?}", import.diagnostics);
    assert!(rows[0].message.contains("array"), "{}", rows[0].message);
    assert!(rows[0].message.contains("Arr"), "{}", rows[0].message);
    assert_eq!(
        import.comm.signals[0].structured_type.as_deref(),
        Some("/P/Arr")
    );
}

#[test]
fn a_record_type_on_the_i_signal_is_reported() {
    let xml = matrix(
        r#"<TYPE-TREF DEST="APPLICATION-RECORD-DATA-TYPE">/P/Rec</TYPE-TREF>"#,
        "",
        RECORD,
    );
    let import = read(&xml);
    let rows = structured(&import);
    assert_eq!(rows.len(), 1, "{:?}", import.diagnostics);
    assert!(rows[0].message.contains("record"), "{}", rows[0].message);
    assert_eq!(
        import.comm.signals[0].structured_type.as_deref(),
        Some("/P/Rec")
    );
}

#[test]
fn an_implementation_data_type_with_structure_category_is_reported() {
    let xml = matrix(
        r#"<IMPLEMENTATION-DATA-TYPE-REF DEST="IMPLEMENTATION-DATA-TYPE">/P/IdtStruct</IMPLEMENTATION-DATA-TYPE-REF>"#,
        "",
        IMPLEMENTATION_STRUCTURE,
    );
    let import = read(&xml);
    let rows = structured(&import);
    assert_eq!(rows.len(), 1, "{:?}", import.diagnostics);
    assert!(rows[0].message.contains("record"), "{}", rows[0].message);
}

#[test]
fn a_primitive_type_is_not_reported_as_structured() {
    let xml = matrix(
        "",
        r#"<PHYSICAL-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <APPLICATION-DATA-TYPE-REF DEST="APPLICATION-PRIMITIVE-DATA-TYPE">/P/Value</APPLICATION-DATA-TYPE-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></PHYSICAL-PROPS>"#,
        RECORD,
    );
    let import = read(&xml);
    assert!(structured(&import).is_empty(), "{:?}", import.diagnostics);
    assert!(import.comm.signals[0].structured_type.is_none());
}

/// The marker is part of the project, not of one import pass: a reopened
/// project must still know not to flatten the signal.
#[test]
fn a_structured_type_survives_a_project_round_trip() {
    let mut project = crate::mock::sample(None);
    let id = project.comm.signals[0].id;
    project.comm.signals[0].structured_type = Some("/P/Arr".into());
    // Only an edited matrix is embedded in the project; otherwise a reopen
    // re-reads the source files and re-detects the type.
    project.matrix_edited = true;
    let dir = std::env::temp_dir().join(format!("roxy-arxml-structured-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("structured.roxyproj");
    crate::project::save(&file, &project).expect("save");
    let loaded = crate::project::load(&file).expect("load");
    assert_eq!(
        loaded
            .comm
            .signal(id)
            .and_then(|signal| signal.structured_type.as_deref()),
        Some("/P/Arr")
    );
    std::fs::remove_file(&file).ok();
}
