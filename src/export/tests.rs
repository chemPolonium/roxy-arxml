//! Unit tests for the writer's naming and unit helpers.

use super::*;

/// writing a valid file with no objects in it and looking like it worked.
#[test]
fn an_export_with_nothing_reachable_writes_no_file() {
    let mut project = crate::mock::sample(None);
    project.rules.excluded_pdus = project.comm.pdus.iter().map(|pdu| pdu.id).collect();
    crate::model::apply_generation(&mut project);
    assert!(
        project.model.elements.is_empty(),
        "the scenario must leave no data element"
    );

    let plan = crate::model::plan_export(&project);
    let (text, report) = arxml(&project, &plan);
    assert!(
        text.is_empty(),
        "an empty export must not be offered as a file: {text}"
    );
    assert!(report.blocked(), "the report must say the export stopped");
    assert!(
        report.lines.iter().any(|line| line.code == "RXA-3205"),
        "the cause must be its own line: {:?}",
        report
            .lines
            .iter()
            .map(|line| line.code.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        report.headline().contains("no object is reachable"),
        "the headline must not blame unresolved references: {}",
        report.headline()
    );
}

/// The importer validates the file against the schema, whose identifier facet
/// is `[a-zA-Z][a-zA-Z0-9_]{0,127}`. The sample's `%` unit used to be written as
/// the short name `_`, which is not one, and that single name made MATLAB reject
/// the whole document - so every name and every path segment is checked here.
#[test]
fn every_written_name_and_path_is_a_valid_autosar_identifier() {
    let mut project = crate::mock::sample(None);
    crate::model::apply_generation(&mut project);
    let plan = crate::model::plan_export(&project);
    let (text, report) = arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());

    let doc = roxmltree::Document::parse(&text).expect("the sample export must be well-formed");
    let mut bad: Vec<String> = vec![];
    let mut checked = 0usize;
    for node in doc.descendants().filter(|node| node.is_element()) {
        let tag = node.tag_name().name();
        let Some(value) = node.text().map(|text| text.trim().to_string()) else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        if tag == "SHORT-NAME" {
            checked += 1;
            if !identifier_ok(&value) || (value.contains('_') && value != "AUTOSAR_Platform") {
                bad.push(format!("SHORT-NAME {value:?}"));
            }
            continue;
        }
        if tag.ends_with("-REF") {
            checked += 1;
            for segment in value.trim_start_matches('/').split('/') {
                if !identifier_ok(segment)
                    || (segment.contains('_') && segment != "AUTOSAR_Platform")
                {
                    bad.push(format!("{tag} {value:?} segment {segment:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?} of {checked} names");
    assert!(
        checked > 30,
        "the check looked at only {checked} names, so it proves nothing"
    );
    // And the unit that caused it is still there, readable, under its own name.
    assert!(
        text.contains("<SHORT-NAME>Pct</SHORT-NAME>")
            && text.contains("<DISPLAY-NAME>%</DISPLAY-NAME>"),
        "the % unit must be written as Pct with its display name kept"
    );
}

/// A unit the file cannot spell the way the matrix does is renamed, and the
/// operator has to hear that from the tool before MATLAB shows a different word.
#[test]
fn a_rewritten_unit_name_is_reported() {
    let mut project = crate::mock::sample(None);
    crate::model::apply_generation(&mut project);
    let plan = crate::model::plan_export(&project);
    let (text, report) = arxml(&project, &plan);
    let rows: Vec<&ReportLine> = report
        .lines
        .iter()
        .filter(|line| line.code == "RXA-3206")
        .collect();
    assert!(
        !rows.is_empty(),
        "the sample has units the file cannot spell, so the rewrite must be reported"
    );
    for line in &rows {
        assert_eq!(
            line.severity(),
            model::Severity::Info,
            "a name the schema forces is not a question: {}",
            line.reason
        );
        assert!(
            line.action.is_none(),
            "an Info row must not promise a fix: {}",
            line.reason
        );
    }
    let percent = rows
        .iter()
        .find(|line| line.subject == "Unit %")
        .expect("the % unit must be named by the report");
    assert!(
        percent.reason.contains("Pct") && text.contains("<SHORT-NAME>Pct</SHORT-NAME>"),
        "the row must name the word the file really holds: {}",
        percent.reason
    );
}

/// Two types on one unit still mean one unit in the file, so the rewrite is a
/// fact about that unit and must be stated once.
#[test]
fn one_rewritten_unit_is_reported_once_however_many_types_use_it() {
    let mut project = crate::mock::sample(None);
    crate::model::apply_generation(&mut project);
    assert!(
        project.model.types.len() > 2,
        "the sample must hold several types to share one unit"
    );
    for data_type in project.model.types.iter_mut().take(3) {
        data_type.unit = Some("%".into());
    }
    let plan = crate::model::plan_export(&project);
    let (_, report) = arxml(&project, &plan);
    let rows: Vec<&ReportLine> = report
        .lines
        .iter()
        .filter(|line| line.code == "RXA-3206" && line.subject == "Unit %")
        .collect();
    assert_eq!(
        rows.len(),
        1,
        "three types share the % unit, so the rewrite is one row, not three"
    );
}

/// A symbol is spelled out rather than flattened into underscores, because an
/// underscore is not allowed where a letter is required.
#[test]
fn an_awkward_unit_is_written_as_a_readable_name() {
    assert_eq!(identifier("%"), "Pct");
    assert_eq!(identifier("km/h"), "kmPerH");
    assert_eq!(identifier("°C"), "DegC");
    assert_eq!(identifier("1/s"), "N1PerS");
    assert_eq!(identifier("m."), "m");
    assert_eq!(identifier("---"), "unnamed");
    assert_eq!(identifier(""), "unnamed");
    for unit in ["%", "km/h", "°C", "1/s", "m.", "", "---", "2", "_", "%"] {
        let name = identifier(unit);
        assert!(identifier_ok(&name), "{unit:?} was written as {name:?}");
    }
}

/// Two units that read the same once written down still need two objects, and
/// a package cannot hold two of one name.
#[test]
fn units_that_share_a_written_name_are_numbered() {
    let names = unit_names(["m.", "m*", "m", "Nm"].iter().copied());
    let shorts: Vec<&str> = names.iter().map(|(short, _)| short.as_str()).collect();
    let mut sorted = shorts.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        shorts.len(),
        "two units share one short name: {names:?}"
    );
    assert_eq!(
        shorts,
        ["Nm", "m", "m2", "m3"],
        "each of the three spellings of metre-per-second must get its own name"
    );
}

/// Two units whose short names differ only by case are legal to hold in the
/// matrix but not in one AUTOSAR package: CONSTR_2508 compares `SHORT-NAME`s
/// case-insensitively. The writer must settle the conflict and say so.
#[test]
fn units_that_differ_only_by_case_are_made_unique_and_reported() {
    let mut project = crate::mock::sample(None);
    crate::model::apply_generation(&mut project);
    let plan = crate::model::plan_export(&project);
    let ids: Vec<model::DataTypeId> = plan
        .types
        .iter()
        .map(|item| model::DataTypeId(item.key.id))
        .take(2)
        .collect();
    assert_eq!(
        ids.len(),
        2,
        "the sample must have at least two exported data types"
    );
    for (id, unit) in ids.iter().zip(["bar", "Bar"]) {
        project
            .model
            .types
            .iter_mut()
            .find(|data_type| data_type.id == *id)
            .expect("the planned type")
            .unit = Some(unit.into());
    }
    project.comm.units.clear();
    for (id, short, display) in [(100, "bar", "bar"), (101, "Bar", "Bar")] {
        project.comm.units.push(crate::model::Unit {
            id: crate::model::UnitId(id),
            short_name: short.into(),
            long_name: display.into(),
            display_name: display.into(),
            factor_si_to_unit: 1.0,
            offset_si_to_unit: 0.0,
        });
    }

    let (text, report) = arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    let doc = roxmltree::Document::parse(&text).expect("the export must be well-formed");
    let written: Vec<String> = doc
        .descendants()
        .filter(|node| node.has_tag_name("UNIT"))
        .filter_map(|node| {
            node.children()
                .find(|child| child.has_tag_name("SHORT-NAME"))
                .and_then(|child| child.text())
        })
        .map(str::to_string)
        .collect();
    let mut unique = written.clone();
    unique.sort_by_key(|name| name.to_ascii_lowercase());
    unique.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    assert_eq!(
        unique.len(),
        written.len(),
        "unit short names are not unique case-insensitively: {written:?}"
    );

    let row = report
        .lines
        .iter()
        .find(|line| line.code == "RXA-3214")
        .expect("the case-only conflict must be reported");
    assert_eq!(row.severity(), model::Severity::Warning);
    assert!(
        row.reason.contains("CONSTR_2508"),
        "the report must name the constraint: {}",
        row.reason
    );
    assert!(
        row.reason.to_ascii_lowercase().contains("bar"),
        "the report must name the conflicting units: {}",
        row.reason
    );
}

/// The normal path still writes, so the new stop cannot be a blanket block.
#[test]
fn a_reachable_export_is_still_written() {
    let mut project = crate::mock::sample(None);
    crate::model::apply_generation(&mut project);
    let plan = crate::model::plan_export(&project);
    let (text, report) = arxml(&project, &plan);
    assert!(!text.is_empty(), "a full model must still export");
    assert!(!report.blocked(), "{}", report.headline());
    assert!(
        report.headline().starts_with("Wrote "),
        "{}",
        report.headline()
    );
}

/// Narrowing to one ECU leaves most of the model out of the file, and every one
/// of those objects has to be named as excluded. An object that is in neither
/// list is an omission the operator cannot see.
#[test]
fn every_model_object_is_written_or_listed_as_excluded() {
    let mut project = crate::mock::sample(None);
    crate::model::apply_generation(&mut project);
    project.export_ecus = vec![project.comm.ecus[0].id];

    let plan = crate::model::plan_export(&project);
    let lines = excluded_lines(&project, &plan);
    let accounted = |key: model::Key, name: &str| {
        lines
            .iter()
            .any(|line| line.object == Some(key) || line.reason.contains(name))
    };
    let mut missing: Vec<String> = vec![];
    for element in &project.model.elements {
        let key = model::Key::new(model::Kind::DataElement, element.id);
        if !plan.elements.iter().any(|item| item.key == key) && !accounted(key, &element.name) {
            missing.push(format!("data element {}", element.name));
        }
    }
    for interface in &project.model.interfaces {
        let key = model::Key::new(model::Kind::Interface, interface.id);
        if !plan.interfaces.iter().any(|item| item.key == key) && !accounted(key, &interface.name) {
            missing.push(format!("interface {}", interface.name));
        }
    }
    for data_type in &project.model.types {
        let key = model::Key::new(model::Kind::DataType, data_type.id);
        if !plan.types.iter().any(|item| item.key == key) && !accounted(key, &data_type.name) {
            missing.push(format!("data type {}", data_type.name));
        }
    }
    assert!(
        !plan.elements.is_empty() && plan.elements.len() < project.model.elements.len(),
        "the scenario must write some but not all of the model: {} of {}",
        plan.elements.len(),
        project.model.elements.len()
    );
    assert!(
        missing.is_empty(),
        "objects neither written nor listed as excluded: {missing:?}"
    );
}

/// Binary noise in a computed limit must not reach the file.
#[test]
fn computed_numbers_lose_binary_noise() {
    assert_eq!(number(102.30000000000001), "102.3");
    assert_eq!(number(0.30000000000000004), "0.3");
    assert_eq!(number(1.0), "1");
    assert_eq!(number(-40.0), "-40");
    assert_eq!(number(0.0), "0");
}
