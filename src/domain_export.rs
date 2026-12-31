//! ARXML writer for the independent data dictionary and basic SWC model.
//!
//! This writer is additive to the existing matrix/interface exporters: it writes
//! dictionary types/interfaces/configurations and the SWC types/ports designed
//! in `Project::domains`.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::arxml::package_tree::PackageTree;
use crate::export::{base_type_shape, check_references, escape, identifier_ok, number};
use crate::model::behavior::{BehaviorState, DataAccessKind, RunnableEntity, RunnableEventKind};
use crate::model::dictionary::{
    DataTypeCategory, DataTypeRole, DictionaryCompuMethodCategory, DictionaryDataType,
    DictionaryInterface, DictionaryInterfaceKind, DictionaryState, DictionaryTypeRef,
};
use crate::model::mapping::{MappingDirection, MappingState};
use crate::model::software::{
    PortEndpoint, SoftwareState, SwComponentTypeRef, SwComposition, SwConnector, SwcComponent,
    SwcDeploymentTarget, SwcKind, SwcPort, SwcPortDirection, SwcPortOwner,
};
use crate::model::{
    Comm, DictionaryElementId, Key, Kind, Project, ReportKind, ReportLine, SwCompositionId,
};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DomainExportReport {
    pub stamp: String,
    pub path: Option<String>,
    pub types: usize,
    pub interfaces: usize,
    pub components: usize,
    pub ports: usize,
    pub lines: Vec<ReportLine>,
}

impl DomainExportReport {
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
        format!(
            "Wrote {} dictionary types, {} dictionary interfaces, {} components, {} ports",
            self.types, self.interfaces, self.components, self.ports
        )
    }

    pub fn blocked(&self) -> bool {
        self.lines
            .iter()
            .any(|line| line.kind == ReportKind::Blocked)
    }
}

pub fn default_name(project: &str) -> String {
    format!("{project}_Domains.arxml")
}

fn normalize_package(package: &str, fallback: &str) -> String {
    let trimmed = package.trim().trim_matches('/');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        format!("/{trimmed}")
    }
}

fn type_path(data_type: &DictionaryDataType) -> String {
    format!(
        "{}/{}",
        normalize_package(&data_type.package, "DataDictionary/Types"),
        data_type.name
    )
}

fn interface_path(interface: &DictionaryInterface) -> String {
    format!(
        "{}/{}",
        normalize_package(&interface.package, "DataDictionary/Interfaces"),
        interface.name
    )
}

fn component_path(component: &SwcComponent) -> String {
    format!(
        "{}/{}",
        normalize_package(&component.package, "SoftwareComponents"),
        component.name
    )
}

fn component_tag(component: &SwcComponent) -> &'static str {
    match component.kind {
        SwcKind::Application => "APPLICATION-SW-COMPONENT-TYPE",
        SwcKind::SensorActuator => "SENSOR-ACTUATOR-SW-COMPONENT-TYPE",
        SwcKind::Service => "SERVICE-SW-COMPONENT-TYPE",
    }
}

fn composition_path(composition: &SwComposition) -> String {
    format!(
        "{}/{}",
        normalize_package(&composition.package, "SoftwareComponents"),
        composition.name
    )
}

fn interface_element_path(
    dictionary: &DictionaryState,
    element_id: DictionaryElementId,
) -> Option<(String, String, DictionaryInterfaceKind)> {
    for interface in &dictionary.interfaces {
        if let Some(element) = interface.elements.iter().find(|item| item.id == element_id) {
            return Some((
                format!("{}/{}", interface_path(interface), element.name),
                interface_path(interface),
                interface.kind,
            ));
        }
    }
    None
}

fn system_name(project_name: &str) -> String {
    let base = crate::export::identifier(project_name.trim());
    if base.is_empty() {
        "RoxySystem".into()
    } else {
        format!("{base}System")
    }
}

fn type_desc(data_type: &DictionaryDataType) -> &'static str {
    match data_type.role {
        DataTypeRole::Application => match data_type.category {
            DataTypeCategory::Primitive
            | DataTypeCategory::Enumeration
            | DataTypeCategory::FixedPoint => "APPLICATION-PRIMITIVE-DATA-TYPE",
            DataTypeCategory::FixedArray => "APPLICATION-ARRAY-DATA-TYPE",
            DataTypeCategory::Record => "APPLICATION-RECORD-DATA-TYPE",
        },
        DataTypeRole::Implementation => "IMPLEMENTATION-DATA-TYPE",
    }
}

fn ref_dest(dictionary: &DictionaryState, reference: &DictionaryTypeRef) -> &'static str {
    match reference {
        DictionaryTypeRef::Base(_) => "SW-BASE-TYPE",
        DictionaryTypeRef::Type(id) => dictionary
            .data_type(*id)
            .map(type_desc)
            .unwrap_or("IMPLEMENTATION-DATA-TYPE"),
    }
}

fn ref_path(dictionary: &DictionaryState, reference: &DictionaryTypeRef) -> String {
    dictionary.type_ref_path(reference)
}

fn impl_ref_path(dictionary: &DictionaryState, reference: &DictionaryTypeRef) -> String {
    match reference {
        DictionaryTypeRef::Type(id) => dictionary
            .data_type(*id)
            .map(type_path)
            .unwrap_or_else(|| "#missing".into()),
        DictionaryTypeRef::Base(name) => {
            format!("/AUTOSAR_Platform/ImplementationDataTypes/{name}")
        }
    }
}

fn description_xml(text: Option<&str>, indent: &str) -> String {
    text.map(|text| {
        format!(
            "{indent}<DESC>\n{indent}  <L-2 L=\"FOR-ALL\">{}</L-2>\n{indent}</DESC>\n",
            escape(text)
        )
    })
    .unwrap_or_default()
}

fn compu_method_body(
    name: &str,
    category: DictionaryCompuMethodCategory,
    factor: f64,
    offset: f64,
    values: &[(i64, String)],
    unit_ref: Option<&str>,
) -> String {
    let mut scales = String::new();
    if matches!(
        category,
        DictionaryCompuMethodCategory::TextTable
            | DictionaryCompuMethodCategory::ScaleLinearAndTextTable
    ) {
        let mut labels = BTreeSet::new();
        for (value, text) in values {
            let label = crate::export::enum_label(text, *value, &mut labels);
            let _ = write!(
                scales,
                "            <COMPU-SCALE>\n              <SHORT-LABEL>{label}</SHORT-LABEL>\n              <SYMBOL>{label}</SYMBOL>\n              <LOWER-LIMIT>{value}</LOWER-LIMIT>\n              <UPPER-LIMIT>{value}</UPPER-LIMIT>\n              <COMPU-CONST>\n                <VT>{}</VT>\n              </COMPU-CONST>\n            </COMPU-SCALE>\n",
                escape(text)
            );
        }
    }
    if !matches!(category, DictionaryCompuMethodCategory::TextTable) {
        let _ = write!(
            scales,
            "            <COMPU-SCALE>\n              <LOWER-LIMIT>-INF</LOWER-LIMIT>\n              <UPPER-LIMIT>INF</UPPER-LIMIT>\n              <COMPU-RATIONAL-COEFFS>\n                <COMPU-NUMERATOR>\n                  <V>{}</V>\n                  <V>{}</V>\n                </COMPU-NUMERATOR>\n                <COMPU-DENOMINATOR>\n                  <V>1</V>\n                </COMPU-DENOMINATOR>\n              </COMPU-RATIONAL-COEFFS>\n            </COMPU-SCALE>\n",
            number(offset),
            number(factor)
        );
    }
    let unit = unit_ref
        .map(|path| {
            format!(
                "        <UNIT-REF DEST=\"UNIT\">{}</UNIT-REF>\n",
                escape(path)
            )
        })
        .unwrap_or_default();
    format!(
        "      <COMPU-METHOD>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>{}</CATEGORY>\n{}        <COMPU-INTERNAL-TO-PHYS>\n          <COMPU-SCALES>\n{}          </COMPU-SCALES>\n        </COMPU-INTERNAL-TO-PHYS>\n      </COMPU-METHOD>",
        escape(name),
        category.label(),
        unit,
        scales
    )
}

fn indent_block(text: &str, indent: &str) -> String {
    text.lines()
        .map(|line| {
            if line.trim().is_empty() {
                String::new()
            } else {
                format!("{indent}{line}\n")
            }
        })
        .collect()
}

fn data_constraint_body(
    name: &str,
    min: Option<f64>,
    max: Option<f64>,
    unit_ref: Option<&str>,
) -> String {
    let lower = min.map_or_else(
        || "<LOWER-LIMIT>-INF</LOWER-LIMIT>".to_string(),
        |value| {
            format!(
                "<LOWER-LIMIT INTERVAL-TYPE=\"CLOSED\">{}</LOWER-LIMIT>",
                number(value)
            )
        },
    );
    let upper = max.map_or_else(
        || "<UPPER-LIMIT>INF</UPPER-LIMIT>".to_string(),
        |value| {
            format!(
                "<UPPER-LIMIT INTERVAL-TYPE=\"CLOSED\">{}</UPPER-LIMIT>",
                number(value)
            )
        },
    );
    let unit = unit_ref
        .map(|path| {
            format!(
                "\n              <UNIT-REF DEST=\"UNIT\">{}</UNIT-REF>",
                escape(path)
            )
        })
        .unwrap_or_default();
    format!(
        "      <DATA-CONSTR>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <DATA-CONSTR-RULES>\n          <DATA-CONSTR-RULE>\n            <PHYS-CONSTRS>\n              {lower}\n              {upper}{unit}\n            </PHYS-CONSTRS>\n          </DATA-CONSTR-RULE>\n        </DATA-CONSTR-RULES>\n      </DATA-CONSTR>",
        escape(name)
    )
}

fn unit_ref_path(
    dictionary: &DictionaryState,
    unit: Option<crate::model::DictionaryUnitId>,
) -> Option<String> {
    unit.and_then(|id| dictionary.unit(id))
        .map(|unit| format!("/DataDictionary/Units/{}", unit.name))
}

struct Writer<'a> {
    project: &'a Project,
    dictionary: &'a DictionaryState,
    software: &'a SoftwareState,
    behavior: &'a BehaviorState,
    mapping: &'a MappingState,
    comm: &'a Comm,
    tree: PackageTree,
    compu_names: BTreeSet<String>,
    constraint_names: BTreeSet<String>,
    base_types: BTreeSet<String>,
    lines: Vec<ReportLine>,
}

impl<'a> Writer<'a> {
    fn new(project: &'a Project) -> Self {
        let mut base_types = BTreeSet::new();
        for data_type in &project.domains.dictionary.data_types {
            if !data_type.base_type.is_empty() {
                base_types.insert(data_type.base_type.clone());
            }
            if let Some(DictionaryTypeRef::Base(name)) = &data_type.element_type {
                base_types.insert(name.clone());
            }
            for field in &data_type.fields {
                if let DictionaryTypeRef::Base(name) = &field.ty {
                    base_types.insert(name.clone());
                }
            }
        }
        for interface in &project.domains.dictionary.interfaces {
            for element in &interface.elements {
                if let Some(DictionaryTypeRef::Base(name)) = &element.ty {
                    base_types.insert(name.clone());
                }
            }
            for operation in &interface.operations {
                if let Some(DictionaryTypeRef::Base(name)) = &operation.return_type {
                    base_types.insert(name.clone());
                }
                for argument in &operation.arguments {
                    if let Some(DictionaryTypeRef::Base(name)) = &argument.ty {
                        base_types.insert(name.clone());
                    }
                }
            }
        }
        for constant in &project.domains.dictionary.constants {
            if let Some(DictionaryTypeRef::Base(name)) = &constant.ty {
                base_types.insert(name.clone());
            }
        }
        for parameter in &project.domains.dictionary.parameters {
            if let Some(DictionaryTypeRef::Base(name)) = &parameter.ty {
                base_types.insert(name.clone());
            }
        }
        Self {
            project,
            dictionary: &project.domains.dictionary,
            software: &project.domains.software,
            behavior: &project.domains.behavior,
            mapping: &project.domains.mapping,
            comm: &project.comm,
            tree: PackageTree::default(),
            compu_names: BTreeSet::new(),
            constraint_names: BTreeSet::new(),
            base_types,
            lines: vec![],
        }
    }

    fn ensure_unique(names: &mut BTreeSet<String>, base: &str) -> String {
        let mut candidate = base.to_string();
        let mut suffix = 2;
        while names.contains(&candidate.to_ascii_lowercase()) {
            candidate = format!("{base}{suffix}");
            suffix += 1;
        }
        names.insert(candidate.to_ascii_lowercase());
        candidate
    }

    fn emit_platform(&mut self) {
        if self.base_types.is_empty() {
            return;
        }
        let mut base_body = String::new();
        let mut impl_body = String::new();
        for name in &self.base_types {
            let (size, encoding) = base_type_shape(name);
            let _ = write!(
                base_body,
                "      <SW-BASE-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>FIXED_LENGTH</CATEGORY>\n        <BASE-TYPE-SIZE>{}</BASE-TYPE-SIZE>\n        <BASE-TYPE-ENCODING>{}</BASE-TYPE-ENCODING>\n        <NATIVE-DECLARATION>{}</NATIVE-DECLARATION>\n      </SW-BASE-TYPE>\n",
                escape(name),
                size,
                encoding,
                escape(name)
            );
            let _ = write!(
                impl_body,
                "      <IMPLEMENTATION-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n        <CATEGORY>VALUE</CATEGORY>\n        <SW-DATA-DEF-PROPS>\n          <SW-DATA-DEF-PROPS-VARIANTS>\n            <SW-DATA-DEF-PROPS-CONDITIONAL>\n              <BASE-TYPE-REF DEST=\"SW-BASE-TYPE\">/AUTOSAR_Platform/BaseTypes/{}</BASE-TYPE-REF>\n            </SW-DATA-DEF-PROPS-CONDITIONAL>\n          </SW-DATA-DEF-PROPS-VARIANTS>\n        </SW-DATA-DEF-PROPS>\n      </IMPLEMENTATION-DATA-TYPE>\n",
                escape(name),
                escape(name)
            );
        }
        self.tree.push("/AUTOSAR_Platform/BaseTypes", base_body);
        self.tree
            .push("/AUTOSAR_Platform/ImplementationDataTypes", impl_body);
    }

    fn emit_units(&mut self) {
        if self.dictionary.units.is_empty() {
            return;
        }
        let mut body = String::new();
        for unit in &self.dictionary.units {
            let _ = write!(
                body,
                "      <UNIT>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <DISPLAY-NAME>{}</DISPLAY-NAME>\n        <FACTOR-SI-TO-UNIT>{}</FACTOR-SI-TO-UNIT>\n        <OFFSET-SI-TO-UNIT>{}</OFFSET-SI-TO-UNIT>\n      </UNIT>\n",
                escape(&unit.name),
                description_xml(unit.description.as_deref(), "        "),
                escape(&unit.display_name),
                number(unit.factor_si_to_unit),
                number(unit.offset_si_to_unit)
            );
        }
        self.tree.push("/DataDictionary/Units", body);
    }

    fn emit_compu_methods(&mut self) {
        let mut body = String::new();
        for method in &self.dictionary.compu_methods {
            let unit = unit_ref_path(self.dictionary, method.unit);
            let xml = compu_method_body(
                &method.name,
                method.category,
                method.factor,
                method.offset,
                &method.values,
                unit.as_deref(),
            );
            self.compu_names.insert(method.name.to_ascii_lowercase());
            let _ = writeln!(body, "{xml}");
        }
        if !body.is_empty() {
            self.tree.push("/DataDictionary/CompuMethods", body);
        }
    }

    fn emit_constraints(&mut self) {
        let mut body = String::new();
        for constraint in &self.dictionary.constraints {
            let unit = unit_ref_path(self.dictionary, constraint.unit);
            let xml = data_constraint_body(
                &constraint.name,
                constraint.min,
                constraint.max,
                unit.as_deref(),
            );
            self.constraint_names
                .insert(constraint.name.to_ascii_lowercase());
            let _ = writeln!(body, "{xml}");
        }
        if !body.is_empty() {
            self.tree.push("/DataDictionary/DataConstraints", body);
        }
    }

    fn emit_types(&mut self) {
        let types = self.dictionary.data_types.clone();
        for data_type in &types {
            let package = normalize_package(&data_type.package, "DataDictionary/Types");
            let path = type_path(data_type);
            let mut compu_ref: Option<String> = None;
            let mut constraint_ref: Option<String> = None;
            let unit_path = unit_ref_path(self.dictionary, data_type.unit);
            if !data_type.enum_values.is_empty()
                || data_type.factor.is_some()
                || data_type.offset.is_some()
            {
                let values: Vec<(i64, String)> = data_type
                    .enum_values
                    .iter()
                    .map(|entry| (entry.value, entry.name.clone()))
                    .collect();
                let factor = data_type.factor.unwrap_or(1.0);
                let offset = data_type.offset.unwrap_or(0.0);
                let category = if !values.is_empty() && (factor != 1.0 || offset != 0.0) {
                    DictionaryCompuMethodCategory::ScaleLinearAndTextTable
                } else if !values.is_empty() {
                    DictionaryCompuMethodCategory::TextTable
                } else {
                    DictionaryCompuMethodCategory::Linear
                };
                let name =
                    Self::ensure_unique(&mut self.compu_names, &format!("{}Compu", data_type.name));
                let xml = compu_method_body(
                    &name,
                    category,
                    factor,
                    offset,
                    &values,
                    unit_path.as_deref(),
                );
                self.tree.push("/DataDictionary/CompuMethods", xml);
                compu_ref = Some(format!("/DataDictionary/CompuMethods/{name}"));
            }
            if data_type.min.is_some() || data_type.max.is_some() {
                let name = Self::ensure_unique(
                    &mut self.constraint_names,
                    &format!("{}Constr", data_type.name),
                );
                let xml =
                    data_constraint_body(&name, data_type.min, data_type.max, unit_path.as_deref());
                self.tree.push("/DataDictionary/DataConstraints", xml);
                constraint_ref = Some(format!("/DataDictionary/DataConstraints/{name}"));
            }
            let desc = description_xml(data_type.description.as_deref(), "        ");
            let body = match data_type.role {
                DataTypeRole::Application => match data_type.category {
                    DataTypeCategory::Primitive
                    | DataTypeCategory::Enumeration
                    | DataTypeCategory::FixedPoint => {
                        let base = if data_type.base_type.is_empty() {
                            "uint8"
                        } else {
                            &data_type.base_type
                        };
                        let compu = compu_ref
                            .map(|path| {
                                format!(
                                    "\n              <COMPU-METHOD-REF DEST=\"COMPU-METHOD\">{}</COMPU-METHOD-REF>",
                                    escape(&path)
                                )
                            })
                            .unwrap_or_default();
                        let constraint = constraint_ref
                            .map(|path| {
                                format!(
                                    "\n              <DATA-CONSTR-REF DEST=\"DATA-CONSTR\">{}</DATA-CONSTR-REF>",
                                    escape(&path)
                                )
                            })
                            .unwrap_or_default();
                        format!(
                            "      <APPLICATION-PRIMITIVE-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <CATEGORY>VALUE</CATEGORY>\n        <SW-DATA-DEF-PROPS>\n          <SW-DATA-DEF-PROPS-VARIANTS>\n            <SW-DATA-DEF-PROPS-CONDITIONAL>\n              <BASE-TYPE-REF DEST=\"SW-BASE-TYPE\">/AUTOSAR_Platform/BaseTypes/{}</BASE-TYPE-REF>{compu}{constraint}\n            </SW-DATA-DEF-PROPS-CONDITIONAL>\n          </SW-DATA-DEF-PROPS-VARIANTS>\n        </SW-DATA-DEF-PROPS>\n      </APPLICATION-PRIMITIVE-DATA-TYPE>",
                            escape(&data_type.name),
                            desc,
                            escape(base)
                        )
                    }
                    DataTypeCategory::FixedArray => {
                        let element = match &data_type.element_type {
                            Some(reference) => format!(
                                "        <ELEMENT>\n          <SHORT-NAME>Element</SHORT-NAME>\n          <TYPE-TREF DEST=\"{}\">{}</TYPE-TREF>\n          <ARRAY-SIZE-SEMANTICS>FIXED-SIZE</ARRAY-SIZE-SEMANTICS>\n          <MAX-NUMBER-OF-ELEMENTS>{}</MAX-NUMBER-OF-ELEMENTS>\n        </ELEMENT>",
                                ref_dest(self.dictionary, reference),
                                escape(&ref_path(self.dictionary, reference)),
                                data_type.length.unwrap_or(1)
                            ),
                            None => String::new(),
                        };
                        format!(
                            "      <APPLICATION-ARRAY-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <CATEGORY>ARRAY</CATEGORY>\n{element}\n      </APPLICATION-ARRAY-DATA-TYPE>",
                            escape(&data_type.name),
                            desc
                        )
                    }
                    DataTypeCategory::Record => {
                        let mut fields = String::new();
                        for field in &data_type.fields {
                            let _ = write!(
                                fields,
                                "          <APPLICATION-RECORD-ELEMENT>\n            <SHORT-NAME>{}</SHORT-NAME>\n            <TYPE-TREF DEST=\"{}\">{}</TYPE-TREF>\n          </APPLICATION-RECORD-ELEMENT>\n",
                                escape(&field.name),
                                ref_dest(self.dictionary, &field.ty),
                                escape(&ref_path(self.dictionary, &field.ty))
                            );
                        }
                        format!(
                            "      <APPLICATION-RECORD-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <CATEGORY>STRUCTURE</CATEGORY>\n        <ELEMENTS>\n{}        </ELEMENTS>\n      </APPLICATION-RECORD-DATA-TYPE>",
                            escape(&data_type.name),
                            desc,
                            fields
                        )
                    }
                },
                DataTypeRole::Implementation => match data_type.category {
                    DataTypeCategory::FixedArray => {
                        let element_ref = data_type
                            .element_type
                            .as_ref()
                            .map(|reference| {
                                format!(
                                    "            <IMPLEMENTATION-DATA-TYPE-ELEMENT>\n              <SHORT-NAME>Element</SHORT-NAME>\n              <CATEGORY>TYPE_REFERENCE</CATEGORY>\n              <ARRAY-SIZE>{}</ARRAY-SIZE>\n              <ARRAY-SIZE-SEMANTICS>FIXED-SIZE</ARRAY-SIZE-SEMANTICS>\n              <SW-DATA-DEF-PROPS>\n                <SW-DATA-DEF-PROPS-VARIANTS>\n                  <SW-DATA-DEF-PROPS-CONDITIONAL>\n                    <IMPLEMENTATION-DATA-TYPE-REF DEST=\"IMPLEMENTATION-DATA-TYPE\">{}</IMPLEMENTATION-DATA-TYPE-REF>\n                  </SW-DATA-DEF-PROPS-CONDITIONAL>\n                </SW-DATA-DEF-PROPS-VARIANTS>\n              </SW-DATA-DEF-PROPS>\n            </IMPLEMENTATION-DATA-TYPE-ELEMENT>\n",
                                    data_type.length.unwrap_or(1),
                                    escape(&impl_ref_path(self.dictionary, reference))
                                )
                            })
                            .unwrap_or_default();
                        format!(
                            "      <IMPLEMENTATION-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <CATEGORY>ARRAY</CATEGORY>\n        <SUB-ELEMENTS>\n{element_ref}        </SUB-ELEMENTS>\n      </IMPLEMENTATION-DATA-TYPE>",
                            escape(&data_type.name),
                            desc
                        )
                    }
                    DataTypeCategory::Record => {
                        let mut fields = String::new();
                        for field in &data_type.fields {
                            let _ = write!(
                                fields,
                                "          <IMPLEMENTATION-DATA-TYPE-ELEMENT>\n            <SHORT-NAME>{}</SHORT-NAME>\n            <CATEGORY>TYPE_REFERENCE</CATEGORY>\n            <SW-DATA-DEF-PROPS>\n              <SW-DATA-DEF-PROPS-VARIANTS>\n                <SW-DATA-DEF-PROPS-CONDITIONAL>\n                  <IMPLEMENTATION-DATA-TYPE-REF DEST=\"IMPLEMENTATION-DATA-TYPE\">{}</IMPLEMENTATION-DATA-TYPE-REF>\n                </SW-DATA-DEF-PROPS-CONDITIONAL>\n              </SW-DATA-DEF-PROPS-VARIANTS>\n            </SW-DATA-DEF-PROPS>\n          </IMPLEMENTATION-DATA-TYPE-ELEMENT>\n",
                                escape(&field.name),
                                escape(&impl_ref_path(self.dictionary, &field.ty))
                            );
                        }
                        format!(
                            "      <IMPLEMENTATION-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <CATEGORY>STRUCTURE</CATEGORY>\n        <SUB-ELEMENTS>\n{}        </SUB-ELEMENTS>\n      </IMPLEMENTATION-DATA-TYPE>",
                            escape(&data_type.name),
                            desc,
                            fields
                        )
                    }
                    _ => {
                        let base = if data_type.base_type.is_empty() {
                            "uint8"
                        } else {
                            &data_type.base_type
                        };
                        let compu = compu_ref
                            .map(|path| {
                                format!(
                                    "\n              <COMPU-METHOD-REF DEST=\"COMPU-METHOD\">{}</COMPU-METHOD-REF>",
                                    escape(&path)
                                )
                            })
                            .unwrap_or_default();
                        format!(
                            "      <IMPLEMENTATION-DATA-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <CATEGORY>VALUE</CATEGORY>\n        <SW-DATA-DEF-PROPS>\n          <SW-DATA-DEF-PROPS-VARIANTS>\n            <SW-DATA-DEF-PROPS-CONDITIONAL>\n              <BASE-TYPE-REF DEST=\"SW-BASE-TYPE\">/AUTOSAR_Platform/BaseTypes/{}</BASE-TYPE-REF>{compu}\n            </SW-DATA-DEF-PROPS-CONDITIONAL>\n          </SW-DATA-DEF-PROPS-VARIANTS>\n        </SW-DATA-DEF-PROPS>\n      </IMPLEMENTATION-DATA-TYPE>",
                            escape(&data_type.name),
                            desc,
                            escape(base)
                        )
                    }
                },
            };
            self.tree.push(&package, body);
            self.lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-4200",
                Some(Key::new(Kind::DictionaryType, data_type.id.get())),
                format!("Dictionary type {}", data_type.name),
                format!(
                    "Written as {} {} at {path}.",
                    data_type.role.label(),
                    data_type.category.label()
                ),
            ));
        }
    }

    fn emit_interfaces(&mut self) {
        for interface in &self.dictionary.interfaces {
            let package = normalize_package(&interface.package, "DataDictionary/Interfaces");
            let desc = description_xml(interface.description.as_deref(), "        ");
            let body = match interface.kind {
                DictionaryInterfaceKind::SenderReceiver => {
                    let mut elements = String::new();
                    for element in &interface.elements {
                        let type_ref = element
                            .ty
                            .as_ref()
                            .map(|reference| {
                                format!(
                                    "          <TYPE-TREF DEST=\"{}\">{}</TYPE-TREF>\n",
                                    ref_dest(self.dictionary, reference),
                                    escape(&ref_path(self.dictionary, reference))
                                )
                            })
                            .unwrap_or_default();
                        let _ = write!(
                            elements,
                            "        <VARIABLE-DATA-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}          <CATEGORY>VALUE</CATEGORY>\n{}        </VARIABLE-DATA-PROTOTYPE>\n",
                            escape(&element.name),
                            description_xml(element.description.as_deref(), "          "),
                            type_ref
                        );
                    }
                    format!(
                        "      <SENDER-RECEIVER-INTERFACE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <IS-SERVICE>false</IS-SERVICE>\n        <DATA-ELEMENTS>\n{}        </DATA-ELEMENTS>\n      </SENDER-RECEIVER-INTERFACE>",
                        escape(&interface.name),
                        desc,
                        elements
                    )
                }
                DictionaryInterfaceKind::Parameter => {
                    let mut parameters = String::new();
                    for element in &interface.elements {
                        let type_ref = element
                            .ty
                            .as_ref()
                            .map(|reference| {
                                format!(
                                    "          <TYPE-TREF DEST=\"{}\">{}</TYPE-TREF>\n",
                                    ref_dest(self.dictionary, reference),
                                    escape(&ref_path(self.dictionary, reference))
                                )
                            })
                            .unwrap_or_default();
                        let _ = write!(
                            parameters,
                            "        <PARAMETER-DATA-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}          <SW-DATA-DEF-PROPS>\n            <SW-DATA-DEF-PROPS-VARIANTS>\n              <SW-DATA-DEF-PROPS-CONDITIONAL/>\n            </SW-DATA-DEF-PROPS-VARIANTS>\n          </SW-DATA-DEF-PROPS>\n{}        </PARAMETER-DATA-PROTOTYPE>\n",
                            escape(&element.name),
                            description_xml(element.description.as_deref(), "          "),
                            type_ref
                        );
                    }
                    format!(
                        "      <PARAMETER-INTERFACE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <IS-SERVICE>false</IS-SERVICE>\n        <PARAMETERS>\n{}        </PARAMETERS>\n      </PARAMETER-INTERFACE>",
                        escape(&interface.name),
                        desc,
                        parameters
                    )
                }
                DictionaryInterfaceKind::ClientServer => {
                    let mut operations = String::new();
                    for operation in &interface.operations {
                        let mut arguments = String::new();
                        for argument in &operation.arguments {
                            let type_ref = argument
                                .ty
                                .as_ref()
                                .map(|reference| {
                                    format!(
                                        "              <TYPE-TREF DEST=\"{}\">{}</TYPE-TREF>\n",
                                        ref_dest(self.dictionary, reference),
                                        escape(&ref_path(self.dictionary, reference))
                                    )
                                })
                                .unwrap_or_default();
                            let _ = write!(
                                arguments,
                                "            <ARGUMENT-DATA-PROTOTYPE>\n              <SHORT-NAME>{}</SHORT-NAME>\n{}              <DIRECTION>{}</DIRECTION>\n            </ARGUMENT-DATA-PROTOTYPE>\n",
                                escape(&argument.name),
                                type_ref,
                                argument.direction.label()
                            );
                        }
                        if let Some(return_type) = &operation.return_type {
                            let name = if operation
                                .arguments
                                .iter()
                                .any(|argument| argument.name.eq_ignore_ascii_case("Return"))
                            {
                                "ReturnValue"
                            } else {
                                "Return"
                            };
                            let _ = write!(
                                arguments,
                                "            <ARGUMENT-DATA-PROTOTYPE>\n              <SHORT-NAME>{name}</SHORT-NAME>\n              <TYPE-TREF DEST=\"{}\">{}</TYPE-TREF>\n              <DIRECTION>OUT</DIRECTION>\n            </ARGUMENT-DATA-PROTOTYPE>\n",
                                ref_dest(self.dictionary, return_type),
                                escape(&ref_path(self.dictionary, return_type))
                            );
                        }
                        let _ = write!(
                            operations,
                            "        <CLIENT-SERVER-OPERATION>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}          <ARGUMENTS>\n{}          </ARGUMENTS>\n        </CLIENT-SERVER-OPERATION>\n",
                            escape(&operation.name),
                            description_xml(operation.description.as_deref(), "          "),
                            arguments
                        );
                    }
                    format!(
                        "      <CLIENT-SERVER-INTERFACE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <IS-SERVICE>true</IS-SERVICE>\n        <OPERATIONS>\n{}        </OPERATIONS>\n      </CLIENT-SERVER-INTERFACE>",
                        escape(&interface.name),
                        desc,
                        operations
                    )
                }
            };
            self.tree.push(&package, body);
            self.lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-4202",
                Some(Key::new(Kind::DictionaryInterface, interface.id.get())),
                format!("Dictionary interface {}", interface.name),
                format!(
                    "Written as {} at {}.",
                    interface.kind.label(),
                    interface_path(interface)
                ),
            ));
        }
    }

    fn emit_mapping_sets(&mut self) {
        for set in &self.dictionary.mapping_sets {
            let mut maps = String::new();
            for map in &set.maps {
                let Some(app) = self.dictionary.data_type(map.application) else {
                    continue;
                };
                let Some(imp) = self.dictionary.data_type(map.implementation) else {
                    continue;
                };
                let _ = write!(
                    maps,
                    "        <DATA-TYPE-MAP>\n          <APPLICATION-DATA-TYPE-REF DEST=\"{}\">{}</APPLICATION-DATA-TYPE-REF>\n          <IMPLEMENTATION-DATA-TYPE-REF DEST=\"IMPLEMENTATION-DATA-TYPE\">{}</IMPLEMENTATION-DATA-TYPE-REF>\n        </DATA-TYPE-MAP>\n",
                    type_desc(app),
                    escape(&type_path(app)),
                    escape(&type_path(imp))
                );
            }
            if maps.is_empty() {
                continue;
            }
            let package = normalize_package(&set.package, "DataDictionary/Mappings");
            let body = format!(
                "      <DATA-TYPE-MAPPING-SET>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <DATA-TYPE-MAPS>\n{}        </DATA-TYPE-MAPS>\n      </DATA-TYPE-MAPPING-SET>",
                escape(&set.name),
                description_xml(set.description.as_deref(), "        "),
                maps
            );
            self.tree.push(&package, body);
            self.lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-4203",
                Some(Key::new(Kind::DictionaryMappingSet, set.id.get())),
                format!("Mapping set {}", set.name),
                format!("Written with {} data type map(s).", set.maps.len()),
            ));
        }
    }

    fn emit_constants(&mut self) {
        let mut body = String::new();
        for constant in &self.dictionary.constants {
            let value = if constant.value.parse::<f64>().is_ok() {
                format!(
                    "<NUMERICAL-VALUE-SPECIFICATION><VALUE>{}</VALUE></NUMERICAL-VALUE-SPECIFICATION>",
                    escape(constant.value.trim())
                )
            } else {
                format!(
                    "<TEXT-VALUE-SPECIFICATION><VALUE>{}</VALUE></TEXT-VALUE-SPECIFICATION>",
                    escape(&constant.value)
                )
            };
            let _ = write!(
                body,
                "      <CONSTANT-SPECIFICATION>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <VALUE-SPEC>{}</VALUE-SPEC>\n      </CONSTANT-SPECIFICATION>\n",
                escape(&constant.name),
                description_xml(constant.description.as_deref(), "        "),
                value
            );
            self.lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-4204",
                Some(Key::new(Kind::DictionaryConstant, constant.id.get())),
                format!("Constant {}", constant.name),
                "Written as CONSTANT-SPECIFICATION.".to_string(),
            ));
        }
        if !body.is_empty() {
            self.tree.push("/DataDictionary/Constants", body);
        }
    }

    fn emit_parameters(&mut self) {
        if self.dictionary.parameters.is_empty() {
            return;
        }
        let mut parameters = String::new();
        for parameter in &self.dictionary.parameters {
            let type_ref = parameter
                .ty
                .as_ref()
                .map(|reference| {
                    format!(
                        "            <TYPE-TREF DEST=\"{}\">{}</TYPE-TREF>\n",
                        ref_dest(self.dictionary, reference),
                        escape(&ref_path(self.dictionary, reference))
                    )
                })
                .unwrap_or_default();
            let init = parameter
                .init_value
                .as_ref()
                .map(|value| {
                    format!(
                        "            <INIT-VALUE><NUMERICAL-VALUE-SPECIFICATION><VALUE>{}</VALUE></NUMERICAL-VALUE-SPECIFICATION></INIT-VALUE>\n",
                        escape(value)
                    )
                })
                .unwrap_or_default();
            let _ = write!(
                parameters,
                "        <PARAMETER-DATA-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}          <SW-DATA-DEF-PROPS>\n            <SW-DATA-DEF-PROPS-VARIANTS>\n              <SW-DATA-DEF-PROPS-CONDITIONAL>\n              </SW-DATA-DEF-PROPS-CONDITIONAL>\n            </SW-DATA-DEF-PROPS-VARIANTS>\n          </SW-DATA-DEF-PROPS>\n{}{}        </PARAMETER-DATA-PROTOTYPE>\n",
                escape(&parameter.name),
                description_xml(parameter.description.as_deref(), "          "),
                type_ref,
                init
            );
            self.lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-4205",
                Some(Key::new(Kind::DictionaryParameter, parameter.id.get())),
                format!("Parameter {}", parameter.name),
                "Written in the DataDictionaryParameters PARAMETER-INTERFACE.".to_string(),
            ));
        }
        let body = format!(
            "      <PARAMETER-INTERFACE>\n        <SHORT-NAME>DataDictionaryParameters</SHORT-NAME>\n        <IS-SERVICE>false</IS-SERVICE>\n        <PARAMETERS>\n{}        </PARAMETERS>\n      </PARAMETER-INTERFACE>",
            parameters
        );
        self.tree.push("/DataDictionary/Parameters", body);
    }

    fn emit_components(&mut self) {
        for component in &self.software.components {
            let mut ports = String::new();
            let ports_for: Vec<&SwcPort> = self
                .software
                .ports
                .iter()
                .filter(|port| port.component() == Some(component.id))
                .collect();
            for port in &ports_for {
                let body = self.port_xml(port);
                ports.push_str(&body);
                self.lines.push(ReportLine::new(
                    ReportKind::Created,
                    "RXA-4207",
                    Some(Key::new(Kind::SoftwarePort, port.id.get())),
                    format!("Port {} of {}", port.name, component.name),
                    format!("Written as {}.", port.direction.label()),
                ));
            }
            let tag = component_tag(component);
            let behavior_xml = self.component_behavior_xml(component);
            let body = format!(
                "      <{tag}>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <PORTS>\n{}        </PORTS>\n{behavior_xml}      </{tag}>",
                escape(&component.name),
                description_xml(component.description.as_deref(), "        "),
                ports
            );
            let package = normalize_package(&component.package, "SoftwareComponents");
            self.tree.push(&package, body);
            self.lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-4206",
                Some(Key::new(Kind::SoftwareComponent, component.id.get())),
                format!("Software component {}", component.name),
                format!("Written as {} at {}.", tag, component_path(component)),
            ));
        }
    }

    fn component_behavior_xml(&self, component: &SwcComponent) -> String {
        let runnables: Vec<RunnableEntity> = self
            .behavior
            .runnables
            .iter()
            .filter(|runnable| runnable.component == component.id)
            .cloned()
            .collect();
        let memories: Vec<_> = self
            .behavior
            .per_instance_memories
            .iter()
            .filter(|item| item.component == component.id)
            .collect();
        let variables: Vec<_> = self
            .behavior
            .inter_runnable_variables
            .iter()
            .filter(|item| item.component == component.id)
            .collect();
        let services: Vec<_> = self
            .behavior
            .bsw_service_needs
            .iter()
            .filter(|item| item.component == component.id)
            .collect();
        if runnables.is_empty()
            && memories.is_empty()
            && variables.is_empty()
            && services.is_empty()
        {
            return String::new();
        }
        let behavior_name = format!("{}Behavior", component.name);
        let behavior_path = format!("{}/{}", component_path(component), behavior_name);
        let mut events = String::new();
        let mut runnable_xml = String::new();
        for runnable in &runnables {
            let runnable_path = format!("{}/{}", behavior_path, runnable.name);
            for event in &runnable.events {
                let start_ref = format!(
                    "          <START-ON-EVENT-REF DEST=\"RUNNABLE-ENTITY\">{}</START-ON-EVENT-REF>\n",
                    escape(&runnable_path)
                );
                let body = match &event.kind {
                    RunnableEventKind::Init => format!(
                        "        <INIT-EVENT>\n          <SHORT-NAME>{}</SHORT-NAME>\n{start_ref}        </INIT-EVENT>\n",
                        escape(&event.name)
                    ),
                    RunnableEventKind::Timing { period_ms } => format!(
                        "        <TIMING-EVENT>\n          <SHORT-NAME>{}</SHORT-NAME>\n{start_ref}          <PERIOD>{}</PERIOD>\n        </TIMING-EVENT>\n",
                        escape(&event.name),
                        number(period_ms / 1000.0)
                    ),
                    RunnableEventKind::DataReceived { port, data_element } => {
                        let port_path = self.port_path(component, *port);
                        let interface_path = self
                            .software
                            .port(*port)
                            .and_then(|port| port.interface)
                            .and_then(|id| self.dictionary.interface(id))
                            .map(interface_path)
                            .unwrap_or_default();
                        let element = data_element
                            .clone()
                            .or_else(|| self.first_interface_element(*port))
                            .unwrap_or_default();
                        let target = if element.is_empty() {
                            interface_path
                        } else {
                            format!("{interface_path}/{element}")
                        };
                        format!(
                            "        <DATA-RECEIVED-EVENT>\n          <SHORT-NAME>{}</SHORT-NAME>\n{start_ref}          <DATA-IREF>\n            <CONTEXT-R-PORT-REF DEST=\"R-PORT-PROTOTYPE\">{}</CONTEXT-R-PORT-REF>\n            <TARGET-DATA-ELEMENT-REF DEST=\"VARIABLE-DATA-PROTOTYPE\">{}</TARGET-DATA-ELEMENT-REF>\n          </DATA-IREF>\n        </DATA-RECEIVED-EVENT>\n",
                            escape(&event.name),
                            escape(&port_path),
                            escape(&target)
                        )
                    }
                    RunnableEventKind::OperationInvoked { port, operation } => {
                        let port_path = self.port_path(component, *port);
                        let interface_path = self
                            .software
                            .port(*port)
                            .and_then(|port| port.interface)
                            .and_then(|id| self.dictionary.interface(id))
                            .map(interface_path)
                            .unwrap_or_default();
                        let operation = operation
                            .clone()
                            .or_else(|| self.first_interface_operation(*port))
                            .unwrap_or_default();
                        let target = if operation.is_empty() {
                            interface_path
                        } else {
                            format!("{interface_path}/{operation}")
                        };
                        format!(
                            "        <OPERATION-INVOKED-EVENT>\n          <SHORT-NAME>{}</SHORT-NAME>\n{start_ref}          <OPERATION-IREF>\n            <CONTEXT-P-PORT-REF DEST=\"P-PORT-PROTOTYPE\">{}</CONTEXT-P-PORT-REF>\n            <TARGET-PROVIDED-OPERATION-REF DEST=\"CLIENT-SERVER-OPERATION\">{}</TARGET-PROVIDED-OPERATION-REF>\n          </OPERATION-IREF>\n        </OPERATION-INVOKED-EVENT>\n",
                            escape(&event.name),
                            escape(&port_path),
                            escape(&target)
                        )
                    }
                };
                events.push_str(&body);
            }
            let mut accesses = String::new();
            // AUTOSAR RUNNABLE-ENTITY requires DATA-READ-ACCESSS,
            // DATA-RECEIVE-POINT-BY-VALUES, DATA-SEND-POINTS and
            // DATA-WRITE-ACCESSS in this sequence. Model ordering can change
            // after import/round-trip, so sort by the schema sequence here.
            let mut ordered_accesses: Vec<_> = runnable.data_accesses.iter().collect();
            ordered_accesses.sort_by_key(|access| match access.kind {
                DataAccessKind::Read => 0u8,
                DataAccessKind::Receive => 1u8,
                DataAccessKind::Send => 2u8,
                DataAccessKind::Write => 3u8,
            });
            for access in ordered_accesses {
                let container = match access.kind {
                    DataAccessKind::Read => "DATA-READ-ACCESSS",
                    DataAccessKind::Write => "DATA-WRITE-ACCESSS",
                    DataAccessKind::Send => "DATA-SEND-POINTS",
                    DataAccessKind::Receive => "DATA-RECEIVE-POINT-BY-VALUES",
                };
                let port_path = self.port_path(component, access.port);
                let interface_path = self
                    .software
                    .port(access.port)
                    .and_then(|port| port.interface)
                    .and_then(|id| self.dictionary.interface(id))
                    .map(interface_path)
                    .unwrap_or_default();
                let element = access
                    .data_element
                    .clone()
                    .or_else(|| self.first_interface_element(access.port))
                    .unwrap_or_default();
                let target = if element.is_empty() {
                    interface_path
                } else {
                    format!("{interface_path}/{element}")
                };
                let _ = write!(
                    accesses,
                    "          <{container}>\n            <VARIABLE-ACCESS>\n              <SHORT-NAME>{}</SHORT-NAME>\n              <ACCESSED-VARIABLE>\n                <AUTOSAR-VARIABLE-IREF>\n                  <PORT-PROTOTYPE-REF DEST=\"{}\">{}</PORT-PROTOTYPE-REF>\n                  <TARGET-DATA-PROTOTYPE-REF DEST=\"VARIABLE-DATA-PROTOTYPE\">{}</TARGET-DATA-PROTOTYPE-REF>\n                </AUTOSAR-VARIABLE-IREF>\n              </ACCESSED-VARIABLE>\n            </VARIABLE-ACCESS>\n          </{container}>\n",
                    escape(&access.name),
                    match access.kind {
                        DataAccessKind::Send => "P-PORT-PROTOTYPE",
                        _ => "R-PORT-PROTOTYPE",
                    },
                    escape(&port_path),
                    escape(&target)
                );
            }
            let mut parameter_accesses = String::new();
            for access in &runnable.parameter_accesses {
                let port_path = self.port_path(component, access.port);
                let interface_path = self
                    .software
                    .port(access.port)
                    .and_then(|port| port.interface)
                    .and_then(|id| self.dictionary.interface(id))
                    .map(interface_path)
                    .unwrap_or_default();
                let element = access
                    .data_element
                    .clone()
                    .or_else(|| self.first_interface_element(access.port))
                    .unwrap_or_default();
                let target = if element.is_empty() {
                    interface_path
                } else {
                    format!("{interface_path}/{element}")
                };
                let dest = self
                    .software
                    .port(access.port)
                    .map(|port| port.direction.xml_tag())
                    .unwrap_or("R-PORT-PROTOTYPE");
                let _ = write!(
                    parameter_accesses,
                    "          <PARAMETER-ACCESS>\n            <SHORT-NAME>{}</SHORT-NAME>\n            <ACCESSED-PARAMETER>\n              <AUTOSAR-PARAMETER-IREF>\n                <PORT-PROTOTYPE-REF DEST=\"{}\">{}</PORT-PROTOTYPE-REF>\n                <TARGET-DATA-PROTOTYPE-REF DEST=\"PARAMETER-DATA-PROTOTYPE\">{}</TARGET-DATA-PROTOTYPE-REF>\n              </AUTOSAR-PARAMETER-IREF>\n            </ACCESSED-PARAMETER>\n          </PARAMETER-ACCESS>\n",
                    escape(&access.name),
                    dest,
                    escape(&port_path),
                    escape(&target)
                );
            }
            let parameter_block = if parameter_accesses.is_empty() {
                String::new()
            } else {
                format!(
                    "          <PARAMETER-ACCESSS>\n{}          </PARAMETER-ACCESSS>\n",
                    indent_block(&parameter_accesses, "  ")
                )
            };
            let mut server_calls = String::new();
            for call in &runnable.server_call_points {
                let port_path = self.port_path(component, call.port);
                let interface_path = self
                    .software
                    .port(call.port)
                    .and_then(|port| port.interface)
                    .and_then(|id| self.dictionary.interface(id))
                    .map(interface_path)
                    .unwrap_or_default();
                let operation = call
                    .operation
                    .clone()
                    .or_else(|| self.first_interface_operation(call.port))
                    .unwrap_or_default();
                let target = if operation.is_empty() {
                    interface_path
                } else {
                    format!("{interface_path}/{operation}")
                };
                let tag = match call.kind {
                    crate::model::behavior::ServerCallKind::Synchronous => {
                        "SYNCHRONOUS-SERVER-CALL-POINT"
                    }
                    crate::model::behavior::ServerCallKind::Asynchronous => {
                        "ASYNCHRONOUS-SERVER-CALL-POINT"
                    }
                };
                let timeout = call
                    .timeout_ms
                    .map(|value| format!("<TIMEOUT>{}</TIMEOUT>", number(value / 1000.0)))
                    .unwrap_or_default();
                let _ = write!(
                    server_calls,
                    "          <{tag}>\n            <SHORT-NAME>{}</SHORT-NAME>\n            <OPERATION-IREF>\n              <CONTEXT-R-PORT-REF DEST=\"R-PORT-PROTOTYPE\">{}</CONTEXT-R-PORT-REF>\n              <TARGET-REQUIRED-OPERATION-REF DEST=\"CLIENT-SERVER-OPERATION\">{}</TARGET-REQUIRED-OPERATION-REF>\n            </OPERATION-IREF>\n            {timeout}\n          </{tag}>\n",
                    escape(&call.name),
                    escape(&port_path),
                    escape(&target)
                );
            }
            let server_call_block = if server_calls.is_empty() {
                String::new()
            } else {
                format!(
                    "          <SERVER-CALL-POINTS>\n{}          </SERVER-CALL-POINTS>\n",
                    indent_block(&server_calls, "  ")
                )
            };
            let local_access_block =
                |variables: &[&crate::model::behavior::InterRunnableVariable],
                 runnable_id: crate::model::RunnableId,
                 is_write: bool| {
                    let selected: Vec<_> = variables
                        .iter()
                        .filter(|variable| {
                            let list = if is_write {
                                &variable.written_by
                            } else {
                                &variable.read_by
                            };
                            list.contains(&runnable_id)
                        })
                        .collect();
                    if selected.is_empty() {
                        return String::new();
                    }
                    let tag = if is_write {
                        "WRITTEN-LOCAL-VARIABLES"
                    } else {
                        "READ-LOCAL-VARIABLES"
                    };
                    let mut accesses = String::new();
                    for variable in selected {
                        let variable_path = format!(
                            "{}/{}/{}",
                            component_path(component),
                            behavior_name,
                            variable.name
                        );
                        let access_name = format!(
                            "{}{}{}",
                            if is_write { "Write" } else { "Read" },
                            runnable.name,
                            variable.name
                        );
                        let _ = write!(
                            accesses,
                            "            <VARIABLE-ACCESS>\n              <SHORT-NAME>{}</SHORT-NAME>\n              <ACCESSED-VARIABLE>\n                <LOCAL-VARIABLE-REF DEST=\"VARIABLE-DATA-PROTOTYPE\">{}</LOCAL-VARIABLE-REF>\n              </ACCESSED-VARIABLE>\n            </VARIABLE-ACCESS>\n",
                            escape(&access_name),
                            escape(&variable_path)
                        );
                    }
                    format!(
                        "          <{tag}>\n{}          </{tag}>\n",
                        indent_block(&accesses, "  ")
                    )
                };
            let read_local_block = local_access_block(&variables, runnable.id, false);
            let written_local_block = local_access_block(&variables, runnable.id, true);
            let _ = write!(
                runnable_xml,
                "        <RUNNABLE-ENTITY>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}          <CAN-BE-INVOKED-CONCURRENTLY>false</CAN-BE-INVOKED-CONCURRENTLY>\n{accesses}{parameter_block}{read_local_block}{server_call_block}{written_local_block}        </RUNNABLE-ENTITY>\n",
                escape(&runnable.name),
                description_xml(runnable.description.as_deref(), "          ")
            );
        }
        let mapping_refs: String = self
            .dictionary
            .mapping_sets
            .iter()
            .filter(|set| !set.maps.is_empty())
            .map(|set| {
                let path = format!(
                    "{}/{}",
                    normalize_package(&set.package, "DataDictionary/Mappings"),
                    set.name
                );
                format!(
                    "            <DATA-TYPE-MAPPING-REF DEST=\"DATA-TYPE-MAPPING-SET\">{}</DATA-TYPE-MAPPING-REF>\n",
                    escape(&path)
                )
            })
            .collect();
        let mapping_block = if mapping_refs.is_empty() {
            String::new()
        } else {
            format!(
                "            <DATA-TYPE-MAPPING-REFS>\n{mapping_refs}            </DATA-TYPE-MAPPING-REFS>\n"
            )
        };
        let explicit_variables: Vec<_> = variables
            .iter()
            .filter(|variable| variable.explicit)
            .collect();
        let implicit_variables: Vec<_> = variables
            .iter()
            .filter(|variable| !variable.explicit)
            .collect();
        let variable_xml = |items: &[&&crate::model::behavior::InterRunnableVariable]| {
            let mut out = String::new();
            for variable in items {
                let type_ref = variable
                    .ty
                    .as_ref()
                    .map(|reference| {
                        format!(
                            "            <TYPE-TREF DEST=\"{}\">{}</TYPE-TREF>\n",
                            ref_dest(self.dictionary, reference),
                            escape(&ref_path(self.dictionary, reference))
                        )
                    })
                    .unwrap_or_default();
                let init = variable
                    .init_value
                    .as_deref()
                    .map(|value| format!("            <INIT-VALUE><NUMERICAL-VALUE-SPECIFICATION><VALUE>{}</VALUE></NUMERICAL-VALUE-SPECIFICATION></INIT-VALUE>\n", escape(value)))
                    .unwrap_or_default();
                let _ = write!(
                    out,
                    "        <VARIABLE-DATA-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}          <SW-DATA-DEF-PROPS>\n            <SW-DATA-DEF-PROPS-VARIANTS>\n              <SW-DATA-DEF-PROPS-CONDITIONAL/>\n            </SW-DATA-DEF-PROPS-VARIANTS>\n          </SW-DATA-DEF-PROPS>\n{type_ref}{init}        </VARIABLE-DATA-PROTOTYPE>\n",
                    escape(&variable.name),
                    description_xml(variable.description.as_deref(), "          ")
                );
            }
            out
        };
        let explicit_block = if explicit_variables.is_empty() {
            String::new()
        } else {
            format!(
                "            <EXPLICIT-INTER-RUNNABLE-VARIABLES>\n{}            </EXPLICIT-INTER-RUNNABLE-VARIABLES>\n",
                indent_block(&variable_xml(&explicit_variables), "  ")
            )
        };
        let implicit_block = if implicit_variables.is_empty() {
            String::new()
        } else {
            format!(
                "            <IMPLICIT-INTER-RUNNABLE-VARIABLES>\n{}            </IMPLICIT-INTER-RUNNABLE-VARIABLES>\n",
                indent_block(&variable_xml(&implicit_variables), "  ")
            )
        };
        let mut memory_xml = String::new();
        for memory in &memories {
            let type_ref = memory
                .ty
                .as_ref()
                .map(|reference| {
                    let name = match reference {
                        DictionaryTypeRef::Type(id) => self
                            .dictionary
                            .data_type(*id)
                            .map(|item| item.name.clone())
                            .unwrap_or_else(|| format!("#{}", id.get())),
                        DictionaryTypeRef::Base(name) => name.clone(),
                    };
                    format!("          <TYPE>{}</TYPE>\n", escape(&name))
                })
                .unwrap_or_default();
            let init = memory
                .init_value
                .as_deref()
                .map(|value| format!("          <INIT-VALUE>{}</INIT-VALUE>\n", escape(value)))
                .unwrap_or_default();
            let _ = write!(
                memory_xml,
                "        <PER-INSTANCE-MEMORY>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}{init}{type_ref}        </PER-INSTANCE-MEMORY>\n",
                escape(&memory.name),
                description_xml(memory.description.as_deref(), "          ")
            );
        }
        let memory_block = if memory_xml.is_empty() {
            String::new()
        } else {
            format!(
                "            <PER-INSTANCE-MEMORYS>\n{}            </PER-INSTANCE-MEMORYS>\n",
                indent_block(&memory_xml, "  ")
            )
        };
        let mut service_xml = String::new();
        for need in &services {
            let _ = write!(
                service_xml,
                "        <SWC-SERVICE-DEPENDENCY>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}        </SWC-SERVICE-DEPENDENCY>\n",
                escape(&need.name),
                description_xml(Some(&need.service), "          ")
            );
        }
        let service_block = if service_xml.is_empty() {
            String::new()
        } else {
            format!(
                "            <SERVICE-DEPENDENCYS>\n{}            </SERVICE-DEPENDENCYS>\n",
                indent_block(&service_xml, "  ")
            )
        };
        format!(
            "        <INTERNAL-BEHAVIORS>\n          <SWC-INTERNAL-BEHAVIOR>\n            <SHORT-NAME>{}</SHORT-NAME>\n{mapping_block}            <EVENTS>\n{}            </EVENTS>\n{explicit_block}{implicit_block}{memory_block}            <RUNNABLES>\n{}            </RUNNABLES>\n{service_block}          </SWC-INTERNAL-BEHAVIOR>\n        </INTERNAL-BEHAVIORS>\n",
            escape(&behavior_name),
            indent_block(&events, "            "),
            indent_block(&runnable_xml, "            ")
        )
    }

    fn port_path(&self, component: &SwcComponent, port_id: crate::model::SwcPortId) -> String {
        self.software
            .port(port_id)
            .map(|port| format!("{}/{}", component_path(component), port.name))
            .unwrap_or_else(|| "#missing".into())
    }

    fn first_interface_element(&self, port_id: crate::model::SwcPortId) -> Option<String> {
        let port = self.software.port(port_id)?;
        let interface = self.dictionary.interface(port.interface?)?;
        interface
            .elements
            .first()
            .map(|element| element.name.clone())
    }

    fn first_interface_operation(&self, port_id: crate::model::SwcPortId) -> Option<String> {
        let port = self.software.port(port_id)?;
        let interface = self.dictionary.interface(port.interface?)?;
        interface
            .operations
            .first()
            .map(|operation| operation.name.clone())
    }

    fn type_ref_path(&self, ty: SwComponentTypeRef) -> Option<String> {
        match ty {
            SwComponentTypeRef::Component(id) => self.software.component(id).map(component_path),
            SwComponentTypeRef::Composition(id) => {
                self.software.composition(id).map(composition_path)
            }
        }
    }

    fn type_ref_dest(&self, ty: SwComponentTypeRef) -> &'static str {
        match ty {
            SwComponentTypeRef::Component(id) => self
                .software
                .component(id)
                .map(component_tag)
                .unwrap_or("APPLICATION-SW-COMPONENT-TYPE"),
            SwComponentTypeRef::Composition(_) => "COMPOSITION-SW-COMPONENT-TYPE",
        }
    }

    fn root_compositions(&self) -> Vec<&SwComposition> {
        let nested: BTreeSet<u32> = self
            .software
            .compositions
            .iter()
            .flat_map(|composition| composition.prototypes.iter())
            .filter_map(|prototype| match prototype.ty {
                SwComponentTypeRef::Composition(id) => Some(id.get()),
                SwComponentTypeRef::Component(_) => None,
            })
            .collect();
        let roots: Vec<&SwComposition> = self
            .software
            .compositions
            .iter()
            .filter(|composition| !nested.contains(&composition.id.get()))
            .collect();
        if roots.is_empty() {
            self.software.compositions.iter().collect()
        } else {
            roots
        }
    }

    fn composition_contains_type(
        &self,
        root: SwCompositionId,
        target: SwCompositionId,
        seen: &mut BTreeSet<u32>,
    ) -> bool {
        if root == target {
            return true;
        }
        if !seen.insert(root.get()) {
            return false;
        }
        let Some(composition) = self.software.composition(root) else {
            return false;
        };
        composition
            .prototypes
            .iter()
            .any(|prototype| match prototype.ty {
                SwComponentTypeRef::Component(_) => false,
                SwComponentTypeRef::Composition(next) => {
                    self.composition_contains_type(next, target, seen)
                }
            })
    }

    fn root_prototype_path_for_composition(&self, composition: SwCompositionId) -> Option<String> {
        let system = system_name(&self.project.name);
        for root in self.root_compositions() {
            if self.composition_contains_type(root.id, composition, &mut BTreeSet::new()) {
                return Some(format!("/System/{system}/{}Root", root.name));
            }
        }
        None
    }

    fn endpoint_ref(
        &self,
        composition: &SwComposition,
        endpoint: &PortEndpoint,
        provider_side: bool,
    ) -> Option<(&'static str, &'static str, String, String)> {
        let (owner, prototype) = self.software.prototype(endpoint.prototype)?;
        if owner.id != composition.id {
            return None;
        }
        let ty = self.software.prototype_type_ref(prototype)?;
        let type_path = self.type_ref_path(ty)?;
        let port = self.software.port(endpoint.port)?;
        let port_path = format!("{type_path}/{}", port.name);
        let prototype_path = format!("{}/{}", composition_path(composition), prototype.name);
        let tag = match port.direction {
            SwcPortDirection::Provide => "TARGET-P-PORT-REF",
            SwcPortDirection::Require => "TARGET-R-PORT-REF",
            SwcPortDirection::ProvideRequire => {
                if provider_side {
                    "TARGET-P-PORT-REF"
                } else {
                    "TARGET-R-PORT-REF"
                }
            }
        };
        Some((tag, port.direction.xml_tag(), port_path, prototype_path))
    }

    fn emit_compositions(&mut self) {
        for composition in &self.software.compositions {
            let composition_element_path = composition_path(composition);
            let mut ports = String::new();
            for port in self.software.ports_of_composition(composition.id) {
                ports.push_str(&self.port_xml(port));
                self.lines.push(ReportLine::new(
                    ReportKind::Created,
                    "RXA-4207",
                    Some(Key::new(Kind::SoftwarePort, port.id.get())),
                    format!("Port {} of {}", port.name, composition.name),
                    format!("Written as {}.", port.direction.label()),
                ));
            }
            let mut components = String::new();
            for prototype in &composition.prototypes {
                let Some(type_path) = self.type_ref_path(prototype.ty) else {
                    continue;
                };
                let _ = write!(
                    components,
                    "        <SW-COMPONENT-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n          <TYPE-TREF DEST=\"{}\">{}</TYPE-TREF>\n        </SW-COMPONENT-PROTOTYPE>\n",
                    escape(&prototype.name),
                    self.type_ref_dest(prototype.ty),
                    escape(&type_path)
                );
            }
            let mut connectors = String::new();
            for connector in &composition.connectors {
                match connector {
                    SwConnector::Assembly {
                        name,
                        provider,
                        requester,
                        ..
                    } => {
                        let (provider_tag, provider_dest, provider_path, provider_proto) =
                            self.endpoint_ref(composition, provider, true).unwrap_or((
                                "TARGET-P-PORT-REF",
                                "P-PORT-PROTOTYPE",
                                "#missing".into(),
                                "#missing".into(),
                            ));
                        let (requester_tag, requester_dest, requester_path, requester_proto) =
                            self.endpoint_ref(composition, requester, false).unwrap_or((
                                "TARGET-R-PORT-REF",
                                "R-PORT-PROTOTYPE",
                                "#missing".into(),
                                "#missing".into(),
                            ));
                        let _ = write!(
                            connectors,
                            "        <ASSEMBLY-SW-CONNECTOR>\n          <SHORT-NAME>{}</SHORT-NAME>\n          <PROVIDER-IREF>\n            <CONTEXT-COMPONENT-REF DEST=\"SW-COMPONENT-PROTOTYPE\">{}</CONTEXT-COMPONENT-REF>\n            <{provider_tag} DEST=\"{provider_dest}\">{}</{provider_tag}>\n          </PROVIDER-IREF>\n          <REQUESTER-IREF>\n            <CONTEXT-COMPONENT-REF DEST=\"SW-COMPONENT-PROTOTYPE\">{}</CONTEXT-COMPONENT-REF>\n            <{requester_tag} DEST=\"{requester_dest}\">{}</{requester_tag}>\n          </REQUESTER-IREF>\n        </ASSEMBLY-SW-CONNECTOR>\n",
                            escape(name),
                            escape(&provider_proto),
                            escape(&provider_path),
                            escape(&requester_proto),
                            escape(&requester_path)
                        );
                    }
                    SwConnector::Delegation {
                        name,
                        outer_port,
                        inner,
                        ..
                    } => {
                        let Some(outer) = self.software.port(*outer_port) else {
                            continue;
                        };
                        let _ = composition_element_path;
                        let outer_path = match outer.owner {
                            SwcPortOwner::Component(component_id) => self
                                .software
                                .component(component_id)
                                .map(|component| {
                                    format!("{}/{}", component_path(component), outer.name)
                                })
                                .unwrap_or_else(|| "#missing".into()),
                            SwcPortOwner::Composition(composition_id) => self
                                .software
                                .composition(composition_id)
                                .map(|item| format!("{}/{}", composition_path(item), outer.name))
                                .unwrap_or_else(|| "#missing".into()),
                        };
                        let (inner_tag, inner_dest, inner_path, inner_proto) =
                            self.endpoint_ref(composition, inner, true).unwrap_or((
                                "TARGET-P-PORT-REF",
                                "P-PORT-PROTOTYPE",
                                "#missing".into(),
                                "#missing".into(),
                            ));
                        let inner_iref = if inner_tag == "TARGET-R-PORT-REF" {
                            "R-PORT-IN-COMPOSITION-INSTANCE-REF"
                        } else {
                            "P-PORT-IN-COMPOSITION-INSTANCE-REF"
                        };
                        let _ = write!(
                            connectors,
                            "        <DELEGATION-SW-CONNECTOR>\n          <SHORT-NAME>{}</SHORT-NAME>\n          <INNER-PORT-IREF>\n            <{inner_iref}>\n              <CONTEXT-COMPONENT-REF DEST=\"SW-COMPONENT-PROTOTYPE\">{}</CONTEXT-COMPONENT-REF>\n              <{inner_tag} DEST=\"{inner_dest}\">{}</{inner_tag}>\n            </{inner_iref}>\n          </INNER-PORT-IREF>\n          <OUTER-PORT-REF DEST=\"{}\">{}</OUTER-PORT-REF>\n        </DELEGATION-SW-CONNECTOR>\n",
                            escape(name),
                            escape(&inner_proto),
                            escape(&inner_path),
                            outer.direction.xml_tag(),
                            escape(&outer_path)
                        );
                    }
                }
            }
            let body = format!(
                "      <COMPOSITION-SW-COMPONENT-TYPE>\n        <SHORT-NAME>{}</SHORT-NAME>\n{}        <PORTS>\n{}        </PORTS>\n        <COMPONENTS>\n{}        </COMPONENTS>\n        <CONNECTORS>\n{}        </CONNECTORS>\n      </COMPOSITION-SW-COMPONENT-TYPE>",
                escape(&composition.name),
                description_xml(composition.description.as_deref(), "        "),
                ports,
                components,
                connectors
            );
            let package = normalize_package(&composition.package, "SoftwareComponents");
            self.tree.push(&package, body);
            self.lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-4216",
                None,
                format!("Composition {}", composition.name),
                format!(
                    "Written with {} prototype(s) and {} connector(s) at {}.",
                    composition.prototypes.len(),
                    composition.connectors.len(),
                    composition_path(composition)
                ),
            ));
        }
    }

    fn port_path_any(&self, port_id: crate::model::SwcPortId) -> Option<String> {
        let port = self.software.port(port_id)?;
        match port.owner {
            SwcPortOwner::Component(id) => self
                .software
                .component(id)
                .map(|component| format!("{}/{}", component_path(component), port.name)),
            SwcPortOwner::Composition(id) => self
                .software
                .composition(id)
                .map(|composition| format!("{}/{}", composition_path(composition), port.name)),
        }
    }

    fn emit_system(&mut self) {
        if self.software.compositions.is_empty()
            && self.software.deployments.is_empty()
            && self.mapping.mappings.is_empty()
        {
            return;
        }
        let ecu_paths = crate::matrix_write::ecu_paths(self.project);
        let signal_paths = crate::matrix_write::system_signal_paths(self.project);
        let mut deployments_xml = String::new();
        for deployment in &self.software.deployments {
            let Some(ecu_path) = ecu_paths.get(&deployment.ecu) else {
                continue;
            };
            let component_iref = match deployment.target {
                SwcDeploymentTarget::Prototype { prototype } => {
                    let Some((composition, prototype)) = self.software.prototype(prototype) else {
                        continue;
                    };
                    let root_path = self
                        .root_prototype_path_for_composition(composition.id)
                        .unwrap_or_default();
                    let prototype_path =
                        format!("{}/{}", composition_path(composition), prototype.name);
                    format!(
                        "          <COMPONENT-IREF>\n            <CONTEXT-COMPOSITION-REF DEST=\"ROOT-SW-COMPOSITION-PROTOTYPE\">{}</CONTEXT-COMPOSITION-REF>\n            <CONTEXT-COMPONENT-REF DEST=\"SW-COMPONENT-PROTOTYPE\">{}</CONTEXT-COMPONENT-REF>\n            <TARGET-COMPONENT-REF DEST=\"SW-COMPONENT-PROTOTYPE\">{}</TARGET-COMPONENT-REF>\n          </COMPONENT-IREF>\n",
                        escape(&root_path),
                        escape(&prototype_path),
                        escape(&prototype_path)
                    )
                }
                SwcDeploymentTarget::Composition { composition } => {
                    let Some(composition_item) = self.software.composition(composition) else {
                        continue;
                    };
                    format!(
                        "          <COMPONENT-IREF>\n            <TARGET-COMPONENT-REF DEST=\"COMPOSITION-SW-COMPONENT-TYPE\">{}</TARGET-COMPONENT-REF>\n          </COMPONENT-IREF>\n",
                        escape(&composition_path(composition_item))
                    )
                }
                SwcDeploymentTarget::Component { component } => {
                    let Some(component_item) = self.software.component(component) else {
                        continue;
                    };
                    format!(
                        "          <COMPONENT-IREF>\n            <TARGET-COMPONENT-REF DEST=\"{}\">{}</TARGET-COMPONENT-REF>\n          </COMPONENT-IREF>\n",
                        component_tag(component_item),
                        escape(&component_path(component_item))
                    )
                }
            };
            let _ = write!(
                deployments_xml,
                "        <SWC-TO-ECU-MAPPING>\n          <SHORT-NAME>{}</SHORT-NAME>\n          <COMPONENT-IREFS>\n{}          </COMPONENT-IREFS>\n          <ECU-INSTANCE-REF DEST=\"ECU-INSTANCE\">{}</ECU-INSTANCE-REF>\n        </SWC-TO-ECU-MAPPING>\n",
                escape(&deployment.name),
                component_iref,
                escape(ecu_path)
            );
            self.lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-4217",
                None,
                format!("Deployment {}", deployment.name),
                format!("Written to ECU {}", deployment.ecu.get()),
            ));
        }
        let mut mappings_xml = String::new();
        for mapping in &self.mapping.mappings {
            let Some((element_path, interface_path, _)) = mapping
                .data_element
                .and_then(|id| interface_element_path(self.dictionary, id))
            else {
                continue;
            };
            let Some(port) = mapping.port.and_then(|id| self.software.port(id)) else {
                continue;
            };
            let Some(port_path) = mapping.port.and_then(|id| self.port_path_any(id)) else {
                continue;
            };
            let (Some(composition_id), Some(prototype_id)) =
                (mapping.composition, mapping.prototype)
            else {
                continue;
            };
            let Some(composition) = self.software.composition(composition_id) else {
                continue;
            };
            let Some(prototype) = composition.prototype(prototype_id) else {
                continue;
            };
            let Some(signal_path) = signal_paths.get(&mapping.signal) else {
                continue;
            };
            let direction = mapping.direction.unwrap_or(match port.direction {
                SwcPortDirection::Require => MappingDirection::In,
                SwcPortDirection::Provide | SwcPortDirection::ProvideRequire => {
                    MappingDirection::Out
                }
            });
            let _ = interface_path;
            let root_path = self
                .root_prototype_path_for_composition(composition.id)
                .unwrap_or_default();
            let prototype_path = format!("{}/{}", composition_path(composition), prototype.name);
            let _ = write!(
                mappings_xml,
                "        <SENDER-RECEIVER-TO-SIGNAL-MAPPING>\n          <COMMUNICATION-DIRECTION>{}</COMMUNICATION-DIRECTION>\n          <DATA-ELEMENT-IREF>\n            <CONTEXT-COMPONENT-REF DEST=\"SW-COMPONENT-PROTOTYPE\">{}</CONTEXT-COMPONENT-REF>\n            <CONTEXT-COMPOSITION-REF DEST=\"ROOT-SW-COMPOSITION-PROTOTYPE\">{}</CONTEXT-COMPOSITION-REF>\n            <CONTEXT-PORT-REF DEST=\"{}\">{}</CONTEXT-PORT-REF>\n            <TARGET-DATA-PROTOTYPE-REF DEST=\"VARIABLE-DATA-PROTOTYPE\">{}</TARGET-DATA-PROTOTYPE-REF>\n          </DATA-ELEMENT-IREF>\n          <SYSTEM-SIGNAL-REF DEST=\"SYSTEM-SIGNAL\">{}</SYSTEM-SIGNAL-REF>\n        </SENDER-RECEIVER-TO-SIGNAL-MAPPING>\n",
                direction.label(),
                escape(&prototype_path),
                escape(&root_path),
                port.direction.xml_tag(),
                escape(&port_path),
                escape(&element_path),
                escape(signal_path)
            );
            self.lines.push(ReportLine::new(
                ReportKind::Created,
                "RXA-4217",
                None,
                format!("System mapping {}", mapping.name),
                format!("Signal #{} -> port {}", mapping.signal.get(), port.name),
            ));
        }
        let mut root_compositions = String::new();
        if !self.software.compositions.is_empty() {
            for composition in self.root_compositions() {
                let _ = write!(
                    root_compositions,
                    "          <ROOT-SW-COMPOSITION-PROTOTYPE>\n            <SHORT-NAME>{}Root</SHORT-NAME>\n            <SOFTWARE-COMPOSITION-TREF DEST=\"COMPOSITION-SW-COMPONENT-TYPE\">{}</SOFTWARE-COMPOSITION-TREF>\n          </ROOT-SW-COMPOSITION-PROTOTYPE>\n",
                    escape(&composition.name),
                    escape(&composition_path(composition))
                );
            }
        }
        let mut body = format!(
            "      <SYSTEM>\n        <SHORT-NAME>{}</SHORT-NAME>\n",
            escape(&system_name(&self.project.name))
        );
        if !deployments_xml.is_empty() || !mappings_xml.is_empty() {
            body.push_str("        <MAPPINGS>\n          <SYSTEM-MAPPING>\n            <SHORT-NAME>SystemMapping</SHORT-NAME>\n");
            if !mappings_xml.is_empty() {
                let _ = write!(
                    body,
                    "            <DATA-MAPPINGS>\n{}            </DATA-MAPPINGS>\n",
                    indent_block(&mappings_xml, "            ")
                );
            }
            if !deployments_xml.is_empty() {
                let _ = write!(
                    body,
                    "            <SW-MAPPINGS>\n{}            </SW-MAPPINGS>\n",
                    indent_block(&deployments_xml, "            ")
                );
            }
            body.push_str("          </SYSTEM-MAPPING>\n        </MAPPINGS>\n");
        }
        if !root_compositions.is_empty() {
            let _ = write!(
                body,
                "        <ROOT-SOFTWARE-COMPOSITIONS>\n{}        </ROOT-SOFTWARE-COMPOSITIONS>\n",
                indent_block(&root_compositions, "        ")
            );
        }
        body.push_str("      </SYSTEM>");
        self.tree.push("/System", body);
    }

    fn port_xml(&self, port: &SwcPort) -> String {
        let desc = description_xml(port.description.as_deref(), "        ");
        let interface = port.interface.and_then(|id| self.dictionary.interface(id));
        let interface_kind = interface.map(|item| item.kind);
        let interface_ref = interface.map(|item| {
            (
                match item.kind {
                    DictionaryInterfaceKind::SenderReceiver => "SENDER-RECEIVER-INTERFACE",
                    DictionaryInterfaceKind::ClientServer => "CLIENT-SERVER-INTERFACE",
                    DictionaryInterfaceKind::Parameter => "PARAMETER-INTERFACE",
                },
                interface_path(item),
            )
        });
        let has_com_spec = interface_kind == Some(DictionaryInterfaceKind::SenderReceiver)
            && (port.com_spec.init_value.is_some() || port.com_spec.is_queued);
        let interface_path_text = interface.map(interface_path).unwrap_or_default();
        let data_elements: Vec<String> = interface
            .map(|item| {
                item.elements
                    .iter()
                    .map(|element| format!("{interface_path_text}/{}", element.name))
                    .collect()
            })
            .unwrap_or_default();
        let sender_com = if has_com_spec && !data_elements.is_empty() {
            data_elements
                .iter()
                .map(|path| self.com_spec_xml(port, true, path))
                .collect::<String>()
        } else {
            String::new()
        };
        let receiver_com = if has_com_spec && !data_elements.is_empty() {
            data_elements
                .iter()
                .map(|path| self.com_spec_xml(port, false, path))
                .collect::<String>()
        } else {
            String::new()
        };
        let provided = if sender_com.is_empty() {
            String::new()
        } else {
            format!("        <PROVIDED-COM-SPECS>\n{sender_com}        </PROVIDED-COM-SPECS>\n")
        };
        let required = if receiver_com.is_empty() {
            String::new()
        } else {
            format!("        <REQUIRED-COM-SPECS>\n{receiver_com}        </REQUIRED-COM-SPECS>\n")
        };
        match port.direction {
            SwcPortDirection::Provide => {
                let reference = interface_ref
                    .map(|(dest, path)| {
                        format!(
                            "        <PROVIDED-INTERFACE-TREF DEST=\"{dest}\">{}</PROVIDED-INTERFACE-TREF>\n",
                            escape(&path)
                        )
                    })
                    .unwrap_or_default();
                format!(
                    "        <P-PORT-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}        </P-PORT-PROTOTYPE>\n",
                    escape(&port.name),
                    format_args!("{desc}{provided}{reference}")
                )
            }
            SwcPortDirection::Require => {
                let reference = interface_ref
                    .map(|(dest, path)| {
                        format!(
                            "        <REQUIRED-INTERFACE-TREF DEST=\"{dest}\">{}</REQUIRED-INTERFACE-TREF>\n",
                            escape(&path)
                        )
                    })
                    .unwrap_or_default();
                format!(
                    "        <R-PORT-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}        </R-PORT-PROTOTYPE>\n",
                    escape(&port.name),
                    format_args!("{desc}{required}{reference}")
                )
            }
            SwcPortDirection::ProvideRequire => {
                let reference = interface_ref
                    .map(|(dest, path)| {
                        format!(
                            "        <PROVIDED-REQUIRED-INTERFACE-TREF DEST=\"{dest}\">{}</PROVIDED-REQUIRED-INTERFACE-TREF>\n",
                            escape(&path)
                        )
                    })
                    .unwrap_or_default();
                format!(
                    "        <PR-PORT-PROTOTYPE>\n          <SHORT-NAME>{}</SHORT-NAME>\n{}        </PR-PORT-PROTOTYPE>\n",
                    escape(&port.name),
                    format_args!("{desc}{provided}{required}{reference}")
                )
            }
        }
    }

    fn com_spec_xml(&self, port: &SwcPort, provided: bool, data_element_path: &str) -> String {
        let tag = match (provided, port.com_spec.is_queued) {
            (true, false) => "NONQUEUED-SENDER-COM-SPEC",
            (true, true) => "QUEUED-SENDER-COM-SPEC",
            (false, false) => "NONQUEUED-RECEIVER-COM-SPEC",
            (false, true) => "QUEUED-RECEIVER-COM-SPEC",
        };
        let init = if !port.com_spec.is_queued {
            port.com_spec
                .init_value
                .map(|value| {
                    format!(
                        "            <INIT-VALUE><NUMERICAL-VALUE-SPECIFICATION><VALUE>{}</VALUE></NUMERICAL-VALUE-SPECIFICATION></INIT-VALUE>\n",
                        number(value)
                    )
                })
                .unwrap_or_default()
        } else {
            String::new()
        };
        format!(
            "          <{tag}>\n            <DATA-ELEMENT-REF DEST=\"VARIABLE-DATA-PROTOTYPE\">{}</DATA-ELEMENT-REF>\n            <USES-END-TO-END-PROTECTION>false</USES-END-TO-END-PROTECTION>\n{init}          </{tag}>\n",
            escape(data_element_path)
        )
    }
}

fn validate_names(project: &Project, lines: &mut Vec<ReportLine>) {
    let dictionary = &project.domains.dictionary;
    for data_type in &dictionary.data_types {
        if !identifier_ok(&data_type.name) || !package_ok(&data_type.package) {
            lines.push(
                ReportLine::new(
                    ReportKind::Blocked,
                    "RXA-4210",
                    Some(Key::new(Kind::DictionaryType, data_type.id.get())),
                    format!("Dictionary type {}", data_type.name),
                    "Its name or package is not a valid AUTOSAR short name/package path.",
                )
                .action("Rename the object or fix its package path, then export again."),
            );
        }
    }
    for interface in &dictionary.interfaces {
        if !identifier_ok(&interface.name) || !package_ok(&interface.package) {
            lines.push(ReportLine::new(
                ReportKind::Blocked,
                "RXA-4211",
                Some(Key::new(Kind::DictionaryInterface, interface.id.get())),
                format!("Dictionary interface {}", interface.name),
                "Its name or package is not a valid AUTOSAR short name/package path.",
            ));
        }
    }
    for component in &project.domains.software.components {
        if !identifier_ok(&component.name) || !package_ok(&component.package) {
            lines.push(ReportLine::new(
                ReportKind::Blocked,
                "RXA-4212",
                Some(Key::new(Kind::SoftwareComponent, component.id.get())),
                format!("Software component {}", component.name),
                "Its name or package is not a valid AUTOSAR short name/package path.",
            ));
        }
    }
}

fn package_ok(package: &str) -> bool {
    let mut segments = package.split('/').filter(|segment| !segment.is_empty());
    let first = segments.next();
    first.is_some()
        && package.starts_with('/')
        && segments.all(identifier_ok)
        && first.is_some_and(identifier_ok)
}

pub fn arxml(project: &Project) -> (String, DomainExportReport) {
    build(project, true, true)
}

/// Domain packages without the cross-file reference check, used when the
/// caller merges them with a matrix/System Description document.
pub(crate) fn arxml_fragment(
    project: &Project,
    check_wiring: bool,
) -> (String, DomainExportReport) {
    build(project, false, check_wiring)
}

fn build(project: &Project, check_refs: bool, check_wiring: bool) -> (String, DomainExportReport) {
    let mut lines = vec![];
    validate_names(project, &mut lines);
    for issue in project.domains.dictionary.validate() {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-4208",
            None,
            "Data dictionary",
            issue,
        ));
    }
    let software_issues = if check_wiring {
        project
            .domains
            .software
            .validate(&project.domains.dictionary)
    } else {
        project
            .domains
            .software
            .validate_basic(&project.domains.dictionary)
    };
    for issue in software_issues {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-4209",
            None,
            "Software model",
            issue,
        ));
    }
    for issue in project
        .domains
        .behavior
        .validate(&project.domains.dictionary, &project.domains.software)
    {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-4209",
            None,
            "SWC behavior",
            issue,
        ));
    }
    for issue in project
        .domains
        .software
        .validate_deployments_against_comm(&project.comm)
    {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-4214",
            None,
            "SWC deployment",
            issue,
        ));
    }
    for deployment in &project.domains.software.deployments {
        if !matches!(deployment.target, SwcDeploymentTarget::Prototype { .. }) {
            lines.push(ReportLine::new(
                ReportKind::Blocked,
                "RXA-4214",
                None,
                "SWC deployment",
                format!(
                    "Deployment {} must target a component prototype for standard SWC-TO-ECU-MAPPING output.",
                    deployment.name
                ),
            ));
        }
    }
    for issue in project.domains.mapping.validate(
        &project.comm,
        &project.domains.dictionary,
        &project.domains.software,
        &project.domains.behavior,
    ) {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-4215",
            None,
            "System mapping",
            issue,
        ));
    }
    if project.domains.dictionary.data_types.is_empty()
        && project.domains.dictionary.interfaces.is_empty()
        && project.domains.software.components.is_empty()
        && project.domains.dictionary.units.is_empty()
        && project.domains.dictionary.compu_methods.is_empty()
        && project.domains.dictionary.constraints.is_empty()
        && project.domains.dictionary.constants.is_empty()
        && project.domains.dictionary.parameters.is_empty()
    {
        lines.push(ReportLine::new(
            ReportKind::Blocked,
            "RXA-4201",
            None,
            "Data dictionary",
            "There are no dictionary or software objects to write.",
        ));
    }
    if lines.iter().any(|line| line.kind == ReportKind::Blocked) {
        return (
            String::new(),
            DomainExportReport {
                stamp: crate::stamp(),
                path: None,
                types: 0,
                interfaces: 0,
                components: 0,
                ports: 0,
                lines,
            },
        );
    }
    let mut writer = Writer::new(project);
    writer.emit_platform();
    writer.emit_units();
    writer.emit_compu_methods();
    writer.emit_constraints();
    writer.emit_types();
    writer.emit_interfaces();
    writer.emit_mapping_sets();
    writer.emit_constants();
    writer.emit_parameters();
    writer.emit_components();
    writer.emit_compositions();
    writer.emit_system();
    let report_counts = (
        project.domains.dictionary.data_types.len(),
        project.domains.dictionary.interfaces.len(),
        project.domains.software.components.len(),
        project.domains.software.ports.len(),
    );
    let text = writer.tree.render(
        project.schema,
        "Written by Roxy ARXML from the data dictionary and software model.",
    );
    let mut lines = writer.lines;
    if check_refs {
        lines.extend(validate_lines_placeholder(&text));
    }
    let blocked = lines.iter().any(|line| line.kind == ReportKind::Blocked);
    let text = if blocked { String::new() } else { text };
    (
        text,
        DomainExportReport {
            stamp: crate::stamp(),
            path: None,
            types: report_counts.0,
            interfaces: report_counts.1,
            components: report_counts.2,
            ports: report_counts.3,
            lines,
        },
    )
}

fn validate_lines_placeholder(text: &str) -> Vec<ReportLine> {
    check_references(text)
        .into_iter()
        .map(|problem| {
            ReportLine::new(
                ReportKind::Blocked,
                "RXA-4213",
                None,
                "Written ARXML",
                problem,
            )
        })
        .collect()
}

pub fn write_to(project: &Project, path: &std::path::Path) -> Result<DomainExportReport, String> {
    let (text, mut report) = arxml(project);
    if report.blocked() || text.is_empty() {
        return Ok(report);
    }
    std::fs::write(path, &text)
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    report.path = Some(path.display().to_string());
    Ok(report)
}

pub(crate) fn sample_domain_project(schema: crate::model::SchemaVersion) -> Project {
    use crate::model::behavior::{
        DataAccessKind, RunnableDataAccess, RunnableEntity, RunnableEvent, RunnableEventKind,
    };
    use crate::model::dictionary::{
        ConstantSpecification, DataConstraint, DataTypeMap, DataTypeMappingSet, DictionaryArgument,
        DictionaryArgumentDirection, DictionaryCompuMethod, DictionaryCompuMethodCategory,
        DictionaryElement, DictionaryEnumEntry, DictionaryOperation, DictionaryParameter,
        DictionaryRecordField, DictionaryUnit,
    };
    use crate::model::ownership::ObjectMetadata;
    use crate::model::software::{SwcPortComSpec, SwcPortDirection};
    use crate::model::{
        DataAccessId, DictionaryInterfaceId, DictionaryTypeId, MappingSetId, RunnableEventId,
        RunnableId,
    };

    let mut project = crate::mock::sample(None);
    project.schema = schema;
    let meta = |id: &str| ObjectMetadata {
        stable_id: crate::model::ownership::StableId::new(id),
        ownership: crate::model::ownership::Ownership::manual(),
    };
    let dictionary = &mut project.domains.dictionary;
    dictionary.units.push(DictionaryUnit {
        id: crate::model::DictionaryUnitId(1),
        metadata: meta("u1"),
        name: "kmh".into(),
        display_name: "km/h".into(),
        factor_si_to_unit: 3.6,
        offset_si_to_unit: 0.0,
        description: Some("Speed".into()),
    });
    let push_type =
        |id: u32, name: &str, role: DataTypeRole, category: DataTypeCategory, base_type: &str| {
            DictionaryDataType {
                id: DictionaryTypeId(id),
                metadata: meta(&format!("t{id}")),
                name: name.into(),
                package: "/DataDictionary/Types".into(),
                description: Some(format!("{name} type")),
                role,
                category,
                base_type: base_type.into(),
                enum_values: vec![],
                factor: None,
                offset: None,
                unit: None,
                min: None,
                max: None,
                element_type: None,
                length: None,
                fields: vec![],
            }
        };
    dictionary.data_types.push(push_type(
        1,
        "Byte",
        DataTypeRole::Application,
        DataTypeCategory::Primitive,
        "uint8",
    ));
    dictionary.data_types.push(push_type(
        2,
        "Speed",
        DataTypeRole::Application,
        DataTypeCategory::Primitive,
        "uint16",
    ));
    let mut mode = push_type(
        3,
        "Mode",
        DataTypeRole::Application,
        DataTypeCategory::Enumeration,
        "uint8",
    );
    mode.enum_values = vec![
        DictionaryEnumEntry {
            name: "Off".into(),
            value: 0,
        },
        DictionaryEnumEntry {
            name: "On".into(),
            value: 1,
        },
    ];
    dictionary.data_types.push(mode);
    let mut temperature = push_type(
        4,
        "Temperature",
        DataTypeRole::Application,
        DataTypeCategory::FixedPoint,
        "sint16",
    );
    temperature.factor = Some(0.1);
    temperature.offset = Some(-40.0);
    temperature.unit = Some(crate::model::DictionaryUnitId(1));
    temperature.min = Some(-40.0);
    temperature.max = Some(125.0);
    dictionary.data_types.push(temperature);
    let mut array = push_type(
        5,
        "ByteArray4",
        DataTypeRole::Application,
        DataTypeCategory::FixedArray,
        "",
    );
    array.element_type = Some(DictionaryTypeRef::Type(DictionaryTypeId(1)));
    array.length = Some(4);
    dictionary.data_types.push(array);
    let mut record = push_type(
        6,
        "SpeedRecord",
        DataTypeRole::Application,
        DataTypeCategory::Record,
        "",
    );
    record.fields = vec![
        DictionaryRecordField {
            name: "Speed".into(),
            ty: DictionaryTypeRef::Type(DictionaryTypeId(2)),
        },
        DictionaryRecordField {
            name: "Bytes".into(),
            ty: DictionaryTypeRef::Type(DictionaryTypeId(5)),
        },
    ];
    dictionary.data_types.push(record);
    dictionary.data_types.push(push_type(
        7,
        "ByteIdt",
        DataTypeRole::Implementation,
        DataTypeCategory::Primitive,
        "uint8",
    ));
    dictionary.data_types.push(push_type(
        8,
        "SpeedIdt",
        DataTypeRole::Implementation,
        DataTypeCategory::Primitive,
        "uint16",
    ));
    dictionary.data_types.push(push_type(
        9,
        "ModeIdt",
        DataTypeRole::Implementation,
        DataTypeCategory::Primitive,
        "uint8",
    ));
    let mut array_idt = push_type(
        10,
        "ByteArray4Idt",
        DataTypeRole::Implementation,
        DataTypeCategory::FixedArray,
        "",
    );
    array_idt.element_type = Some(DictionaryTypeRef::Type(DictionaryTypeId(7)));
    array_idt.length = Some(4);
    dictionary.data_types.push(array_idt);
    let mut record_idt = push_type(
        11,
        "SpeedRecordIdt",
        DataTypeRole::Implementation,
        DataTypeCategory::Record,
        "",
    );
    record_idt.fields = vec![
        DictionaryRecordField {
            name: "Speed".into(),
            ty: DictionaryTypeRef::Type(DictionaryTypeId(8)),
        },
        DictionaryRecordField {
            name: "Bytes".into(),
            ty: DictionaryTypeRef::Type(DictionaryTypeId(10)),
        },
    ];
    dictionary.data_types.push(record_idt);
    dictionary.data_types.push(push_type(
        12,
        "TemperatureIdt",
        DataTypeRole::Implementation,
        DataTypeCategory::Primitive,
        "sint16",
    ));
    dictionary.compu_methods.push(DictionaryCompuMethod {
        id: crate::model::DictionaryCompuMethodId(1),
        metadata: meta("cm1"),
        name: "SpeedScale".into(),
        description: None,
        category: DictionaryCompuMethodCategory::Linear,
        unit: Some(crate::model::DictionaryUnitId(1)),
        factor: 0.1,
        offset: 0.0,
        values: vec![],
    });
    dictionary.constraints.push(DataConstraint {
        id: crate::model::DataConstraintId(1),
        metadata: meta("dc1"),
        name: "SpeedRange".into(),
        description: None,
        min: Some(0.0),
        max: Some(250.0),
        unit: Some(crate::model::DictionaryUnitId(1)),
    });
    dictionary.constants.push(ConstantSpecification {
        id: crate::model::ConstantSpecificationId(1),
        metadata: meta("c1"),
        name: "MaxSpeed".into(),
        description: None,
        ty: Some(DictionaryTypeRef::Type(DictionaryTypeId(2))),
        value: "250".into(),
    });
    dictionary.parameters.push(DictionaryParameter {
        id: crate::model::ParameterId(1),
        metadata: meta("p1"),
        name: "DefaultSpeed".into(),
        description: None,
        ty: Some(DictionaryTypeRef::Type(DictionaryTypeId(2))),
        init_value: Some("0".into()),
    });
    dictionary.interfaces.push(DictionaryInterface {
        id: DictionaryInterfaceId(1),
        metadata: meta("i1"),
        name: "SpeedInterface".into(),
        package: "/DataDictionary/Interfaces".into(),
        kind: DictionaryInterfaceKind::SenderReceiver,
        description: Some("Speed signals".into()),
        elements: vec![DictionaryElement {
            id: crate::model::DictionaryElementId(1),
            name: "Speed".into(),
            ty: Some(DictionaryTypeRef::Type(DictionaryTypeId(2))),
            description: None,
        }],
        operations: vec![],
    });
    dictionary.interfaces.push(DictionaryInterface {
        id: DictionaryInterfaceId(3),
        metadata: meta("i3"),
        name: "ExtendedInterface".into(),
        package: "/DataDictionary/Interfaces".into(),
        kind: DictionaryInterfaceKind::SenderReceiver,
        description: Some("Structured and enumerated data elements".into()),
        elements: vec![
            DictionaryElement {
                id: crate::model::DictionaryElementId(2),
                name: "Record".into(),
                ty: Some(DictionaryTypeRef::Type(DictionaryTypeId(6))),
                description: None,
            },
            DictionaryElement {
                id: crate::model::DictionaryElementId(3),
                name: "Mode".into(),
                ty: Some(DictionaryTypeRef::Type(DictionaryTypeId(3))),
                description: None,
            },
            DictionaryElement {
                id: crate::model::DictionaryElementId(4),
                name: "Temperature".into(),
                ty: Some(DictionaryTypeRef::Type(DictionaryTypeId(4))),
                description: None,
            },
        ],
        operations: vec![],
    });
    dictionary.interfaces.push(DictionaryInterface {
        id: DictionaryInterfaceId(2),
        metadata: meta("i2"),
        name: "SpeedService".into(),
        package: "/DataDictionary/Interfaces".into(),
        kind: DictionaryInterfaceKind::ClientServer,
        description: None,
        elements: vec![],
        operations: vec![DictionaryOperation {
            name: "GetSpeed".into(),
            return_type: Some(DictionaryTypeRef::Type(DictionaryTypeId(2))),
            arguments: vec![DictionaryArgument {
                name: "Request".into(),
                direction: DictionaryArgumentDirection::In,
                ty: Some(DictionaryTypeRef::Type(DictionaryTypeId(1))),
            }],
            description: None,
        }],
    });
    dictionary.mapping_sets.push(DataTypeMappingSet {
        id: MappingSetId(1),
        metadata: meta("ms1"),
        name: "SpeedMappings".into(),
        package: "/DataDictionary/Mappings".into(),
        description: None,
        maps: vec![
            DataTypeMap {
                application: DictionaryTypeId(1),
                implementation: DictionaryTypeId(7),
            },
            DataTypeMap {
                application: DictionaryTypeId(2),
                implementation: DictionaryTypeId(8),
            },
            DataTypeMap {
                application: DictionaryTypeId(3),
                implementation: DictionaryTypeId(9),
            },
            DataTypeMap {
                application: DictionaryTypeId(4),
                implementation: DictionaryTypeId(12),
            },
            DataTypeMap {
                application: DictionaryTypeId(5),
                implementation: DictionaryTypeId(10),
            },
            DataTypeMap {
                application: DictionaryTypeId(6),
                implementation: DictionaryTypeId(11),
            },
        ],
    });
    let software = &mut project.domains.software;
    for (id, name, kind) in [
        (1, "Controller", SwcKind::Application),
        (2, "SpeedSensor", SwcKind::SensorActuator),
        (3, "SpeedServiceSwc", SwcKind::Service),
    ] {
        software.components.push(SwcComponent {
            id: crate::model::SwcComponentId(id),
            metadata: meta(&format!("sc{id}")),
            name: name.into(),
            package: "/SoftwareComponents".into(),
            kind,
            description: None,
        });
    }
    software.ports.push(SwcPort {
        id: crate::model::SwcPortId(1),
        metadata: meta("sp1"),
        owner: crate::model::software::SwcPortOwner::Component(crate::model::SwcComponentId(1)),
        name: "SpeedOut".into(),
        direction: SwcPortDirection::Provide,
        interface: Some(DictionaryInterfaceId(1)),
        description: None,
        com_spec: SwcPortComSpec {
            init_value: Some(0.0),
            is_queued: false,
        },
    });
    software.ports.push(SwcPort {
        id: crate::model::SwcPortId(2),
        metadata: meta("sp2"),
        owner: crate::model::software::SwcPortOwner::Component(crate::model::SwcComponentId(1)),
        name: "ServiceClient".into(),
        direction: SwcPortDirection::Require,
        interface: Some(DictionaryInterfaceId(2)),
        description: None,
        com_spec: SwcPortComSpec::default(),
    });
    software.ports.push(SwcPort {
        id: crate::model::SwcPortId(3),
        metadata: meta("sp3"),
        owner: crate::model::software::SwcPortOwner::Component(crate::model::SwcComponentId(1)),
        name: "ModePort".into(),
        direction: SwcPortDirection::ProvideRequire,
        interface: Some(DictionaryInterfaceId(1)),
        description: None,
        com_spec: SwcPortComSpec {
            init_value: Some(1.0),
            is_queued: true,
        },
    });
    software.ports.push(SwcPort {
        id: crate::model::SwcPortId(4),
        metadata: meta("sp4"),
        owner: crate::model::software::SwcPortOwner::Component(crate::model::SwcComponentId(1)),
        name: "ServiceServer".into(),
        direction: SwcPortDirection::Provide,
        interface: Some(DictionaryInterfaceId(2)),
        description: None,
        com_spec: SwcPortComSpec::default(),
    });
    software.ports.push(SwcPort {
        id: crate::model::SwcPortId(5),
        metadata: meta("sp5"),
        owner: crate::model::software::SwcPortOwner::Component(crate::model::SwcComponentId(1)),
        name: "SpeedIn".into(),
        direction: SwcPortDirection::Require,
        interface: Some(DictionaryInterfaceId(1)),
        description: None,
        com_spec: SwcPortComSpec::default(),
    });
    project.domains.behavior.runnables.push(RunnableEntity {
        id: RunnableId(1),
        metadata: meta("r1"),
        component: crate::model::SwcComponentId(1),
        name: "SpeedRunnable".into(),
        description: Some("Main speed runnable".into()),
        events: vec![
            RunnableEvent {
                id: RunnableEventId(1),
                name: "InitEvent".into(),
                kind: RunnableEventKind::Init,
            },
            RunnableEvent {
                id: RunnableEventId(2),
                name: "CyclicEvent".into(),
                kind: RunnableEventKind::Timing { period_ms: 10.0 },
            },
            RunnableEvent {
                id: RunnableEventId(3),
                name: "SpeedReceived".into(),
                kind: RunnableEventKind::DataReceived {
                    port: crate::model::SwcPortId(5),
                    data_element: Some("Speed".into()),
                },
            },
        ],
        server_call_points: vec![],

        parameter_accesses: vec![],

        data_accesses: vec![
            RunnableDataAccess {
                id: DataAccessId(1),
                name: "ReadSpeed".into(),
                kind: DataAccessKind::Receive,
                port: crate::model::SwcPortId(5),
                data_element: Some("Speed".into()),
            },
            RunnableDataAccess {
                id: DataAccessId(2),
                name: "WriteSpeed".into(),
                kind: DataAccessKind::Send,
                port: crate::model::SwcPortId(1),
                data_element: Some("Speed".into()),
            },
        ],
    });
    project.domains.behavior.runnables.push(RunnableEntity {
        id: RunnableId(2),
        metadata: meta("r2"),
        component: crate::model::SwcComponentId(1),
        name: "ServiceRunnable".into(),
        description: Some("Handles GetSpeed service calls".into()),
        events: vec![RunnableEvent {
            id: RunnableEventId(4),
            name: "GetSpeedInvoked".into(),
            kind: RunnableEventKind::OperationInvoked {
                port: crate::model::SwcPortId(4),
                operation: Some("GetSpeed".into()),
            },
        }],
        server_call_points: vec![],

        parameter_accesses: vec![],

        data_accesses: vec![RunnableDataAccess {
            id: DataAccessId(3),
            name: "ReadSpeedForService".into(),
            kind: DataAccessKind::Read,
            port: crate::model::SwcPortId(5),
            data_element: Some("Speed".into()),
        }],
    });
    project
}

pub(crate) fn sample_system_project(schema: crate::model::SchemaVersion) -> Project {
    use crate::model::mapping::{MappingDirection, SystemMapping};
    use crate::model::ownership::ObjectMetadata;
    use crate::model::software::{
        PortEndpoint, SwComponentPrototype, SwComponentTypeRef, SwComposition, SwConnector,
        SwcComponent, SwcDeployment, SwcDeploymentTarget, SwcPort, SwcPortComSpec,
        SwcPortDirection, SwcPortOwner,
    };
    use crate::model::{
        DictionaryElementId, DictionaryInterfaceId, EcuId, SwComponentPrototypeId, SwCompositionId,
        SwConnectorId, SwcComponentId, SwcDeploymentId, SwcPortId, SystemMappingId, SystemSignal,
        SystemSignalId,
    };

    let mut project = sample_domain_project(schema);
    let meta = |id: &str| ObjectMetadata {
        stable_id: crate::model::ownership::StableId::new(id),
        ownership: crate::model::ownership::Ownership::manual(),
    };
    project
        .domains
        .dictionary
        .interfaces
        .push(DictionaryInterface {
            id: DictionaryInterfaceId(4),
            metadata: meta("i4"),
            name: "SpeedParameterInterface".into(),
            package: "/DataDictionary/Interfaces".into(),
            kind: DictionaryInterfaceKind::Parameter,
            description: Some("Speed calibration parameter".into()),
            elements: vec![crate::model::dictionary::DictionaryElement {
                id: DictionaryElementId(5),
                name: "Speed".into(),
                ty: Some(DictionaryTypeRef::Type(DictionaryTypeId(2))),
                description: None,
            }],
            operations: vec![],
        });
    project.domains.software.components.push(SwcComponent {
        id: SwcComponentId(4),
        metadata: meta("sc4"),
        name: "Display".into(),
        package: "/SoftwareComponents".into(),
        kind: SwcKind::Application,
        description: Some("Display component paired with Controller".into()),
    });
    let mut push_port = |id: u32, name: &str, direction: SwcPortDirection, interface: u32| {
        project.domains.software.ports.push(SwcPort {
            id: SwcPortId(id),
            metadata: meta(&format!("sp{id}")),
            owner: SwcPortOwner::Component(SwcComponentId(4)),
            name: name.into(),
            direction,
            interface: Some(DictionaryInterfaceId(interface)),
            description: None,
            com_spec: SwcPortComSpec::default(),
        });
    };
    push_port(6, "SpeedIn", SwcPortDirection::Require, 1);
    push_port(7, "SpeedOut", SwcPortDirection::Provide, 1);
    push_port(8, "ServiceClient", SwcPortDirection::Require, 2);
    push_port(9, "ServiceServer", SwcPortDirection::Provide, 2);
    push_port(10, "ModePort", SwcPortDirection::ProvideRequire, 1);
    project.domains.software.ports.push(SwcPort {
        id: SwcPortId(12),
        metadata: meta("sp12"),
        owner: SwcPortOwner::Component(SwcComponentId(1)),
        name: "SpeedParamIn".into(),
        direction: SwcPortDirection::Require,
        interface: Some(DictionaryInterfaceId(4)),
        description: Some("Speed calibration parameter provider/consumer".into()),
        com_spec: SwcPortComSpec::default(),
    });
    project.domains.software.ports.push(SwcPort {
        id: SwcPortId(11),
        metadata: meta("sp11"),
        owner: SwcPortOwner::Composition(SwCompositionId(1)),
        name: "VehicleSpeedOut".into(),
        direction: SwcPortDirection::Provide,
        interface: Some(DictionaryInterfaceId(1)),
        description: None,
        com_spec: SwcPortComSpec::default(),
    });
    project.domains.software.compositions.push(SwComposition {
        id: SwCompositionId(1),
        metadata: meta("comp1"),
        name: "VehicleComposition".into(),
        package: "/SoftwareComponents".into(),
        description: Some("Vehicle software composition".into()),
        prototypes: vec![
            SwComponentPrototype {
                id: SwComponentPrototypeId(1),
                metadata: meta("proto1"),
                name: "ControllerInstance".into(),
                ty: SwComponentTypeRef::Component(SwcComponentId(1)),
            },
            SwComponentPrototype {
                id: SwComponentPrototypeId(2),
                metadata: meta("proto2"),
                name: "DisplayInstance".into(),
                ty: SwComponentTypeRef::Component(SwcComponentId(4)),
            },
        ],
        connectors: vec![
            SwConnector::Assembly {
                id: SwConnectorId(1),
                metadata: meta("cn1"),
                name: "SpeedToDisplay".into(),
                provider: PortEndpoint {
                    prototype: SwComponentPrototypeId(1),
                    port: SwcPortId(1),
                },
                requester: PortEndpoint {
                    prototype: SwComponentPrototypeId(2),
                    port: SwcPortId(6),
                },
            },
            SwConnector::Assembly {
                id: SwConnectorId(2),
                metadata: meta("cn2"),
                name: "DisplaySpeedToController".into(),
                provider: PortEndpoint {
                    prototype: SwComponentPrototypeId(2),
                    port: SwcPortId(7),
                },
                requester: PortEndpoint {
                    prototype: SwComponentPrototypeId(1),
                    port: SwcPortId(5),
                },
            },
            SwConnector::Assembly {
                id: SwConnectorId(3),
                metadata: meta("cn3"),
                name: "ServiceToDisplay".into(),
                provider: PortEndpoint {
                    prototype: SwComponentPrototypeId(1),
                    port: SwcPortId(4),
                },
                requester: PortEndpoint {
                    prototype: SwComponentPrototypeId(2),
                    port: SwcPortId(8),
                },
            },
            SwConnector::Assembly {
                id: SwConnectorId(4),
                metadata: meta("cn4"),
                name: "DisplayServiceToController".into(),
                provider: PortEndpoint {
                    prototype: SwComponentPrototypeId(2),
                    port: SwcPortId(9),
                },
                requester: PortEndpoint {
                    prototype: SwComponentPrototypeId(1),
                    port: SwcPortId(2),
                },
            },
            SwConnector::Assembly {
                id: SwConnectorId(5),
                metadata: meta("cn5"),
                name: "ModeLink".into(),
                provider: PortEndpoint {
                    prototype: SwComponentPrototypeId(1),
                    port: SwcPortId(3),
                },
                requester: PortEndpoint {
                    prototype: SwComponentPrototypeId(2),
                    port: SwcPortId(10),
                },
            },
            SwConnector::Delegation {
                id: SwConnectorId(6),
                metadata: meta("cn6"),
                name: "VehicleSpeedDelegation".into(),
                outer_port: SwcPortId(11),
                inner: PortEndpoint {
                    prototype: SwComponentPrototypeId(1),
                    port: SwcPortId(1),
                },
            },
        ],
    });
    project.domains.software.deployments.push(SwcDeployment {
        id: SwcDeploymentId(1),
        metadata: meta("dep1"),
        name: "DeployController".into(),
        target: SwcDeploymentTarget::Prototype {
            prototype: SwComponentPrototypeId(1),
        },
        ecu: EcuId(0),
    });
    project.domains.software.deployments.push(SwcDeployment {
        id: SwcDeploymentId(2),
        metadata: meta("dep2"),
        name: "DeployDisplay".into(),
        target: SwcDeploymentTarget::Prototype {
            prototype: SwComponentPrototypeId(2),
        },
        ecu: EcuId(3),
    });
    project.comm.system_signals.push(SystemSignal {
        id: SystemSignalId(1),
        name: "EngineSpeed".into(),
    });
    if let Some(signal) = project
        .comm
        .signals
        .iter_mut()
        .find(|signal| signal.name == "EngineSpeed")
    {
        signal.system_signal = Some(SystemSignalId(1));
    }
    let mapping_id = SystemMappingId(0);
    let _ = mapping_id;
    project.domains.mapping.mappings.push(SystemMapping {
        id: SystemMappingId(1),
        metadata: meta("map1"),
        name: "ControllerSpeedOutMap".into(),
        signal: SystemSignalId(1),
        data_element: Some(DictionaryElementId(1)),
        port: Some(SwcPortId(1)),
        prototype: Some(SwComponentPrototypeId(1)),
        composition: Some(SwCompositionId(1)),
        runnable: Some(crate::model::RunnableId(1)),
        data_access: Some(crate::model::DataAccessId(2)),
        simulink_element: Some("Controller/SpeedOut_Speed".into()),
        direction: Some(MappingDirection::Out),
    });
    project.domains.mapping.mappings.push(SystemMapping {
        id: SystemMappingId(2),
        metadata: meta("map2"),
        name: "DisplaySpeedInMap".into(),
        signal: SystemSignalId(1),
        data_element: Some(DictionaryElementId(1)),
        port: Some(SwcPortId(6)),
        prototype: Some(SwComponentPrototypeId(2)),
        composition: Some(SwCompositionId(1)),
        runnable: None,
        data_access: None,
        simulink_element: Some("Display/SpeedIn_Speed".into()),
        direction: Some(MappingDirection::In),
    });
    use crate::model::behavior::{
        BswServiceNeed, DataAccessKind, InterRunnableVariable, ParameterAccess, PerInstanceMemory,
        RunnableEntity, RunnableEvent, RunnableEventKind, ServerCallKind, ServerCallPoint,
    };
    use crate::model::{
        BswServiceNeedId, DictionaryTypeId, InterRunnableVariableId, ParameterAccessId,
        PerInstanceMemoryId, RunnableEventId, RunnableId, ServerCallPointId,
    };
    if let Some(runnable) = project
        .domains
        .behavior
        .runnables
        .iter_mut()
        .find(|item| item.name == "SpeedRunnable")
    {
        runnable.server_call_points.push(ServerCallPoint {
            id: ServerCallPointId(1),
            name: "CallGetSpeed".into(),
            kind: ServerCallKind::Synchronous,
            port: SwcPortId(2),
            operation: Some("GetSpeed".into()),
            timeout_ms: Some(100.0),
        });
        runnable.parameter_accesses.push(ParameterAccess {
            id: ParameterAccessId(1),
            name: "ReadSpeedParameter".into(),
            kind: DataAccessKind::Read,
            port: SwcPortId(12),
            data_element: Some("Speed".into()),
        });
    }
    project
        .domains
        .behavior
        .per_instance_memories
        .push(PerInstanceMemory {
            id: PerInstanceMemoryId(1),
            metadata: meta("pim1"),
            component: SwcComponentId(1),
            name: "SpeedPim".into(),
            description: Some("Per-instance speed memory".into()),
            ty: Some(crate::model::dictionary::DictionaryTypeRef::Type(
                DictionaryTypeId(2),
            )),
            init_value: Some("0".into()),
        });
    project
        .domains
        .behavior
        .inter_runnable_variables
        .push(InterRunnableVariable {
            id: InterRunnableVariableId(1),
            metadata: meta("irv1"),
            component: SwcComponentId(1),
            name: "SpeedIrv".into(),
            description: Some("Shared speed variable".into()),
            ty: Some(crate::model::dictionary::DictionaryTypeRef::Type(
                DictionaryTypeId(2),
            )),
            init_value: Some("0".into()),
            explicit: true,
            read_by: vec![crate::model::RunnableId(2)],
            written_by: vec![crate::model::RunnableId(1)],
        });
    project
        .domains
        .behavior
        .bsw_service_needs
        .push(BswServiceNeed {
            id: BswServiceNeedId(1),
            metadata: meta("need1"),
            component: SwcComponentId(1),
            name: "SpeedServiceNeed".into(),
            service: "Diagnostics".into(),
        });
    project.domains.behavior.runnables.push(RunnableEntity {
        id: RunnableId(3),
        metadata: meta("r3"),
        component: SwcComponentId(4),
        name: "DisplayRunnable".into(),
        description: Some("Display refresh runnable".into()),
        events: vec![RunnableEvent {
            id: RunnableEventId(5),
            name: "DisplayCyclic".into(),
            kind: RunnableEventKind::Timing { period_ms: 20.0 },
        }],
        data_accesses: vec![],
        server_call_points: vec![],
        parameter_accesses: vec![],
    });
    project
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_arxml_roundtrips_into_the_domain_model() {
        let project = sample_domain_project(crate::model::SchemaVersion::R21_11);
        let (text, report) = arxml(&project);
        assert!(!text.is_empty(), "{}", report.headline());
        let entries = vec![("domains.arxml".to_string(), text)];
        let back = crate::arxml::domains::parse_entries(&entries);
        assert_eq!(
            back.dictionary.data_types.len(),
            12,
            "{:?}",
            back.dictionary
                .data_types
                .iter()
                .map(|item| (&item.name, &item.package))
                .collect::<Vec<_>>()
        );
        assert_eq!(back.dictionary.interfaces.len(), 3);
        assert_eq!(back.dictionary.units.len(), 1);
        assert_eq!(back.dictionary.compu_methods.len(), 3);
        assert_eq!(back.dictionary.constants.len(), 1);
        assert_eq!(back.dictionary.parameters.len(), 1);
        assert_eq!(back.dictionary.mapping_sets.len(), 1);
        assert_eq!(back.software.components.len(), 3);
        assert_eq!(back.software.ports.len(), 5);
        assert_eq!(back.behavior.runnables.len(), 2);
        let speed_runnable = back
            .behavior
            .runnables
            .iter()
            .find(|item| item.name == "SpeedRunnable")
            .expect("speed runnable");
        assert_eq!(speed_runnable.events.len(), 3);
        assert_eq!(speed_runnable.data_accesses.len(), 2);
        assert!(speed_runnable.events.iter().any(|event| matches!(
            event.kind,
            RunnableEventKind::Timing { period_ms } if (period_ms - 10.0).abs() < 1e-9
        )));
        let service_runnable = back
            .behavior
            .runnables
            .iter()
            .find(|item| item.name == "ServiceRunnable")
            .expect("service runnable");
        assert_eq!(service_runnable.events.len(), 1);
        assert!(service_runnable.events.iter().any(|event| matches!(
            &event.kind,
            RunnableEventKind::OperationInvoked { operation, .. } if operation.as_deref() == Some("GetSpeed")
        )));
        assert_eq!(service_runnable.data_accesses.len(), 1);
        let record = back
            .dictionary
            .data_types
            .iter()
            .find(|item| item.name == "SpeedRecord")
            .expect("record");
        assert_eq!(record.category, DataTypeCategory::Record);
        let array = back
            .dictionary
            .data_types
            .iter()
            .find(|item| item.name == "ByteArray4")
            .expect("array");
        assert_eq!(array.category, DataTypeCategory::FixedArray);
        assert_eq!(array.length, Some(4));
        let mode = back
            .dictionary
            .data_types
            .iter()
            .find(|item| item.name == "Mode")
            .expect("mode");
        assert_eq!(mode.category, DataTypeCategory::Enumeration);
        assert_eq!(mode.enum_values.len(), 2);
        let component = back
            .software
            .components
            .iter()
            .find(|item| item.name == "Controller")
            .expect("component");
        let ports = back.software.ports_of(component.id);
        assert_eq!(ports.len(), 5);
        assert!(
            ports
                .iter()
                .any(|port| port.name == "ModePort" && port.com_spec.is_queued)
        );
    }

    #[test]
    fn repository_dictionary_sample_parses_into_domains() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("samples")
            .join("dictionary-swc.arxml");
        let text = std::fs::read_to_string(path).expect("sample");
        let domains =
            crate::arxml::domains::parse_entries(&[("dictionary-swc.arxml".to_string(), text)]);
        assert_eq!(domains.dictionary.data_types.len(), 11);
        assert_eq!(domains.dictionary.interfaces.len(), 2);
        assert_eq!(domains.dictionary.mapping_sets.len(), 1);
        assert_eq!(domains.software.components.len(), 3);
        assert_eq!(domains.software.ports.len(), 5);
        assert_eq!(domains.behavior.runnables.len(), 2);
        assert_eq!(
            domains
                .behavior
                .runnables
                .iter()
                .map(|runnable| runnable.events.len())
                .sum::<usize>(),
            4
        );
    }

    #[test]
    fn manual_domains_survive_project_save_and_reopen() {
        let project = sample_domain_project(crate::model::SchemaVersion::R21_11);
        let dir = std::env::temp_dir().join(format!("roxy-arxml-domains-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let file = dir.join("domains.raproj");
        crate::project::save(&file, &project).expect("save");
        let loaded = crate::project::load(&file).expect("load");
        assert_eq!(loaded.domains, project.domains);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn imported_domains_reach_the_main_import_result() {
        let project = sample_domain_project(crate::model::SchemaVersion::R21_11);
        let (text, report) = arxml(&project);
        assert!(!text.is_empty(), "{}", report.headline());
        let import = crate::import::parse_entries(&[("domains.arxml".to_string(), text)])
            .expect("parse via the common import entry point");
        assert_eq!(import.domains.dictionary.data_types.len(), 12);
        assert_eq!(import.domains.dictionary.interfaces.len(), 3);
        assert_eq!(import.domains.software.components.len(), 3);
        assert_eq!(import.domains.software.ports.len(), 5);
        assert_eq!(import.domains.behavior.runnables.len(), 2);
    }

    #[test]
    fn simulink_parameter_and_irv_access_shapes_are_exported() {
        let project = sample_system_project(crate::model::SchemaVersion::R21_11);
        let (text, report) = crate::system_export::arxml(&project);
        assert!(!text.is_empty(), "{}", report.headline());
        assert!(text.contains("<PARAMETER-INTERFACE>"));
        assert!(text.contains("DEST=\"PARAMETER-DATA-PROTOTYPE\""));
        assert!(text.contains("<READ-LOCAL-VARIABLES>"));
        assert!(text.contains("<WRITTEN-LOCAL-VARIABLES>"));
        assert!(text.contains("<LOCAL-VARIABLE-REF DEST=\"VARIABLE-DATA-PROTOTYPE\">"));
        let first_runnable = text.find("<RUNNABLE-ENTITY>").expect("first runnable");
        let first_end = text[first_runnable..]
            .find("</RUNNABLE-ENTITY>")
            .map(|offset| first_runnable + offset)
            .expect("first runnable end");
        let speed_runnable = &text[first_runnable..first_end];
        let call_pos = speed_runnable
            .find("<SERVER-CALL-POINTS>")
            .expect("server call points");
        let written_pos = speed_runnable
            .find("<WRITTEN-LOCAL-VARIABLES>")
            .expect("written local vars");
        assert!(call_pos < written_pos);
        assert!(!speed_runnable.contains("<READ-LOCAL-VARIABLES>"));
        let second_runnable = text[first_end..]
            .find("<RUNNABLE-ENTITY>")
            .map(|offset| first_end + offset)
            .expect("second runnable");
        let rest = &text[second_runnable..];
        assert!(rest.contains("<READ-LOCAL-VARIABLES>"));
        let iref = text.find("<DATA-ELEMENT-IREF>").expect("data element iref");
        let tail = &text[iref..iref + 600];
        let component = tail
            .find("<CONTEXT-COMPONENT-REF")
            .expect("context component");
        let composition = tail
            .find("<CONTEXT-COMPOSITION-REF")
            .expect("context composition");
        assert!(component < composition);
    }
}
