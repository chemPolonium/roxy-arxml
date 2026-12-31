//! Test-time ARXML validation against the AUTOSAR XSD specification.
//!
//! `autosar-data-specification` carries the merged element/attribute metadata
//! from all AUTOSAR 4 XSD revisions. These tests walk the files our writers
//! and samples produce and check them against the exact schema revision named
//! by `xsi:schemaLocation`, so schema regressions are caught without MATLAB or
//! Vector tools.

use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use autosar_data_specification::{
    AttributeName, AutosarVersion, CharacterDataSpec, ContentMode, ElementMultiplicity,
    ElementName, ElementType, EnumItem,
};
use roxmltree::{Document, Node};

const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// Validate one ARXML document against the schema revision it names.
fn validate_arxml(text: &str) -> Result<(), Vec<String>> {
    let document = Document::parse(text).map_err(|error| vec![format!("XML parse: {error}")])?;
    let root = document.root_element();
    if root.tag_name().name() != "AUTOSAR" {
        return Err(vec![format!(
            "root element is <{}>, not <AUTOSAR>",
            root.tag_name().name()
        )]);
    }
    let schema = root
        .attribute((XSI, "schemaLocation"))
        .and_then(|value| value.split_whitespace().last())
        .ok_or_else(|| vec!["missing xsi:schemaLocation".to_string()])?;
    let version = AutosarVersion::from_str(schema)
        .map_err(|_| vec![format!("unknown AUTOSAR schema {schema}")])?;
    let mut validator = Validator {
        version,
        version_mask: version as u32,
        errors: vec![],
    };
    validator.check_element(root, ElementType::ROOT, "AUTOSAR");
    if validator.errors.is_empty() {
        Ok(())
    } else {
        Err(validator.errors)
    }
}

struct Validator {
    version: AutosarVersion,
    version_mask: u32,
    errors: Vec<String>,
}

impl Validator {
    fn error(&mut self, path: &str, message: impl Into<String>) {
        self.errors.push(format!("{path}: {}", message.into()));
    }

    fn check_element(&mut self, node: Node, elem_type: ElementType, path: &str) {
        self.check_attributes(node, elem_type, path);
        self.check_character_content(node, elem_type, path);

        if elem_type.is_named_in_version(self.version)
            && !node
                .children()
                .any(|child| child.is_element() && child.tag_name().name() == "SHORT-NAME")
        {
            self.error(path, "missing required SHORT-NAME");
        }

        let mut counts: HashMap<String, usize> = HashMap::new();
        let mut previous: Option<Vec<usize>> = None;
        for child in node.children().filter(|child| child.is_element()) {
            let name_text = child.tag_name().name();
            let child_path = format!("{path}/{name_text}");
            let name = match ElementName::from_str(name_text) {
                Ok(name) => name,
                Err(_) => {
                    self.error(&child_path, format!("unknown AUTOSAR element {name_text}"));
                    continue;
                }
            };

            let (child_type, indices) = match elem_type.find_sub_element(name, self.version_mask) {
                Some(found) => found,
                None => {
                    if let Some((child_type, indices)) = elem_type.find_sub_element(name, u32::MAX)
                    {
                        let allowed = elem_type
                            .get_sub_element_version_mask(&indices)
                            .unwrap_or_default();
                        self.error(
                            &child_path,
                            format!(
                                "element {name_text} is not allowed by {} (defined for {allowed:#x})",
                                self.version.describe()
                            ),
                        );
                        (child_type, indices)
                    } else {
                        self.error(
                            &child_path,
                            format!("element {name_text} is not a valid child of this element"),
                        );
                        continue;
                    }
                }
            };

            if let Some(previous) = &previous
                && let Some(group) = elem_type.find_common_group(previous, &indices)
                && group.content_mode() == ContentMode::Choice
            {
                self.error(
                    &child_path,
                    format!("element {name_text} conflicts with the previous choice"),
                );
            }

            if matches!(
                elem_type.get_sub_element_container_mode(&indices),
                Some(ContentMode::Sequence | ContentMode::Choice)
            ) && let Some(multiplicity) = elem_type.get_sub_element_multiplicity(&indices)
                && multiplicity != ElementMultiplicity::Any
            {
                let count = counts.entry(name_text.to_string()).or_default();
                *count += 1;
                if *count > 1 {
                    self.error(
                        &child_path,
                        format!(
                            "element {name_text} occurs more than once but {:?} allows one",
                            multiplicity
                        ),
                    );
                }
            }

            previous = Some(indices.to_vec());
            self.check_element(child, child_type, &child_path);
        }
    }

    fn check_attributes(&mut self, node: Node, elem_type: ElementType, path: &str) {
        let mut seen: HashSet<AttributeName> = HashSet::new();
        // The XSD declares xmlns declarations as required attributes on the root
        // element. roxmltree exposes them through `namespaces`, not `attributes`.
        for namespace in node.namespaces() {
            let name_text = match namespace.name() {
                Some(prefix) => format!("xmlns:{prefix}"),
                None => "xmlns".to_string(),
            };
            if let Ok(name) = AttributeName::from_str(&name_text) {
                seen.insert(name);
            }
        }
        for attribute in node.attributes() {
            let name_text = match attribute.namespace() {
                None => attribute.name().to_string(),
                Some(XSI) => format!("xsi:{}", attribute.name()),
                Some("http://www.w3.org/XML/1998/namespace") => {
                    format!("xml:{}", attribute.name())
                }
                Some(_) => continue,
            };
            let name = match AttributeName::from_str(&name_text) {
                Ok(name) => name,
                Err(_) => {
                    self.error(path, format!("unknown AUTOSAR attribute {name_text}"));
                    continue;
                }
            };
            let Some(spec) = elem_type.find_attribute_spec(name) else {
                self.error(path, format!("attribute {name_text} is not allowed here"));
                continue;
            };
            if spec.version & self.version_mask == 0 {
                self.error(
                    path,
                    format!(
                        "attribute {name_text} is not allowed by {}",
                        self.version.describe()
                    ),
                );
            }
            if !seen.insert(name) {
                self.error(path, format!("attribute {name_text} occurs more than once"));
            }
            self.check_character_data(
                attribute.value(),
                spec.spec,
                &format!("{path}/@{name_text}"),
            );
        }

        for (name, _, required) in elem_type.attribute_spec_iter() {
            if !required {
                continue;
            }
            let Some(spec) = elem_type.find_attribute_spec(name) else {
                continue;
            };
            if spec.version & self.version_mask != 0 && !seen.contains(&name) {
                self.error(path, format!("missing required attribute {name:?}"));
            }
        }
    }

    fn check_character_content(&mut self, node: Node, elem_type: ElementType, path: &str) {
        let text: String = node
            .children()
            .filter(|child| child.is_text())
            .filter_map(|child| child.text())
            .collect();
        let trimmed = text.trim_matches(|ch: char| ch.is_ascii_whitespace());
        if let Some(spec) = elem_type.chardata_spec() {
            if !trimmed.is_empty() {
                self.check_character_data(&text, spec, path);
            }
        } else if !trimmed.is_empty() {
            self.error(path, "character content is not allowed here");
        }
    }

    fn check_character_data(&mut self, value: &str, spec: &CharacterDataSpec, path: &str) {
        let trimmed = value.trim_matches(|ch: char| ch.is_ascii_whitespace());
        match spec {
            CharacterDataSpec::Enum { items } => match EnumItem::from_str(trimmed) {
                Ok(item) => match items.version_mask(item) {
                    Some(mask) if mask & self.version_mask != 0 => {}
                    Some(_) => self.error(
                        path,
                        format!(
                            "enum value {trimmed:?} is not allowed by {}",
                            self.version.describe()
                        ),
                    ),
                    None => self.error(path, format!("enum value {trimmed:?} is not valid here")),
                },
                Err(_) => self.error(path, format!("enum value {trimmed:?} is not valid here")),
            },
            CharacterDataSpec::Pattern {
                check_fn,
                regex,
                max_length,
            } => {
                if let Some(max) = max_length
                    && trimmed.len() > *max
                {
                    self.error(
                        path,
                        format!("value {trimmed:?} is longer than {max} bytes"),
                    );
                }
                if !check_fn(trimmed.as_bytes()) {
                    self.error(path, format!("value {trimmed:?} does not match /{regex}/"));
                }
            }
            CharacterDataSpec::String {
                preserve_whitespace,
                max_length,
            } => {
                let checked = if *preserve_whitespace { value } else { trimmed };
                if let Some(max) = max_length
                    && checked.len() > *max
                {
                    self.error(
                        path,
                        format!("value {checked:?} is longer than {max} bytes"),
                    );
                }
            }
            CharacterDataSpec::UnsignedInteger => {
                if trimmed.parse::<u64>().is_err() {
                    self.error(
                        path,
                        format!("value {trimmed:?} is not an unsigned integer"),
                    );
                }
            }
            CharacterDataSpec::Float => {
                if trimmed.parse::<f64>().is_err() {
                    self.error(path, format!("value {trimmed:?} is not a float"));
                }
            }
        }
    }
}

fn sample(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("samples")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn arxml_samples_match_the_autosar_specification() {
    for name in [
        "flexray-demo.arxml",
        "comfort-matrix.arxml",
        "powertrain-matrix.arxml",
        "structured-interface.arxml",
        "dictionary-swc.arxml",
    ] {
        let text = sample(name);
        if let Err(errors) = validate_arxml(&text) {
            panic!(
                "{name} has {} schema violations:\n{}",
                errors.len(),
                errors.join("\n")
            );
        }
    }
}
#[test]
fn the_schema_validator_rejects_invalid_arxml() {
    let valid = sample("comfort-matrix.arxml");

    let unknown_child = valid.replace(
        "<IDENTIFIER>256</IDENTIFIER>",
        "<IDENTIFIER>256</IDENTIFIER><BOGUS-ELEMENT/>",
    );
    let errors = validate_arxml(&unknown_child).expect_err("unknown child must be rejected");
    assert!(
        errors.iter().any(|error| error.contains("BOGUS-ELEMENT")),
        "{errors:?}"
    );

    let bad_enum = valid.replace(
        "<CAN-ADDRESSING-MODE>STANDARD</CAN-ADDRESSING-MODE>",
        "<CAN-ADDRESSING-MODE>BOGUS</CAN-ADDRESSING-MODE>",
    );
    let errors = validate_arxml(&bad_enum).expect_err("bad enum value must be rejected");
    assert!(
        errors.iter().any(|error| error.contains("BOGUS")),
        "{errors:?}"
    );

    let bad_short_name = valid.replace(
        "<SHORT-NAME>ComfortBus</SHORT-NAME>",
        "<SHORT-NAME>1ComfortBus</SHORT-NAME>",
    );
    let errors = validate_arxml(&bad_short_name).expect_err("bad SHORT-NAME must be rejected");
    assert!(
        errors.iter().any(|error| error.contains("SHORT-NAME")),
        "{errors:?}"
    );
}

#[test]
fn generated_interface_arxml_matches_the_autosar_specification() {
    for schema in [
        crate::model::SchemaVersion::R21_11,
        crate::model::SchemaVersion::R23_11,
        crate::model::SchemaVersion::R4_3_1,
    ] {
        let mut project = crate::mock::sample(None);
        project.schema = schema;
        crate::model::apply_generation(&mut project);
        let plan = crate::model::plan_export(&project);
        let (text, report) = crate::export::arxml(&project, &plan);
        assert!(!text.is_empty(), "{}", report.headline());
        if let Err(errors) = validate_arxml(&text) {
            panic!(
                "interface ARXML for {schema:?} has {} schema violations:\n{}",
                errors.len(),
                errors.join("\n")
            );
        }
    }
}

#[test]
fn generated_domain_arxml_matches_the_autosar_specification() {
    for schema in [
        crate::model::SchemaVersion::R21_11,
        crate::model::SchemaVersion::R23_11,
        crate::model::SchemaVersion::R4_3_1,
    ] {
        let project = crate::domain_export::sample_domain_project(schema);
        let (text, report) = crate::domain_export::arxml(&project);
        assert!(!text.is_empty(), "{}", report.headline());
        if let Err(errors) = validate_arxml(&text) {
            panic!(
                "domain ARXML for {schema:?} has {} schema violations:\n{}",
                errors.len(),
                errors.join("\n")
            );
        }
    }
}

#[test]
fn generated_system_arxml_matches_the_autosar_specification() {
    for schema in [
        crate::model::SchemaVersion::R21_11,
        crate::model::SchemaVersion::R23_11,
        crate::model::SchemaVersion::R4_3_1,
    ] {
        let project = crate::domain_export::sample_system_project(schema);
        let (text, report) = crate::system_export::arxml(&project);
        assert!(!text.is_empty(), "{}", report.headline());
        if let Err(errors) = validate_arxml(&text) {
            panic!(
                "system ARXML for {schema:?} has {} schema violations:\n{}",
                errors.len(),
                errors.join("\n")
            );
        }
        for ecu in project.comm.ecus.iter().take(2) {
            let (extract, report) = crate::system_export::ecu_extract(&project, ecu.id);
            assert!(!extract.is_empty(), "{}", report.headline());
            if let Err(errors) = validate_arxml(&extract) {
                panic!(
                    "ECU {} system extract for {schema:?} has {} schema violations:\n{}",
                    ecu.name,
                    errors.len(),
                    errors.join("\n")
                );
            }
        }
    }
}

#[test]
fn generated_matrix_arxml_matches_the_autosar_specification() {
    for schema in [
        crate::model::SchemaVersion::R21_11,
        crate::model::SchemaVersion::R23_11,
        crate::model::SchemaVersion::R4_3_1,
    ] {
        let mut project = crate::mock::sample(None);
        project.schema = schema;
        crate::model::apply_generation(&mut project);
        let (text, report) = crate::matrix_write::arxml(&project);
        assert!(!text.is_empty(), "{}", report.headline());
        if let Err(errors) = validate_arxml(&text) {
            panic!(
                "matrix ARXML for {schema:?} has {} schema violations:\n{}",
                errors.len(),
                errors.join("\n")
            );
        }
    }
}
