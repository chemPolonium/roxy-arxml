//! Read the independent data dictionary and basic SWC model from ARXML.

use std::collections::BTreeMap;

use roxmltree::{Document, Node};

use crate::model::behavior::{
    BehaviorState, DataAccessKind, RunnableDataAccess, RunnableEntity, RunnableEvent,
    RunnableEventKind,
};
use crate::model::dictionary::{
    ConstantSpecification, DataConstraint, DataTypeCategory, DataTypeMap, DataTypeMappingSet,
    DataTypeRole, DictionaryArgument, DictionaryArgumentDirection, DictionaryCompuMethod,
    DictionaryCompuMethodCategory, DictionaryDataType, DictionaryElement, DictionaryEnumEntry,
    DictionaryInterface, DictionaryInterfaceKind, DictionaryOperation, DictionaryParameter,
    DictionaryRecordField, DictionaryState, DictionaryTypeRef, DictionaryUnit,
};
use crate::model::mapping::{MappingDirection, SystemMapping};
use crate::model::ownership::{ObjectMetadata, Ownership};
use crate::model::software::{
    PortEndpoint, SoftwareState, SwComponentPrototype, SwComponentTypeRef, SwComposition,
    SwConnector, SwcComponent, SwcDeployment, SwcDeploymentTarget, SwcKind, SwcPort,
    SwcPortComSpec, SwcPortDirection, SwcPortOwner,
};
use crate::model::{
    Comm, DataAccessId, DictionaryCompuMethodId, DictionaryElementId, DictionaryInterfaceId,
    DictionaryTypeId, DictionaryUnitId, EcuId, ProjectDomains, RunnableEventId, RunnableId,
    SwComponentPrototypeId, SwCompositionId, SwcComponentId, SwcPortId, SystemSignalId,
};

fn package_of(path: &str) -> String {
    path.rsplit_once('/')
        .map(|(package, _)| package.to_string())
        .unwrap_or_default()
}

fn direct_child<'a, 'b>(node: Node<'a, 'b>, tag: &str) -> Option<Node<'a, 'b>> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name(tag))
}

fn descendant_text(node: Node<'_, '_>, tag: &str) -> Option<String> {
    node.descendants()
        .find(|child| child.is_element() && child.has_tag_name(tag))
        .and_then(|child| child.text())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn child_text(node: Node<'_, '_>, tag: &str) -> Option<String> {
    direct_child(node, tag)
        .and_then(|child| child.text())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn reference_path(node: Node<'_, '_>, tag: &str) -> Option<String> {
    direct_child(node, tag)
        .and_then(|child| child.text())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn desc(node: Node<'_, '_>) -> Option<String> {
    crate::arxml::desc(node)
}

fn metadata(state: &mut DictionaryState, file: &str, path: &str, prefix: &str) -> ObjectMetadata {
    ObjectMetadata {
        stable_id: state.take_identity(prefix),
        ownership: Ownership::imported(file.to_string(), Some(path.to_string()), ""),
    }
}

fn metadata_software(
    state: &mut SoftwareState,
    file: &str,
    path: &str,
    prefix: &str,
) -> ObjectMetadata {
    ObjectMetadata {
        stable_id: state.take_identity(prefix),
        ownership: Ownership::imported(file.to_string(), Some(path.to_string()), ""),
    }
}

fn metadata_behavior(
    state: &mut BehaviorState,
    file: &str,
    path: &str,
    prefix: &str,
) -> ObjectMetadata {
    ObjectMetadata {
        stable_id: state.take_identity(prefix),
        ownership: Ownership::imported(file.to_string(), Some(path.to_string()), ""),
    }
}

fn ref_last_segment(node: Node<'_, '_>, path: &str) -> Option<String> {
    direct_child(node, path)
        .and_then(|child| child.text())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| text.rsplit('/').next().unwrap_or(text).to_string())
}

fn type_ref_from_path(
    types: &BTreeMap<String, DictionaryTypeId>,
    dictionary: &DictionaryState,
    path: &str,
) -> DictionaryTypeRef {
    if let Some(id) = types.get(path) {
        return DictionaryTypeRef::Type(*id);
    }
    let _ = dictionary;
    let name = path.rsplit('/').next().unwrap_or(path).to_string();
    DictionaryTypeRef::Base(name)
}

fn parse_endpoint_ref(
    iref: Node<'_, '_>,
    prototype_paths: &BTreeMap<
        String,
        (SwCompositionId, SwComponentPrototypeId, SwComponentTypeRef),
    >,
    port_paths: &BTreeMap<String, SwcPortId>,
) -> Option<PortEndpoint> {
    let context = reference_path(iref, "CONTEXT-COMPONENT-REF")?;
    let prototype = prototype_paths.get(&context)?.1;
    let port = iref
        .children()
        .filter(|child| child.is_element())
        .find(|child| {
            let name = child.tag_name().name();
            name != "CONTEXT-COMPONENT-REF" && name.ends_with("-PORT-REF")
        })
        .and_then(|child| child.text())
        .map(str::trim)
        .and_then(|path| port_paths.get(path).copied())?;
    Some(PortEndpoint { prototype, port })
}

fn resolve_ecu(comm: &Comm, path: &str) -> Option<EcuId> {
    let short = path.rsplit('/').next()?;
    comm.ecus
        .iter()
        .find(|ecu| {
            ecu.name.eq_ignore_ascii_case(short)
                || crate::export::identifier(&ecu.name).eq_ignore_ascii_case(short)
        })
        .map(|ecu| ecu.id)
}

fn resolve_system_signal(comm: &Comm, path: &str) -> Option<SystemSignalId> {
    let short = path.rsplit('/').next()?;
    comm.system_signals
        .iter()
        .find(|signal| {
            signal.name.eq_ignore_ascii_case(short)
                || crate::export::identifier(&signal.name).eq_ignore_ascii_case(short)
        })
        .map(|signal| signal.id)
}

fn parse(entries: &[(String, String)], comm: &Comm) -> ProjectDomains {
    let mut domains = ProjectDomains::default();
    let mut documents: Vec<(String, Document<'_>)> = vec![];
    for (file, text) in entries {
        if let Ok(document) = Document::parse(text) {
            documents.push((file.clone(), document));
        }
    }
    let mut objects: BTreeMap<String, Node<'_, '_>> = BTreeMap::new();
    let mut file_of: BTreeMap<String, String> = BTreeMap::new();
    for (file, document) in &documents {
        let mut nested = vec![];
        let mut packages = 0;
        let mut clashes = vec![];
        crate::arxml::xml::index(
            document.root_element(),
            "",
            false,
            file,
            &mut objects,
            &mut file_of,
            &mut nested,
            &mut packages,
            &mut clashes,
        );
    }
    let mut paths_by_tag: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (path, node) in &objects {
        paths_by_tag
            .entry(node.tag_name().name())
            .or_default()
            .push(path.clone());
    }
    for paths in paths_by_tag.values_mut() {
        paths.sort();
    }
    let file_for = |path: &str| {
        file_of.get(path).cloned().unwrap_or_else(|| {
            documents
                .first()
                .map(|(f, _)| f.clone())
                .unwrap_or_default()
        })
    };

    // Units first, so compu methods and data types can resolve them.
    let mut unit_paths: BTreeMap<String, DictionaryUnitId> = BTreeMap::new();
    for path in paths_by_tag.get("UNIT").into_iter().flatten() {
        let node = objects[path];
        let name = child_text(node, "SHORT-NAME").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let id = domains.dictionary.next_unit_id();
        let file = file_for(path);
        let mut meta = metadata(&mut domains.dictionary, &file, path, "import-unit");
        let unit = DictionaryUnit {
            id,
            metadata: meta.clone(),
            name,
            display_name: child_text(node, "DISPLAY-NAME").unwrap_or_default(),
            factor_si_to_unit: descendant_text(node, "FACTOR-SI-TO-UNIT")
                .and_then(|text| text.parse().ok())
                .unwrap_or(1.0),
            offset_si_to_unit: descendant_text(node, "OFFSET-SI-TO-UNIT")
                .and_then(|text| text.parse().ok())
                .unwrap_or(0.0),
            description: desc(node),
        };
        let fp = unit.content_fingerprint();
        meta.ownership.baseline = Some(fp);
        let mut unit = unit;
        unit.metadata = meta;
        domains.dictionary.units.push(unit);
        unit_paths.insert(path.clone(), id);
    }

    // Compu methods.
    let mut compu_paths: BTreeMap<String, DictionaryCompuMethodId> = BTreeMap::new();
    for path in paths_by_tag.get("COMPU-METHOD").into_iter().flatten() {
        let node = objects[path];
        let name = child_text(node, "SHORT-NAME").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let category = match child_text(node, "CATEGORY").as_deref() {
            Some("TEXTTABLE") => DictionaryCompuMethodCategory::TextTable,
            Some("SCALE_LINEAR_AND_TEXTTABLE") => {
                DictionaryCompuMethodCategory::ScaleLinearAndTextTable
            }
            _ => DictionaryCompuMethodCategory::Linear,
        };
        let mut factor = 1.0;
        let mut offset = 0.0;
        let mut values = vec![];
        for scale in node
            .descendants()
            .filter(|child| child.is_element() && child.has_tag_name("COMPU-SCALE"))
        {
            if let Some(text) = scale_text_value(scale) {
                let value = descendant_text(scale, "LOWER-LIMIT")
                    .and_then(|lower| lower.parse::<i64>().ok())
                    .unwrap_or(0);
                values.push((value, text));
            }
            if let Some(coeffs) = scale
                .descendants()
                .find(|child| child.is_element() && child.has_tag_name("COMPU-RATIONAL-COEFFS"))
            {
                let nums: Vec<f64> = coeffs
                    .descendants()
                    .filter(|child| child.is_element() && child.has_tag_name("V"))
                    .filter_map(|child| child.text())
                    .filter_map(|text| text.trim().parse::<f64>().ok())
                    .collect();
                if nums.len() >= 2 {
                    offset = nums[0];
                    factor = nums[1];
                } else if nums.len() == 1 {
                    factor = nums[0];
                }
            }
        }
        let unit = reference_path(node, "UNIT-REF")
            .and_then(|reference| unit_paths.get(&reference).copied());
        let file = file_for(path);
        let mut meta = metadata(&mut domains.dictionary, &file, path, "import-compu");
        let method = DictionaryCompuMethod {
            id: domains.dictionary.next_compu_method_id(),
            metadata: meta.clone(),
            name: name.clone(),
            description: desc(node),
            category,
            unit,
            factor,
            offset,
            values,
        };
        let fp = method.content_fingerprint();
        meta.ownership.baseline = Some(fp);
        let id = method.id;
        let mut method = method;
        method.metadata = meta;
        domains.dictionary.compu_methods.push(method);
        compu_paths.insert(path.clone(), id);
    }

    // Data constraints.
    let mut constraint_paths: BTreeMap<String, crate::model::DataConstraintId> = BTreeMap::new();
    for path in paths_by_tag.get("DATA-CONSTR").into_iter().flatten() {
        let node = objects[path];
        let name = child_text(node, "SHORT-NAME").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let lower = descendant_text(node, "LOWER-LIMIT").and_then(|text| text.parse::<f64>().ok());
        let upper = descendant_text(node, "UPPER-LIMIT").and_then(|text| text.parse::<f64>().ok());
        let unit = reference_path(node, "UNIT-REF")
            .and_then(|reference| unit_paths.get(&reference).copied());
        let file = file_for(path);
        let mut meta = metadata(&mut domains.dictionary, &file, path, "import-constraint");
        let constraint = DataConstraint {
            id: domains.dictionary.next_constraint_id(),
            metadata: meta.clone(),
            name,
            description: desc(node),
            min: lower,
            max: upper,
            unit,
        };
        let fp = constraint.content_fingerprint();
        meta.ownership.baseline = Some(fp);
        let id = constraint.id;
        let mut constraint = constraint;
        constraint.metadata = meta;
        domains.dictionary.constraints.push(constraint);
        constraint_paths.insert(path.clone(), id);
    }

    // Data types first pass: reserve ids by path so references can resolve.
    let type_tags = [
        "APPLICATION-PRIMITIVE-DATA-TYPE",
        "APPLICATION-ARRAY-DATA-TYPE",
        "APPLICATION-RECORD-DATA-TYPE",
        "IMPLEMENTATION-DATA-TYPE",
    ];
    let mut type_paths: BTreeMap<String, DictionaryTypeId> = BTreeMap::new();
    let mut ordered_type_paths: Vec<(String, &str)> = vec![];
    for tag in type_tags {
        for path in paths_by_tag.get(tag).into_iter().flatten() {
            // Platform implementation types are not stored as dictionary
            // objects; references to them resolve to Base(name) instead.
            if !path.starts_with("/AUTOSAR_Platform/") {
                ordered_type_paths.push((path.clone(), tag));
            }
        }
    }
    ordered_type_paths.sort_by(|a, b| a.0.cmp(&b.0));
    for (index, (path, _)) in ordered_type_paths.iter().enumerate() {
        let id = DictionaryTypeId(index as u32 + 1);
        type_paths.insert(path.clone(), id);
    }
    for (path, tag) in &ordered_type_paths {
        let node = objects[path];
        let name = child_text(node, "SHORT-NAME").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let id = type_paths[path];
        let file = file_for(path);
        let mut meta = metadata(&mut domains.dictionary, &file, path, "import-type");
        let role = if *tag == "IMPLEMENTATION-DATA-TYPE" {
            DataTypeRole::Implementation
        } else {
            DataTypeRole::Application
        };
        let package = package_of(path);
        let mut definition = DictionaryDataType {
            id,
            metadata: meta.clone(),
            name: name.clone(),
            package: package.clone(),
            description: desc(node),
            role,
            category: DataTypeCategory::Primitive,
            base_type: String::new(),
            enum_values: vec![],
            factor: None,
            offset: None,
            unit: None,
            min: None,
            max: None,
            element_type: None,
            length: None,
            fields: vec![],
        };
        let base_ref = descendant_text(node, "BASE-TYPE-REF");
        if let Some(reference) = base_ref {
            definition.base_type = reference
                .rsplit('/')
                .next()
                .unwrap_or(&reference)
                .to_string();
        }
        if let Some(compu_ref) = reference_path(node, "COMPU-METHOD-REF")
            .or_else(|| descendant_text(node, "COMPU-METHOD-REF"))
        {
            if let Some(method_id) = compu_paths.get(&compu_ref).copied()
                && let Some(method) = domains.dictionary.compu_method(method_id)
            {
                definition.factor = Some(method.factor);
                definition.offset = Some(method.offset);
                definition.unit = method.unit;
                definition.enum_values = method
                    .values
                    .iter()
                    .map(|(value, name)| DictionaryEnumEntry {
                        name: name.clone(),
                        value: *value,
                    })
                    .collect();
            }
        }
        if let Some(constr_ref) = descendant_text(node, "DATA-CONSTR-REF")
            && let Some(constraint_id) = constraint_paths.get(&constr_ref).copied()
            && let Some(constraint) = domains.dictionary.constraint(constraint_id)
        {
            definition.min = constraint.min;
            definition.max = constraint.max;
            if definition.unit.is_none() {
                definition.unit = constraint.unit;
            }
        }
        definition.category = match *tag {
            "APPLICATION-ARRAY-DATA-TYPE" => DataTypeCategory::FixedArray,
            "APPLICATION-RECORD-DATA-TYPE" => DataTypeCategory::Record,
            "IMPLEMENTATION-DATA-TYPE" => match child_text(node, "CATEGORY").as_deref() {
                Some("ARRAY") => DataTypeCategory::FixedArray,
                Some("STRUCTURE") => DataTypeCategory::Record,
                _ => DataTypeCategory::Primitive,
            },
            _ => {
                if !definition.enum_values.is_empty() {
                    DataTypeCategory::Enumeration
                } else if definition.factor.is_some()
                    || definition.offset.is_some()
                    || definition.unit.is_some()
                {
                    DataTypeCategory::FixedPoint
                } else {
                    DataTypeCategory::Primitive
                }
            }
        };
        match definition.category {
            DataTypeCategory::FixedArray => {
                let element = direct_child(node, "ELEMENT").or_else(|| {
                    node.descendants()
                        .find(|child| child.is_element() && child.has_tag_name("ELEMENT"))
                });
                if *tag == "IMPLEMENTATION-DATA-TYPE" {
                    let element = node.descendants().find(|child| {
                        child.is_element() && child.has_tag_name("IMPLEMENTATION-DATA-TYPE-ELEMENT")
                    });
                    if let Some(element) = element {
                        if let Some(reference) =
                            descendant_text(element, "IMPLEMENTATION-DATA-TYPE-REF")
                        {
                            definition.element_type = Some(type_ref_from_path(
                                &type_paths,
                                &domains.dictionary,
                                &reference,
                            ));
                        }
                        definition.length = descendant_text(element, "ARRAY-SIZE")
                            .or_else(|| descendant_text(element, "MAX-NUMBER-OF-ELEMENTS"))
                            .and_then(|text| text.parse::<u32>().ok());
                    }
                } else if let Some(element) = element {
                    if let Some(reference) = descendant_text(element, "TYPE-TREF") {
                        definition.element_type = Some(type_ref_from_path(
                            &type_paths,
                            &domains.dictionary,
                            &reference,
                        ));
                    }
                    definition.length = descendant_text(element, "MAX-NUMBER-OF-ELEMENTS")
                        .and_then(|text| text.parse::<u32>().ok());
                }
            }
            DataTypeCategory::Record => {
                let field_tag = if *tag == "IMPLEMENTATION-DATA-TYPE" {
                    "IMPLEMENTATION-DATA-TYPE-ELEMENT"
                } else {
                    "APPLICATION-RECORD-ELEMENT"
                };
                let type_tag = if *tag == "IMPLEMENTATION-DATA-TYPE" {
                    "IMPLEMENTATION-DATA-TYPE-REF"
                } else {
                    "TYPE-TREF"
                };
                for field in node
                    .descendants()
                    .filter(|child| child.is_element() && child.has_tag_name(field_tag))
                {
                    let Some(field_name) = child_text(field, "SHORT-NAME") else {
                        continue;
                    };
                    let Some(reference) = descendant_text(field, type_tag) else {
                        continue;
                    };
                    definition.fields.push(DictionaryRecordField {
                        name: field_name,
                        ty: type_ref_from_path(&type_paths, &domains.dictionary, &reference),
                    });
                }
            }
            _ => {}
        }
        let fp = definition.content_fingerprint();
        meta.ownership.baseline = Some(fp);
        definition.metadata = meta;
        domains.dictionary.data_types.push(definition);
    }

    // Interfaces.
    let mut interface_paths: BTreeMap<String, DictionaryInterfaceId> = BTreeMap::new();
    let mut interface_nodes: Vec<(String, &str)> = vec![];
    for tag in [
        "SENDER-RECEIVER-INTERFACE",
        "CLIENT-SERVER-INTERFACE",
        "PARAMETER-INTERFACE",
    ] {
        for path in paths_by_tag.get(tag).into_iter().flatten() {
            if tag == "PARAMETER-INTERFACE"
                && path == "/DataDictionary/Parameters/DataDictionaryParameters"
            {
                // The global data-dictionary parameter interface is stored in
                // `dictionary.parameters`, not as a port interface.
                continue;
            }
            interface_nodes.push((path.clone(), tag));
        }
    }
    interface_nodes.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, tag) in &interface_nodes {
        let node = objects[path];
        let name = child_text(node, "SHORT-NAME").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let id = domains.dictionary.next_interface_id();
        let file = file_for(path);
        let mut meta = metadata(&mut domains.dictionary, &file, path, "import-interface");
        let kind = match *tag {
            "CLIENT-SERVER-INTERFACE" => DictionaryInterfaceKind::ClientServer,
            "PARAMETER-INTERFACE" => DictionaryInterfaceKind::Parameter,
            _ => DictionaryInterfaceKind::SenderReceiver,
        };
        let mut elements = vec![];
        let mut operations = vec![];
        let mut next_element = domains
            .dictionary
            .interfaces
            .iter()
            .flat_map(|interface| interface.elements.iter().map(|element| element.id.get()))
            .max()
            .unwrap_or(0)
            + 1;
        if matches!(
            kind,
            DictionaryInterfaceKind::SenderReceiver | DictionaryInterfaceKind::Parameter
        ) {
            let element_tag = if kind == DictionaryInterfaceKind::Parameter {
                "PARAMETER-DATA-PROTOTYPE"
            } else {
                "VARIABLE-DATA-PROTOTYPE"
            };
            for element in node
                .descendants()
                .filter(|child| child.is_element() && child.has_tag_name(element_tag))
            {
                let Some(element_name) = child_text(element, "SHORT-NAME") else {
                    continue;
                };
                let ty = descendant_text(element, "TYPE-TREF").map(|reference| {
                    type_ref_from_path(&type_paths, &domains.dictionary, &reference)
                });
                elements.push(DictionaryElement {
                    id: DictionaryElementId(next_element),
                    name: element_name,
                    ty,
                    description: desc(element),
                });
                next_element += 1;
            }
        } else {
            for operation in node
                .descendants()
                .filter(|child| child.is_element() && child.has_tag_name("CLIENT-SERVER-OPERATION"))
            {
                let Some(operation_name) = child_text(operation, "SHORT-NAME") else {
                    continue;
                };
                let mut arguments = vec![];
                let mut return_type = None;
                let arg_nodes: Vec<Node> = operation
                    .descendants()
                    .filter(|child| {
                        child.is_element() && child.has_tag_name("ARGUMENT-DATA-PROTOTYPE")
                    })
                    .collect();
                for (index, argument) in arg_nodes.iter().enumerate() {
                    let Some(argument_name) = child_text(*argument, "SHORT-NAME") else {
                        continue;
                    };
                    let ty = descendant_text(*argument, "TYPE-TREF").map(|reference| {
                        type_ref_from_path(&type_paths, &domains.dictionary, &reference)
                    });
                    let direction = match descendant_text(*argument, "DIRECTION").as_deref() {
                        Some("OUT") => DictionaryArgumentDirection::Out,
                        Some("INOUT") => DictionaryArgumentDirection::InOut,
                        _ => DictionaryArgumentDirection::In,
                    };
                    if direction == DictionaryArgumentDirection::Out
                        && index + 1 == arg_nodes.len()
                        && (argument_name == "Return" || argument_name == "ReturnValue")
                    {
                        return_type = ty;
                        continue;
                    }
                    arguments.push(DictionaryArgument {
                        name: argument_name,
                        direction,
                        ty,
                    });
                }
                operations.push(DictionaryOperation {
                    name: operation_name,
                    return_type,
                    arguments,
                    description: desc(operation),
                });
            }
        }
        let interface = DictionaryInterface {
            id,
            metadata: meta.clone(),
            name,
            package: package_of(path),
            kind,
            description: desc(node),
            elements,
            operations,
        };
        let fp = interface.content_fingerprint();
        meta.ownership.baseline = Some(fp);
        let mut interface = interface;
        interface.metadata = meta;
        domains.dictionary.interfaces.push(interface);
        interface_paths.insert(path.clone(), id);
    }

    // Mapping sets.
    for path in paths_by_tag
        .get("DATA-TYPE-MAPPING-SET")
        .into_iter()
        .flatten()
    {
        let node = objects[path];
        let name = child_text(node, "SHORT-NAME").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let file = file_for(path);
        let mut meta = metadata(&mut domains.dictionary, &file, path, "import-mapping");
        let mut maps = vec![];
        for map in node
            .descendants()
            .filter(|child| child.is_element() && child.has_tag_name("DATA-TYPE-MAP"))
        {
            let app_ref = descendant_text(map, "APPLICATION-DATA-TYPE-REF")
                .or_else(|| descendant_text(map, "APPLICATION-DATA-TYPE-REF"));
            let impl_ref = descendant_text(map, "IMPLEMENTATION-DATA-TYPE-REF");
            if let (Some(app_ref), Some(impl_ref)) = (app_ref, impl_ref)
                && let (Some(app), Some(implementation)) = (
                    type_paths.get(&app_ref).copied(),
                    type_paths.get(&impl_ref).copied(),
                )
            {
                maps.push(DataTypeMap {
                    application: app,
                    implementation,
                });
            }
        }
        let set = DataTypeMappingSet {
            id: domains.dictionary.next_mapping_set_id(),
            metadata: meta.clone(),
            name,
            package: package_of(path),
            description: desc(node),
            maps,
        };
        let fp = set.content_fingerprint();
        meta.ownership.baseline = Some(fp);
        let mut set = set;
        set.metadata = meta;
        domains.dictionary.mapping_sets.push(set);
    }

    // Constants.
    for path in paths_by_tag
        .get("CONSTANT-SPECIFICATION")
        .into_iter()
        .flatten()
    {
        let node = objects[path];
        let name = child_text(node, "SHORT-NAME").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let file = file_for(path);
        let mut meta = metadata(&mut domains.dictionary, &file, path, "import-constant");
        let value = descendant_text(node, "VALUE").unwrap_or_default();
        let constant = ConstantSpecification {
            id: domains.dictionary.next_constant_id(),
            metadata: meta.clone(),
            name,
            description: desc(node),
            ty: reference_path(node, "TYPE-TREF")
                .map(|reference| type_ref_from_path(&type_paths, &domains.dictionary, &reference)),
            value,
        };
        let fp = constant.content_fingerprint();
        meta.ownership.baseline = Some(fp);
        let mut constant = constant;
        constant.metadata = meta;
        domains.dictionary.constants.push(constant);
    }

    // Parameters are grouped under PARAMETER-INTERFACE / PARAMETERS.
    for path in paths_by_tag
        .get("PARAMETER-INTERFACE")
        .into_iter()
        .flatten()
    {
        let node = objects[path];
        let file = file_for(path);
        for parameter in node
            .descendants()
            .filter(|child| child.is_element() && child.has_tag_name("PARAMETER-DATA-PROTOTYPE"))
        {
            let Some(name) = child_text(parameter, "SHORT-NAME") else {
                continue;
            };
            let mut meta = metadata(&mut domains.dictionary, &file, path, "import-parameter");
            let parameter = DictionaryParameter {
                id: domains.dictionary.next_parameter_id(),
                metadata: meta.clone(),
                name,
                description: desc(parameter),
                ty: descendant_text(parameter, "TYPE-TREF").map(|reference| {
                    type_ref_from_path(&type_paths, &domains.dictionary, &reference)
                }),
                init_value: descendant_text(parameter, "VALUE"),
            };
            let fp = parameter.content_fingerprint();
            meta.ownership.baseline = Some(fp);
            let mut parameter = parameter;
            parameter.metadata = meta;
            domains.dictionary.parameters.push(parameter);
        }
    }

    // Software components and their ports.
    let component_tags = [
        "APPLICATION-SW-COMPONENT-TYPE",
        "SENSOR-ACTUATOR-SW-COMPONENT-TYPE",
        "SERVICE-SW-COMPONENT-TYPE",
    ];
    let mut component_nodes: Vec<(String, &str)> = vec![];
    for tag in component_tags {
        for path in paths_by_tag.get(tag).into_iter().flatten() {
            component_nodes.push((path.clone(), tag));
        }
    }
    component_nodes.sort_by(|a, b| a.0.cmp(&b.0));
    let mut port_paths: BTreeMap<String, SwcPortId> = BTreeMap::new();
    let mut component_paths: BTreeMap<String, SwcComponentId> = BTreeMap::new();
    for (path, tag) in component_nodes {
        let node = objects[&path];
        let name = child_text(node, "SHORT-NAME").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let file = file_for(&path);
        let mut meta = metadata_software(&mut domains.software, &file, &path, "import-component");
        let kind = match tag {
            "SENSOR-ACTUATOR-SW-COMPONENT-TYPE" => SwcKind::SensorActuator,
            "SERVICE-SW-COMPONENT-TYPE" => SwcKind::Service,
            _ => SwcKind::Application,
        };
        let component = SwcComponent {
            id: domains.software.next_component_id(),
            metadata: meta.clone(),
            name,
            package: package_of(&path),
            kind,
            description: desc(node),
        };
        let fp = component.content_fingerprint();
        meta.ownership.baseline = Some(fp);
        let component_id = component.id;
        let mut component = component;
        component.metadata = meta;
        component_paths.insert(path.clone(), component_id);
        domains.software.components.push(component);
        for port_node in node.descendants().filter(|child| {
            child.is_element()
                && matches!(
                    child.tag_name().name(),
                    "P-PORT-PROTOTYPE" | "R-PORT-PROTOTYPE" | "PR-PORT-PROTOTYPE"
                )
        }) {
            let Some(port_name) = child_text(port_node, "SHORT-NAME") else {
                continue;
            };
            let direction = match port_node.tag_name().name() {
                "R-PORT-PROTOTYPE" => SwcPortDirection::Require,
                "PR-PORT-PROTOTYPE" => SwcPortDirection::ProvideRequire,
                _ => SwcPortDirection::Provide,
            };
            let interface_ref = port_node
                .children()
                .find(|child| {
                    child.is_element()
                        && matches!(
                            child.tag_name().name(),
                            "PROVIDED-INTERFACE-TREF"
                                | "REQUIRED-INTERFACE-TREF"
                                | "PROVIDED-REQUIRED-INTERFACE-TREF"
                                | "PORT-INTERFACE-TREF"
                                | "SERVICE-INTERFACE-TREF"
                        )
                })
                .and_then(|child| child.text())
                .map(str::trim)
                .map(str::to_string);
            let interface = interface_ref
                .as_deref()
                .and_then(|reference| interface_paths.get(reference).copied());
            let mut init_value = None;
            let mut is_queued = false;
            for com_spec in port_node.children().filter(|child| {
                child.is_element()
                    && matches!(
                        child.tag_name().name(),
                        "PROVIDED-COM-SPECS" | "REQUIRED-COM-SPECS"
                    )
            }) {
                for spec in com_spec.children().filter(|child| child.is_element()) {
                    let tag = spec.tag_name().name();
                    if tag.contains("QUEUED") && !tag.contains("NONQUEUED") {
                        is_queued = true;
                    }
                    if let Some(value) =
                        descendant_text(spec, "VALUE").and_then(|text| text.parse::<f64>().ok())
                    {
                        init_value = Some(value);
                    }
                }
            }
            let mut meta = metadata_software(&mut domains.software, &file, &path, "import-port");
            let port = SwcPort {
                id: domains.software.next_port_id(),
                metadata: meta.clone(),
                owner: SwcPortOwner::Component(component_id),
                name: port_name,
                direction,
                interface,
                description: desc(port_node),
                com_spec: SwcPortComSpec {
                    init_value,
                    is_queued,
                },
            };
            meta.ownership.arxml_path = Some(path.clone());
            let port_id = port.id;
            let port_name_for_map = port.name.clone();
            let mut port = port;
            port.metadata = meta;
            domains.software.ports.push(port);
            port_paths.insert(format!("{path}/{port_name_for_map}"), port_id);
        }
        // InternalBehavior: runnables, events and data access.
        for internal in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("INTERNAL-BEHAVIORS"))
        {
            for behavior in internal
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("SWC-INTERNAL-BEHAVIOR"))
            {
                let behavior_name = child_text(behavior, "SHORT-NAME").unwrap_or_default();
                let behavior_path = if behavior_name.is_empty() {
                    path.clone()
                } else {
                    format!("{path}/{behavior_name}")
                };
                let behavior_file = file_for(&behavior_path);
                let mut next_event = domains
                    .behavior
                    .runnables
                    .iter()
                    .flat_map(|item| item.events.iter().map(|event| event.id.get()))
                    .max()
                    .unwrap_or(0)
                    + 1;
                let mut next_access = domains
                    .behavior
                    .runnables
                    .iter()
                    .flat_map(|item| item.data_accesses.iter().map(|access| access.id.get()))
                    .max()
                    .unwrap_or(0)
                    + 1;
                let mut next_call = domains
                    .behavior
                    .runnables
                    .iter()
                    .flat_map(|item| item.server_call_points.iter().map(|call| call.id.get()))
                    .max()
                    .unwrap_or(0)
                    + 1;
                let mut next_parameter = domains
                    .behavior
                    .runnables
                    .iter()
                    .flat_map(|item| item.parameter_accesses.iter().map(|access| access.id.get()))
                    .max()
                    .unwrap_or(0)
                    + 1;
                let mut parsed_events: BTreeMap<String, Vec<(String, RunnableEventKind)>> =
                    BTreeMap::new();
                if let Some(event_container) = direct_child(behavior, "EVENTS") {
                    for event_node in event_container
                        .children()
                        .filter(|child| child.is_element())
                    {
                        let Some(event_name) = child_text(event_node, "SHORT-NAME") else {
                            continue;
                        };
                        let Some(start_ref) = reference_path(event_node, "START-ON-EVENT-REF")
                        else {
                            continue;
                        };
                        let runnable_name = start_ref
                            .rsplit('/')
                            .next()
                            .unwrap_or(start_ref.as_str())
                            .to_string();
                        let kind = match event_node.tag_name().name() {
                            "INIT-EVENT" => Some(RunnableEventKind::Init),
                            "TIMING-EVENT" => Some(RunnableEventKind::Timing {
                                period_ms: descendant_text(event_node, "PERIOD")
                                    .and_then(|text| text.parse::<f64>().ok())
                                    .map(|seconds| seconds * 1000.0)
                                    .unwrap_or(0.0),
                            }),
                            "DATA-RECEIVED-EVENT" => direct_child(event_node, "DATA-IREF")
                                .and_then(|iref| {
                                    let port_ref =
                                        direct_child(iref, "CONTEXT-R-PORT-REF")?.text()?.trim();
                                    let port = *port_paths.get(port_ref)?;
                                    Some(RunnableEventKind::DataReceived {
                                        port,
                                        data_element: ref_last_segment(
                                            iref,
                                            "TARGET-DATA-ELEMENT-REF",
                                        ),
                                    })
                                }),
                            "OPERATION-INVOKED-EVENT" => direct_child(event_node, "OPERATION-IREF")
                                .and_then(|iref| {
                                    let port_ref =
                                        direct_child(iref, "CONTEXT-P-PORT-REF")?.text()?.trim();
                                    let port = *port_paths.get(port_ref)?;
                                    Some(RunnableEventKind::OperationInvoked {
                                        port,
                                        operation: ref_last_segment(
                                            iref,
                                            "TARGET-PROVIDED-OPERATION-REF",
                                        ),
                                    })
                                }),
                            _ => None,
                        };
                        if let Some(kind) = kind {
                            parsed_events
                                .entry(runnable_name)
                                .or_default()
                                .push((event_name, kind));
                        }
                    }
                }
                if let Some(runnables) = direct_child(behavior, "RUNNABLES") {
                    for runnable_node in runnables
                        .children()
                        .filter(|child| child.is_element() && child.has_tag_name("RUNNABLE-ENTITY"))
                    {
                        let Some(runnable_name) = child_text(runnable_node, "SHORT-NAME") else {
                            continue;
                        };
                        let runnable_path = format!("{behavior_path}/{runnable_name}");
                        let mut meta = metadata_behavior(
                            &mut domains.behavior,
                            &behavior_file,
                            &runnable_path,
                            "import-runnable",
                        );
                        let runnable_id = RunnableId(
                            domains
                                .behavior
                                .runnables
                                .iter()
                                .map(|item| item.id.get())
                                .max()
                                .unwrap_or(0)
                                + 1,
                        );
                        let mut events = vec![];
                        if let Some(items) = parsed_events.remove(&runnable_name) {
                            for (name, kind) in items {
                                events.push(RunnableEvent {
                                    id: RunnableEventId(next_event),
                                    name,
                                    kind,
                                });
                                next_event += 1;
                            }
                        }
                        let mut data_accesses = vec![];
                        for (container_tag, kind) in [
                            ("DATA-READ-ACCESSS", DataAccessKind::Read),
                            ("DATA-WRITE-ACCESSS", DataAccessKind::Write),
                            ("DATA-SEND-POINTS", DataAccessKind::Send),
                            ("DATA-RECEIVE-POINT-BY-VALUES", DataAccessKind::Receive),
                        ] {
                            for container in runnable_node.children().filter(|child| {
                                child.is_element() && child.has_tag_name(container_tag)
                            }) {
                                for variable in container.children().filter(|child| {
                                    child.is_element() && child.has_tag_name("VARIABLE-ACCESS")
                                }) {
                                    let Some(access_name) = child_text(variable, "SHORT-NAME")
                                    else {
                                        continue;
                                    };
                                    let Some(iref) = variable
                                        .descendants()
                                        .find(|child| child.has_tag_name("AUTOSAR-VARIABLE-IREF"))
                                    else {
                                        continue;
                                    };
                                    let Some(port_path) = direct_child(iref, "PORT-PROTOTYPE-REF")
                                        .and_then(|child| child.text())
                                        .map(str::trim)
                                    else {
                                        continue;
                                    };
                                    let Some(port) = port_paths.get(port_path).copied() else {
                                        continue;
                                    };
                                    data_accesses.push(RunnableDataAccess {
                                        id: DataAccessId(next_access),
                                        name: access_name,
                                        kind,
                                        port,
                                        data_element: ref_last_segment(
                                            iref,
                                            "TARGET-DATA-PROTOTYPE-REF",
                                        ),
                                    });
                                    next_access += 1;
                                }
                            }
                        }
                        let mut parameter_accesses = vec![];
                        if let Some(container) = direct_child(runnable_node, "PARAMETER-ACCESSS") {
                            for access_node in container.children().filter(|child| {
                                child.is_element() && child.has_tag_name("PARAMETER-ACCESS")
                            }) {
                                let Some(name) = child_text(access_node, "SHORT-NAME") else {
                                    continue;
                                };
                                let Some(iref) = access_node
                                    .descendants()
                                    .find(|child| child.has_tag_name("AUTOSAR-PARAMETER-IREF"))
                                else {
                                    continue;
                                };
                                let Some(port_path) = direct_child(iref, "PORT-PROTOTYPE-REF")
                                    .and_then(|child| child.text())
                                    .map(str::trim)
                                else {
                                    continue;
                                };
                                let Some(port) = port_paths.get(port_path).copied() else {
                                    continue;
                                };
                                let kind =
                                    match domains.software.port(port).map(|item| item.direction) {
                                        Some(SwcPortDirection::Provide) => DataAccessKind::Write,
                                        _ => DataAccessKind::Read,
                                    };
                                parameter_accesses.push(crate::model::behavior::ParameterAccess {
                                    id: crate::model::ParameterAccessId(next_parameter),
                                    name,
                                    kind,
                                    port,
                                    data_element: ref_last_segment(
                                        iref,
                                        "TARGET-DATA-PROTOTYPE-REF",
                                    ),
                                });
                                next_parameter += 1;
                            }
                        }
                        let mut server_call_points = vec![];
                        if let Some(container) = direct_child(runnable_node, "SERVER-CALL-POINTS") {
                            for call_node in container.children().filter(|child| {
                                child.is_element()
                                    && matches!(
                                        child.tag_name().name(),
                                        "SYNCHRONOUS-SERVER-CALL-POINT"
                                            | "ASYNCHRONOUS-SERVER-CALL-POINT"
                                    )
                            }) {
                                let Some(name) = child_text(call_node, "SHORT-NAME") else {
                                    continue;
                                };
                                let Some(iref) = direct_child(call_node, "OPERATION-IREF") else {
                                    continue;
                                };
                                let Some(port_path) = direct_child(iref, "CONTEXT-R-PORT-REF")
                                    .and_then(|child| child.text())
                                    .map(str::trim)
                                else {
                                    continue;
                                };
                                let Some(port) = port_paths.get(port_path).copied() else {
                                    continue;
                                };
                                let kind = if call_node.tag_name().name()
                                    == "ASYNCHRONOUS-SERVER-CALL-POINT"
                                {
                                    crate::model::behavior::ServerCallKind::Asynchronous
                                } else {
                                    crate::model::behavior::ServerCallKind::Synchronous
                                };
                                let timeout_ms = descendant_text(call_node, "TIMEOUT")
                                    .and_then(|text| text.parse::<f64>().ok())
                                    .map(|seconds| seconds * 1000.0);
                                server_call_points.push(crate::model::behavior::ServerCallPoint {
                                    id: crate::model::ServerCallPointId(next_call),
                                    name,
                                    kind,
                                    port,
                                    operation: ref_last_segment(
                                        iref,
                                        "TARGET-REQUIRED-OPERATION-REF",
                                    ),
                                    timeout_ms,
                                });
                                next_call += 1;
                            }
                        }
                        let mut runnable = RunnableEntity {
                            id: runnable_id,
                            metadata: meta.clone(),
                            component: component_id,
                            name: runnable_name,
                            description: desc(runnable_node),
                            events,
                            data_accesses,
                            server_call_points,
                            parameter_accesses,
                        };
                        let fp = runnable.content_fingerprint();
                        meta.ownership.baseline = Some(fp);
                        runnable.metadata = meta;
                        domains.behavior.runnables.push(runnable);
                    }
                }
                if let Some(container) = direct_child(behavior, "PER-INSTANCE-MEMORYS") {
                    for memory_node in container.children().filter(|child| {
                        child.is_element() && child.has_tag_name("PER-INSTANCE-MEMORY")
                    }) {
                        let Some(name) = child_text(memory_node, "SHORT-NAME") else {
                            continue;
                        };
                        let path = format!("{behavior_path}/{name}");
                        let meta = metadata_behavior(
                            &mut domains.behavior,
                            &behavior_file,
                            &path,
                            "import-pim",
                        );
                        let type_ref = child_text(memory_node, "TYPE").map(|name| {
                            domains
                                .dictionary
                                .data_types
                                .iter()
                                .find(|item| item.name.eq_ignore_ascii_case(&name))
                                .map(|item| DictionaryTypeRef::Type(item.id))
                                .unwrap_or(DictionaryTypeRef::Base(name))
                        });
                        let id = domains.behavior.next_per_instance_memory_id();
                        domains.behavior.per_instance_memories.push(
                            crate::model::behavior::PerInstanceMemory {
                                id,
                                metadata: meta,
                                component: component_id,
                                name,
                                description: desc(memory_node),
                                ty: type_ref,
                                init_value: descendant_text(memory_node, "INIT-VALUE"),
                            },
                        );
                    }
                }
                for (container_tag, explicit) in [
                    ("EXPLICIT-INTER-RUNNABLE-VARIABLES", true),
                    ("IMPLICIT-INTER-RUNNABLE-VARIABLES", false),
                ] {
                    if let Some(container) = direct_child(behavior, container_tag) {
                        for variable_node in container.children().filter(|child| {
                            child.is_element() && child.has_tag_name("VARIABLE-DATA-PROTOTYPE")
                        }) {
                            let Some(name) = child_text(variable_node, "SHORT-NAME") else {
                                continue;
                            };
                            let path = format!("{behavior_path}/{name}");
                            let meta = metadata_behavior(
                                &mut domains.behavior,
                                &behavior_file,
                                &path,
                                "import-irv",
                            );
                            let type_ref = reference_path(variable_node, "TYPE-TREF").map(|path| {
                                type_ref_from_path(&type_paths, &domains.dictionary, &path)
                            });
                            let id = domains.behavior.next_inter_runnable_variable_id();
                            domains.behavior.inter_runnable_variables.push(
                                crate::model::behavior::InterRunnableVariable {
                                    id,
                                    metadata: meta,
                                    component: component_id,
                                    name,
                                    description: desc(variable_node),
                                    ty: type_ref,
                                    init_value: descendant_text(variable_node, "VALUE"),
                                    explicit,
                                    read_by: vec![],
                                    written_by: vec![],
                                },
                            );
                        }
                    }
                }
                // IRV read/write access points belong to runnables.
                let mut irv_accesses: Vec<(String, u32, bool)> = vec![];
                if let Some(runnables_node) = direct_child(behavior, "RUNNABLES") {
                    for runnable_node in runnables_node
                        .children()
                        .filter(|child| child.is_element() && child.has_tag_name("RUNNABLE-ENTITY"))
                    {
                        let Some(runnable_name) = child_text(runnable_node, "SHORT-NAME") else {
                            continue;
                        };
                        let Some(runnable_id) = domains
                            .behavior
                            .runnables
                            .iter()
                            .find(|runnable| {
                                runnable.component == component_id
                                    && runnable.name.eq_ignore_ascii_case(&runnable_name)
                            })
                            .map(|runnable| runnable.id.get())
                        else {
                            continue;
                        };
                        for (container_tag, is_write) in [
                            ("READ-LOCAL-VARIABLES", false),
                            ("WRITTEN-LOCAL-VARIABLES", true),
                        ] {
                            let Some(container) = direct_child(runnable_node, container_tag) else {
                                continue;
                            };
                            for access in container.children().filter(|child| {
                                child.is_element() && child.has_tag_name("VARIABLE-ACCESS")
                            }) {
                                let Some(reference) = descendant_text(access, "LOCAL-VARIABLE-REF")
                                else {
                                    continue;
                                };
                                let variable_name = reference
                                    .rsplit('/')
                                    .next()
                                    .unwrap_or(reference.as_str())
                                    .to_string();
                                irv_accesses.push((variable_name, runnable_id, is_write));
                            }
                        }
                    }
                }
                for (variable_name, runnable_id, is_write) in irv_accesses {
                    if let Some(variable) = domains
                        .behavior
                        .inter_runnable_variables
                        .iter_mut()
                        .find(|variable| {
                            variable.component == component_id
                                && variable.name.eq_ignore_ascii_case(&variable_name)
                        })
                    {
                        let list = if is_write {
                            &mut variable.written_by
                        } else {
                            &mut variable.read_by
                        };
                        let runnable_id = RunnableId(runnable_id);
                        if !list.contains(&runnable_id) {
                            list.push(runnable_id);
                        }
                    }
                }
                if let Some(container) = direct_child(behavior, "SERVICE-DEPENDENCYS") {
                    for need_node in container.children().filter(|child| {
                        child.is_element() && child.has_tag_name("SWC-SERVICE-DEPENDENCY")
                    }) {
                        let Some(name) = child_text(need_node, "SHORT-NAME") else {
                            continue;
                        };
                        let path = format!("{behavior_path}/{name}");
                        let meta = metadata_behavior(
                            &mut domains.behavior,
                            &behavior_file,
                            &path,
                            "import-bsw-need",
                        );
                        let id = domains.behavior.next_bsw_service_need_id();
                        domains.behavior.bsw_service_needs.push(
                            crate::model::behavior::BswServiceNeed {
                                id,
                                metadata: meta,
                                component: component_id,
                                name,
                                service: desc(need_node).unwrap_or_default(),
                            },
                        );
                    }
                }
            }
        }
    }

    let mut element_paths: BTreeMap<String, DictionaryElementId> = BTreeMap::new();
    for interface in &domains.dictionary.interfaces {
        let path = format!(
            "{}/{}",
            interface.package.trim_end_matches('/'),
            interface.name
        );
        for element in &interface.elements {
            element_paths.insert(format!("{path}/{}", element.name), element.id);
        }
    }

    // Compositions (types, prototypes, ports and connectors).
    let composition_nodes: Vec<String> = paths_by_tag
        .get("COMPOSITION-SW-COMPONENT-TYPE")
        .cloned()
        .unwrap_or_default();
    let mut composition_paths: BTreeMap<String, SwCompositionId> = BTreeMap::new();
    for path in &composition_nodes {
        let node = objects[path];
        let Some(name) = child_text(node, "SHORT-NAME") else {
            continue;
        };
        let file = file_for(path);
        let mut meta = metadata_software(&mut domains.software, &file, path, "import-composition");
        let id = domains.software.next_composition_id();
        let composition = SwComposition {
            id,
            metadata: meta.clone(),
            name,
            package: package_of(path),
            description: desc(node),
            prototypes: vec![],
            connectors: vec![],
        };
        let fp = composition.content_fingerprint();
        meta.ownership.baseline = Some(fp);
        let mut composition = composition;
        composition.metadata = meta;
        domains.software.compositions.push(composition);
        composition_paths.insert(path.clone(), id);
        for port_node in node.descendants().filter(|child| {
            child.is_element()
                && matches!(
                    child.tag_name().name(),
                    "P-PORT-PROTOTYPE" | "R-PORT-PROTOTYPE" | "PR-PORT-PROTOTYPE"
                )
        }) {
            let Some(port_name) = child_text(port_node, "SHORT-NAME") else {
                continue;
            };
            let direction = match port_node.tag_name().name() {
                "R-PORT-PROTOTYPE" => SwcPortDirection::Require,
                "PR-PORT-PROTOTYPE" => SwcPortDirection::ProvideRequire,
                _ => SwcPortDirection::Provide,
            };
            let interface_ref = port_node
                .children()
                .find(|child| {
                    child.is_element()
                        && matches!(
                            child.tag_name().name(),
                            "PROVIDED-INTERFACE-TREF"
                                | "REQUIRED-INTERFACE-TREF"
                                | "PROVIDED-REQUIRED-INTERFACE-TREF"
                                | "PORT-INTERFACE-TREF"
                                | "SERVICE-INTERFACE-TREF"
                        )
                })
                .and_then(|child| child.text())
                .map(str::trim)
                .map(str::to_string);
            let interface = interface_ref
                .as_deref()
                .and_then(|reference| interface_paths.get(reference).copied());
            let mut init_value = None;
            let mut is_queued = false;
            for com_spec in port_node.children().filter(|child| {
                child.is_element()
                    && matches!(
                        child.tag_name().name(),
                        "PROVIDED-COM-SPECS" | "REQUIRED-COM-SPECS"
                    )
            }) {
                for spec in com_spec.children().filter(|child| child.is_element()) {
                    let tag = spec.tag_name().name();
                    if tag.contains("QUEUED") && !tag.contains("NONQUEUED") {
                        is_queued = true;
                    }
                    if let Some(value) =
                        descendant_text(spec, "VALUE").and_then(|text| text.parse::<f64>().ok())
                    {
                        init_value = Some(value);
                    }
                }
            }
            let mut meta = metadata_software(
                &mut domains.software,
                &file,
                &format!("{path}/{port_name}"),
                "import-port",
            );
            let port = SwcPort {
                id: domains.software.next_port_id(),
                metadata: meta.clone(),
                owner: SwcPortOwner::Composition(id),
                name: port_name.clone(),
                direction,
                interface,
                description: desc(port_node),
                com_spec: SwcPortComSpec {
                    init_value,
                    is_queued,
                },
            };
            let port_id = port.id;
            meta.ownership.arxml_path = Some(path.clone());
            let mut port = port;
            port.metadata = meta;
            domains.software.ports.push(port);
            port_paths.insert(format!("{path}/{port_name}"), port_id);
        }
    }
    let mut prototype_paths: BTreeMap<
        String,
        (SwCompositionId, SwComponentPrototypeId, SwComponentTypeRef),
    > = BTreeMap::new();
    for path in &composition_nodes {
        let node = objects[path];
        let Some(composition_id) = composition_paths.get(path).copied() else {
            continue;
        };
        let file = file_for(path);
        let Some(prototypes) = direct_child(node, "COMPONENTS") else {
            continue;
        };
        for prototype_node in prototypes
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("SW-COMPONENT-PROTOTYPE"))
        {
            let Some(name) = child_text(prototype_node, "SHORT-NAME") else {
                continue;
            };
            let Some(type_path) = reference_path(prototype_node, "TYPE-TREF") else {
                continue;
            };
            let ty = if let Some(id) = component_paths.get(&type_path) {
                SwComponentTypeRef::Component(*id)
            } else if let Some(id) = composition_paths.get(&type_path) {
                SwComponentTypeRef::Composition(*id)
            } else {
                continue;
            };
            let prototype_path = format!("{path}/{name}");
            let meta = metadata_software(
                &mut domains.software,
                &file,
                &prototype_path,
                "import-prototype",
            );
            let id = domains.software.next_prototype_id();
            prototype_paths.insert(prototype_path, (composition_id, id, ty));
            if let Some(composition) = domains.software.composition_mut(composition_id) {
                composition.prototypes.push(SwComponentPrototype {
                    id,
                    metadata: meta,
                    name,
                    ty,
                });
            }
        }
    }
    for path in &composition_nodes {
        let node = objects[path];
        let Some(composition_id) = composition_paths.get(path).copied() else {
            continue;
        };
        let file = file_for(path);
        let Some(connectors) = direct_child(node, "CONNECTORS") else {
            continue;
        };
        for connector_node in connectors.children().filter(|child| child.is_element()) {
            let Some(name) = child_text(connector_node, "SHORT-NAME") else {
                continue;
            };
            let connector = match connector_node.tag_name().name() {
                "ASSEMBLY-SW-CONNECTOR" => {
                    let Some(provider_node) = direct_child(connector_node, "PROVIDER-IREF") else {
                        continue;
                    };
                    let Some(requester_node) = direct_child(connector_node, "REQUESTER-IREF")
                    else {
                        continue;
                    };
                    let Some(provider) =
                        parse_endpoint_ref(provider_node, &prototype_paths, &port_paths)
                    else {
                        continue;
                    };
                    let Some(requester) =
                        parse_endpoint_ref(requester_node, &prototype_paths, &port_paths)
                    else {
                        continue;
                    };
                    let meta = metadata_software(
                        &mut domains.software,
                        &file,
                        &format!("{path}/{name}"),
                        "import-connector",
                    );
                    let id = domains.software.next_connector_id();
                    SwConnector::Assembly {
                        id,
                        metadata: meta,
                        name,
                        provider,
                        requester,
                    }
                }
                "DELEGATION-SW-CONNECTOR" => {
                    let Some(inner_node) = direct_child(connector_node, "INNER-PORT-IREF")
                        .and_then(|node| {
                            node.children().find(|child| {
                                child.is_element()
                                    && child.tag_name().name().contains("PORT-IN-COMPOSITION")
                            })
                        })
                    else {
                        continue;
                    };
                    let Some(inner) = parse_endpoint_ref(inner_node, &prototype_paths, &port_paths)
                    else {
                        continue;
                    };
                    let Some(outer_port) = reference_path(connector_node, "OUTER-PORT-REF")
                        .and_then(|reference| port_paths.get(&reference).copied())
                    else {
                        continue;
                    };
                    let meta = metadata_software(
                        &mut domains.software,
                        &file,
                        &format!("{path}/{name}"),
                        "import-connector",
                    );
                    let id = domains.software.next_connector_id();
                    SwConnector::Delegation {
                        id,
                        metadata: meta,
                        name,
                        outer_port,
                        inner,
                    }
                }
                _ => continue,
            };
            if let Some(composition) = domains.software.composition_mut(composition_id) {
                composition.connectors.push(connector);
            }
        }
    }

    // System root composition prototypes, SWC-to-ECU deployments and
    // SenderReceiver-to-SystemSignal mappings.
    let system_nodes: Vec<String> = paths_by_tag.get("SYSTEM").cloned().unwrap_or_default();
    let mut root_prototype_paths: BTreeMap<String, SwCompositionId> = BTreeMap::new();
    for system_path in &system_nodes {
        let node = objects[system_path];
        if let Some(roots) = direct_child(node, "ROOT-SOFTWARE-COMPOSITIONS") {
            for root in roots.children().filter(|child| {
                child.is_element() && child.has_tag_name("ROOT-SW-COMPOSITION-PROTOTYPE")
            }) {
                let Some(root_name) = child_text(root, "SHORT-NAME") else {
                    continue;
                };
                let Some(composition_path) = reference_path(root, "SOFTWARE-COMPOSITION-TREF")
                else {
                    continue;
                };
                if let Some(composition_id) = composition_paths.get(&composition_path) {
                    root_prototype_paths
                        .insert(format!("{system_path}/{root_name}"), *composition_id);
                }
            }
        }
    }
    let mut deployment_names: BTreeMap<String, u32> = BTreeMap::new();
    for system_path in &system_nodes {
        let node = objects[system_path];
        let file = file_for(system_path);
        let Some(mappings_node) = direct_child(node, "MAPPINGS") else {
            continue;
        };
        for system_mapping in mappings_node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("SYSTEM-MAPPING"))
        {
            if let Some(sw_mappings) = direct_child(system_mapping, "SW-MAPPINGS") {
                for mapping_node in sw_mappings
                    .children()
                    .filter(|child| child.is_element() && child.has_tag_name("SWC-TO-ECU-MAPPING"))
                {
                    let base_name = child_text(mapping_node, "SHORT-NAME")
                        .unwrap_or_else(|| "Deployment".into());
                    let Some(ecu) = reference_path(mapping_node, "ECU-INSTANCE-REF")
                        .and_then(|path| resolve_ecu(comm, &path))
                    else {
                        continue;
                    };
                    let irefs = direct_child(mapping_node, "COMPONENT-IREFS")
                        .into_iter()
                        .flat_map(|container| {
                            container.children().filter(|child| {
                                child.is_element() && child.has_tag_name("COMPONENT-IREF")
                            })
                        })
                        .collect::<Vec<_>>();
                    let multiple = irefs.len() > 1;
                    for (index, iref) in irefs.iter().enumerate() {
                        let context = reference_path(*iref, "CONTEXT-COMPONENT-REF")
                            .and_then(|path| prototype_paths.get(&path).map(|entry| entry.1));
                        let target = reference_path(*iref, "TARGET-COMPONENT-REF")
                            .and_then(|path| prototype_paths.get(&path).map(|entry| entry.1));
                        let Some(prototype) = target.or(context) else {
                            continue;
                        };
                        let mut name = if multiple {
                            format!("{base_name}_{}", index + 1)
                        } else {
                            base_name.clone()
                        };
                        let count = deployment_names.entry(name.clone()).or_default();
                        *count += 1;
                        if *count > 1 {
                            name = format!("{name}_{count}");
                        }
                        let meta = metadata_software(
                            &mut domains.software,
                            &file,
                            &format!("{system_path}/{}", name),
                            "import-deployment",
                        );
                        let id = domains.software.next_deployment_id();
                        domains.software.deployments.push(SwcDeployment {
                            id,
                            metadata: meta,
                            name,
                            target: SwcDeploymentTarget::Prototype { prototype },
                            ecu,
                        });
                    }
                }
            }
            if let Some(data_mappings) = direct_child(system_mapping, "DATA-MAPPINGS") {
                for mapping_node in data_mappings.children().filter(|child| {
                    child.is_element() && child.has_tag_name("SENDER-RECEIVER-TO-SIGNAL-MAPPING")
                }) {
                    let Some(iref) = direct_child(mapping_node, "DATA-ELEMENT-IREF") else {
                        continue;
                    };
                    let Some(port) = reference_path(iref, "CONTEXT-PORT-REF")
                        .and_then(|path| port_paths.get(&path).copied())
                    else {
                        continue;
                    };
                    let Some(prototype) = reference_path(iref, "CONTEXT-COMPONENT-REF")
                        .and_then(|path| prototype_paths.get(&path).map(|entry| entry.1))
                    else {
                        continue;
                    };
                    let Some(composition) = reference_path(iref, "CONTEXT-COMPOSITION-REF")
                        .and_then(|path| root_prototype_paths.get(&path).copied())
                    else {
                        continue;
                    };
                    let Some(data_element) = reference_path(iref, "TARGET-DATA-PROTOTYPE-REF")
                        .and_then(|path| element_paths.get(&path).copied())
                    else {
                        continue;
                    };
                    let Some(signal) = reference_path(mapping_node, "SYSTEM-SIGNAL-REF")
                        .and_then(|path| resolve_system_signal(comm, &path))
                    else {
                        continue;
                    };
                    let direction =
                        match child_text(mapping_node, "COMMUNICATION-DIRECTION").as_deref() {
                            Some("IN") => Some(MappingDirection::In),
                            Some("OUT") => Some(MappingDirection::Out),
                            _ => None,
                        };
                    let port_name = domains
                        .software
                        .port(port)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| "Port".into());
                    let signal_name = comm
                        .system_signal(signal)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("Signal{}", signal.get()));
                    let base = format!("{signal_name}_{port_name}");
                    let mut name = base.clone();
                    let mut suffix = 2;
                    while domains
                        .mapping
                        .mappings
                        .iter()
                        .any(|item| item.name.eq_ignore_ascii_case(&name))
                    {
                        name = format!("{base}_{suffix}");
                        suffix += 1;
                    }
                    let id = domains.mapping.next_mapping_id();
                    let metadata = ObjectMetadata {
                        stable_id: domains.mapping.take_identity("import-mapping"),
                        ownership: Ownership::imported(
                            file.clone(),
                            Some(format!("{system_path}/{name}")),
                            "",
                        ),
                    };
                    domains.mapping.mappings.push(SystemMapping {
                        id,
                        metadata,
                        name,
                        signal,
                        data_element: Some(data_element),
                        port: Some(port),
                        prototype: Some(prototype),
                        composition: Some(composition),
                        runnable: None,
                        data_access: None,
                        simulink_element: None,
                        direction,
                    });
                }
            }
        }
    }

    domains
}

fn scale_text_value(scale: Node<'_, '_>) -> Option<String> {
    scale
        .descendants()
        .find(|child| child.is_element() && child.has_tag_name("VT"))
        .and_then(|child| child.text())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

pub(crate) fn parse_entries(entries: &[(String, String)]) -> ProjectDomains {
    parse(entries, &Comm::default())
}

pub(crate) fn parse_entries_with_comm(entries: &[(String, String)], comm: &Comm) -> ProjectDomains {
    parse(entries, comm)
}
