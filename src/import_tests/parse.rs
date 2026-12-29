//! Reading ARXML text: objects, references, merging and project files.

use super::*;
use crate::model::{EcuId, FrameId, NetworkId, SystemSignalId};

#[test]
fn a_matrix_is_read_into_the_communication_model() {
    let import = read(MATRIX);
    let comm = &import.comm;
    assert_eq!(comm.ecus.len(), 1);
    assert_eq!(comm.networks.len(), 1);
    assert_eq!(comm.networks[0].cluster, "CAN, 500000 bit/s");
    assert_eq!(comm.frames.len(), 1);
    assert_eq!(comm.frames[0].can_id, 291);
    assert_eq!(comm.pdus.len(), 1);
    assert_eq!(
        comm.pdu_frame(comm.pdus[0].id),
        Some(FrameId(0)),
        "the PDU-to-frame mapping is read"
    );
    assert_eq!(
        comm.pdu_relation_senders(comm.pdus[0].id).first().copied(),
        Some(EcuId(0)),
        "the OUT PDU group names the sender"
    );
    assert_eq!(comm.signals.len(), 1);
    assert_eq!(
        comm.signal_start_bit(comm.signals[0].id),
        Some(8),
        "position comes from the PDU mapping"
    );
    assert_eq!(comm.signals[0].length, 12);
    assert!(comm.signals[0].signed, "sint16 is signed");
    assert_eq!(
        comm.networks_of_ecu(comm.ecus[0].id),
        vec![NetworkId(0)],
        "the frame port ties the ECU to the cluster"
    );
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|d| d.severity != Severity::Info),
        "a complete matrix must read without warnings: {:?}",
        codes(&import)
    );
}

#[test]
fn physical_values_come_from_the_referenced_compu_method() {
    let signal = &read(MATRIX).comm.signals[0];
    assert_eq!(signal.factor, 0.5);
    assert_eq!(signal.offset, -10.0);
    assert_eq!(signal.unit.as_deref(), Some("degC"));
    assert_eq!(signal.min, Some(-10.0));
    assert_eq!(signal.max, Some(40.0));
}

#[test]
fn missing_compu_limits_leave_the_range_unspecified() {
    let no_limits = MATRIX.replace(
        "<LOWER-LIMIT>0</LOWER-LIMIT><UPPER-LIMIT>100</UPPER-LIMIT>",
        "",
    );
    let import = read(&no_limits);
    let signal = &import.comm.signals[0];
    assert_eq!(signal.factor, 0.5);
    assert_eq!(signal.offset, -10.0);
    assert_eq!(
        signal.min, None,
        "the missing lower limit must not become the offset"
    );
    assert_eq!(
        signal.max, None,
        "the missing upper limit must not become the offset"
    );
}

#[test]
fn a_dangling_reference_is_reported_rather_than_guessed() {
    let broken = MATRIX.replace("/DT/sint16", "/DT/missing");
    let import = read(&broken);
    assert!(
        import
            .diagnostics
            .iter()
            .any(|d| d.code == "RXA-1101" && d.severity == Severity::Error),
        "the missing base type must be reported: {:?}",
        codes(&import)
    );
    assert!(!import.comm.signals[0].signed, "nothing is invented for it");
}

#[test]
fn a_file_without_signals_is_reported_as_not_a_matrix() {
    let import = read(
        r#"<?xml version="1.0"?><AUTOSAR xmlns="http://autosar.org/schema/r4.0"><AR-PACKAGES/></AUTOSAR>"#,
    );
    assert!(import.comm.signals.is_empty());
    assert!(
        import
            .diagnostics
            .iter()
            .any(|d| d.code == "RXA-1100" && d.severity == Severity::Error),
        "{:?}",
        codes(&import)
    );
}

#[test]
fn a_non_autosar_file_is_rejected_with_the_reason() {
    let result = parse_all(&[("other.xml".to_string(), "<NotAutosar/>".to_string())]);
    match result {
        Ok(_) => panic!("a file without an AUTOSAR root must not read as a matrix"),
        Err(error) => assert!(error.contains("not <AUTOSAR>"), "{error}"),
    }
}

#[test]
fn the_same_file_always_reads_to_the_same_ids() {
    let names = |import: &crate::arxml::Import| {
        import
            .comm
            .signals
            .iter()
            .map(|signal| (signal.id, signal.name.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&read(MATRIX)), names(&read(MATRIX)));
}

/// The public comfort sample: a synthetic CAN matrix with scaling, a character
/// array and an untyped signal.
#[test]
fn the_public_comfort_matrix_reads_without_errors() {
    let path = sample("comfort-matrix.arxml");
    let import = parse_files(&[path]).expect("read the public comfort matrix");
    assert_eq!(import.comm.signals.len(), 6);
    assert_eq!(import.comm.pdus.len(), 3);
    assert_eq!(import.comm.frames.len(), 3);
    assert_eq!(import.comm.ecus.len(), 3);
    assert_eq!(import.comm.networks.len(), 1);
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error),
        "the public comfort matrix must read without errors: {:?}",
        codes(&import)
    );
    let speed = import
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "CarSpeed")
        .expect("CarSpeed");
    assert_eq!(speed.factor, 0.5, "its scaling is stated by the file");
    assert_eq!(speed.unit.as_deref(), Some("mph"));
}

#[test]
fn an_untested_autosar_schema_is_reported() {
    let other = MATRIX.replace("AUTOSAR_4-2-1.xsd", "AUTOSAR_00041.xsd");
    let import = read(&other);
    let note = import
        .diagnostics
        .iter()
        .find(|d| d.code == "RXA-1113")
        .expect("the reader must say which schema it saw");
    assert_eq!(note.severity, crate::model::Severity::Warning);
    assert!(note.message.contains("AUTOSAR_00041"), "{}", note.message);
    assert!(note.suggested_action.is_some());

    let tested = read(MATRIX);
    let note = tested
        .diagnostics
        .iter()
        .find(|d| d.code == "RXA-1113")
        .expect("the tested schema is reported too");
    assert_eq!(note.severity, crate::model::Severity::Info);
}

/// The same matrix with every package-level name and reference moved to a
/// disjoint set of paths, so two files can be merged without colliding.
fn second_matrix() -> String {
    MATRIX
        .replace(">C1</", ">C2</")
        .replace(">P</", ">P2</")
        .replace("/PDU/P<", "/PDU/P2<")
        .replace(">S</", ">S2</")
        .replace("/ISignal/S<", "/ISignal/S2<")
        .replace(">G_tx</", ">G2_tx</")
        .replace("/PDU/G_tx<", "/PDU/G2_tx<")
}

#[test]
fn two_files_are_read_as_one_matrix_and_each_object_keeps_its_file() {
    let second = second_matrix();
    let import = parse_all(&[
        ("comfort.arxml".to_string(), MATRIX.to_string()),
        ("powertrain.arxml".to_string(), second),
    ])
    .expect("read both files");
    assert_eq!(import.comm.signals.len(), 2, "one signal from each file");
    assert_eq!(import.comm.pdus.len(), 2);
    // The two files share the frame and data-type paths, which must be reported
    // once each and taken from the first file rather than duplicated.
    assert!(
        import
            .diagnostics
            .iter()
            .any(|d| d.code == "RXA-1114" && d.message.contains("/CanFrame/F")),
        "{:?}",
        codes(&import)
    );
    assert_eq!(import.comm.frames.len(), 1, "a shared path is taken once");
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|d| d.severity == crate::model::Severity::Error),
        "a merge of two readable files must not report an error: {:?}",
        codes(&import)
    );
    assert_eq!(import.files, vec!["comfort.arxml", "powertrain.arxml"]);

    let signal = import
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "S2")
        .expect("the second file's signal");
    let (file, path) = import
        .provenance
        .get(&crate::model::Key::new(
            crate::model::Kind::Signal,
            signal.id,
        ))
        .expect("provenance for the imported signal");
    assert_eq!(file, "powertrain.arxml");
    assert_eq!(path, "/ISignal/S2");

    let groups = crate::model::properties(
        &project_with(&import),
        crate::model::Key::new(crate::model::Kind::Signal, signal.id),
    );
    let source = groups
        .iter()
        .flat_map(|group| group.rows.iter())
        .find(|row| row.label == "Source")
        .expect("a Source row");
    match &source.value {
        crate::model::Value::Text(text) => {
            assert!(text.contains("powertrain.arxml"), "{text}");
            assert!(text.contains("/ISignal/S2"), "{text}");
        }
        other => panic!("expected text, got {other:?}"),
    }
}

fn project_with(import: &crate::arxml::Import) -> crate::model::Project {
    let mut project = crate::model::Project::default();
    project.source_file = Some(import.files.join(" + "));
    project.mock = false;
    project.comm = import.comm.clone();
    project.provenance = import.provenance.clone();
    project
}

#[test]
fn a_path_defined_in_two_files_is_reported_and_the_first_wins() {
    let import = parse_all(&[
        ("a.arxml".to_string(), MATRIX.to_string()),
        ("b.arxml".to_string(), MATRIX.to_string()),
    ])
    .expect("read both");
    assert_eq!(
        import.comm.signals.len(),
        1,
        "the duplicate path is not added twice"
    );
    let clash = import
        .diagnostics
        .iter()
        .find(|d| d.code == "RXA-1114")
        .expect("one aggregated duplicate-path line");
    assert_eq!(
        clash.severity,
        Severity::Info,
        "the reader merged identical copies, so this is a fact and not a warning: {}",
        clash.message
    );
    assert!(
        clash.message.starts_with("10 path(s)"),
        "the count must be stated once, not per path: {}",
        clash.message
    );
    assert!(
        clash.message.contains("/CanFrame/F"),
        "a few example paths must be named: {}",
        clash.message
    );
    assert_eq!(
        import
            .diagnostics
            .iter()
            .filter(|d| d.code == "RXA-1114")
            .count(),
        1,
        "duplicate paths are reported as one line"
    );
    assert!(
        import
            .diagnostics
            .iter()
            .any(|d| d.code == "RXA-1115" && d.message.contains("b.arxml")),
        "the reader must say which files were merged"
    );
}

/// A project file points at its matrix; reopening re-reads the file rather than
/// substituting the sample model.
#[test]
fn a_saved_project_reads_its_matrix_back_from_the_file() {
    use crate::model::{self, Project, Stage};
    use crate::project;

    let dir = std::env::temp_dir().join(format!("roxy-arxml-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let matrix = dir.join("matrix.arxml");
    std::fs::write(&matrix, MATRIX).expect("write the matrix");
    let import = parse_files(&[matrix.clone()]).expect("read the matrix");

    let mut source = Project::default();
    source.name = "Round".into();
    source.source_file = Some("matrix.arxml".into());
    source.source_paths = vec![matrix.clone()];
    source.source_stamps = import.stamps.clone();
    source.mock = false;
    source.comm = import.comm;
    source.diagnostics = import.diagnostics;
    source.stage = Stage::Imported;
    model::apply_generation(&mut source);

    let file = dir.join("round.raproj");
    project::save(&file, &source).expect("save the project");
    let loaded = project::load(&file).expect("load it back");

    assert_eq!(
        loaded.comm.signals.len(),
        1,
        "the matrix came from the file"
    );
    assert!(!loaded.mock);
    assert_eq!(loaded.model.elements.len(), source.model.elements.len());
    assert!(
        loaded.generation.is_some(),
        "the generation report survives the round trip"
    );
    assert!(
        loaded
            .logs
            .iter()
            .any(|line| line.text.contains("re-read from")),
        "{:?}",
        loaded.logs.iter().map(|l| &l.text).collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The matrix lives in the files until it is edited here. After that the project
/// carries it: a reopen must show the edit, not re-read the file over the top of it.
#[test]
fn a_saved_project_keeps_a_matrix_that_was_edited_here() {
    use crate::model::{self, Key, Kind, Project, Stage};
    use crate::{matrix, project};

    let dir = std::env::temp_dir().join(format!("roxy-arxml-edited-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let matrix_path = dir.join("matrix.arxml");
    std::fs::write(&matrix_path, MATRIX).expect("write the matrix");
    let import = parse_files(&[matrix_path.clone()]).expect("read the matrix");

    let mut source = Project::default();
    source.name = "Edited".into();
    source.source_file = Some("matrix.arxml".into());
    source.source_paths = vec![matrix_path.clone()];
    source.source_stamps = import.stamps.clone();
    source.mock = false;
    source.comm = import.comm;
    source.diagnostics = import.diagnostics;
    source.stage = Stage::Imported;
    let signal = Key::new(Kind::Signal, source.comm.signals[0].id);
    assert!(matrix::rename(&mut source, signal, "RenamedByHand"));
    model::apply_generation(&mut source);

    let file = dir.join("edited.raproj");
    project::save(&file, &source).expect("save the project");

    // The file on disk still says "S"; the project must say RenamedByHand.
    let loaded = project::load(&file).expect("load it back");
    assert_eq!(
        loaded.comm.signal(signal.id).map(|item| item.name.as_str()),
        Some("RenamedByHand"),
        "the edited name must come back instead of what the file says"
    );
    assert_eq!(
        loaded.comm.signals.len(),
        source.comm.signals.len(),
        "the whole matrix must come back, not just the object that was renamed"
    );
    assert_eq!(
        loaded.origin_name(signal),
        Some("S"),
        "the source name has to survive so the edit can still be put back"
    );
    assert!(loaded.matrix_edited);

    // Even with the source file gone, the matrix must not be replaced by the sample.
    std::fs::remove_file(&matrix_path).expect("remove the matrix");
    let alone = project::load(&file).expect("load without the source");
    assert_eq!(
        alone.comm.signal(signal.id).map(|item| item.name.as_str()),
        Some("RenamedByHand"),
        "a missing source file must not throw away the edited matrix"
    );
    assert!(
        !alone
            .logs
            .iter()
            .any(|line| line.text.contains("built-in sample")),
        "the sample must not stand in for a matrix this project carries"
    );

    // A project whose matrix was never edited stays a pointer at the files.
    let mut plain = source.clone();
    plain.matrix_edited = false;
    let plain_file = dir.join("plain.raproj");
    project::save(&plain_file, &plain).expect("save the plain project");
    let text = std::fs::read_to_string(&plain_file).expect("read the file");
    let json: serde_json::Value = serde_json::from_str(&text).expect("it is JSON");
    assert!(
        json["comm"].is_null(),
        "an untouched matrix must not be copied into the project file"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// One batch decision has to answer every review row the public matrices
/// produce, otherwise the report head offers less than it claims.
#[test]
fn confirming_the_public_types_answers_every_review_row() {
    let paths: Vec<std::path::PathBuf> = vec![
        sample("comfort-matrix.arxml"),
        sample("powertrain-matrix.arxml"),
    ];
    let import = parse_files(&paths).expect("read both public matrices");
    let mut project = crate::model::Project::default();
    project.mock = false;
    project.comm = import.comm;
    project.diagnostics = import.diagnostics;

    let report = crate::model::apply_generation(&mut project);
    let asked = count_rows(&report, "RXA-2211");
    assert!(asked > 0, "the real matrices must produce type questions");
    let offered = crate::model::reviewable_types(&project);
    assert!(
        !offered.is_empty(),
        "the report must offer a way to answer its own {asked} rows"
    );

    let ids: Vec<u32> = offered.iter().map(|(id, _, _)| *id).collect();
    crate::model::confirm_data_types(&mut project, &ids);
    let after = crate::model::apply_generation(&mut project);
    let left = count_rows(&after, "RXA-2211");
    assert_eq!(
        left,
        0,
        "confirming {} data types must answer all {asked} rows, {left} were left",
        offered.len()
    );
    assert!(
        count_rows(&after, "RXA-2203") == count_rows(&report, "RXA-2203"),
        "confirming a type must not hide the info rows about signal widths"
    );
}

fn count_rows(report: &crate::model::GenerationReport, code: &str) -> usize {
    report.lines.iter().filter(|line| line.code == code).count()
}

/// Fan-out is one SYSTEM-SIGNAL with one I-SIGNAL per PDU. The mapping fields
/// (init value, update bit, PDU start and packing order) belong to their ARXML
/// objects, not to the logical signal.
#[test]
fn system_signal_fanout_and_mapping_properties_are_read() {
    let xml = r#"<AUTOSAR>
      <AR-PACKAGES><AR-PACKAGE><SHORT-NAME>P</SHORT-NAME><ELEMENTS>
        <SYSTEM-SIGNAL><SHORT-NAME>Shared</SHORT-NAME></SYSTEM-SIGNAL>
        <I-SIGNAL><SHORT-NAME>S1</SHORT-NAME>
          <INIT-VALUE><NUMERICAL-VALUE-SPECIFICATION><VALUE>3</VALUE></NUMERICAL-VALUE-SPECIFICATION></INIT-VALUE>
          <LENGTH>8</LENGTH>
          <SYSTEM-SIGNAL-REF DEST="SYSTEM-SIGNAL">/P/Shared</SYSTEM-SIGNAL-REF>
        </I-SIGNAL>
        <I-SIGNAL><SHORT-NAME>S2</SHORT-NAME><LENGTH>8</LENGTH>
          <SYSTEM-SIGNAL-REF DEST="SYSTEM-SIGNAL">/P/Shared</SYSTEM-SIGNAL-REF>
        </I-SIGNAL>
        <I-SIGNAL-I-PDU><SHORT-NAME>P1</SHORT-NAME><LENGTH>2</LENGTH>
          <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M1</SHORT-NAME>
            <I-SIGNAL-REF DEST="I-SIGNAL">/P/S1</I-SIGNAL-REF>
            <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-FIRST</PACKING-BYTE-ORDER>
            <START-POSITION>0</START-POSITION>
            <UPDATE-INDICATION-BIT-POSITION>15</UPDATE-INDICATION-BIT-POSITION>
          </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
        </I-SIGNAL-I-PDU>
        <I-SIGNAL-I-PDU><SHORT-NAME>P2</SHORT-NAME><LENGTH>2</LENGTH>
          <I-SIGNAL-TO-PDU-MAPPINGS><I-SIGNAL-TO-I-PDU-MAPPING><SHORT-NAME>M2</SHORT-NAME>
            <I-SIGNAL-REF DEST="I-SIGNAL">/P/S2</I-SIGNAL-REF>
            <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
            <START-POSITION>8</START-POSITION>
          </I-SIGNAL-TO-I-PDU-MAPPING></I-SIGNAL-TO-PDU-MAPPINGS>
        </I-SIGNAL-I-PDU>
        <CAN-FRAME><SHORT-NAME>F1</SHORT-NAME><FRAME-LENGTH>8</FRAME-LENGTH>
          <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>PF1</SHORT-NAME>
            <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-FIRST</PACKING-BYTE-ORDER>
            <PDU-REF DEST="I-SIGNAL-I-PDU">/P/P1</PDU-REF>
            <START-POSITION>0</START-POSITION>
          </PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
        </CAN-FRAME>
        <CAN-FRAME><SHORT-NAME>F2</SHORT-NAME><FRAME-LENGTH>8</FRAME-LENGTH>
          <PDU-TO-FRAME-MAPPINGS><PDU-TO-FRAME-MAPPING><SHORT-NAME>PF2</SHORT-NAME>
            <PACKING-BYTE-ORDER>MOST-SIGNIFICANT-BYTE-LAST</PACKING-BYTE-ORDER>
            <PDU-REF DEST="I-SIGNAL-I-PDU">/P/P2</PDU-REF>
            <START-POSITION>8</START-POSITION>
          </PDU-TO-FRAME-MAPPING></PDU-TO-FRAME-MAPPINGS>
        </CAN-FRAME>
      </ELEMENTS></AR-PACKAGE></AR-PACKAGES>
    </AUTOSAR>"#;
    let import = read(xml);
    let comm = &import.comm;
    assert_eq!(comm.system_signals.len(), 1);
    assert_eq!(comm.signals[0].system_signal, Some(SystemSignalId(0)));
    assert_eq!(comm.signals[1].system_signal, Some(SystemSignalId(0)));
    assert_eq!(
        comm.fanout_of(0).len(),
        2,
        "one SystemSignal, two instances"
    );
    assert_eq!(comm.signals[0].init_value, Some(3.0));
    assert_eq!(comm.signal_update_bit(comm.signals[0].id), Some(15));
    assert_eq!(comm.signal_start_bit(comm.signals[1].id), Some(8));
    assert_eq!(
        comm.signal_byte_order(comm.signals[0].id),
        Some(crate::model::ByteOrder::MostSignificantFirst)
    );
    assert_eq!(
        comm.signal_byte_order(comm.signals[1].id),
        Some(crate::model::ByteOrder::LeastSignificantFirst)
    );
    let first = comm.frames.iter().find(|frame| frame.name == "F1").unwrap();
    let second = comm.frames.iter().find(|frame| frame.name == "F2").unwrap();
    let first_mapping = comm.frame_pdu_mapping(first.id).unwrap();
    let second_mapping = comm.frame_pdu_mapping(second.id).unwrap();
    assert_eq!(first_mapping.start_position, 0);
    assert_eq!(
        first_mapping.byte_order,
        crate::model::ByteOrder::MostSignificantFirst
    );
    assert_eq!(second_mapping.start_position, 8);
    assert_eq!(
        second_mapping.byte_order,
        crate::model::ByteOrder::LeastSignificantFirst
    );
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|line| line.severity == Severity::Error),
        "a valid fan-out matrix must read: {:?}",
        codes(&import)
    );
}

/// Saved projects keep the flattened API shape while the live model keeps the
/// mapping tables: loading rebuilds them, and new fields survive the trip.
#[test]
fn a_saved_project_rebuilds_mapping_tables_and_keeps_signal_state() {
    let mut project = crate::mock::sample(None);
    project.matrix_edited = true;
    let signal = project.comm.signals[0].id;
    let frame = project.comm.frames[0].id;
    project.comm.signals[0].init_value = Some(7.0);
    project
        .comm
        .system_signals
        .push(crate::model::SystemSignal {
            id: crate::model::SystemSignalId(0),
            name: "Shared".into(),
        });
    project.comm.signals[0].system_signal = Some(crate::model::SystemSignalId(0));
    if let Some(mapping) = project.comm.isignal_pdu_mapping_mut(signal) {
        mapping.update_bit = Some(63);
        mapping.start_bit = 0;
    }
    if let Some(mapping) = project.comm.frame_pdu_mapping_mut(frame) {
        mapping.start_position = 0;
        mapping.byte_order = crate::model::ByteOrder::MostSignificantFirst;
    }

    let json = serde_json::to_value(&project.comm).expect("serialize the matrix");
    assert!(json["signals"][0].get("pdu").is_some(), "flat signal PDU");
    assert!(
        json["signals"][0].get("start_bit").is_some(),
        "flat start bit"
    );
    assert!(
        json.get("isignal_pdu_mappings").is_none(),
        "mapping tables are internal"
    );
    assert!(
        json["frames"][0]
            .get("pdus")
            .and_then(|pdus| pdus.as_array())
            .is_some_and(|pdus| pdus.len() == 1),
        "frame mappings are written as the complete list"
    );
    assert!(json["frames"][0].get("pdu").is_none());
    assert!(json["frames"][0].get("pdu_start_position").is_none());
    assert!(json["networks"][0].get("vlan_id").is_none());
    assert!(json["pdus"][0].get("sender").is_none());
    assert!(
        json.get("domains").is_none(),
        "Comm wire stays communication-only"
    );

    let dir = std::env::temp_dir().join(format!("roxy-arxml-state-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("state.raproj");
    crate::project::save(&file, &project).expect("save the project");
    let loaded = crate::project::load(&file).expect("load it back");
    assert_eq!(loaded.comm.signals[0].init_value, Some(7.0));
    assert_eq!(loaded.comm.signal_update_bit(signal), Some(63));
    assert_eq!(
        loaded.comm.signals[0].system_signal,
        Some(crate::model::SystemSignalId(0))
    );
    assert_eq!(
        loaded
            .comm
            .frame_pdu_mapping(frame)
            .map(|mapping| mapping.byte_order),
        Some(crate::model::ByteOrder::MostSignificantFirst)
    );
    assert_eq!(
        loaded.comm.isignal_pdu_mappings.len(),
        project.comm.isignal_pdu_mappings.len()
    );
    let first_pdu = loaded.comm.pdus[0].id;
    assert_eq!(
        loaded.comm.pdu_relation_senders(first_pdu),
        project.comm.pdu_relation_senders(first_pdu)
    );
    assert!(
        !loaded.comm.frame_ecu_relations.is_empty(),
        "frame sender relations are rebuilt from the flat wire arrays"
    );
    assert!(
        !loaded.comm.signal_group_ecu_relations.is_empty(),
        "signal-group sender relations are rebuilt from the flat wire arrays"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
