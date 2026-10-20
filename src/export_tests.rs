//! Tests for the ARXML writer: the file must be self-consistent, and anything
//! that would make it incomplete must stop the write and be reported.

use crate::export;
use crate::model::ReportKind;
use crate::{arxml, mock, model};

fn generated() -> model::Project {
    let mut project = mock::sample(Some("VehiclePlatform_Communication.arxml".into()));
    model::apply_generation(&mut project);
    project
}

/// A matrix that never wrote sender/receiver must still export: the target-ECU filter
/// cannot reach those PDUs, and interfaces are grouped by frame anyway. This is the
/// real <redacted-network> matrix's shape — 52 PDUs, no OUT group, no I-SIGNAL-PORT.
#[test]
fn a_pdu_with_no_sender_or_receiver_is_exported_whatever_ecus_are_ticked() {
    let mut project = generated();
    for pdu in &mut project.comm.pdus {
        pdu.sender = u32::MAX;
        pdu.senders.clear();
        pdu.receivers.clear();
    }
    let ecu = project.comm.ecus[0].id;
    project.export_ecus = vec![ecu];

    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(
        !text.is_empty(),
        "a matrix without senders must still write: {}",
        report.headline()
    );
    assert!(!report.blocked(), "{}", report.headline());
    assert_eq!(
        plan.elements.len(),
        project.model.elements.len(),
        "every element must be written when no PDU belongs to an ECU"
    );
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3207" && line.severity() == model::Severity::Info),
        "the report must say why the file is wider than the ECU selection"
    );
}

/// The software component is built in Simulink System Composer, not here. The
/// exported file supplies the interfaces, types and mapping set that binding
/// needs; a component of its own would take that decision away from the user.
#[test]
fn the_export_leaves_the_application_component_to_system_composer() {
    let project = generated();
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    for tag in [
        "<APPLICATION-SW-COMPONENT-TYPE",
        "<P-PORT-PROTOTYPE",
        "<R-PORT-PROTOTYPE",
        "<SWC-INTERNAL-BEHAVIOR",
    ] {
        assert!(
            !text.contains(tag),
            "the export must not define {tag}; the component is built in System Composer"
        );
    }
    let row = report
        .lines
        .iter()
        .find(|line| line.code == "RXA-3212")
        .expect("the report must say the file holds no application component");
    assert_eq!(row.severity(), model::Severity::Info);
    assert!(
        row.reason.contains("Simulink System Composer"),
        "the row must say where the component is built: {}",
        row.reason
    );
    assert!(
        row.reason
            .contains("DataTypeMappings/RoxyDataTypeMappings"),
        "with scaled types the row must name the mapping set the component has to reference: {}",
        row.reason
    );
}

/// A component built in System Composer can only map an application type that
/// has a `DATA-TYPE-MAP`; MATLAB fails code generation otherwise. Every
/// application type this file writes has to be reachable from the mapping set.
#[test]
fn every_application_type_written_is_reachable_from_the_mapping_set() {
    let project = generated();
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    let base = project.rules.package.trim_end_matches('/');
    let mut application_types: Vec<String> = vec![];
    for chunk in text.split("<APPLICATION-PRIMITIVE-DATA-TYPE>").skip(1) {
        let name = chunk
            .split("<SHORT-NAME>")
            .nth(1)
            .and_then(|rest| rest.split("</SHORT-NAME>").next())
            .expect("every application type has a short name");
        application_types.push(name.to_string());
    }
    assert!(
        !application_types.is_empty(),
        "the sample must exercise scaled application types, or this proves nothing"
    );
    assert_eq!(
        plan.mappings,
        application_types.len(),
        "the preview must count exactly the application types the file maps"
    );
    for name in &application_types {
        let path = format!("{base}/ApplDataTypes/{name}");
        assert!(
            text.contains(&format!(
                "<APPLICATION-DATA-TYPE-REF DEST=\"APPLICATION-PRIMITIVE-DATA-TYPE\">{path}</APPLICATION-DATA-TYPE-REF>"
            )),
            "application type {path} has no DATA-TYPE-MAP"
        );
    }
    assert_eq!(
        text.matches("<DATA-TYPE-MAP>").count(),
        application_types.len(),
        "a mapping that names no application type would be dead weight"
    );
}

/// A model whose types all fit an implementation type needs no mapping set, and
/// the report must say that instead of naming a path that the file does not hold.
#[test]
fn a_model_without_application_types_plans_no_mapping() {
    let mut project = generated();
    for data_type in &mut project.model.types {
        data_type.factor = None;
        data_type.offset = None;
        data_type.values.clear();
    }
    let plan = model::plan_export(&project);
    assert_eq!(plan.mappings, 0);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        !text.contains("<DATA-TYPE-MAPPING-SET>"),
        "no application type means no mapping set"
    );
    let row = report
        .lines
        .iter()
        .find(|line| line.code == "RXA-3212")
        .expect("the report must still say the file holds no component");
    assert!(
        row.reason.contains("No data type mapping is needed"),
        "the report must not name a mapping set that was not written: {}",
        row.reason
    );
}

/// A data element's type reference has to take the form the inspector promises:
/// a scaled type is an application type with a map, an enum or unit-only type
/// is a local implementation type with a compu method, and a plain type points
/// straight at the platform. All three forms must be in the sample, or the
/// check proves nothing.
#[test]
fn each_types_export_form_matches_the_written_file() {
    let project = generated();
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    let base = project.rules.package.trim_end_matches('/');
    let mut seen = [0usize; 3];
    for item in &plan.types {
        let Some(data_type) = project.model.data_type(item.key.id) else {
            continue;
        };
        let element = project
            .model
            .elements
            .iter()
            .find(|element| {
                element.data_type == Some(data_type.id)
                    && plan.elements.iter().any(|item| item.key.id == element.id)
            })
            .expect("every planned type is used by a planned element");
        let element_name = export::identifier(&element.name);
        let block = text
            .split("<VARIABLE-DATA-PROTOTYPE>")
            .skip(1)
            .find(|block| block.contains(&format!("<SHORT-NAME>{element_name}</SHORT-NAME>")))
            .unwrap_or_else(|| panic!("data element {element_name}"));
        let written_type = export::identifier(&data_type.name);
        match data_type.export_form() {
            model::ExportForm::ApplicationWithMapping => {
                let path = format!("{base}/ApplDataTypes/{written_type}");
                assert!(
                    block.contains(&format!(
                        "<TYPE-TREF DEST=\"APPLICATION-PRIMITIVE-DATA-TYPE\">{path}</TYPE-TREF>"
                    )),
                    "{} must be an application type: {block}",
                    data_type.name
                );
                assert!(
                    text.contains(&format!(
                        "<APPLICATION-DATA-TYPE-REF DEST=\"APPLICATION-PRIMITIVE-DATA-TYPE\">{path}</APPLICATION-DATA-TYPE-REF>"
                    )),
                    "{} has no DATA-TYPE-MAP though the inspector promises one",
                    data_type.name
                );
                seen[0] += 1;
            }
            model::ExportForm::ImplementationWithCompu => {
                let path = format!("{base}/ImplementationDataTypes/{written_type}");
                assert!(
                    block.contains(&format!(
                        "<TYPE-TREF DEST=\"IMPLEMENTATION-DATA-TYPE\">{path}</TYPE-TREF>"
                    )),
                    "{} must be a local implementation type: {block}",
                    data_type.name
                );
                assert!(
                    !text.contains(&format!("{base}/ApplDataTypes/{written_type}")),
                    "{} is an implementation type, not an application type",
                    data_type.name
                );
                seen[1] += 1;
            }
            model::ExportForm::PlatformImplementation => {
                let base_name = export::identifier(&data_type.impl_type);
                let path = format!("/AUTOSAR_Platform/ImplementationDataTypes/{base_name}");
                assert!(
                    block.contains(&format!(
                        "<TYPE-TREF DEST=\"IMPLEMENTATION-DATA-TYPE\">{path}</TYPE-TREF>"
                    )),
                    "{} must point straight at the platform type: {block}",
                    data_type.name
                );
                assert!(
                    !text.contains(&format!("{base}/ImplementationDataTypes/{written_type}</TYPE-TREF>")),
                    "{} needs no local implementation type",
                    data_type.name
                );
                seen[2] += 1;
            }
        }
    }
    assert!(
        seen.iter().all(|count| *count > 0),
        "the sample must exercise all three export forms, got {seen:?}"
    );
}

/// The one `DATA-CONSTR` a short name belongs to.
fn data_constr<'a>(text: &'a str, short: &str) -> &'a str {
    text.split("<DATA-CONSTR>")
        .skip(1)
        .find(|chunk| chunk.contains(&format!("<SHORT-NAME>{short}</SHORT-NAME>")))
        .unwrap_or_else(|| panic!("no data constraint named {short}"))
}

/// A scaled type used by at least two signals, preferring one that states a
/// unit, so the range and unit assertions exercise both branches.
fn application_type_with_signals(
    project: &model::Project,
) -> (u32, String, Option<String>, Vec<u32>) {
    let mut fallback = None;
    for data_type in project
        .model
        .types
        .iter()
        .filter(|data_type| {
            data_type.export_form() == model::ExportForm::ApplicationWithMapping
                && !data_type.needs_review
        })
    {
        let mut signals: Vec<u32> = vec![];
        for element in &project.model.elements {
            if element.data_type == Some(data_type.id)
                && let Some(signal) = element.source_signal
                && !signals.contains(&signal)
            {
                signals.push(signal);
            }
        }
        if signals.len() < 2 {
            continue;
        }
        let entry = (
            data_type.id,
            data_type.name.clone(),
            data_type.unit.clone(),
            signals,
        );
        if data_type.unit.is_some() {
            return entry;
        }
        if fallback.is_none() {
            fallback = Some(entry);
        }
    }
    fallback.expect("the sample has a scaled type used by at least two signals")
}

/// A stated physical range belongs in the type's `DATA-CONSTR`, together with
/// the unit; this is the constraint a System Composer model can use for range
/// checks. The physical values must not be scaled a second time.
#[test]
fn a_stated_physical_range_becomes_the_data_constraint() {
    let mut project = generated();
    let (_, name, unit, signals) = application_type_with_signals(&project);
    assert!(!signals.is_empty(), "the sample type must have signals");
    for id in &signals {
        let signal = project.comm.signal_mut(*id).expect("signal");
        signal.min = -40.0;
        signal.max = 85.0;
    }
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    let dc = data_constr(&text, &export::identifier(&name));
    assert!(
        dc.contains("<LOWER-LIMIT INTERVAL-TYPE=\"CLOSED\">-40</LOWER-LIMIT>"),
        "the physical lower limit must be written as stated: {dc}"
    );
    assert!(
        dc.contains("<UPPER-LIMIT INTERVAL-TYPE=\"CLOSED\">85</UPPER-LIMIT>"),
        "the physical upper limit must be written as stated: {dc}"
    );
    assert!(
        !dc.contains("-INF") && !dc.contains(">INF<"),
        "a stated range must not stay open: {dc}"
    );
    if let Some(unit) = unit {
        let doc = roxmltree::Document::parse(&text).expect("export");
        let short = doc
            .descendants()
            .filter(|node| node.has_tag_name("UNIT"))
            .find(|node| {
                node.children().any(|child| {
                    child.has_tag_name("DISPLAY-NAME") && child.text() == Some(unit.as_str())
                })
            })
            .and_then(|node| node.children().find(|child| child.has_tag_name("SHORT-NAME")))
            .and_then(|node| node.text())
            .expect("the unit the type references is written");
        let path = format!(
            "{}/Units/{short}",
            project.rules.package.trim_end_matches('/')
        );
        assert!(
            dc.contains(&format!("<UNIT-REF DEST=\"UNIT\">{path}</UNIT-REF>")),
            "the constraint must state the unit: {dc}"
        );
    }
}

/// One signal without a stated range leaves the whole type open. Taking the
/// bound from its siblings would be a claim the matrix never made.
#[test]
fn an_unstated_range_keeps_the_data_constraint_open() {
    let mut project = generated();
    let (_, name, _, signals) = application_type_with_signals(&project);
    assert!(
        signals.len() >= 2,
        "the sample type must be shared to prove the mixed case"
    );
    for (index, id) in signals.iter().enumerate() {
        let signal = project.comm.signal_mut(*id).expect("signal");
        if index == 0 {
            signal.min = 0.0;
            signal.max = 100.0;
        } else {
            signal.min = 0.0;
            signal.max = 0.0;
        }
    }
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    let dc = data_constr(&text, &export::identifier(&name));
    assert!(
        dc.contains("<LOWER-LIMIT>-INF</LOWER-LIMIT>"),
        "an unstated range must stay open: {dc}"
    );
    assert!(
        dc.contains("<UPPER-LIMIT>INF</UPPER-LIMIT>"),
        "an unstated range must stay open: {dc}"
    );
}

/// An invalid rule input is refused by generation, but a model generated under
/// the old rules could otherwise still be exported with the bad path in every
/// reference. The export has to stop at the rule, not at the XML.
#[test]
fn invalid_rule_inputs_stop_the_export() {
    let mut project = generated();
    project.rules.package = "/ApplicationDataTypes/_".into();
    project.rules.interface_prefix = "_".into();
    let plan = model::plan_export(&project);
    assert!(
        plan.is_blocked() && plan.blockers.iter().any(|line| line.code == "RXA-2206"),
        "the preview must show the invalid rule before the export is tried: {:?}",
        plan.blockers
            .iter()
            .map(|line| line.code.as_str())
            .collect::<Vec<_>>()
    );
    let (text, report) = export::arxml(&project, &plan);
    assert!(
        text.is_empty(),
        "an invalid rule must not be written into a file: {text}"
    );
    assert!(report.blocked(), "{}", report.headline());
    assert!(
        report.headline().contains("rule input is invalid"),
        "the headline must blame the rule, not references: {}",
        report.headline()
    );
    let codes: Vec<&str> = report
        .lines
        .iter()
        .filter(|line| line.kind == ReportKind::Blocked)
        .map(|line| line.code.as_str())
        .collect();
    assert_eq!(
        codes,
        vec!["RXA-2206", "RXA-2206"],
        "each invalid input must be its own row"
    );
    assert!(
        report.lines.iter().all(|line| line.action.is_some()),
        "a refused export must say what to fix"
    );
    assert_eq!(
        report.interfaces + report.elements + report.types,
        0,
        "nothing was written"
    );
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
    assert!(
        text.contains("TEXTTABLE"),
        "the sample states text tables, so the exported file must carry them"
    );
    let maps = text.matches("<DATA-TYPE-MAP>").count();
    let application_types = project
        .model
        .types
        .iter()
        .filter(|data_type| {
            data_type.values.is_empty()
                && (data_type.factor.is_some() || data_type.offset.is_some())
        })
        .count();
    assert_eq!(
        maps, application_types,
        "only a scaled type needs an application type and a map to an implementation type"
    );
    let element = |name: &str| {
        text.split("<VARIABLE-DATA-PROTOTYPE>")
            .skip(1)
            .find(|block| block.contains(&format!("<SHORT-NAME>{name}</SHORT-NAME>")))
            .unwrap_or_else(|| panic!("the data element {name}"))
    };
    assert!(
        element("BrakeSwitch").contains("DEST=\"IMPLEMENTATION-DATA-TYPE\""),
        "an unscaled signal is an implementation type, so Simulink needs no mapping for it"
    );
    assert!(
        element("EngineSpeed").contains("DEST=\"IMPLEMENTATION-DATA-TYPE\""),
        "a unit alone is carried by an implementation type with a compu method"
    );
    assert!(
        element("EngineTemperature").contains("DEST=\"APPLICATION-PRIMITIVE-DATA-TYPE\""),
        "a scaled signal stays an application type with a mapping"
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
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3210" && line.severity() == model::Severity::Info),
        "a rewritten source name must be reported as Info, not as a warning"
    );
    assert_eq!(export::check_references(&text), Vec::<String>::new());
}

/// A source name with a space, a slash or a leading digit is not an ARXML
/// identifier. The writer fixes it and says so at Info level; the file must not
/// carry the unsuitable spelling.
#[test]
fn unsuitable_source_names_are_fixed_and_reported_as_info() {
    let mut project = generated();
    let interface_id = project.model.interfaces[0].id;
    project.model.interfaces[0].name = "If A/B".into();
    let element = project
        .model
        .elements
        .iter_mut()
        .find(|element| element.interface_id == interface_id)
        .expect("the first interface has a data element");
    element.name = "1Speed".into();
    project.model.types[0].name = "uint8 mph".into();

    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        report
            .lines
            .iter()
            .filter(|line| line.code == "RXA-3210")
            .all(|line| line.severity() == model::Severity::Info),
        "source-name rewrites must be Info, not Warning: {:?}",
        report
            .lines
            .iter()
            .filter(|line| line.code == "RXA-3210")
            .map(|line| line.reason.clone())
            .collect::<Vec<_>>()
    );
    assert!(text.contains("<SHORT-NAME>IfAPerB</SHORT-NAME>"));
    assert!(text.contains("<SHORT-NAME>N1Speed</SHORT-NAME>"));
    assert!(!text.contains("If A/B"));
    assert!(!text.contains("<SHORT-NAME>1Speed</SHORT-NAME>"));
    assert_eq!(export::check_references(&text), Vec::<String>::new());
}

/// AUTOSAR compares SHORT-NAME uniqueness case-insensitively. Two interfaces
/// named `Status` and `status` must not both reach the same package unchanged.
#[test]
fn names_that_differ_only_by_case_are_made_unique() {
    let mut project = generated();
    project.model.interfaces[0].name = "Status".into();
    project.model.interfaces[1].name = "status".into();
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3210" && line.severity() == model::Severity::Info),
        "the case-only collision must be reported as Info"
    );
    assert!(text.contains("<SHORT-NAME>Status</SHORT-NAME>"));
    assert!(
        text.contains("<SHORT-NAME>status2</SHORT-NAME>"),
        "the second interface must get a case-insensitively unique name"
    );
    assert_eq!(export::check_references(&text), Vec::<String>::new());
}

#[test]
fn the_export_says_what_was_left_out() {
    let mut project = generated();
    project.export_ecus = vec![project.comm.ecus[0].id];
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
        "a narrower ECU scope leaves matrix objects out, so the export must say so"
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

/// The one `COMPU-METHOD` a short name belongs to, so an assertion cannot be
/// satisfied by some other type's method in the same file.
fn compu_method<'a>(text: &'a str, short: &str) -> &'a str {
    text.split("<COMPU-METHOD>")
        .skip(1)
        .find(|chunk| chunk.contains(&format!("<SHORT-NAME>{short}</SHORT-NAME>")))
        .unwrap_or_else(|| panic!("no compu method named {short}"))
}

fn enumerate(project: &mut model::Project, name: &str, table: &[(i64, &str)]) {
    let signal = project
        .comm
        .signals
        .iter_mut()
        .find(|signal| signal.name == name)
        .unwrap_or_else(|| panic!("signal {name}"));
    signal.values = table
        .iter()
        .map(|(value, text)| (*value, (*text).to_string()))
        .collect();
}

/// A text table is a meaning the matrix stated. The exported application type
/// must carry it as a `TEXTTABLE` compu method, with one closed scale per value.
#[test]
fn preserving_signal_width_emits_a_nonstandard_base_type() {
    let mut project = generated();
    project.rules.preserve_signal_width = true;
    model::apply_generation(&mut project);

    let data_type = project
        .model
        .types
        .iter()
        .find(|data_type| data_type.impl_type == "uint3")
        .expect("the 3-bit signal keeps a 3-bit base type");
    assert_eq!(data_type.size_bits, 3);

    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    assert!(
        text.contains("<SHORT-NAME>uint3</SHORT-NAME>"),
        "the custom base type must be written"
    );
    assert!(
        text.contains("<BASE-TYPE-SIZE>3</BASE-TYPE-SIZE>"),
        "the base type must keep the exact 3-bit size"
    );
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3211" && line.severity() == model::Severity::Info),
        "the optional non-standard width must be reported as Info"
    );
    assert_eq!(export::check_references(&text), Vec::<String>::new());
}

#[test]
fn a_text_table_becomes_an_enumerated_type() {
    let mut project = generated();
    for signal in &mut project.comm.signals {
        signal.values.clear();
    }
    enumerate(
        &mut project,
        "GearPosition",
        &[(0, "Park"), (1, "Reverse"), (2, "Neutral"), (3, "Drive")],
    );
    model::apply_generation(&mut project);

    let data_type = project
        .model
        .types
        .iter()
        .find(|data_type| !data_type.values.is_empty())
        .expect("the enumerated type");
    assert_eq!(
        data_type.category,
        model::TypeCategory::Implementation,
        "an enum is written as an implementation type with a text table"
    );
    assert_eq!(
        data_type.name, "uint8GearPosition",
        "an enumerated type needs a name of its own, not the bare base type"
    );
    assert_eq!(data_type.values.len(), 4);

    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    assert_eq!(export::check_references(&text), Vec::<String>::new());

    let method = compu_method(&text, "uint8GearPosition");
    assert!(method.contains("<CATEGORY>TEXTTABLE</CATEGORY>"));
    assert!(
        !method.contains("COMPU-RATIONAL-COEFFS"),
        "a text table is not a scale: {method}"
    );
    assert_eq!(method.matches("<COMPU-SCALE>").count(), 4);
    for (value, word) in [(0, "Park"), (1, "Reverse"), (2, "Neutral"), (3, "Drive")] {
        assert!(
            method.contains(&format!("<LOWER-LIMIT>{value}</LOWER-LIMIT>"))
                && method.contains(&format!("<UPPER-LIMIT>{value}</UPPER-LIMIT>")),
            "value {value} must cover exactly one raw code"
        );
        assert!(method.contains(&format!("<VT>{word}</VT>")));
        assert!(
            method.contains(&format!("<SYMBOL>{word}</SYMBOL>")),
            "a scale needs a symbol MATLAB can read"
        );
    }
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.code == "RXA-3208" && line.severity() == model::Severity::Info),
        "the log must say the table was written"
    );
    let element = text
        .split("<VARIABLE-DATA-PROTOTYPE>")
        .skip(1)
        .find(|block| block.contains("<SHORT-NAME>GearPosition</SHORT-NAME>"))
        .expect("the GearPosition element");
    assert!(
        element.contains("DEST=\"IMPLEMENTATION-DATA-TYPE\""),
        "an enum element points directly at an implementation type"
    );
    assert!(
        text.contains("/ImplementationDataTypes/uint8GearPosition"),
        "the enum implementation type must exist"
    );
    assert!(
        !text.contains("/ApplDataTypes/uint8GearPosition"),
        "an enum must not create an application type that needs a mapping"
    );
    assert!(
        !report.lines.iter().any(|line| line.code == "RXA-3209"),
        "a plain text table has no scaling to lose"
    );
}

/// A text table and a scaling are written together as an application type with
/// a SCALE_LINEAR_AND_TEXTTABLE compu method and a data type mapping.
#[test]
fn a_text_table_and_a_scaling_are_written_together() {
    let mut project = generated();
    enumerate(&mut project, "GearPosition", &[(0, "Off"), (1, "On")]);
    let signal = project
        .comm
        .signals
        .iter_mut()
        .find(|signal| signal.name == "GearPosition")
        .expect("the signal");
    signal.factor = 2.0;
    signal.offset = 1.0;
    model::apply_generation(&mut project);

    let data_type = project
        .model
        .types
        .iter()
        .find(|data_type| {
            data_type.values.len() == 2 && data_type.name.contains("GearPosition")
        })
        .expect("the combined data type");
    assert_eq!(
        data_type.export_form(),
        model::ExportForm::ApplicationWithMapping,
        "a scaled enum needs an application type and a mapping"
    );

    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    assert!(!report.blocked(), "{}", report.headline());
    assert_eq!(export::check_references(&text), Vec::<String>::new());
    let method = compu_method(&text, "uint8GearPosition");
    assert!(
        method.contains("<CATEGORY>SCALE_LINEAR_AND_TEXTTABLE</CATEGORY>"),
        "{method}"
    );
    assert!(method.contains("<COMPU-RATIONAL-COEFFS>"), "{method}");
    assert!(method.contains("<VT>Off</VT>"), "{method}");
    assert!(
        !report.lines.iter().any(|line| line.code == "RXA-3209"),
        "the combined method keeps both meanings"
    );
    let element = text
        .split("<VARIABLE-DATA-PROTOTYPE>")
        .skip(1)
        .find(|block| block.contains("<SHORT-NAME>GearPosition</SHORT-NAME>"))
        .expect("the GearPosition element");
    assert!(
        element.contains("DEST=\"APPLICATION-PRIMITIVE-DATA-TYPE\""),
        "a scaled enum element points at the application type"
    );
    assert!(
        text.contains("<DATA-TYPE-MAP>")
            && text.contains("<SHORT-NAME>RoxyDataTypeMappings</SHORT-NAME>"),
        "the application type needs a data type mapping"
    );
}

/// MATLAB takes a scale's symbol from SYMBOL, else from a VT that is a C
/// identifier, else SHORT-LABEL — and rejects the whole file when none of them
/// exists. Chinese matrix texts are not identifiers, so every scale must state
/// one while VT keeps the original words.
#[test]
fn a_text_table_scale_states_a_symbol_even_when_the_text_is_not_an_identifier() {
    let mut project = generated();
    enumerate(
        &mut project,
        "GearPosition",
        &[(0, "空挡"), (1, "空挡"), (2, "0 = Drive"), (-1, "倒挡")],
    );
    model::apply_generation(&mut project);
    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    let method = compu_method(&text, "uint8GearPosition");

    assert!(method.contains("<SYMBOL>Value0</SYMBOL>"));
    assert!(
        method.contains("<SYMBOL>Value1</SYMBOL>"),
        "the same text on a different raw code still needs its own symbol"
    );
    assert!(method.contains("<SYMBOL>Valuem1</SYMBOL>"));
    assert!(method.contains("<SYMBOL>N0Drive</SYMBOL>"));
    assert!(
        method.contains("<VT>空挡</VT>") && method.contains("<VT>0 = Drive</VT>"),
        "the matrix text must survive even when the symbol is derived"
    );
    assert_eq!(
        method.matches("<SYMBOL>").count(),
        method.matches("<COMPU-SCALE>").count(),
        "every scale needs exactly one symbol"
    );
}

/// Type identity has to include the text table: two signals on the same base
/// type with different tables are two enumerations, not one type.
#[test]
fn signals_with_different_text_tables_get_their_own_types() {
    let mut project = generated();
    for signal in &mut project.comm.signals {
        signal.values.clear();
    }
    enumerate(&mut project, "GearPosition", &[(0, "Park"), (1, "Drive")]);
    enumerate(
        &mut project,
        "TransmissionMode",
        &[(0, "Normal"), (1, "Sport")],
    );
    model::apply_generation(&mut project);

    let enums = project
        .model
        .types
        .iter()
        .filter(|data_type| !data_type.values.is_empty())
        .count();
    assert_eq!(enums, 2, "different tables must not collapse onto one type");

    let plan = model::plan_export(&project);
    let (text, report) = export::arxml(&project, &plan);
    assert!(!text.is_empty(), "{}", report.headline());
    assert_eq!(
        text.matches("<CATEGORY>TEXTTABLE</CATEGORY>").count(),
        2,
        "each enumeration needs its own compu method"
    );
}
