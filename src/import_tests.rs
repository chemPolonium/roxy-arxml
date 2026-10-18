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

fn codes(import: &crate::arxml::Import) -> Vec<(String, String)> {
    import
        .diagnostics
        .iter()
        .map(|d| (d.code.clone(), d.message.clone()))
        .collect()
}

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
        comm.pdus[0].frame,
        Some(0),
        "the PDU-to-frame mapping is read"
    );
    assert_eq!(comm.pdus[0].sender, 0, "the OUT PDU group names the sender");
    assert_eq!(comm.signals.len(), 1);
    assert_eq!(
        comm.signals[0].start_bit, 8,
        "position comes from the PDU mapping"
    );
    assert_eq!(comm.signals[0].length, 12);
    assert!(comm.signals[0].signed, "sint16 is signed");
    assert_eq!(
        comm.ecus[0].networks,
        vec![0],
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
    assert_eq!(signal.min, -10.0);
    assert_eq!(signal.max, 40.0);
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

/// The acceptance input on this machine: a Vector-exported comfort matrix.
#[test]
fn the_real_comfort_matrix_reads_without_errors() {
    let path =
        std::path::Path::new("C:/Users/chemp/source/rust/roxy-dbc/can-arxml-sample/Comfort.arxml");
    if !path.is_file() {
        return;
    }
    let import = parse_files(&[path.to_path_buf()]).expect("read the real matrix");
    assert_eq!(import.comm.signals.len(), 30);
    assert_eq!(import.comm.pdus.len(), 9);
    assert_eq!(import.comm.frames.len(), 18);
    assert_eq!(import.comm.ecus.len(), 5);
    assert_eq!(import.comm.networks.len(), 1);
    assert!(
        !import
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error),
        "the comfort matrix must read without errors: {:?}",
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

    let file = dir.join("round.roxyproj");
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

    let file = dir.join("edited.roxyproj");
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
    let plain_file = dir.join("plain.roxyproj");
    project::save(&plain_file, &plain).expect("save the plain project");
    let text = std::fs::read_to_string(&plain_file).expect("read the file");
    let json: serde_json::Value = serde_json::from_str(&text).expect("it is JSON");
    assert!(
        json["comm"].is_null(),
        "an untouched matrix must not be copied into the project file"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// One batch decision has to answer every review row the real matrices produce,
/// otherwise the report head offers less than it claims.
#[test]
fn confirming_the_real_types_answers_every_review_row() {
    let dir = std::path::Path::new("C:/Users/chemp/source/rust/roxy-dbc/can-arxml-sample");
    let paths: Vec<std::path::PathBuf> = ["Comfort.arxml", "PowerTrain.arxml"]
        .iter()
        .map(|name| dir.join(name))
        .filter(|path| path.is_file())
        .collect();
    if paths.len() < 2 {
        return;
    }
    let import = parse_files(&paths).expect("read both matrices");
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

/// The three reopen paths a saved project can take: several files, an older
/// project file, and a matrix that changed on disk after the model was built.
mod reopen {
    use super::MATRIX;
    use crate::arxml::parse_files;
    use crate::model::{self, Project, Severity, Stage};
    use crate::project;
    use std::path::{Path, PathBuf};

    fn dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("roxy-arxml-reopen-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn project_from(paths: &[PathBuf], name: &str) -> Project {
        let import = parse_files(paths).expect("read the matrices");
        let mut source = Project::default();
        source.name = name.into();
        source.source_file = Some(import.files.iter().cloned().collect::<Vec<_>>().join(" + "));
        source.source_paths = paths.to_vec();
        source.source_stamps = import.stamps.clone();
        source.mock = false;
        source.provenance = import.provenance.clone();
        source.comm = import.comm;
        source.diagnostics = import.diagnostics;
        source.stage = Stage::Imported;
        model::apply_generation(&mut source);
        source
    }

    /// A merge is only worth reading if a reopen can read all of it back.
    #[test]
    fn a_project_saved_from_two_matrices_re_reads_both() {
        let sample = Path::new("C:/Users/chemp/source/rust/roxy-dbc/can-arxml-sample");
        let paths: Vec<PathBuf> = ["Comfort.arxml", "PowerTrain.arxml"]
            .iter()
            .map(|name| sample.join(name))
            .filter(|path| path.is_file())
            .collect();
        if paths.len() < 2 {
            return;
        }
        let source = project_from(&paths, "Merge");
        let merged = source.comm.signals.len();
        let one = parse_files(&paths[..1])
            .expect("read one")
            .comm
            .signals
            .len();
        assert!(
            merged > one,
            "the merge must carry more than one file alone: {merged} vs {one}"
        );

        let dir = dir("merge");
        let file = dir.join("merge.roxyproj");
        project::save(&file, &source).expect("save");
        let loaded = project::load(&file).expect("load");

        assert_eq!(
            loaded.source_paths, paths,
            "every file the project was built from must be recorded"
        );
        assert_eq!(
            loaded.comm.signals.len(),
            merged,
            "reopening must re-read both files, not just the first"
        );
        assert!(
            loaded
                .logs
                .iter()
                .any(|line| line.text.contains("re-read from")
                    && line.text.contains("Comfort.arxml")
                    && line.text.contains("PowerTrain.arxml")),
            "the log must name both files: {:?}",
            loaded.logs.iter().map(|l| &l.text).collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reopening a project must not cost the operator the traceability line: every
    /// object still names the file and ARXML path it came from.
    #[test]
    fn a_reopened_project_still_names_where_each_object_came_from() {
        let dir = dir("trace");
        let matrix = dir.join("matrix.arxml");
        std::fs::write(&matrix, MATRIX).expect("write the matrix");
        let source = project_from(&[matrix.clone()], "Trace");
        assert!(
            !source.provenance.is_empty(),
            "the import must record where each object came from"
        );

        let file = dir.join("trace.roxyproj");
        project::save(&file, &source).expect("save");
        let loaded = project::load(&file).expect("load");

        assert_eq!(
            loaded.provenance, source.provenance,
            "traceability must survive a save and reopen"
        );
        let signal = loaded
            .comm
            .signals
            .iter()
            .next()
            .expect("a signal was read");
        let (file_name, path) = loaded
            .provenance
            .get(&crate::model::Key::new(
                crate::model::Kind::Signal,
                signal.id,
            ))
            .expect("the signal keeps its source");
        assert_eq!(
            file_name, "matrix.arxml",
            "the source file must still be named, got {file_name}"
        );
        assert!(
            path.starts_with('/'),
            "the ARXML path must be absolute: {path}"
        );
    }

    /// The rules page promises its numbers from the same generator, on a real
    /// vendor matrix as much as on the built-in sample.
    #[test]
    fn the_rules_page_numbers_hold_for_a_real_matrix() {
        let dir = Path::new("C:/Users/chemp/source/rust/roxy-dbc/can-arxml-sample");
        let paths: Vec<PathBuf> = ["Comfort.arxml", "PowerTrain.arxml"]
            .iter()
            .map(|name| dir.join(name))
            .filter(|path| path.is_file())
            .collect();
        if paths.is_empty() {
            return;
        }
        let source = project_from(&paths, "Real");
        let options = crate::model::rule_options(&source);
        let grouping: Vec<&crate::model::RuleOption> = options
            .iter()
            .find(|(title, _)| *title == "Interface grouping")
            .expect("the grouping section")
            .1
            .iter()
            .collect();
        assert!(grouping.len() > 1, "every grouping choice is listed");
        for value in crate::model::Grouping::all() {
            let claimed = grouping
                .iter()
                .find(|option| option.name == crate::model::describe_grouping(value))
                .expect("the option row");
            let mut applied = source.clone();
            applied.rules.grouping = value;
            let (model, _) = crate::model::plan_generation(&applied);
            let expected = format!(
                "{} interfaces · {} data elements",
                model.interfaces.len(),
                model.elements.len()
            );
            assert_eq!(
                claimed
                    .result
                    .trim_end_matches(" · this matrix cannot satisfy it"),
                expected,
                "the {} row must match a real generation",
                claimed.name
            );
        }
    }

    /// The Problems list is where a bad matrix first shows up, so every import
    /// finding has to say what to do next — not just what went wrong.
    #[test]
    fn every_import_problem_offers_a_suggested_action() {
        let dir = Path::new("C:/Users/chemp/source/rust/roxy-dbc/can-arxml-sample");
        let paths: Vec<PathBuf> = ["Comfort.arxml", "PowerTrain.arxml"]
            .iter()
            .map(|name| dir.join(name))
            .filter(|path| path.is_file())
            .collect();
        if paths.is_empty() {
            return;
        }
        let import = parse_files(&paths).expect("read the matrices");
        let mut missing: Vec<String> = import
            .diagnostics
            .iter()
            .filter(|entry| entry.severity != crate::model::Severity::Info)
            .filter(|entry| {
                entry
                    .suggested_action
                    .as_deref()
                    .unwrap_or_default()
                    .is_empty()
            })
            .map(|entry| entry.code.clone())
            .collect();
        missing.sort();
        missing.dedup();
        let mut seen: Vec<String> = import
            .diagnostics
            .iter()
            .map(|entry| entry.code.clone())
            .collect();
        seen.sort();
        seen.dedup();
        assert!(
            !seen.is_empty(),
            "the sample matrices must raise something for this to mean anything"
        );
        assert!(
            missing.is_empty(),
            "import problems with no suggested action, of codes seen {seen:?}: {missing:?}"
        );
    }

    /// The same promise on a real vendor matrix, and with teeth: take the biggest
    /// PDU out of the generation and every signal it carried must still be named by
    /// a report line instead of quietly disappearing.
    #[test]
    fn a_real_matrix_leaves_no_signal_unexplained() {
        let path = Path::new("C:/Users/chemp/source/rust/roxy-dbc/can-arxml-sample/Comfort.arxml");
        if !path.is_file() {
            return;
        }
        let mut source = project_from(&[path.to_path_buf()], "Comfort");

        let unexplained = |source: &crate::model::Project,
                           report: &crate::model::GenerationReport|
         -> Vec<String> {
            source
                .comm
                .signals
                .iter()
                .filter(|signal| {
                    !source
                        .model
                        .elements
                        .iter()
                        .any(|element| element.source_signal == Some(signal.id))
                })
                .filter(|signal| {
                    !report.lines.iter().any(|line| {
                        line.subject.contains(&signal.name) || line.reason.contains(&signal.name)
                    })
                })
                .map(|signal| signal.name.clone())
                .collect()
        };

        let report = source.generation.clone().expect("the generation report");
        assert!(
            unexplained(&source, &report).is_empty(),
            "Comfort.arxml signals with no data element and no report line: {:?}",
            unexplained(&source, &report)
        );

        let (pdu_id, pdu_name, dropped) = {
            let pdu = source
                .comm
                .pdus
                .iter()
                .max_by_key(|pdu| pdu.signals.len())
                .expect("a PDU with signals");
            let dropped: Vec<String> = pdu
                .signals
                .iter()
                .filter_map(|id| source.comm.signal(*id))
                .map(|signal| signal.name.clone())
                .collect();
            (pdu.id, pdu.name.clone(), dropped)
        };
        assert!(
            dropped.len() > 1,
            "the biggest PDU must carry several signals for this to mean anything"
        );
        source.rules.excluded_pdus = vec![pdu_id];
        let report = crate::model::apply_generation(&mut source);
        let silent: Vec<String> = dropped
            .iter()
            .filter(|name| {
                !report
                    .lines
                    .iter()
                    .any(|line| line.code == "RXA-2201" && line.subject.contains(name.as_str()))
            })
            .cloned()
            .collect();
        assert!(
            silent.is_empty(),
            "excluding {pdu_name} left these signals with no skip line saying why: {silent:?}"
        );
    }

    /// A grouping the rules page offers for a real matrix that declares no signal
    /// groups must name that cause once.
    #[test]
    fn a_real_matrix_without_signal_groups_names_the_cause() {
        let path = Path::new("C:/Users/chemp/source/rust/roxy-dbc/can-arxml-sample/Comfort.arxml");
        if !path.is_file() {
            return;
        }
        let mut source = project_from(&[path.to_path_buf()], "Comfort");
        assert!(
            source.comm.groups.is_empty(),
            "Comfort.arxml is expected to declare no signal groups, found {}",
            source.comm.groups.len()
        );
        source.rules.grouping = crate::model::Grouping::PerSignalGroup;
        let report = crate::model::apply_generation(&mut source);
        let causes: Vec<&crate::model::ReportLine> = report
            .lines
            .iter()
            .filter(|line| line.code == "RXA-2212")
            .collect();
        assert_eq!(causes.len(), 1, "the cause must stand once: {causes:?}");
        assert!(
            causes[0].reason.contains("no signal groups"),
            "{}",
            causes[0].reason
        );
    }

    /// The layout a table was left in belongs to the project, not to the session:
    /// sort, state chip and the widths the operator dragged.
    #[test]
    fn a_saved_project_carries_the_table_layout() {
        let dir = dir("layout");
        let matrix = dir.join("matrix.arxml");
        std::fs::write(&matrix, MATRIX).expect("write the matrix");
        let mut source = project_from(&[matrix.clone()], "Layout");
        source.layout = vec![crate::model::PageLayout {
            page: "Signals".into(),
            sort: Some(("unit".into(), true)),
            filter: Some("Unmapped".into()),
            widths: vec![("name".into(), 244.0)],
        }];

        let file = dir.join("layout.roxyproj");
        project::save(&file, &source).expect("save");
        let text = std::fs::read_to_string(&file).expect("read the project file");
        assert!(
            text.contains("\"format_version\": 4"),
            "a saved project is version 4: {text}"
        );

        let loaded = project::load(&file).expect("load");
        assert_eq!(
            loaded.layout,
            vec![crate::model::PageLayout {
                page: "Signals".into(),
                sort: Some(("unit".into(), true)),
                filter: Some("Unmapped".into()),
                widths: vec![("name".into(), 244.0)],
            }],
            "the layout must come back unchanged"
        );
    }

    /// A file written before the layout existed must still open, on defaults.
    #[test]
    fn a_version_two_project_reopens_with_the_default_layout() {
        let dir = dir("v2");
        let matrix = dir.join("matrix.arxml");
        std::fs::write(&matrix, MATRIX).expect("write the matrix");
        let source = project_from(&[matrix.clone()], "Earlier");
        let file = dir.join("older.roxyproj");
        project::save(&file, &source).expect("save");

        let text = std::fs::read_to_string(&file).expect("read the project file");
        let mut json: serde_json::Value = serde_json::from_str(&text).expect("parse");
        let fields = json.as_object_mut().expect("an object");
        fields.remove("layout");
        fields.insert("format_version".into(), 2.into());
        std::fs::write(&file, json.to_string()).expect("write the older file");

        let loaded = project::load(&file).expect("a version 2 file must still open");
        assert!(
            loaded.layout.is_empty(),
            "no layout recorded means the default layout: {:?}",
            loaded.layout
        );
        assert_eq!(
            loaded.comm.signals.len(),
            source.comm.signals.len(),
            "the matrix must still be re-read"
        );
    }

    /// Version 1 recorded a single path. Old project files must still work.
    #[test]
    fn a_version_one_project_still_finds_its_matrix() {
        let dir = dir("v1");
        let matrix = dir.join("matrix.arxml");
        std::fs::write(&matrix, MATRIX).expect("write the matrix");
        let source = project_from(&[matrix.clone()], "Old");
        let file = dir.join("old.roxyproj");
        project::save(&file, &source).expect("save");

        let text = std::fs::read_to_string(&file).expect("read the project file");
        let mut json: serde_json::Value = serde_json::from_str(&text).expect("parse");
        let fields = json.as_object_mut().expect("an object");
        fields.remove("source_paths");
        fields.remove("source_stamps");
        fields.insert(
            "source_path".into(),
            serde_json::Value::String(matrix.display().to_string()),
        );
        fields.insert("format_version".into(), serde_json::json!(1u32));
        std::fs::write(&file, serde_json::to_string(&json).expect("write")).expect("write");

        let loaded = project::load(&file).expect("a version 1 project must load");
        assert!(
            !loaded.mock,
            "the recorded matrix must be re-read, not replaced"
        );
        assert_eq!(loaded.comm.signals.len(), 1);
        assert_eq!(loaded.source_paths, vec![matrix]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// When the file on disk is no longer the copy the model came from, the
    /// reopened project has to say so instead of showing a stale report.
    #[test]
    fn a_changed_matrix_is_reported_on_reopen() {
        let dir = dir("changed");
        let matrix = dir.join("matrix.arxml");
        std::fs::write(&matrix, MATRIX).expect("write the matrix");
        let source = project_from(&[matrix.clone()], "Changed");
        let file = dir.join("changed.roxyproj");
        project::save(&file, &source).expect("save");

        std::fs::write(
            &matrix,
            format!("{MATRIX}\n<!-- edited after the model was built -->"),
        )
        .expect("change the matrix");
        let loaded = project::load(&file).expect("load after the file changed");

        let note = loaded
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == "RXA-1116")
            .expect("the changed file must be reported");
        assert_eq!(note.severity, Severity::Warning);
        assert!(
            note.message.contains("matrix.arxml") && note.message.contains("Generate Interfaces"),
            "the report must name the file and the way out: {}",
            note.message
        );
        assert!(
            loaded
                .logs
                .iter()
                .any(|line| line.text.contains("RXA-1116") || line.text.contains("changed since")),
            "the import log must carry it too"
        );

        // The project file on disk still records the old fingerprint, so the
        // warning repeats until the operator saves the project again.
        let again = project::load(&file).expect("load again");
        assert!(
            again
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "RXA-1116"),
            "an unsaved mismatch must keep being reported"
        );

        let refreshed = project_from(&[matrix.clone()], "Changed");
        project::save(&file, &refreshed).expect("re-save after the change");
        let settled = project::load(&file).expect("load the re-saved project");
        assert!(
            !settled
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "RXA-1116"),
            "a file that has not moved since the last save must not be reported"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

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
        import.comm.pdus[0].signals,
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
        reversed.comm.pdus[0].signals,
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
        let marker = format!("<SHORT-NAME>CM_{}</SHORT-NAME>", data_type.name);
        let at = text
            .find(&marker)
            .unwrap_or_else(|| panic!("no COMPU-METHOD was written for {}", data_type.name));
        let body = &text[at..text[at..]
            .find("</COMPU-METHOD>")
            .map(|end| at + end)
            .unwrap_or(text.len())];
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
    for name in [
        "arxml.rs",
        "model.rs",
        "export.rs",
        "mock.rs",
        "project.rs",
        "app.rs",
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(name);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("could not read {}: {error}", path.display()));
        // Only the shipped half of each file: a code that appears in a test is not
        // one the operator can meet.
        let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
        raised.extend(codes_in(shipped));
    }
    raised.sort();
    raised.dedup();

    let documented = codes_in(include_str!("../README.md"));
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
            .signals
            .iter()
            .any(|signal| signal.base_type.as_deref() == Some("uint16")),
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
