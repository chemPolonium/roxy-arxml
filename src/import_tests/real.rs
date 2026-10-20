//! The acceptance paths against the real vendor matrices on this machine.

use super::*;

/// §6.1/§7.1: a merge is read as one matrix, so a reference in one file has to
/// find its definition in another and the object order must not matter.
#[test]
fn a_reference_resolves_across_two_files() {
    let pdu_file = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>PDU</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>P</SHORT-NAME><LENGTH>4</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/ISignal/S</I-SIGNAL-REF>
          <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
          <START-POSITION>8</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#;
    let signal_file = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>ISignal</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>S</SHORT-NAME><LENGTH>12</LENGTH>
        <NETWORK-REPRESENTATION-PROPS><SW-DATA-DEF-PROPS-VARIANTS><SW-DATA-DEF-PROPS-CONDITIONAL>
          <BASE-TYPE-REF DEST="SW-BASE-TYPE">/DT/sint16</BASE-TYPE-REF>
        </SW-DATA-DEF-PROPS-CONDITIONAL></SW-DATA-DEF-PROPS-VARIANTS></NETWORK-REPRESENTATION-PROPS>
      </I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>DT</SHORT-NAME><ELEMENTS>
      <SW-BASE-TYPE><SHORT-NAME>sint16</SHORT-NAME><CATEGORY>FIXED_LENGTH</CATEGORY><BASE-TYPE-ENCODING>2C</BASE-TYPE-ENCODING></SW-BASE-TYPE>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>"#;

    let import = parse_all(&[
        ("pdu.arxml".to_string(), pdu_file.to_string()),
        ("signal.arxml".to_string(), signal_file.to_string()),
    ])
    .expect("read the two files as one matrix");

    let unresolved: Vec<String> = import
        .diagnostics
        .iter()
        .filter(|entry| matches!(entry.code.as_str(), "RXA-1101" | "RXA-1107"))
        .map(|entry| format!("{}: {}", entry.code, entry.message))
        .collect();
    assert!(
        unresolved.is_empty(),
        "the PDU must find the signal defined in the other file: {unresolved:?}"
    );
    assert_eq!(import.comm.signals.len(), 1, "one signal was read");
    assert_eq!(import.comm.pdus.len(), 1, "one PDU was read");
    assert_eq!(
        import.comm.pdu_signal_ids(import.comm.pdus[0].id),
        vec![import.comm.signals[0].id],
        "the cross-file mapping must be recorded on the PDU"
    );
    assert_eq!(
        import.comm.signals[0].length, 12,
        "the signal keeps the attributes from its own file"
    );

    // The same pair the other way round: neither order may be the reason it works.
    let reversed = parse_all(&[
        ("signal.arxml".to_string(), signal_file.to_string()),
        ("pdu.arxml".to_string(), pdu_file.to_string()),
    ])
    .expect("read them the other way round");
    assert_eq!(
        reversed.comm.pdu_signal_ids(reversed.comm.pdus[0].id),
        vec![reversed.comm.signals[0].id],
        "the mapping must resolve whichever file came first"
    );
    let reversed_unresolved: Vec<String> = reversed
        .diagnostics
        .iter()
        .filter(|entry| matches!(entry.code.as_str(), "RXA-1101" | "RXA-1107"))
        .map(|entry| entry.code.clone())
        .collect();
    assert!(
        reversed_unresolved.is_empty(),
        "neither order may leave a reference open: {reversed_unresolved:?}"
    );
}

/// The comfort matrix puts three different scalings on `uint16` - CarSpeed (0.5,
/// mph), EngSpeed (rpm) and Voltage (V). Each has to keep its own type, and the
/// written file has to carry that type's factor, offset and unit in a
/// `COMPU-METHOD`, because that is the only place a MATLAB `numerictype` reads
/// them from.
#[test]
fn a_real_scaling_survives_into_the_compu_method() {
    let path =
        std::path::Path::new("C:/Users/chemp/source/rust/roxy-dbc/can-arxml-sample/Comfort.arxml");
    if !path.is_file() {
        return;
    }
    let import = parse_files(&[path.to_path_buf()]).expect("read the matrix");
    let mut project = crate::model::Project::default();
    project.comm = import.comm;
    crate::model::apply_generation(&mut project);

    for element in &project.model.elements {
        let Some(signal) = element.source_signal.and_then(|id| project.comm.signal(id)) else {
            continue;
        };
        let Some(type_id) = element.data_type else {
            continue;
        };
        let data_type = project
            .model
            .data_type(type_id)
            .expect("the element points at a type");
        assert_eq!(
            data_type.unit, signal.unit,
            "{}: its type carries a different unit",
            signal.name
        );
        assert_eq!(
            data_type.factor.unwrap_or(1.0),
            signal.factor,
            "{}: its type dropped the factor",
            signal.name
        );
        assert_eq!(
            data_type.offset.unwrap_or(0.0),
            signal.offset,
            "{}: its type dropped the offset",
            signal.name
        );
    }

    let scaled: Vec<&crate::model::DataType> = project
        .model
        .types
        .iter()
        .filter(|data_type| {
            data_type.factor.is_some() || data_type.offset.is_some() || data_type.unit.is_some()
        })
        .collect();
    assert!(
        scaled.len() >= 3,
        "the disagreement must have made its own types, not one shared one: {:?}",
        project
            .model
            .types
            .iter()
            .map(|data_type| (&data_type.name, data_type.factor, data_type.unit.clone()))
            .collect::<Vec<_>>()
    );

    let plan = crate::model::plan_export(&project);
    let (text, _report) = crate::export::arxml(&project, &plan);
    for data_type in &scaled {
        let marker = format!("<SHORT-NAME>{}</SHORT-NAME>", data_type.name);
        let body = text
            .split("<COMPU-METHOD>")
            .skip(1)
            .find(|chunk| chunk.contains(&marker))
            .unwrap_or_else(|| panic!("no COMPU-METHOD was written for {}", data_type.name));
        let body = &body[..body.find("</COMPU-METHOD>").unwrap_or(body.len())];
        if let Some(factor) = data_type.factor {
            assert!(
                body.contains(&format!("<V>{factor}</V>")),
                "{}: its factor {factor} is not in the written coefficients: {body}",
                data_type.name
            );
        }
        if let Some(offset) = data_type.offset {
            assert!(
                body.contains(&format!("<V>{offset}</V>")),
                "{}: its offset {offset} is not in the written coefficients: {body}",
                data_type.name
            );
        }
        if data_type.unit.is_some() {
            assert!(
                body.contains("<UNIT-REF"),
                "{}: its unit was not referenced: {body}",
                data_type.name
            );
        }
    }
}
