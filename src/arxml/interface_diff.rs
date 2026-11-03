//! Compare the generated interface model with an interface ARXML that is
//! already in use, for example the file a System Composer project imported.
//!
//! The comparison is deliberately structural: interface short names, data
//! element names and the last segment of each element's `TYPE-TREF`. That is
//! enough to expose an interface that was renamed, an element added or removed,
//! or a data type swapped after the last export without pretending to merge a
//! foreign model into this one.

use std::collections::BTreeMap;

use roxmltree::{Document, Node};
use serde::Serialize;

use crate::model::{IsignalId, Key, Kind, Project};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum DiffStatus {
    Match,
    Changed,
    MissingInFile,
    OnlyInFile,
}

impl DiffStatus {
    fn rank(self) -> u8 {
        match self {
            Self::Changed => 0,
            Self::MissingInFile => 1,
            Self::OnlyInFile => 2,
            Self::Match => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ElementStatus {
    Match,
    TypeChanged,
    MissingInFile,
    OnlyInFile,
}

impl ElementStatus {
    fn rank(self) -> u8 {
        match self {
            Self::TypeChanged => 0,
            Self::MissingInFile => 1,
            Self::OnlyInFile => 2,
            Self::Match => 3,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ElementDiff {
    pub name: String,
    pub status: ElementStatus,
    pub model_type: Option<String>,
    pub file_type: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum InterfaceKind {
    SenderReceiver,
    ClientServer,
}

#[derive(Clone, Debug, Serialize)]
pub struct InterfaceDiffEntry {
    pub kind: InterfaceKind,
    pub name: String,
    /// Present when the interface exists in the generated model.
    pub key: Option<Key>,
    pub status: DiffStatus,
    pub model_elements: usize,
    pub file_elements: usize,
    pub elements: Vec<ElementDiff>,
}

#[derive(Clone, Debug, Serialize)]
pub struct InterfaceDiff {
    pub file_name: String,
    pub model_interfaces: usize,
    pub file_interfaces: usize,
    pub matching: usize,
    pub changed: usize,
    /// Interfaces in the generated model that the file does not carry.
    pub missing: usize,
    /// Interfaces in the file that the generated model does not carry.
    pub extra: usize,
    pub entries: Vec<InterfaceDiffEntry>,
}

/// Read Sender-Receiver and Client-Server interfaces and compare them with the
/// generated model. Service operation signatures are compared as element types.
pub fn compare(text: &str, project: &Project, file_name: &str) -> Result<InterfaceDiff, String> {
    let (file_sr, file_cs) = read_interfaces(text)?;
    if file_sr.is_empty() && file_cs.is_empty() {
        return Err(
            "The file has no SENDER-RECEIVER-INTERFACE or CLIENT-SERVER-INTERFACE; choose the interface ARXML, not a component or matrix file."
                .into(),
        );
    }
    let model_sr = sender_receiver_map(project);
    let model_cs = service_interface_map(project);

    let mut entries = vec![];
    for (kind, model_map, file_map) in [
        (InterfaceKind::SenderReceiver, &model_sr, &file_sr),
        (InterfaceKind::ClientServer, &model_cs, &file_cs),
    ] {
        let mut names: Vec<&String> = model_map.keys().chain(file_map.keys()).collect();
        names.sort_unstable();
        names.dedup();
        for name in names {
            let model_elements = model_map.get(name);
            let file_elements = file_map.get(name);
            let (status, key) = match (model_elements, file_elements) {
                (Some(_), Some(_)) => (
                    DiffStatus::Changed,
                    (kind == InterfaceKind::SenderReceiver)
                        .then(|| {
                            project
                                .model
                                .interfaces
                                .iter()
                                .find(|interface| interface.name == *name)
                                .map(|interface| Key::new(Kind::Interface, interface.id))
                        })
                        .flatten(),
                ),
                (Some(_), None) => (
                    DiffStatus::MissingInFile,
                    (kind == InterfaceKind::SenderReceiver)
                        .then(|| {
                            project
                                .model
                                .interfaces
                                .iter()
                                .find(|interface| interface.name == *name)
                                .map(|interface| Key::new(Kind::Interface, interface.id))
                        })
                        .flatten(),
                ),
                (None, Some(_)) => (DiffStatus::OnlyInFile, None),
                (None, None) => continue,
            };
            let mut elements = operation_diffs(model_elements, file_elements);
            elements.sort_by(|left, right| {
                left.status
                    .rank()
                    .cmp(&right.status.rank())
                    .then_with(|| left.name.cmp(&right.name))
            });
            let matched = elements
                .iter()
                .all(|element| element.status == ElementStatus::Match);
            let status = match status {
                DiffStatus::Changed if matched => DiffStatus::Match,
                other => other,
            };
            entries.push(InterfaceDiffEntry {
                kind,
                name: name.clone(),
                key,
                status,
                model_elements: model_elements.map_or(0, BTreeMap::len),
                file_elements: file_elements.map_or(0, BTreeMap::len),
                elements,
            });
        }
    }
    entries.sort_by(|left, right| {
        left.status
            .rank()
            .cmp(&right.status.rank())
            .then_with(|| format!("{:?}", left.kind).cmp(&format!("{:?}", right.kind)))
            .then_with(|| left.name.cmp(&right.name))
    });

    let count = |wanted: DiffStatus| {
        entries
            .iter()
            .filter(|entry| entry.status == wanted)
            .count()
    };
    Ok(InterfaceDiff {
        file_name: file_name.to_string(),
        model_interfaces: model_sr.len() + model_cs.len(),
        file_interfaces: file_sr.len() + file_cs.len(),
        matching: count(DiffStatus::Match),
        changed: count(DiffStatus::Changed),
        missing: count(DiffStatus::MissingInFile),
        extra: count(DiffStatus::OnlyInFile),
        entries,
    })
}

fn sender_receiver_map(project: &Project) -> BTreeMap<String, BTreeMap<String, Option<String>>> {
    let model = &project.model;
    model
        .interfaces
        .iter()
        .map(|interface| {
            let elements = interface
                .elements
                .iter()
                .filter_map(|id| model.element(*id))
                .map(|element| {
                    let name = element
                        .data_type
                        .and_then(|id| model.data_type(id))
                        .map(|data_type| data_type.name.clone());
                    (element.name.clone(), name)
                })
                .collect();
            (interface.name.clone(), elements)
        })
        .collect()
}

/// Service methods and field getter/setters become operations. The operation's
/// value is its argument signature, so a type or direction change is drift.
fn service_interface_map(project: &Project) -> BTreeMap<String, BTreeMap<String, Option<String>>> {
    let type_name = |signal: Option<IsignalId>| {
        let signal = signal?;
        project
            .model
            .elements
            .iter()
            .find(|element| element.source_signal == Some(signal))
            .and_then(|element| element.data_type)
            .and_then(|id| project.model.data_type(id))
            .map(|data_type| data_type.name.clone())
    };
    let signature = |arguments: &[(String, Option<IsignalId>, &str)]| {
        arguments
            .iter()
            .map(|(name, signal, direction)| {
                format!(
                    "{direction} {name}:{}",
                    type_name(*signal).unwrap_or_else(|| "?".into())
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    project
        .comm
        .someip_services
        .iter()
        .filter_map(|service| {
            let mut operations = BTreeMap::new();
            for method in &service.methods {
                let arguments = method
                    .arguments
                    .iter()
                    .map(|argument| {
                        (
                            argument.name.clone(),
                            argument.signal,
                            match argument.direction {
                                crate::model::SomeIpArgumentDirection::In => "IN",
                                crate::model::SomeIpArgumentDirection::Out => "OUT",
                                crate::model::SomeIpArgumentDirection::InOut => "INOUT",
                            },
                        )
                    })
                    .collect::<Vec<_>>();
                operations.insert(method.name.clone(), Some(signature(&arguments)));
            }
            for field in &service.fields {
                if field.getter_id.is_some() {
                    operations.insert(
                        format!("Get{}", field.name),
                        Some(signature(&[(field.name.clone(), field.signal, "OUT")])),
                    );
                }
                if field.setter_id.is_some() {
                    operations.insert(
                        format!("Set{}", field.name),
                        Some(signature(&[(field.name.clone(), field.signal, "IN")])),
                    );
                }
            }
            (!operations.is_empty()).then(|| (service.name.clone(), operations))
        })
        .collect()
}

fn operation_diffs(
    model: Option<&BTreeMap<String, Option<String>>>,
    file: Option<&BTreeMap<String, Option<String>>>,
) -> Vec<ElementDiff> {
    let mut names: Vec<&String> = model
        .into_iter()
        .flat_map(|map| map.keys())
        .chain(file.into_iter().flat_map(|map| map.keys()))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
        .into_iter()
        .filter_map(|name| {
            let model_type = model.and_then(|map| map.get(name)).cloned().flatten();
            let file_type = file.and_then(|map| map.get(name)).cloned().flatten();
            let status = match (&model_type, &file_type) {
                (Some(left), Some(right)) if left == right => ElementStatus::Match,
                (Some(_), Some(_)) => ElementStatus::TypeChanged,
                (Some(_), None) => ElementStatus::MissingInFile,
                (None, Some(_)) => ElementStatus::OnlyInFile,
                (None, None) => return None,
            };
            Some(ElementDiff {
                name: name.clone(),
                status,
                model_type,
                file_type,
            })
        })
        .collect()
}

type FileInterfaces = BTreeMap<String, BTreeMap<String, Option<String>>>;

fn read_interfaces(text: &str) -> Result<(FileInterfaces, FileInterfaces), String> {
    let document = Document::parse(text)
        .map_err(|error| format!("The interface file is not valid XML: {error}"))?;
    let mut sender_receiver = BTreeMap::new();
    for node in document
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "SENDER-RECEIVER-INTERFACE")
    {
        let Some(name) = direct_short_name(node) else {
            continue;
        };
        let mut elements = BTreeMap::new();
        for prototype in node
            .descendants()
            .filter(|node| node.is_element() && node.tag_name().name() == "VARIABLE-DATA-PROTOTYPE")
        {
            let Some(element_name) = direct_short_name(prototype) else {
                continue;
            };
            let type_name = prototype
                .descendants()
                .find(|node| node.is_element() && node.tag_name().name() == "TYPE-TREF")
                .and_then(|node| node.text())
                .map(last_segment)
                .filter(|name| !name.is_empty());
            elements.insert(element_name, type_name);
        }
        sender_receiver.insert(name, elements);
    }
    let mut client_server = BTreeMap::new();
    for node in document
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "CLIENT-SERVER-INTERFACE")
    {
        let Some(name) = direct_short_name(node) else {
            continue;
        };
        let mut operations = BTreeMap::new();
        for operation in node
            .descendants()
            .filter(|node| node.is_element() && node.tag_name().name() == "CLIENT-SERVER-OPERATION")
        {
            let Some(operation_name) = direct_short_name(operation) else {
                continue;
            };
            let signature = operation
                .descendants()
                .filter(|node| {
                    node.is_element() && node.tag_name().name() == "ARGUMENT-DATA-PROTOTYPE"
                })
                .filter_map(|argument| {
                    let name = direct_short_name(argument)?;
                    let direction =
                        child_text(argument, "DIRECTION").unwrap_or_else(|| "IN".into());
                    let type_name = argument
                        .descendants()
                        .find(|node| node.is_element() && node.tag_name().name() == "TYPE-TREF")
                        .and_then(|node| node.text())
                        .map(last_segment)
                        .filter(|name| !name.is_empty())
                        .unwrap_or_else(|| "?".into());
                    Some(format!("{direction} {name}:{type_name}"))
                })
                .collect::<Vec<_>>()
                .join("; ");
            operations.insert(operation_name, Some(signature));
        }
        client_server.insert(name, operations);
    }
    Ok((sender_receiver, client_server))
}

fn child_text(node: Node<'_, '_>, tag: &str) -> Option<String> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == tag)
        .and_then(|child| child.text())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn direct_short_name(node: Node<'_, '_>) -> Option<String> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == "SHORT-NAME")
        .and_then(|child| child.text())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn last_segment(path: &str) -> String {
    path.trim()
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{export, mock, model};

    fn exported() -> (model::Project, String) {
        let mut project = mock::sample(Some("VehiclePlatform_Communication.arxml".into()));
        model::apply_generation(&mut project);
        let plan = model::plan_export(&project);
        let (text, report) = export::arxml(&project, &plan);
        assert!(!report.blocked(), "{}", report.headline());
        (project, text)
    }

    #[test]
    fn an_exported_file_is_in_sync_with_the_model() {
        let (project, text) = exported();
        let diff = compare(&text, &project, "interfaces.arxml").expect("compare");
        let expected = project.model.interfaces.len() + project.comm.someip_services.len();
        assert_eq!(diff.model_interfaces, expected);
        assert_eq!(diff.file_interfaces, expected);
        assert_eq!(diff.matching, expected);
        assert_eq!(diff.changed, 0);
        assert_eq!(diff.missing, 0);
        assert_eq!(diff.extra, 0);
        assert!(
            diff.entries
                .iter()
                .all(|entry| entry.status == DiffStatus::Match)
        );
    }

    #[test]
    fn a_changed_type_reference_is_reported_for_its_element_and_interface() {
        let (project, text) = exported();
        let drifted = text.replace(
            "/ApplicationDataTypes/ApplDataTypes/BrakeSwitch</TYPE-TREF>",
            "/ApplicationDataTypes/ApplDataTypes/BrakeSwitchOld</TYPE-TREF>",
        );
        assert_ne!(text, drifted, "the fixture must contain the type reference");
        let diff = compare(&drifted, &project, "interfaces.arxml").expect("compare");
        assert_eq!(diff.changed, 1, "{:?}", diff.entries);
        let entry = diff
            .entries
            .iter()
            .find(|entry| entry.status == DiffStatus::Changed)
            .expect("the changed interface");
        let element = entry
            .elements
            .iter()
            .find(|element| element.name == "BrakeSwitch")
            .expect("BrakeSwitch is an element of the changed interface");
        assert_eq!(element.status, ElementStatus::TypeChanged);
        assert_eq!(element.model_type.as_deref(), Some("BrakeSwitch"));
        assert_eq!(element.file_type.as_deref(), Some("BrakeSwitchOld"));
    }

    #[test]
    fn a_renamed_interface_is_missing_here_and_extra_there() {
        let (project, text) = exported();
        let drifted = text.replace(
            "<SHORT-NAME>EngineStatus</SHORT-NAME>",
            "<SHORT-NAME>EngineStatusOld</SHORT-NAME>",
        );
        assert_ne!(text, drifted, "the fixture must contain the interface");
        let diff = compare(&drifted, &project, "interfaces.arxml").expect("compare");
        assert_eq!(diff.missing, 1);
        assert_eq!(diff.extra, 1);
        let missing = diff
            .entries
            .iter()
            .find(|entry| entry.status == DiffStatus::MissingInFile)
            .expect("the generated interface");
        assert_eq!(missing.name, "EngineStatus");
        let extra = diff
            .entries
            .iter()
            .find(|entry| entry.status == DiffStatus::OnlyInFile)
            .expect("the file's interface");
        assert_eq!(extra.name, "EngineStatusOld");
    }

    #[test]
    fn a_file_without_interfaces_is_refused() {
        let (project, _) = exported();
        let error = compare("<AUTOSAR/>", &project, "component.arxml").unwrap_err();
        assert!(error.contains("SENDER-RECEIVER-INTERFACE"), "{error}");
    }

    /// Client-Server interfaces take part in the same drift check; a renamed
    /// service interface is missing here and extra in the file.
    #[test]
    fn a_renamed_service_interface_is_reported() {
        let (project, text) = exported();
        let drifted = text.replace(
            "<SHORT-NAME>CameraService</SHORT-NAME>",
            "<SHORT-NAME>CameraServiceOld</SHORT-NAME>",
        );
        assert_ne!(text, drifted, "the fixture must contain the service");
        let diff = compare(&drifted, &project, "interfaces.arxml").expect("compare");
        let missing = diff
            .entries
            .iter()
            .find(|entry| entry.status == DiffStatus::MissingInFile)
            .expect("the generated service");
        assert_eq!(missing.kind, InterfaceKind::ClientServer);
        assert_eq!(missing.name, "CameraService");
        let extra = diff
            .entries
            .iter()
            .find(|entry| entry.status == DiffStatus::OnlyInFile)
            .expect("the file's service");
        assert_eq!(extra.kind, InterfaceKind::ClientServer);
        assert_eq!(extra.name, "CameraServiceOld");
    }
}
