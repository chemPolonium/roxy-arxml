//! Multiplexed-I-PDU import, display aggregation and write-back.

use super::read;
use crate::matrix::{self, MatrixEdit, MultiplexedPartEdit};
use crate::model::{self, Key, Kind, PduKind, Project};

const MATRIX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AUTOSAR xmlns="http://autosar.org/schema/r4.0">
  <AR-PACKAGES>
    <AR-PACKAGE><SHORT-NAME>Cluster</SHORT-NAME><ELEMENTS>
      <CAN-CLUSTER><SHORT-NAME>Can</SHORT-NAME><CAN-CLUSTER-VARIANTS><CAN-CLUSTER-CONDITIONAL>
        <BAUDRATE>500000</BAUDRATE>
        <CAN-FRAME-TRIGGERINGS>
          <CAN-FRAME-TRIGGERING><SHORT-NAME>FT_Mux</SHORT-NAME>
            <FRAME-REF DEST="CAN-FRAME">/Frames/MuxFrame</FRAME-REF>
            <IDENTIFIER>256</IDENTIFIER>
          </CAN-FRAME-TRIGGERING>
        </CAN-FRAME-TRIGGERINGS>
      </CAN-CLUSTER-CONDITIONAL></CAN-CLUSTER-VARIANTS></CAN-CLUSTER>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Frames</SHORT-NAME><ELEMENTS>
      <CAN-FRAME><SHORT-NAME>MuxFrame</SHORT-NAME><FRAME-LENGTH>8</FRAME-LENGTH>
        <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>PF</SHORT-NAME>
          <PDU-REF DEST="MULTIPLEXED-I-PDU">/Pdus/Mux</PDU-REF>
        </PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
      </CAN-FRAME>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Pdus</SHORT-NAME><ELEMENTS>
      <I-SIGNAL-I-PDU><SHORT-NAME>Mux_static</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>MS</SHORT-NAME>
          <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/StaticSig</I-SIGNAL-REF>
          <START-POSITION>16</START-POSITION>
        </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL-I-PDU><SHORT-NAME>Mux_m0</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS>
          <I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M0S</SHORT-NAME>
            <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/Selector</I-SIGNAL-REF>
            <START-POSITION>0</START-POSITION>
          </I-SIGNAL-TO-I-PDU-MAPPING>
          <I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M0A</SHORT-NAME>
            <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/First</I-SIGNAL-REF>
            <START-POSITION>8</START-POSITION>
          </I-SIGNAL-TO-I-PDU-MAPPING>
        </I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <I-SIGNAL-I-PDU><SHORT-NAME>Mux_m1</SHORT-NAME><LENGTH>8</LENGTH>
        <I-SIGNAL-TO-PDU-MAPPINGS>
          <I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M1A</SHORT-NAME>
            <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/Second</I-SIGNAL-REF>
            <START-POSITION>8</START-POSITION>
          </I-SIGNAL-TO-I-PDU-MAPPING>
          <I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M1S</SHORT-NAME>
            <I-SIGNAL-REF DEST="I-SIGNAL">/Signals/Selector</I-SIGNAL-REF>
            <START-POSITION>0</START-POSITION>
          </I-SIGNAL-TO-I-PDU-MAPPING>
        </I-SIGNAL-TO-PDU-MAPPINGS>
      </I-SIGNAL-I-PDU>
      <MULTIPLEXED-I-PDU><SHORT-NAME>Mux</SHORT-NAME><LENGTH>8</LENGTH>
        <DYNAMIC-PARTS><DYNAMIC-PART><DYNAMIC-PART-ALTERNATIVES>
          <DYNAMIC-PART-ALTERNATIVE>
            <I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/Mux_m0</I-PDU-REF>
            <INITIAL-DYNAMIC-PART>true</INITIAL-DYNAMIC-PART>
            <SELECTOR-FIELD-CODE>0</SELECTOR-FIELD-CODE>
          </DYNAMIC-PART-ALTERNATIVE>
          <DYNAMIC-PART-ALTERNATIVE>
            <I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/Mux_m1</I-PDU-REF>
            <INITIAL-DYNAMIC-PART>false</INITIAL-DYNAMIC-PART>
            <SELECTOR-FIELD-CODE>1</SELECTOR-FIELD-CODE>
          </DYNAMIC-PART-ALTERNATIVE>
        </DYNAMIC-PART-ALTERNATIVES></DYNAMIC-PART></DYNAMIC-PARTS>
        <SELECTOR-FIELD-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</SELECTOR-FIELD-BYTE-ORDER>
        <SELECTOR-FIELD-LENGTH>2</SELECTOR-FIELD-LENGTH>
        <SELECTOR-FIELD-START-POSITION>0</SELECTOR-FIELD-START-POSITION>
        <STATIC-PARTS><STATIC-PART>
          <I-PDU-REF DEST="I-SIGNAL-I-PDU">/Pdus/Mux_static</I-PDU-REF>
        </STATIC-PART></STATIC-PARTS>
      </MULTIPLEXED-I-PDU>
      <I-SIGNAL-I-PDU-GROUP><SHORT-NAME>G_tx</SHORT-NAME><COMMUNICATION-DIRECTION>OUT</COMMUNICATION-DIRECTION>
        <I-SIGNAL-I-PDUS><I-SIGNAL-I-PDU-REF-CONDITIONAL>
          <I-SIGNAL-I-PDU-REF DEST="MULTIPLEXED-I-PDU">/Pdus/Mux</I-SIGNAL-I-PDU-REF>
        </I-SIGNAL-I-PDU-REF-CONDITIONAL></I-SIGNAL-I-PDUS>
      </I-SIGNAL-I-PDU-GROUP>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>Signals</SHORT-NAME><ELEMENTS>
      <I-SIGNAL><SHORT-NAME>Selector</SHORT-NAME><LENGTH>2</LENGTH></I-SIGNAL>
      <I-SIGNAL><SHORT-NAME>First</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL><SHORT-NAME>Second</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
      <I-SIGNAL><SHORT-NAME>StaticSig</SHORT-NAME><LENGTH>8</LENGTH></I-SIGNAL>
    </ELEMENTS></AR-PACKAGE>
    <AR-PACKAGE><SHORT-NAME>ECUs</SHORT-NAME><ELEMENTS>
      <ECU-INSTANCE><SHORT-NAME>SenderEcu</SHORT-NAME>
        <ASSOCIATED-COM-I-PDU-GROUP-REFS><ASSOCIATED-COM-I-PDU-GROUP-REF DEST="I-SIGNAL-I-PDU-GROUP">/Pdus/G_tx</ASSOCIATED-COM-I-PDU-GROUP-REF></ASSOCIATED-COM-I-PDU-GROUP-REFS>
      </ECU-INSTANCE>
    </ELEMENTS></AR-PACKAGE>
  </AR-PACKAGES>
</AUTOSAR>
"#;

#[test]
fn a_multiplexed_pdu_reads_its_parts_and_selector() {
    let import = read(MATRIX);
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|item| item.code == "RXA-1146" || item.code == "RXA-1110"),
        "{:?}",
        import
            .diagnostics
            .iter()
            .map(|item| (&item.code, &item.message))
            .collect::<Vec<_>>()
    );
    let mux = import
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Mux")
        .expect("the multiplexed PDU");
    assert_eq!(mux.kind, PduKind::Multiplexed);
    let selector = mux.selector.as_ref().expect("selector");
    assert_eq!((selector.start_bit, selector.length), (0, 2));
    assert_eq!(
        selector
            .signal
            .and_then(|id| import.comm.signal(id))
            .map(|signal| signal.name.as_str()),
        Some("Selector")
    );
    let parts: Vec<(Option<u32>, bool, &str)> = import
        .comm
        .multiplexed_parts(mux.id)
        .into_iter()
        .filter_map(|part| {
            import
                .comm
                .pdu(part.part)
                .map(|pdu| (part.selector_code, part.initial, pdu.name.as_str()))
        })
        .collect();
    assert_eq!(
        parts,
        [
            (Some(0), true, "Mux_m0"),
            (Some(1), false, "Mux_m1"),
            (None, false, "Mux_static"),
        ]
    );
    let mut signals: Vec<&str> = import
        .comm
        .pdu_signal_ids(mux.id)
        .into_iter()
        .filter_map(|id| import.comm.signal(id))
        .map(|signal| signal.name.as_str())
        .collect();
    signals.sort_unstable();
    assert_eq!(signals, ["First", "Second", "Selector", "StaticSig"]);
    assert_eq!(
        import.comm.frame_pdu_id(import.comm.frames[0].id),
        Some(mux.id)
    );
    let first = import
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "First")
        .expect("First");
    let senders: Vec<&str> = import
        .comm
        .pdu_senders(import.comm.pdu_of(first.id).expect("its child PDU"))
        .into_iter()
        .filter_map(|id| import.comm.ecu(id))
        .map(|ecu| ecu.name.as_str())
        .collect();
    assert_eq!(
        senders,
        ["SenderEcu"],
        "the child inherits the parent sender"
    );
}

#[test]
fn a_multiplexed_pdu_survives_project_json() {
    let import = read(MATRIX);
    let json = serde_json::to_string(&import.comm).expect("serialize the matrix");
    let back: model::Comm = serde_json::from_str(&json).expect("read the matrix back");
    let mux = back
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Mux")
        .expect("the multiplexed PDU");
    assert_eq!(mux.kind, PduKind::Multiplexed);
    assert_eq!(back.multiplexed_parts(mux.id).len(), 3);
    assert_eq!(
        mux.selector
            .as_ref()
            .and_then(|selector| selector.signal)
            .and_then(|id| back.signal(id))
            .map(|signal| signal.name.as_str()),
        Some("Selector")
    );
    assert_eq!(back.pdu_signal_ids(mux.id).len(), 4);
}

#[test]
fn every_multiplexed_variant_generates_with_a_selector_note() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    let report = model::apply_generation(&mut project);
    let note = report
        .lines
        .iter()
        .find(|line| line.code == "RXA-2215" && line.kind == model::ReportKind::Note)
        .unwrap_or_else(|| {
            panic!(
                "{:?}",
                report
                    .lines
                    .iter()
                    .map(|line| (&line.code, &line.reason))
                    .collect::<Vec<_>>()
            )
        });
    assert!(
        note.reason.contains("selector = Selector"),
        "{}",
        note.reason
    );
    assert!(note.reason.contains("m0"), "{}", note.reason);
    assert!(note.reason.contains("m1"), "{}", note.reason);
    assert!(
        note.reason.contains("static = StaticSig"),
        "{}",
        note.reason
    );
    assert_eq!(
        project.model.elements.len(),
        4,
        "selector, both variants and the static signal generate"
    );

    let plan = model::plan_export(&project);
    let mux = plan
        .multiplexed
        .first()
        .expect("the multiplexed layout in the export preview");
    assert_eq!(mux.name, "Mux");
    assert_eq!(
        mux.selector.as_ref().map(|signal| signal.name.as_str()),
        Some("Selector")
    );
    let branches: Vec<(u32, bool, Vec<&str>)> = mux
        .dynamic
        .iter()
        .map(|variant| {
            (
                variant.code,
                variant.initial,
                variant
                    .signals
                    .iter()
                    .map(|signal| signal.name.as_str())
                    .collect(),
            )
        })
        .map(|(code, initial, mut names): (u32, bool, Vec<&str>)| {
            names.sort_unstable();
            (code, initial, names)
        })
        .collect();
    assert_eq!(
        branches,
        [
            (0, true, vec!["First", "Selector"]),
            (1, false, vec!["Second"]),
        ]
    );
    let static_names: Vec<&str> = mux
        .static_signals
        .iter()
        .map(|signal| signal.name.as_str())
        .collect();
    assert_eq!(static_names, ["StaticSig"]);
    assert!(
        mux.dynamic
            .iter()
            .flat_map(|variant| &variant.signals)
            .chain(mux.static_signals.iter())
            .all(|signal| signal.exported),
        "the parent sender must keep every child signal in the export"
    );
}

#[test]
fn multiplexed_edits_keep_the_selector_and_parts_valid() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    let mux = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Mux")
        .expect("the multiplexed PDU")
        .clone();
    let child = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Mux_m1")
        .expect("the m1 child")
        .clone();
    let frame = project.comm.frames[0].id;

    let error = matrix::apply_edit(
        &mut project,
        Key::new(Kind::Pdu, child.id),
        &MatrixEdit {
            frame: Some(Some(frame.get())),
            ..Default::default()
        },
    )
    .expect_err("a dynamic part cannot also carry the frame");
    assert!(error.contains("multiplexed part"), "{error}");

    let error = matrix::apply_edit(
        &mut project,
        Key::new(Kind::Pdu, mux.id),
        &MatrixEdit {
            selector_start: Some(1),
            ..Default::default()
        },
    )
    .expect_err("the selector signal is mapped at bit 0");
    assert!(error.contains("selector signal"), "{error}");

    let parts: Vec<MultiplexedPartEdit> = project
        .comm
        .multiplexed_parts(mux.id)
        .into_iter()
        .map(|part| MultiplexedPartEdit {
            pdu: part.part.get(),
            selector_code: part.selector_code,
            initial: part.selector_code == Some(1),
        })
        .collect();
    matrix::apply_edit(
        &mut project,
        Key::new(Kind::Pdu, mux.id),
        &MatrixEdit {
            multiplexed_parts: Some(parts),
            ..Default::default()
        },
    )
    .expect("moving the initial flag between dynamic parts is valid");
    let initial: Vec<u32> = project
        .comm
        .multiplexed_parts(mux.id)
        .into_iter()
        .filter(|part| part.initial)
        .filter_map(|part| part.selector_code)
        .collect();
    assert_eq!(initial, [1]);
}

#[test]
fn a_multiplexed_pdu_survives_a_matrix_write_and_read() {
    let import = read(MATRIX);
    let mut project = Project {
        comm: import.comm,
        ..Default::default()
    };
    project.name = "Multiplexed".into();
    let (text, report) = crate::matrix_write::arxml(&project);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    assert!(text.contains("<MULTIPLEXED-I-PDU>"), "{text}");
    assert!(text.contains("<SELECTOR-FIELD-START-POSITION>0</SELECTOR-FIELD-START-POSITION>"));
    assert!(text.contains("<SELECTOR-FIELD-LENGTH>2</SELECTOR-FIELD-LENGTH>"));
    assert!(text.contains("<SELECTOR-FIELD-CODE>0</SELECTOR-FIELD-CODE>"));
    assert!(text.contains("<SELECTOR-FIELD-CODE>1</SELECTOR-FIELD-CODE>"));
    assert!(text.contains("<STATIC-PART>"));
    assert!(
        !text.contains("<I-SIGNAL-I-PDU-REF DEST=\"MULTIPLEXED-I-PDU\">"),
        "PDU groups may only list ISignalIPdus"
    );
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-3322"),
        "the report names the group membership it leaves out"
    );
    assert!(
        text.matches("/Selector</I-SIGNAL-REF>").count() >= 2,
        "the selector is repeated in both dynamic layouts"
    );

    let back = crate::arxml::parse_all(&[("written.arxml".to_string(), text)])
        .expect("read the written file");
    assert!(
        !back
            .diagnostics
            .iter()
            .any(|item| item.severity == model::Severity::Error),
        "{:?}",
        back.diagnostics
            .iter()
            .map(|item| (&item.code, &item.message))
            .collect::<Vec<_>>()
    );
    let mux = back
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "Mux")
        .expect("the written multiplexed PDU");
    assert_eq!(mux.kind, PduKind::Multiplexed);
    assert_eq!(back.comm.multiplexed_parts(mux.id).len(), 3);
    assert_eq!(
        mux.selector
            .as_ref()
            .and_then(|selector| selector.signal)
            .and_then(|id| back.comm.signal(id))
            .map(|signal| signal.name.as_str()),
        Some("Selector")
    );
}
