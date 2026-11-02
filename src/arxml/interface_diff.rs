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

use crate::model::{IfModel, Key, Kind};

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

#[derive(Clone, Debug, Serialize)]
pub struct InterfaceDiffEntry {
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

/// Read `SENDER-RECEIVER-INTERFACE` objects and compare them with `model`.
pub fn compare(text: &str, model: &IfModel, file_name: &str) -> Result<InterfaceDiff, String> {
    let file = read_interfaces(text)?;
    if file.is_empty() {
        return Err(
            "The file has no SENDER-RECEIVER-INTERFACE; choose the interface ARXML, not a component or matrix file."
                .into(),
        );
    }
    let model_map: BTreeMap<String, (&crate::model::Interface, BTreeMap<String, Option<String>>)> =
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
                (interface.name.clone(), (interface, elements))
            })
            .collect();

    let mut names: Vec<&String> = model_map.keys().chain(file.keys()).collect();
    names.sort_unstable();
    names.dedup();

    let mut entries = vec![];
    for name in names {
        let model_interface = model_map.get(name);
        let file_elements = file.get(name);
        let (status, key) = match (model_interface, file_elements) {
            (Some(_), Some(_)) => (DiffStatus::Changed, model_interface.map(|(i, _)| *i)),
            (Some(_), None) => (DiffStatus::MissingInFile, model_interface.map(|(i, _)| *i)),
            (None, Some(_)) => (DiffStatus::OnlyInFile, None),
            (None, None) => continue,
        };
        let model_elements = model_interface.map(|(_, elements)| elements);
        let mut element_names: Vec<&String> = model_elements
            .into_iter()
            .flat_map(|elements| elements.keys())
            .chain(
                file_elements
                    .into_iter()
                    .flat_map(|elements| elements.keys()),
            )
            .collect();
        element_names.sort_unstable();
        element_names.dedup();
        let mut elements = vec![];
        for element_name in element_names {
            let model_type = model_elements
                .and_then(|elements| elements.get(element_name))
                .cloned()
                .flatten();
            let file_type = file_elements
                .and_then(|elements| elements.get(element_name))
                .cloned()
                .flatten();
            let element_status = match (&model_type, &file_type) {
                (Some(left), Some(right)) if left == right => ElementStatus::Match,
                (Some(_), Some(_)) => ElementStatus::TypeChanged,
                (Some(_), None) => ElementStatus::MissingInFile,
                (None, Some(_)) => ElementStatus::OnlyInFile,
                (None, None) => continue,
            };
            elements.push(ElementDiff {
                name: element_name.clone(),
                status: element_status,
                model_type,
                file_type,
            });
        }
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
            name: name.clone(),
            key: key.map(|interface| Key::new(Kind::Interface, interface.id)),
            status,
            model_elements: model_elements.map_or(0, |elements| elements.len()),
            file_elements: file_elements.map_or(0, |elements| elements.len()),
            elements,
        });
    }
    entries.sort_by(|left, right| {
        left.status
            .rank()
            .cmp(&right.status.rank())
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
        model_interfaces: model.interfaces.len(),
        file_interfaces: file.len(),
        matching: count(DiffStatus::Match),
        changed: count(DiffStatus::Changed),
        missing: count(DiffStatus::MissingInFile),
        extra: count(DiffStatus::OnlyInFile),
        entries,
    })
}

type FileInterfaces = BTreeMap<String, BTreeMap<String, Option<String>>>;

fn read_interfaces(text: &str) -> Result<FileInterfaces, String> {
    let document = Document::parse(text)
        .map_err(|error| format!("The interface file is not valid XML: {error}"))?;
    let mut interfaces = BTreeMap::new();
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
        interfaces.insert(name, elements);
    }
    Ok(interfaces)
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
        let diff = compare(&text, &project.model, "interfaces.arxml").expect("compare");
        assert_eq!(diff.model_interfaces, project.model.interfaces.len());
        assert_eq!(diff.file_interfaces, project.model.interfaces.len());
        assert_eq!(diff.matching, project.model.interfaces.len());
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
            "/ApplicationDataTypes/ApplDataTypes/EngineSpeed</TYPE-TREF>",
            "/ApplicationDataTypes/ApplDataTypes/EngineSpeedOld</TYPE-TREF>",
        );
        assert_ne!(text, drifted, "the fixture must contain the type reference");
        let diff = compare(&drifted, &project.model, "interfaces.arxml").expect("compare");
        assert_eq!(diff.changed, 1, "{:?}", diff.entries);
        let entry = diff
            .entries
            .iter()
            .find(|entry| entry.status == DiffStatus::Changed)
            .expect("the changed interface");
        let element = entry
            .elements
            .iter()
            .find(|element| element.name == "EngineSpeed")
            .expect("EngineSpeed is an element of the changed interface");
        assert_eq!(element.status, ElementStatus::TypeChanged);
        assert_eq!(element.model_type.as_deref(), Some("EngineSpeed"));
        assert_eq!(element.file_type.as_deref(), Some("EngineSpeedOld"));
    }

    #[test]
    fn a_renamed_interface_is_missing_here_and_extra_there() {
        let (project, text) = exported();
        let drifted = text.replace(
            "<SHORT-NAME>EngineStatus</SHORT-NAME>",
            "<SHORT-NAME>EngineStatusOld</SHORT-NAME>",
        );
        assert_ne!(text, drifted, "the fixture must contain the interface");
        let diff = compare(&drifted, &project.model, "interfaces.arxml").expect("compare");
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
        let error = compare("<AUTOSAR/>", &project.model, "component.arxml").unwrap_err();
        assert!(error.contains("SENDER-RECEIVER-INTERFACE"), "{error}");
    }
}
