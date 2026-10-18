//! Tests for the ARXML writer: the file must be self-consistent, and anything
//! that would make it incomplete must stop the write and be reported.

use crate::export;
use crate::model::ReportKind;
use crate::{arxml, mock, model};

fn generated() -> model::Project {
    let mut project = mock::sample(Some("VehiclePlatform_Comm.arxml".into()));
    model::apply_generation(&mut project);
    project
}

#[test]
fn the_written_file_resolves_every_reference() {
    let project = generated();
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(
        !text.is_empty(),
        "a complete model must write: {}",
        report.headline()
    );
    assert!(!report.blocked(), "{}", report.headline());
    assert_eq!(
        export::check_references(&text),
        Vec::<String>::new(),
        "every reference in the written file must resolve inside it"
    );
    assert!(text.contains("<SENDER-RECEIVER-INTERFACE>"));
    assert!(text.contains("DEST=\"APPLICATION-PRIMITIVE-DATA-TYPE\""));
    assert!(text.contains("<SW-BASE-TYPE>"));
    assert!(text.contains("<DATA-TYPE-MAPPING-SET>"));
    let maps = text.matches("<DATA-TYPE-MAP>").count();
    assert_eq!(
        maps,
        project.model.types.len(),
        "every application type needs its own map to an implementation type"
    );
    let interfaces = text.matches("<SENDER-RECEIVER-INTERFACE>").count();
    assert_eq!(interfaces, report.interfaces);
    let elements = text.matches("<VARIABLE-DATA-PROTOTYPE>").count();
    assert_eq!(elements, report.elements);
}

#[test]
fn an_element_without_a_data_type_stops_the_export() {
    let mut project = generated();
    let id = project.model.elements[0].id;
    project.model.element_mut(id).expect("element").data_type = None;
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(text.is_empty(), "nothing may be written with an open type");
    assert!(report.blocked());
    assert!(report.headline().contains("Export stopped"));
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3201" && line.kind == ReportKind::Blocked),
        "the report must name the element without a type"
    );
}

#[test]
fn names_are_written_as_valid_identifiers() {
    let mut project = generated();
    for data_type in project.model.types.iter_mut() {
        data_type.name = format!("{} km/h 100%", data_type.name);
    }
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        !text.contains("km/h 100%"),
        "a unit spelling must not reach a short name"
    );
    assert_eq!(export::check_references(&text), Vec::<String>::new());
}

#[test]
fn the_export_says_what_was_left_out() {
    let project = generated();
    let plan = model::plan_export(&project);
    let (_text, report) = export::arxml(&project, &plan);
    let skipped: Vec<&String> = report
        .lines
        .iter()
        .filter(|line| line.code == "RXA-3204")
        .map(|line| &line.reason)
        .collect();
    assert!(
        !skipped.is_empty(),
        "the sample has a signal with no data element, so the export must say so"
    );
}

/// The reader and the writer must agree on the same path conventions.
#[test]
fn a_written_file_is_read_back_by_the_same_path_rules() {
    let project = generated();
    let plan = model::plan_export(&project);
    let (text, _) = export::arxml(&project, &plan);
    // Not a communication matrix, so the reader reports that instead of objects —
    // what matters here is that it parses and indexes the nested packages.
    let import = arxml::parse_all(&[("written.arxml".to_string(), text.clone())]).expect("parse");
    assert!(
        import
            .diagnostics
            .iter()
            .any(|d| d.code == "RXA-1100" && d.severity == model::Severity::Error),
        "the reader must say plainly that this is not a matrix"
    );
    assert!(import.objects > 0, "the packages must still be indexed");
}
