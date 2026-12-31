//! Full System Description and target-ECU System Extract writer.
//!
//! It combines the software/dictionary System packages from `domain_export`
//! with the communication System packages from `matrix_write` into one
//! self-contained ARXML document. For an ECU extract, SWC architecture,
//! behavior, deployments and system mappings are reduced to the closure of the
//! target ECU's deployed prototypes/components; unrelated ECUs, components,
//! deployments and mappings are omitted with explicit notes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use roxmltree::Node;

use crate::export::{check_references, escape, identifier};
use crate::model::dictionary::{DictionaryState, DictionaryTypeRef};
use crate::model::mapping::MappingState;
use crate::model::software::{SoftwareState, SwComponentTypeRef, SwcPortOwner};
use crate::model::{
    DictionaryTypeId, EcuId, Project, ProjectDomains, ReportKind, ReportLine,
    SwComponentPrototypeId, SwCompositionId, SwcComponentId, SwcPortId,
};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SystemExportReport {
    pub stamp: String,
    pub path: Option<String>,
    pub system_name: String,
    pub target_ecu: Option<String>,
    pub components: usize,
    pub compositions: usize,
    pub deployments: usize,
    pub mappings: usize,
    pub lines: Vec<ReportLine>,
}

impl SystemExportReport {
    pub fn headline(&self) -> String {
        if let Some(line) = self
            .lines
            .iter()
            .find(|line| line.kind == ReportKind::Blocked)
        {
            return format!(
                "Export stopped: {} {}. Nothing was written.",
                line.code, line.reason
            );
        }
        let scope = self
            .target_ecu
            .as_ref()
            .map(|ecu| format!(" for ECU {ecu}"))
            .unwrap_or_default();
        format!(
            "Wrote System Description{scope} with {} component(s), {} composition(s), {} deployment(s) and {} mapping(s)",
            self.components, self.compositions, self.deployments, self.mappings
        )
    }

    pub fn blocked(&self) -> bool {
        self.lines
            .iter()
            .any(|line| line.kind == ReportKind::Blocked)
    }
}

pub fn default_name(project: &str) -> String {
    format!("{}_System.arxml", identifier(project))
}

pub fn default_extract_name(project: &str, ecu: &str) -> String {
    format!(
        "{}_{}_SystemExtract.arxml",
        identifier(project),
        identifier(ecu)
    )
}

pub fn arxml(project: &Project) -> (String, SystemExportReport) {
    build(project, None)
}

pub fn ecu_extract(project: &Project, ecu: EcuId) -> (String, SystemExportReport) {
    build(project, Some(ecu))
}

fn build(project: &Project, target: Option<EcuId>) -> (String, SystemExportReport) {
    let mut lines = vec![];
    let system_name = system_export_name(&project.name);
    let mut target_name = None;
    let scoped_project;
    let export_project: &Project = match target {
        Some(ecu) => {
            let Some(ecu_item) = project.comm.ecu(ecu) else {
                lines.push(ReportLine::new(
                    ReportKind::Blocked,
                    "RXA-4300",
                    None,
                    "ECU Extract",
                    format!("ECU #{} is not in the communication matrix.", ecu.get()),
                ));
                return empty_report(&system_name, None, lines);
            };
            target_name = Some(ecu_item.name.clone());
            let mut comm_scoped = crate::scope::for_ecu(project, ecu);
            let (domains, notes) = filter_domains(project, ecu, &comm_scoped);
            comm_scoped.domains = domains;
            for note in notes {
                lines.push(ReportLine::new(
                    ReportKind::Note,
                    "RXA-4301",
                    None,
                    "ECU Extract scope",
                    note,
                ));
            }
            scoped_project = comm_scoped;
            &scoped_project
        }
        None => project,
    };
    let check_wiring = target.is_none();
    let (domain_text, domain_report) =
        crate::domain_export::arxml_fragment(export_project, check_wiring);
    for line in domain_report
        .lines
        .iter()
        .filter(|line| line.kind != ReportKind::Created)
    {
        lines.push(line.clone());
    }
    if !domain_report.blocked() && domain_text.is_empty() {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-4300",
            None,
            "System Description",
            "The software/dictionary part produced no ARXML.",
        ));
    }
    let (matrix_text, matrix_report) = crate::matrix_write::arxml(export_project);
    for line in matrix_report
        .lines
        .iter()
        .filter(|line| line.kind != ReportKind::Created)
    {
        lines.push(line.clone());
    }
    if !matrix_report.blocked() && matrix_text.is_empty() && !export_project.comm.ecus.is_empty() {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-4300",
            None,
            "System Description",
            "The communication matrix part produced no ARXML.",
        ));
    }
    if lines.iter().any(|line| line.kind == ReportKind::Blocked)
        || (domain_text.is_empty() && matrix_text.is_empty())
    {
        return empty_report(&system_name, target_name, lines);
    }
    let merged = match merge_documents(
        &domain_text,
        &matrix_text,
        export_project.schema,
        "Written by Roxy ARXML as a full System Description / ECU Extract.",
    ) {
        Ok(text) => text,
        Err(error) => {
            lines.push(ReportLine::new(
                ReportKind::Blocked,
                "RXA-4302",
                None,
                "System Description",
                error,
            ));
            return empty_report(&system_name, target_name, lines);
        }
    };
    for problem in check_references(&merged) {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-4302",
            None,
            "Written ARXML",
            problem,
        ));
    }
    let text = if lines.iter().any(|line| line.kind == ReportKind::Blocked) {
        String::new()
    } else {
        merged
    };
    let report = SystemExportReport {
        stamp: crate::stamp(),
        path: None,
        system_name,
        target_ecu: target_name,
        components: export_project.domains.software.components.len(),
        compositions: export_project.domains.software.compositions.len(),
        deployments: export_project.domains.software.deployments.len(),
        mappings: export_project.domains.mapping.mappings.len(),
        lines,
    };
    (text, report)
}

fn empty_report(
    system_name: &str,
    target_ecu: Option<String>,
    lines: Vec<ReportLine>,
) -> (String, SystemExportReport) {
    (
        String::new(),
        SystemExportReport {
            stamp: crate::stamp(),
            path: None,
            system_name: system_name.to_string(),
            target_ecu,
            components: 0,
            compositions: 0,
            deployments: 0,
            mappings: 0,
            lines,
        },
    )
}

fn system_export_name(project_name: &str) -> String {
    let base = identifier(project_name.trim());
    if base.is_empty() {
        "RoxySystem".into()
    } else {
        format!("{base}System")
    }
}

fn include_type(
    software: &SoftwareState,
    ty: SwComponentTypeRef,
    compositions: &mut BTreeSet<SwCompositionId>,
    prototypes: &mut BTreeSet<SwComponentPrototypeId>,
    components: &mut BTreeSet<SwcComponentId>,
) {
    match ty {
        SwComponentTypeRef::Component(id) => {
            components.insert(id);
        }
        SwComponentTypeRef::Composition(id) => {
            include_all_composition(software, id, compositions, prototypes, components);
        }
    }
}

fn include_all_composition(
    software: &SoftwareState,
    composition: SwCompositionId,
    compositions: &mut BTreeSet<SwCompositionId>,
    prototypes: &mut BTreeSet<SwComponentPrototypeId>,
    components: &mut BTreeSet<SwcComponentId>,
) {
    if !compositions.insert(composition) {
        return;
    }
    let Some(item) = software.composition(composition) else {
        return;
    };
    for prototype in &item.prototypes {
        prototypes.insert(prototype.id);
        include_type(software, prototype.ty, compositions, prototypes, components);
    }
}

fn include_prototype(
    software: &SoftwareState,
    prototype: SwComponentPrototypeId,
    compositions: &mut BTreeSet<SwCompositionId>,
    prototypes: &mut BTreeSet<SwComponentPrototypeId>,
    components: &mut BTreeSet<SwcComponentId>,
) {
    let Some((composition, item)) = software.prototype(prototype) else {
        return;
    };
    compositions.insert(composition.id);
    prototypes.insert(prototype);
    include_type(software, item.ty, compositions, prototypes, components);
}

fn filter_mapping_sets(dictionary: &mut DictionaryState, included_types: &BTreeSet<u32>) {
    for set in &mut dictionary.mapping_sets {
        set.maps.retain(|map| {
            included_types.contains(&map.application.get())
                && included_types.contains(&map.implementation.get())
        });
    }
    dictionary.mapping_sets.retain(|set| !set.maps.is_empty());
}

fn collect_types(dictionary: &DictionaryState, seeds: Vec<DictionaryTypeId>) -> BTreeSet<u32> {
    let mut included: BTreeSet<u32> = BTreeSet::new();
    let mut stack: Vec<DictionaryTypeId> = seeds;
    loop {
        while let Some(id) = stack.pop() {
            if !included.insert(id.get()) {
                continue;
            }
            if let Some(data_type) = dictionary.data_type(id) {
                if let Some(DictionaryTypeRef::Type(next)) = &data_type.element_type {
                    stack.push(*next);
                }
                for field in &data_type.fields {
                    if let DictionaryTypeRef::Type(next) = &field.ty {
                        stack.push(*next);
                    }
                }
            }
        }
        let mut changed = false;
        for set in &dictionary.mapping_sets {
            for map in &set.maps {
                let app = included.contains(&map.application.get());
                let imp = included.contains(&map.implementation.get());
                if app && !imp && included.insert(map.implementation.get()) {
                    stack.push(map.implementation);
                    changed = true;
                }
                if imp && !app && included.insert(map.application.get()) {
                    stack.push(map.application);
                    changed = true;
                }
            }
        }
        if stack.is_empty() && !changed {
            break;
        }
    }
    included
}

fn filter_domain_dictionary(
    dictionary: &mut DictionaryState,
    ports: &[crate::model::SwcPortId],
    software: &SoftwareState,
) {
    let interface_ids: BTreeSet<u32> = software
        .ports
        .iter()
        .filter(|port| ports.contains(&port.id))
        .filter_map(|port| port.interface.map(|id| id.get()))
        .collect();
    let mut seeds = vec![];
    for interface in &dictionary.interfaces {
        if !interface_ids.contains(&interface.id.get()) {
            continue;
        }
        for element in &interface.elements {
            if let Some(DictionaryTypeRef::Type(id)) = &element.ty {
                seeds.push(*id);
            }
        }
        for operation in &interface.operations {
            if let Some(DictionaryTypeRef::Type(id)) = &operation.return_type {
                seeds.push(*id);
            }
            for argument in &operation.arguments {
                if let Some(DictionaryTypeRef::Type(id)) = &argument.ty {
                    seeds.push(*id);
                }
            }
        }
    }
    let included_types = collect_types(dictionary, seeds);
    dictionary
        .interfaces
        .retain(|interface| interface_ids.contains(&interface.id.get()));
    dictionary
        .data_types
        .retain(|data_type| included_types.contains(&data_type.id.get()));
    dictionary.constants.retain(|constant| match &constant.ty {
        Some(DictionaryTypeRef::Type(id)) => included_types.contains(&id.get()),
        _ => true,
    });
    dictionary
        .parameters
        .retain(|parameter| match &parameter.ty {
            Some(DictionaryTypeRef::Type(id)) => included_types.contains(&id.get()),
            _ => true,
        });
    filter_mapping_sets(dictionary, &included_types);
}

fn filter_domains(
    project: &Project,
    ecu: EcuId,
    scoped_comm: &Project,
) -> (ProjectDomains, Vec<String>) {
    let software = &project.domains.software;
    let mut compositions = BTreeSet::new();
    let mut prototypes = BTreeSet::new();
    let mut components = BTreeSet::new();
    for deployment in &software.deployments {
        if deployment.ecu != ecu {
            continue;
        }
        match deployment.target {
            crate::model::software::SwcDeploymentTarget::Component { component } => {
                components.insert(component);
            }
            crate::model::software::SwcDeploymentTarget::Composition { composition } => {
                include_all_composition(
                    software,
                    composition,
                    &mut compositions,
                    &mut prototypes,
                    &mut components,
                );
            }
            crate::model::software::SwcDeploymentTarget::Prototype { prototype } => {
                include_prototype(
                    software,
                    prototype,
                    &mut compositions,
                    &mut prototypes,
                    &mut components,
                );
            }
        }
    }
    let ports: BTreeSet<SwcPortId> = software
        .ports
        .iter()
        .filter(|port| match port.owner {
            SwcPortOwner::Component(id) => components.contains(&id),
            SwcPortOwner::Composition(id) => compositions.contains(&id),
        })
        .map(|port| port.id)
        .collect();
    let mut domains = project.domains.clone();
    let mut notes = vec![];
    for component in &software.components {
        if !components.contains(&component.id) {
            notes.push(format!(
                "Excluded component {} (not deployed to the target ECU).",
                component.name
            ));
        }
    }
    for deployment in &software.deployments {
        if deployment.ecu != ecu {
            notes.push(format!(
                "Excluded deployment {} (ECU #{} is outside the target ECU).",
                deployment.name,
                deployment.ecu.get()
            ));
        }
    }
    domains
        .software
        .components
        .retain(|item| components.contains(&item.id));
    domains
        .software
        .compositions
        .retain(|item| compositions.contains(&item.id));
    for composition in &mut domains.software.compositions {
        composition
            .prototypes
            .retain(|item| prototypes.contains(&item.id));
        composition.connectors.retain(|connector| match connector {
            crate::model::software::SwConnector::Assembly {
                provider,
                requester,
                ..
            } => {
                prototypes.contains(&provider.prototype)
                    && prototypes.contains(&requester.prototype)
                    && ports.contains(&provider.port)
                    && ports.contains(&requester.port)
            }
            crate::model::software::SwConnector::Delegation {
                outer_port, inner, ..
            } => {
                ports.contains(outer_port)
                    && prototypes.contains(&inner.prototype)
                    && ports.contains(&inner.port)
            }
        });
    }
    domains
        .software
        .ports
        .retain(|port| ports.contains(&port.id));
    domains.software.deployments.retain(|deployment| {
        deployment.ecu == ecu
            && match deployment.target {
                crate::model::software::SwcDeploymentTarget::Component { component } => {
                    components.contains(&component)
                }
                crate::model::software::SwcDeploymentTarget::Composition { composition } => {
                    compositions.contains(&composition)
                }
                crate::model::software::SwcDeploymentTarget::Prototype { prototype } => {
                    prototypes.contains(&prototype)
                }
            }
    });
    domains
        .behavior
        .runnables
        .retain(|runnable| components.contains(&runnable.component));
    domains
        .behavior
        .per_instance_memories
        .retain(|memory| components.contains(&memory.component));
    domains
        .behavior
        .inter_runnable_variables
        .retain(|variable| components.contains(&variable.component));
    domains
        .behavior
        .bsw_service_needs
        .retain(|need| components.contains(&need.component));
    let port_list: Vec<SwcPortId> = ports.iter().copied().collect();
    filter_domain_dictionary(&mut domains.dictionary, &port_list, &domains.software);
    let mut excluded_mappings = vec![];
    domains.mapping.mappings.retain(|mapping| {
        let signal_ok = scoped_comm.comm.system_signal(mapping.signal).is_some();
        let port_ok = mapping.port.is_some_and(|id| ports.contains(&id));
        let prototype_ok = mapping.prototype.is_some_and(|id| prototypes.contains(&id));
        let composition_ok = mapping
            .composition
            .is_some_and(|id| compositions.contains(&id));
        let keep = signal_ok && port_ok && prototype_ok && composition_ok;
        if !keep {
            excluded_mappings.push(mapping.name.clone());
        }
        keep
    });
    for name in excluded_mappings {
        notes.push(format!(
            "Excluded system mapping {name} (outside the target ECU closure)."
        ));
    }
    let _ = MappingState::default();
    (domains, notes)
}

#[derive(Default)]
struct RawTree {
    elements: Vec<String>,
    children: BTreeMap<String, RawTree>,
}

fn insert_element(tree: &mut RawTree, path: &str, xml: String) {
    let mut node = tree;
    for segment in path.split('/').filter(|segment| !segment.is_empty()) {
        node = node.children.entry(segment.to_string()).or_default();
    }
    node.elements.push(xml);
}

fn serialize_node(node: Node, indent: usize) -> String {
    let pad = " ".repeat(indent);
    let mut out = String::new();
    let tag = node.tag_name().name();
    let _ = write!(out, "{pad}<{tag}");
    for attribute in node.attributes() {
        if attribute.namespace().is_some() {
            continue;
        }
        let _ = write!(
            out,
            " {}=\"{}\"",
            attribute.name(),
            escape(attribute.value())
        );
    }
    let children: Vec<Node> = node.children().filter(|child| child.is_element()).collect();
    if children.is_empty() {
        let text: String = node
            .children()
            .filter(|child| child.is_text())
            .filter_map(|child| child.text())
            .collect();
        let text = text.trim();
        if text.is_empty() {
            out.push_str("/>\n");
        } else {
            let _ = writeln!(out, ">{}</{tag}>", escape(text));
        }
        return out;
    }
    out.push_str(">\n");
    for child in children {
        out.push_str(&serialize_node(child, indent + 2));
    }
    let _ = writeln!(out, "{pad}</{tag}>");
    out
}

fn short_name(node: Node) -> String {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name("SHORT-NAME"))
        .and_then(|child| child.text())
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

fn collect_packages(node: Node, parent: &str, out: &mut BTreeMap<String, Vec<String>>) {
    for package in node
        .children()
        .filter(|child| child.is_element() && child.has_tag_name("AR-PACKAGE"))
    {
        let name = short_name(package);
        if name.is_empty() {
            continue;
        }
        let path = format!("{parent}/{name}");
        if let Some(elements) = package
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ELEMENTS"))
        {
            for element in elements.children().filter(|child| child.is_element()) {
                let _ = short_name(element);
                let xml = serialize_node(element, 0);
                out.entry(path.clone()).or_default().push(xml);
            }
        }
        if let Some(nested) = package
            .children()
            .find(|child| child.is_element() && child.has_tag_name("AR-PACKAGES"))
        {
            collect_packages(nested, &path, out);
        }
    }
}

fn extract_packages(text: &str) -> Result<BTreeMap<String, Vec<String>>, String> {
    let document = roxmltree::Document::parse(text)
        .map_err(|error| format!("ARXML merge could not parse a document: {error}"))?;
    let root = document.root_element();
    let packages = root
        .children()
        .find(|child| child.is_element() && child.has_tag_name("AR-PACKAGES"))
        .ok_or_else(|| "ARXML merge found no AR-PACKAGES.".to_string())?;
    let mut out = BTreeMap::new();
    collect_packages(packages, "", &mut out);
    Ok(out)
}

fn render_package(name: &str, node: &RawTree, depth: usize, out: &mut String) {
    let pad = " ".repeat(depth * 2);
    let inner = " ".repeat(depth * 2 + 2);
    let _ = writeln!(out, "{pad}<AR-PACKAGE>");
    let _ = writeln!(out, "{inner}<SHORT-NAME>{}</SHORT-NAME>", escape(name));
    if !node.elements.is_empty() {
        let _ = writeln!(out, "{inner}<ELEMENTS>");
        let element_indent = " ".repeat(depth * 2 + 4);
        for element in &node.elements {
            for line in element.trim_end().lines() {
                if line.trim().is_empty() {
                    out.push('\n');
                } else {
                    let _ = writeln!(out, "{element_indent}{line}");
                }
            }
        }
        let _ = writeln!(out, "{inner}</ELEMENTS>");
    }
    if !node.children.is_empty() {
        let _ = writeln!(out, "{inner}<AR-PACKAGES>");
        for (child_name, child) in &node.children {
            render_package(child_name, child, depth + 2, out);
        }
        let _ = writeln!(out, "{inner}</AR-PACKAGES>");
    }
    let _ = writeln!(out, "{pad}</AR-PACKAGE>");
}

fn merge_documents(
    first: &str,
    second: &str,
    schema: crate::model::SchemaVersion,
    comment: &str,
) -> Result<String, String> {
    let mut packages = extract_packages(first)?;
    let extra = extract_packages(second)?;
    for (path, elements) in extra {
        let entry = packages.entry(path).or_default();
        for element in elements {
            let name = roxmltree::Document::parse(&element)
                .ok()
                .map(|document| short_name(document.root_element()))
                .unwrap_or_default();
            if !name.is_empty() {
                let duplicate = entry.iter().any(|existing| {
                    roxmltree::Document::parse(existing)
                        .ok()
                        .map(|document| short_name(document.root_element()) == name)
                        .unwrap_or(false)
                });
                if duplicate {
                    return Err(format!(
                        "ARXML merge found duplicate element {name} in the same package."
                    ));
                }
            }
            entry.push(element);
        }
    }
    let mut tree = RawTree::default();
    for (path, elements) in packages {
        for element in elements {
            insert_element(&mut tree, &path, element);
        }
    }
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!--{comment}-->\n\
         <AUTOSAR xmlns=\"http://autosar.org/schema/r4.0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://autosar.org/schema/r4.0 {}\">\n    <AR-PACKAGES>\n",
        schema.file()
    );
    for (name, node) in &tree.children {
        render_package(name, node, 3, &mut out);
    }
    out.push_str("    </AR-PACKAGES>\n</AUTOSAR>\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DictionaryInterfaceId;

    #[test]
    fn sample_system_description_merges_and_resolves() {
        let project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        let (text, report) = arxml(&project);
        assert!(!report.blocked(), "{:?}", report.lines);
        assert!(!text.is_empty());
        assert!(text.contains("COMPOSITION-SW-COMPONENT-TYPE"));
        assert!(text.contains("SWC-TO-ECU-MAPPING"));
        assert!(text.contains("SENDER-RECEIVER-TO-SIGNAL-MAPPING"));
        assert!(
            check_references(&text).is_empty(),
            "{:?}",
            check_references(&text)
        );
    }

    #[test]
    fn ecu_extract_keeps_target_closure_and_trims_other_ecu_objects() {
        let project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        let (text, report) = ecu_extract(&project, EcuId(0));
        assert!(!report.blocked(), "{:?}", report.lines);
        assert!(text.contains("DeployController"));
        assert!(!text.contains("DeployDisplay"));
        assert!(text.contains("ControllerInstance"));
        assert!(!text.contains("DisplayInstance"));
        assert!(text.contains("Controller/SpeedOut"));
        assert!(!text.contains("Display/SpeedIn"));
        assert!(!text.contains(">Display<"));
        assert!(
            check_references(&text).is_empty(),
            "{:?}",
            check_references(&text)
        );
        let (other, other_report) = ecu_extract(&project, EcuId(3));
        assert!(!other_report.blocked(), "{:?}", other_report.lines);
        assert!(other.contains("DeployDisplay"));
        assert!(!other.contains("DeployController"));
        assert!(other.contains("DisplayInstance"));
        assert!(!other.contains("ControllerInstance"));
        assert!(other.contains("Display/SpeedIn"));
        assert!(!other.contains("Controller/SpeedOut"));
        assert!(!other.contains(">Controller<"));
        assert!(
            check_references(&other).is_empty(),
            "{:?}",
            check_references(&other)
        );
    }

    #[test]
    fn system_description_roundtrips_into_domains_and_comm() {
        let project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        let (text, report) = arxml(&project);
        assert!(!report.blocked(), "{}", report.headline());
        let imported = crate::import::parse_entries(&[("system.arxml".to_string(), text)])
            .expect("parse system description");
        let domains = imported.domains;
        assert_eq!(domains.software.compositions.len(), 1);
        let composition = &domains.software.compositions[0];
        assert_eq!(composition.name, "VehicleComposition");
        assert_eq!(composition.prototypes.len(), 2);
        assert_eq!(composition.connectors.len(), 6);
        assert_eq!(
            domains.software.ports_of_composition(composition.id).len(),
            1
        );
        assert_eq!(domains.software.deployments.len(), 2);
        assert!(domains.software.deployments.iter().any(|deployment| {
            deployment.name == "DeployController"
                && imported
                    .comm
                    .ecu(deployment.ecu)
                    .is_some_and(|ecu| ecu.name == "EngineControl")
        }));
        assert_eq!(domains.mapping.mappings.len(), 2);
        assert!(
            imported
                .comm
                .system_signals
                .iter()
                .any(|signal| signal.name == "EngineSpeed")
        );
        assert!(domains.mapping.mappings.iter().any(|mapping| {
            mapping.name.contains("EngineSpeed")
                && mapping
                    .port
                    .and_then(|port| domains.software.port(port))
                    .is_some_and(|port| port.name == "SpeedOut")
                && imported
                    .comm
                    .system_signal(mapping.signal)
                    .is_some_and(|signal| signal.name == "EngineSpeed")
        }));
        assert_eq!(domains.behavior.per_instance_memories.len(), 1);
        assert_eq!(domains.behavior.per_instance_memories[0].name, "SpeedPim");
        assert_eq!(domains.behavior.inter_runnable_variables.len(), 1);
        assert_eq!(
            domains.behavior.inter_runnable_variables[0].name,
            "SpeedIrv"
        );
        assert_eq!(domains.behavior.bsw_service_needs.len(), 1);
        assert_eq!(domains.behavior.bsw_service_needs[0].service, "Diagnostics");
        let speed_runnable = domains
            .behavior
            .runnables
            .iter()
            .find(|runnable| runnable.name == "SpeedRunnable")
            .expect("SpeedRunnable");
        assert_eq!(speed_runnable.server_call_points.len(), 1);
        assert_eq!(speed_runnable.parameter_accesses.len(), 1);
        assert_eq!(
            speed_runnable.server_call_points[0]
                .timeout_ms
                .map(|value| (value - 100.0).abs() < 1e-6),
            Some(true)
        );

        let (extract, report) = ecu_extract(&project, EcuId(0));
        assert!(!report.blocked(), "{}", report.headline());
        let imported = crate::import::parse_entries(&[("extract.arxml".to_string(), extract)])
            .expect("parse extract");
        assert_eq!(imported.domains.software.compositions.len(), 1);
        assert_eq!(
            imported.domains.software.compositions[0].prototypes.len(),
            1
        );
        assert_eq!(imported.domains.software.deployments.len(), 1);
        assert_eq!(imported.domains.mapping.mappings.len(), 1);
    }

    #[test]
    fn signal_impact_reports_fanout_and_deployed_ecus() {
        let project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        let impact =
            crate::model::mapping::signal_impact(&project, crate::model::SystemSignalId(1));
        assert_eq!(impact.mappings.len(), 2);
        assert_eq!(impact.components.len(), 2);
        assert_eq!(impact.ecus.len(), 2);
        assert!(impact.interfaces.contains(&DictionaryInterfaceId(1)));
        assert!(!impact.dictionary_types.is_empty());
        assert_eq!(impact.runnables.len(), 1);
        assert_eq!(impact.data_accesses.len(), 1);
        assert_eq!(impact.simulink_elements.len(), 2);
    }
}
