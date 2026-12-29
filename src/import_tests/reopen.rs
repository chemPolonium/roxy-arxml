//! Reopening a saved project and noticing a matrix that changed on disk.

use super::MATRIX;
use crate::arxml::parse_files;
use crate::model::{self, Project, Severity, Stage};
use crate::project;
use std::path::PathBuf;

fn dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("roxy-arxml-reopen-{tag}-{}", std::process::id()));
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

/// An appended matrix has no source path left to re-read. Its source texts must
/// survive the project file, or Add ARXML cannot continue after a reopen.
#[test]
fn appended_source_documents_survive_a_reopen() {
    let mut source = crate::mock::sample(None);
    source.source_documents = vec![crate::model::SourceDocument {
        name: "body.arxml".into(),
        text: std::sync::Arc::from("<AUTOSAR><AR-PACKAGES/></AUTOSAR>"),
    }];
    source.source_paths.clear();
    source.matrix_edited = true;

    let dir = dir("documents");
    let file = dir.join("documents.raproj");
    project::save(&file, &source).expect("save");
    let loaded = project::load(&file).expect("load");

    assert_eq!(loaded.source_documents.len(), 1);
    assert_eq!(loaded.source_documents[0].name, "body.arxml");
    assert_eq!(
        loaded.source_documents[0].text.as_ref(),
        "<AUTOSAR><AR-PACKAGES/></AUTOSAR>"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The change-impact baseline is part of the handoff, not a session-only view.
#[test]
fn a_mapping_baseline_survives_a_reopen() {
    let mut source = crate::mock::sample(None);
    model::apply_generation(&mut source);
    source.mapping_baseline = Some(model::capture_baseline(&source));
    source.matrix_edited = true;

    let dir = dir("baseline");
    let file = dir.join("baseline.raproj");
    project::save(&file, &source).expect("save");
    let loaded = project::load(&file).expect("load");

    let baseline = loaded.mapping_baseline.as_ref().expect("baseline");
    let diff = baseline.diff(&loaded);
    assert_eq!(diff.changed, 0);
    assert_eq!(diff.unchanged, loaded.model.interfaces.len());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A merge is only worth reading if a reopen can read all of it back.
#[test]
fn a_project_saved_from_two_public_matrices_re_reads_both() {
    let paths: Vec<PathBuf> = vec![
        super::sample("comfort-matrix.arxml"),
        super::sample("powertrain-matrix.arxml"),
    ];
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
    let file = dir.join("merge.raproj");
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
                && line.text.contains("comfort-matrix.arxml")
                && line.text.contains("powertrain-matrix.arxml")),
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

    let file = dir.join("trace.raproj");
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

/// The rules page promises its numbers from the same generator, on the public
/// sample matrices as much as on the built-in sample.
#[test]
fn the_rules_page_numbers_hold_for_the_public_matrix() {
    let paths: Vec<PathBuf> = vec![
        super::sample("comfort-matrix.arxml"),
        super::sample("powertrain-matrix.arxml"),
    ];
    let source = project_from(&paths, "Public");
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
    let paths: Vec<PathBuf> = vec![
        super::sample("comfort-matrix.arxml"),
        super::sample("powertrain-matrix.arxml"),
    ];
    let import = parse_files(&paths).expect("read the public matrices");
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

/// The same promise on the public comfort matrix, and with teeth: take the
/// biggest PDU out of the generation and every signal it carried must still be
/// named by a report line instead of quietly disappearing.
#[test]
fn a_public_matrix_leaves_no_signal_unexplained() {
    let path = super::sample("comfort-matrix.arxml");
    let mut source = project_from(&[path], "Comfort");

    let unexplained =
        |source: &crate::model::Project, report: &crate::model::GenerationReport| -> Vec<String> {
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
        "comfort-matrix.arxml signals with no data element and no report line: {:?}",
        unexplained(&source, &report)
    );

    let (pdu_id, pdu_name, dropped) = {
        let pdu = source
            .comm
            .pdus
            .iter()
            .max_by_key(|pdu| source.comm.pdu_signal_ids(pdu.id).len())
            .expect("a PDU with signals");
        let dropped: Vec<String> = source
            .comm
            .pdu_signal_ids(pdu.id)
            .into_iter()
            .filter_map(|id| source.comm.signal(id))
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

/// A grouping the rules page offers for the public matrix that declares no
/// signal groups must name that cause once.
#[test]
fn a_public_matrix_without_signal_groups_names_the_cause() {
    let path = super::sample("comfort-matrix.arxml");
    let mut source = project_from(&[path], "Comfort");
    assert!(
        source.comm.groups.is_empty(),
        "comfort-matrix.arxml is expected to declare no signal groups, found {}",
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

    let file = dir.join("layout.raproj");
    project::save(&file, &source).expect("save");
    let text = std::fs::read_to_string(&file).expect("read the project file");
    assert!(
        text.contains(&format!("\"format_version\": {}", project::FORMAT_VERSION)),
        "a saved project uses the current format version: {text}"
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
    let file = dir.join("older.raproj");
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
    let file = dir.join("old.raproj");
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
    let file = dir.join("changed.raproj");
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

/// Format version 6 predates the `domains` container. It must still open with
/// empty domain state and save forward as the current format.
#[test]
fn a_version_six_project_loads_with_empty_domains() {
    let dir = dir("v6-domains");
    let matrix = dir.join("matrix.arxml");
    std::fs::write(&matrix, MATRIX).expect("write the matrix");
    let source = project_from(&[matrix.clone()], "VersionSix");
    let file = dir.join("v6.raproj");
    project::save(&file, &source).expect("save");

    let text = std::fs::read_to_string(&file).expect("read the project file");
    let mut json: serde_json::Value = serde_json::from_str(&text).expect("parse");
    let fields = json.as_object_mut().expect("an object");
    fields.remove("domains");
    fields.insert("format_version".into(), serde_json::json!(6u32));
    std::fs::write(&file, serde_json::to_string(&json).expect("write")).expect("write");

    let loaded = project::load(&file).expect("a version 6 project must load");
    assert_eq!(loaded.domains, model::ProjectDomains::default());

    let saved = project::to_json(&loaded).expect("save forward");
    let expected_version = format!("\"format_version\": {}", project::FORMAT_VERSION);
    assert!(saved.contains(&expected_version), "{saved}");
    assert!(saved.contains("\"domains\""), "{saved}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The extension changed from `.roxyproj` to `.raproj`; old files are still
/// the same JSON container and must open.
#[test]
fn a_legacy_roxyproj_file_still_opens() {
    let dir = dir("legacy-extension");
    let matrix = dir.join("matrix.arxml");
    std::fs::write(&matrix, MATRIX).expect("write the matrix");
    let source = project_from(&[matrix.clone()], "Legacy");
    let file = dir.join("legacy.roxyproj");
    project::save(&file, &source).expect("save with the legacy name");
    assert!(project::is_project_path(&file));

    let loaded = project::load(&file).expect("a legacy .roxyproj project must load");
    assert_eq!(loaded.name, "Legacy");
    assert_eq!(loaded.comm.signals.len(), 1);
    assert_eq!(project::default_name("legacy.roxyproj"), "legacy.raproj");
    let _ = std::fs::remove_dir_all(&dir);
}
