//! Independent data dictionary domain.
//!
//! Persistent dictionary objects live here, separate from the communication
//! matrix and the generated `IfModel` projection. Every object carries an
//! [`ObjectMetadata`] identity/ownership record; communication-generated types
//! are reconciled through the Phase 0 update decision table and never overwrite
//! manual types silently.

use serde::{Deserialize, Serialize};

use super::IfModel;
use super::ids::*;
use super::ownership::{ObjectMetadata, Ownership, StableId, UpdateDecision, decide_update};

// ---------------------------------------------------------------------------
// Data types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataTypeRole {
    Application,
    Implementation,
}

impl DataTypeRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Application => "ADT",
            Self::Implementation => "IDT",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataTypeCategory {
    Primitive,
    Enumeration,
    FixedPoint,
    FixedArray,
    Record,
}

impl DataTypeCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Primitive => "Primitive",
            Self::Enumeration => "Enumeration",
            Self::FixedPoint => "Fixed-point",
            Self::FixedArray => "Fixed array",
            Self::Record => "Record",
        }
    }

    pub const ALL: [Self; 5] = [
        Self::Primitive,
        Self::Enumeration,
        Self::FixedPoint,
        Self::FixedArray,
        Self::Record,
    ];
}

/// A reference to another dictionary type or an AUTOSAR platform base type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum DictionaryTypeRef {
    Type(DictionaryTypeId),
    Base(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryEnumEntry {
    pub name: String,
    pub value: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryRecordField {
    pub name: String,
    pub ty: DictionaryTypeRef,
}

/// One Application or Implementation Data Type.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DictionaryDataType {
    pub id: DictionaryTypeId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub package: String,
    pub description: Option<String>,
    pub role: DataTypeRole,
    pub category: DataTypeCategory,
    /// Platform base type for primitive/enumeration/fixed-point types, for
    /// example `uint8` or `float32`.
    pub base_type: String,
    pub enum_values: Vec<DictionaryEnumEntry>,
    pub factor: Option<f64>,
    pub offset: Option<f64>,
    pub unit: Option<DictionaryUnitId>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Element type of a fixed-length array.
    pub element_type: Option<DictionaryTypeRef>,
    pub length: Option<u32>,
    pub fields: Vec<DictionaryRecordField>,
}

impl DictionaryDataType {
    /// The content fingerprint used as the ownership baseline. Metadata and
    /// identity are excluded so a rename/edit is detected as a local change.
    pub fn content_fingerprint(&self) -> String {
        let value = format!(
            "{:?}|{:?}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            self.role,
            self.category,
            self.base_type,
            self.name,
            self.package,
            self.description,
            self.enum_values,
            self.factor,
            self.offset,
            self.unit,
            self.min,
            self.max,
            self.element_type,
            self.length,
            self.fields
        );
        fingerprint(&value)
    }
}

fn fingerprint(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

// ---------------------------------------------------------------------------
// Units, compu methods, constraints, constants and parameters
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DictionaryUnit {
    pub id: DictionaryUnitId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub display_name: String,
    pub factor_si_to_unit: f64,
    pub offset_si_to_unit: f64,
    pub description: Option<String>,
}

impl DictionaryUnit {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!(
            "{}|{}|{}|{}|{:?}",
            self.name,
            self.display_name,
            self.factor_si_to_unit,
            self.offset_si_to_unit,
            self.description
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DictionaryCompuMethodCategory {
    Linear,
    TextTable,
    ScaleLinearAndTextTable,
}

impl DictionaryCompuMethodCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "LINEAR",
            Self::TextTable => "TEXTTABLE",
            Self::ScaleLinearAndTextTable => "SCALE_LINEAR_AND_TEXTTABLE",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DictionaryCompuMethod {
    pub id: DictionaryCompuMethodId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub description: Option<String>,
    pub category: DictionaryCompuMethodCategory,
    pub unit: Option<DictionaryUnitId>,
    pub factor: f64,
    pub offset: f64,
    pub values: Vec<(i64, String)>,
}

impl DictionaryCompuMethod {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!(
            "{:?}|{:?}|{}|{}|{}|{:?}",
            self.category, self.unit, self.factor, self.offset, self.name, self.values
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataConstraint {
    pub id: DataConstraintId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub description: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub unit: Option<DictionaryUnitId>,
}

impl DataConstraint {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!(
            "{:?}|{:?}|{:?}|{}",
            self.min, self.max, self.unit, self.name
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConstantSpecification {
    pub id: ConstantSpecificationId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub description: Option<String>,
    pub ty: Option<DictionaryTypeRef>,
    pub value: String,
}

impl ConstantSpecification {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!(
            "{}|{}|{:?}|{:?}",
            self.name, self.value, self.ty, self.description
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DictionaryParameter {
    pub id: ParameterId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub description: Option<String>,
    pub ty: Option<DictionaryTypeRef>,
    pub init_value: Option<String>,
}

impl DictionaryParameter {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!(
            "{}|{:?}|{:?}|{:?}",
            self.name, self.init_value, self.ty, self.description
        ))
    }
}

// ---------------------------------------------------------------------------
// Interfaces and mappings
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DictionaryInterfaceKind {
    SenderReceiver,
    ClientServer,
    Parameter,
}

impl DictionaryInterfaceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::SenderReceiver => "Sender-Receiver",
            Self::ClientServer => "Client-Server",
            Self::Parameter => "Parameter",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryElement {
    pub id: DictionaryElementId,
    pub name: String,
    pub ty: Option<DictionaryTypeRef>,
    pub description: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DictionaryArgumentDirection {
    In,
    Out,
    InOut,
}

impl DictionaryArgumentDirection {
    pub fn label(self) -> &'static str {
        match self {
            Self::In => "IN",
            Self::Out => "OUT",
            Self::InOut => "INOUT",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryArgument {
    pub name: String,
    pub direction: DictionaryArgumentDirection,
    pub ty: Option<DictionaryTypeRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryOperation {
    pub name: String,
    pub return_type: Option<DictionaryTypeRef>,
    pub arguments: Vec<DictionaryArgument>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryInterface {
    pub id: DictionaryInterfaceId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub package: String,
    pub kind: DictionaryInterfaceKind,
    pub description: Option<String>,
    pub elements: Vec<DictionaryElement>,
    pub operations: Vec<DictionaryOperation>,
}

impl DictionaryInterface {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!(
            "{:?}|{}|{}|{:?}|{:?}|{:?}|{:?}",
            self.kind,
            self.name,
            self.package,
            self.description,
            self.elements
                .iter()
                .map(|element| (&element.name, &element.ty, &element.description))
                .collect::<Vec<_>>(),
            self.operations
                .iter()
                .map(|operation| (
                    &operation.name,
                    &operation.return_type,
                    &operation.arguments,
                    &operation.description
                ))
                .collect::<Vec<_>>(),
            self.id
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataTypeMap {
    pub application: DictionaryTypeId,
    pub implementation: DictionaryTypeId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataTypeMappingSet {
    pub id: MappingSetId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub package: String,
    pub description: Option<String>,
    pub maps: Vec<DataTypeMap>,
}

impl DataTypeMappingSet {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!("{}|{}|{:?}", self.name, self.package, self.maps))
    }
}

// ---------------------------------------------------------------------------
// State and operations
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DictionaryState {
    pub data_types: Vec<DictionaryDataType>,
    pub interfaces: Vec<DictionaryInterface>,
    pub mapping_sets: Vec<DataTypeMappingSet>,
    pub units: Vec<DictionaryUnit>,
    pub compu_methods: Vec<DictionaryCompuMethod>,
    pub constraints: Vec<DataConstraint>,
    pub constants: Vec<ConstantSpecification>,
    pub parameters: Vec<DictionaryParameter>,
    /// Monotonic allocator for persisted stable identities; never reused.
    pub next_identity: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainSyncIssue {
    pub object: Option<DictionaryTypeId>,
    pub name: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionarySyncReport {
    pub created: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub kept: usize,
    pub conflicts: Vec<DomainSyncIssue>,
    pub orphaned: Vec<DomainSyncIssue>,
}

impl DictionarySyncReport {
    pub fn headline(&self) -> String {
        format!(
            "Data dictionary sync: {} created, {} updated, {} unchanged, {} kept, {} conflict(s), {} orphaned",
            self.created,
            self.updated,
            self.unchanged,
            self.kept,
            self.conflicts.len(),
            self.orphaned.len()
        )
    }
}

impl DictionaryState {
    pub fn take_identity(&mut self, prefix: &str) -> StableId {
        self.next_identity += 1;
        StableId::new(format!("{prefix}:{}", self.next_identity))
    }

    pub fn next_type_id(&self) -> DictionaryTypeId {
        DictionaryTypeId(
            self.data_types
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_interface_id(&self) -> DictionaryInterfaceId {
        DictionaryInterfaceId(
            self.interfaces
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_mapping_set_id(&self) -> MappingSetId {
        MappingSetId(
            self.mapping_sets
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_unit_id(&self) -> DictionaryUnitId {
        DictionaryUnitId(
            self.units
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_compu_method_id(&self) -> DictionaryCompuMethodId {
        DictionaryCompuMethodId(
            self.compu_methods
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_constraint_id(&self) -> DataConstraintId {
        DataConstraintId(
            self.constraints
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_constant_id(&self) -> ConstantSpecificationId {
        ConstantSpecificationId(
            self.constants
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_parameter_id(&self) -> ParameterId {
        ParameterId(
            self.parameters
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn data_type(&self, id: impl Into<DictionaryTypeId>) -> Option<&DictionaryDataType> {
        let id = id.into();
        self.data_types.iter().find(|item| item.id == id)
    }

    pub fn data_type_mut(
        &mut self,
        id: impl Into<DictionaryTypeId>,
    ) -> Option<&mut DictionaryDataType> {
        let id = id.into();
        self.data_types.iter_mut().find(|item| item.id == id)
    }

    pub fn interface(&self, id: impl Into<DictionaryInterfaceId>) -> Option<&DictionaryInterface> {
        let id = id.into();
        self.interfaces.iter().find(|item| item.id == id)
    }

    pub fn interface_mut(
        &mut self,
        id: impl Into<DictionaryInterfaceId>,
    ) -> Option<&mut DictionaryInterface> {
        let id = id.into();
        self.interfaces.iter_mut().find(|item| item.id == id)
    }

    pub fn unit(&self, id: impl Into<DictionaryUnitId>) -> Option<&DictionaryUnit> {
        let id = id.into();
        self.units.iter().find(|item| item.id == id)
    }

    pub fn compu_method(
        &self,
        id: impl Into<DictionaryCompuMethodId>,
    ) -> Option<&DictionaryCompuMethod> {
        let id = id.into();
        self.compu_methods.iter().find(|item| item.id == id)
    }

    pub fn mapping_set(&self, id: impl Into<MappingSetId>) -> Option<&DataTypeMappingSet> {
        let id = id.into();
        self.mapping_sets.iter().find(|item| item.id == id)
    }

    pub fn constant(
        &self,
        id: impl Into<ConstantSpecificationId>,
    ) -> Option<&ConstantSpecification> {
        let id = id.into();
        self.constants.iter().find(|item| item.id == id)
    }

    pub fn parameter(&self, id: impl Into<ParameterId>) -> Option<&DictionaryParameter> {
        let id = id.into();
        self.parameters.iter().find(|item| item.id == id)
    }

    pub fn constraint(&self, id: impl Into<DataConstraintId>) -> Option<&DataConstraint> {
        let id = id.into();
        self.constraints.iter().find(|item| item.id == id)
    }

    fn type_name(&self, id: DictionaryTypeId) -> String {
        self.data_type(id)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| format!("#{id}"))
    }

    pub fn type_ref_label(&self, reference: &DictionaryTypeRef) -> String {
        match reference {
            DictionaryTypeRef::Type(id) => self.type_name(*id),
            DictionaryTypeRef::Base(name) => name.clone(),
        }
    }

    pub fn type_ref_path(&self, reference: &DictionaryTypeRef) -> String {
        match reference {
            DictionaryTypeRef::Type(id) => self
                .data_type(*id)
                .map(|item| format!("{}/{}", item.package.trim_end_matches('/'), item.name))
                .unwrap_or_else(|| "#missing".into()),
            DictionaryTypeRef::Base(name) => format!("/AUTOSAR_Platform/BaseTypes/{name}"),
        }
    }

    /// Validate all references and case-insensitive names in the dictionary.
    pub fn validate(&self) -> Vec<String> {
        let mut issues = vec![];
        let mut type_names = std::collections::BTreeSet::new();
        for data_type in &self.data_types {
            let key = format!(
                "{}::{}",
                data_type.package.trim().to_ascii_lowercase(),
                data_type.name.trim().to_ascii_lowercase()
            );
            if !type_names.insert(key) {
                issues.push(format!(
                    "Duplicate dictionary type {} in {}",
                    data_type.name, data_type.package
                ));
            }
            if data_type.category == DataTypeCategory::FixedArray {
                match &data_type.element_type {
                    Some(DictionaryTypeRef::Type(id)) if self.data_type(*id).is_none() => {
                        issues.push(format!(
                            "Fixed array {} references missing dictionary type #{id}",
                            data_type.name
                        ));
                    }
                    None => issues.push(format!(
                        "Fixed array {} has no element type",
                        data_type.name
                    )),
                    _ => {}
                }
                if data_type.length.unwrap_or(0) == 0 {
                    issues.push(format!(
                        "Fixed array {} needs a positive element count",
                        data_type.name
                    ));
                }
            }
            if data_type.category == DataTypeCategory::Record {
                let mut field_names = std::collections::BTreeSet::new();
                for field in &data_type.fields {
                    if !field_names.insert(field.name.trim().to_ascii_lowercase()) {
                        issues.push(format!(
                            "Record {} has duplicate field {}",
                            data_type.name, field.name
                        ));
                    }
                    if let DictionaryTypeRef::Type(id) = &field.ty
                        && self.data_type(*id).is_none()
                    {
                        issues.push(format!(
                            "Record {} field {} references missing dictionary type #{id}",
                            data_type.name, field.name
                        ));
                    }
                }
            }
            if let Some(unit) = data_type.unit
                && self.unit(unit).is_none()
            {
                issues.push(format!(
                    "Data type {} references missing unit #{unit}",
                    data_type.name
                ));
            }
        }
        let mut interface_names = std::collections::BTreeSet::new();
        for interface in &self.interfaces {
            let key = format!(
                "{}::{}",
                interface.package.trim().to_ascii_lowercase(),
                interface.name.trim().to_ascii_lowercase()
            );
            if !interface_names.insert(key) {
                issues.push(format!(
                    "Duplicate dictionary interface {} in {}",
                    interface.name, interface.package
                ));
            }
            for element in &interface.elements {
                if let Some(DictionaryTypeRef::Type(id)) = &element.ty
                    && self.data_type(*id).is_none()
                {
                    issues.push(format!(
                        "Interface {} element {} references missing dictionary type #{id}",
                        interface.name, element.name
                    ));
                }
            }
            for operation in &interface.operations {
                if let Some(DictionaryTypeRef::Type(id)) = &operation.return_type
                    && self.data_type(*id).is_none()
                {
                    issues.push(format!(
                        "Operation {} of interface {} references missing return type #{id}",
                        operation.name, interface.name
                    ));
                }
                for argument in &operation.arguments {
                    if let Some(DictionaryTypeRef::Type(id)) = &argument.ty
                        && self.data_type(*id).is_none()
                    {
                        issues.push(format!(
                            "Argument {} of operation {} in interface {} references missing type #{id}",
                            argument.name, operation.name, interface.name
                        ));
                    }
                }
            }
        }
        for set in &self.mapping_sets {
            for map in &set.maps {
                if self.data_type(map.application).is_none()
                    || self.data_type(map.implementation).is_none()
                {
                    issues.push(format!(
                        "Mapping set {} contains a map to a missing data type",
                        set.name
                    ));
                }
            }
        }
        issues
    }

    // -------------------------- type CRUD ---------------------------------

    pub fn save_type(
        &mut self,
        id: Option<DictionaryTypeId>,
        mut data: DictionaryDataType,
    ) -> Result<DictionaryTypeId, String> {
        if data.name.trim().is_empty() {
            return Err("A dictionary data type needs a name.".into());
        }
        data.name = data.name.trim().to_string();
        if data.package.trim().is_empty() {
            data.package = "/DataDictionary/Types".into();
        }
        let existing = id.and_then(|id| self.data_types.iter().position(|item| item.id == id));
        let target_id = id.unwrap_or_else(|| self.next_type_id());
        if self.data_types.iter().any(|item| {
            item.id != target_id
                && item.package.eq_ignore_ascii_case(data.package.trim())
                && item.name.eq_ignore_ascii_case(&data.name)
        }) {
            return Err(format!("Dictionary type {} already exists.", data.name));
        }
        let mut previous = None;
        let metadata = match existing {
            Some(index) => {
                let old = self.data_types.remove(index);
                let metadata = old.metadata.clone();
                previous = Some(old);
                metadata
            }
            None => ObjectMetadata {
                stable_id: self.take_identity("dict-type"),
                ownership: Ownership::manual(),
            },
        };
        data.id = target_id;
        data.metadata = metadata;
        // Validate against the prospective state so refs are checked on save.
        self.data_types.push(data);
        let issues = self.validate();
        if !issues.is_empty() {
            self.data_types.retain(|item| item.id != target_id);
            if let Some(old) = previous {
                self.data_types.push(old);
            }
            return Err(issues.join("; "));
        }
        Ok(target_id)
    }

    pub fn delete_type(&mut self, id: DictionaryTypeId) -> Result<(), String> {
        if self.data_type(id).is_none() {
            return Err("That dictionary type no longer exists.".into());
        }
        let mut used = vec![];
        for other in &self.data_types {
            if other.id == id {
                continue;
            }
            if matches!(other.element_type, Some(DictionaryTypeRef::Type(target)) if target == id) {
                used.push(format!("array {}", other.name));
            }
            for field in &other.fields {
                if matches!(field.ty, DictionaryTypeRef::Type(target) if target == id) {
                    used.push(format!("record {} field {}", other.name, field.name));
                }
            }
        }
        for interface in &self.interfaces {
            for element in &interface.elements {
                if matches!(element.ty, Some(DictionaryTypeRef::Type(target)) if target == id) {
                    used.push(format!(
                        "interface {} element {}",
                        interface.name, element.name
                    ));
                }
            }
            for operation in &interface.operations {
                if matches!(operation.return_type, Some(DictionaryTypeRef::Type(target)) if target == id)
                {
                    used.push(format!("operation {}", operation.name));
                }
                for argument in &operation.arguments {
                    if matches!(argument.ty, Some(DictionaryTypeRef::Type(target)) if target == id)
                    {
                        used.push(format!(
                            "operation {} argument {}",
                            operation.name, argument.name
                        ));
                    }
                }
            }
        }
        for constant in &self.constants {
            if matches!(constant.ty, Some(DictionaryTypeRef::Type(target)) if target == id) {
                used.push(format!("constant {}", constant.name));
            }
        }
        for parameter in &self.parameters {
            if matches!(parameter.ty, Some(DictionaryTypeRef::Type(target)) if target == id) {
                used.push(format!("parameter {}", parameter.name));
            }
        }
        if !used.is_empty() {
            return Err(format!(
                "Dictionary type is still referenced by {}; update or delete those objects first.",
                used.join(", ")
            ));
        }
        // Mapping entries that referenced the removed type are cleaned up.
        for set in &mut self.mapping_sets {
            set.maps
                .retain(|map| map.application != id && map.implementation != id);
        }
        self.data_types.retain(|item| item.id != id);
        Ok(())
    }

    pub fn rename_type(&mut self, id: DictionaryTypeId, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A dictionary data type needs a name.".into());
        }
        let Some(current) = self.data_type(id).cloned() else {
            return Err("That dictionary type no longer exists.".into());
        };
        if self.data_types.iter().any(|item| {
            item.id != id
                && item.package.eq_ignore_ascii_case(&current.package)
                && item.name.eq_ignore_ascii_case(name)
        }) {
            return Err(format!("Dictionary type {name} already exists."));
        }
        if let Some(item) = self.data_type_mut(id) {
            item.name = name.to_string();
        }
        Ok(())
    }

    // ------------------------- unit / method CRUD -------------------------

    pub fn save_unit(
        &mut self,
        id: Option<DictionaryUnitId>,
        mut unit: DictionaryUnit,
    ) -> Result<DictionaryUnitId, String> {
        if unit.name.trim().is_empty() || unit.display_name.trim().is_empty() {
            return Err("A dictionary unit needs a short name and display name.".into());
        }
        unit.name = unit.name.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_unit_id());
        if self
            .units
            .iter()
            .any(|item| item.id != target_id && item.name.eq_ignore_ascii_case(&unit.name))
        {
            return Err(format!("Dictionary unit {} already exists.", unit.name));
        }
        let metadata = if let Some(index) = self.units.iter().position(|item| item.id == target_id)
        {
            let old = self.units[index].metadata.clone();
            self.units.remove(index);
            old
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("dict-unit"),
                ownership: Ownership::manual(),
            }
        };
        unit.id = target_id;
        unit.metadata = metadata;
        self.units.push(unit);
        Ok(target_id)
    }

    pub fn delete_unit(&mut self, id: DictionaryUnitId) -> Result<(), String> {
        if self.unit(id).is_none() {
            return Err("That dictionary unit no longer exists.".into());
        }
        for data_type in &mut self.data_types {
            if data_type.unit == Some(id) {
                data_type.unit = None;
            }
        }
        for method in &mut self.compu_methods {
            if method.unit == Some(id) {
                method.unit = None;
            }
        }
        for constraint in &mut self.constraints {
            if constraint.unit == Some(id) {
                constraint.unit = None;
            }
        }
        self.units.retain(|item| item.id != id);
        Ok(())
    }

    pub fn save_compu_method(
        &mut self,
        id: Option<DictionaryCompuMethodId>,
        mut method: DictionaryCompuMethod,
    ) -> Result<DictionaryCompuMethodId, String> {
        if method.name.trim().is_empty() {
            return Err("A compu method needs a name.".into());
        }
        method.name = method.name.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_compu_method_id());
        if self
            .compu_methods
            .iter()
            .any(|item| item.id != target_id && item.name.eq_ignore_ascii_case(&method.name))
        {
            return Err(format!("Compu method {} already exists.", method.name));
        }
        let metadata = if let Some(index) = self
            .compu_methods
            .iter()
            .position(|item| item.id == target_id)
        {
            let old = self.compu_methods[index].metadata.clone();
            self.compu_methods.remove(index);
            old
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("dict-compu"),
                ownership: Ownership::manual(),
            }
        };
        method.id = target_id;
        method.metadata = metadata;
        self.compu_methods.push(method);
        Ok(target_id)
    }

    pub fn delete_compu_method(&mut self, id: DictionaryCompuMethodId) -> Result<(), String> {
        if self.compu_method(id).is_none() {
            return Err("That compu method no longer exists.".into());
        }
        self.compu_methods.retain(|item| item.id != id);
        Ok(())
    }

    pub fn save_constraint(
        &mut self,
        id: Option<DataConstraintId>,
        mut constraint: DataConstraint,
    ) -> Result<DataConstraintId, String> {
        if constraint.name.trim().is_empty() {
            return Err("A data constraint needs a name.".into());
        }
        constraint.name = constraint.name.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_constraint_id());
        let metadata = if let Some(index) = self
            .constraints
            .iter()
            .position(|item| item.id == target_id)
        {
            let old = self.constraints[index].metadata.clone();
            self.constraints.remove(index);
            old
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("dict-constraint"),
                ownership: Ownership::manual(),
            }
        };
        constraint.id = target_id;
        constraint.metadata = metadata;
        self.constraints.push(constraint);
        Ok(target_id)
    }

    pub fn save_constant(
        &mut self,
        id: Option<ConstantSpecificationId>,
        mut constant: ConstantSpecification,
    ) -> Result<ConstantSpecificationId, String> {
        if constant.name.trim().is_empty() {
            return Err("A constant needs a name.".into());
        }
        constant.name = constant.name.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_constant_id());
        let metadata =
            if let Some(index) = self.constants.iter().position(|item| item.id == target_id) {
                let old = self.constants[index].metadata.clone();
                self.constants.remove(index);
                old
            } else {
                ObjectMetadata {
                    stable_id: self.take_identity("dict-constant"),
                    ownership: Ownership::manual(),
                }
            };
        constant.id = target_id;
        constant.metadata = metadata;
        self.constants.push(constant);
        Ok(target_id)
    }

    pub fn save_parameter(
        &mut self,
        id: Option<ParameterId>,
        mut parameter: DictionaryParameter,
    ) -> Result<ParameterId, String> {
        if parameter.name.trim().is_empty() {
            return Err("A parameter needs a name.".into());
        }
        parameter.name = parameter.name.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_parameter_id());
        let metadata =
            if let Some(index) = self.parameters.iter().position(|item| item.id == target_id) {
                let old = self.parameters[index].metadata.clone();
                self.parameters.remove(index);
                old
            } else {
                ObjectMetadata {
                    stable_id: self.take_identity("dict-parameter"),
                    ownership: Ownership::manual(),
                }
            };
        parameter.id = target_id;
        parameter.metadata = metadata;
        self.parameters.push(parameter);
        Ok(target_id)
    }

    // ------------------------ interface / mapping CRUD --------------------

    pub fn save_interface(
        &mut self,
        id: Option<DictionaryInterfaceId>,
        mut interface: DictionaryInterface,
    ) -> Result<DictionaryInterfaceId, String> {
        if interface.name.trim().is_empty() {
            return Err("A dictionary interface needs a name.".into());
        }
        interface.name = interface.name.trim().to_string();
        if interface.package.trim().is_empty() {
            interface.package = "/DataDictionary/Interfaces".into();
        }
        let target_id = id.unwrap_or_else(|| self.next_interface_id());
        if self.interfaces.iter().any(|item| {
            item.id != target_id
                && item.package.eq_ignore_ascii_case(interface.package.trim())
                && item.name.eq_ignore_ascii_case(&interface.name)
        }) {
            return Err(format!(
                "Dictionary interface {} already exists.",
                interface.name
            ));
        }
        let mut previous = None;
        let metadata =
            if let Some(index) = self.interfaces.iter().position(|item| item.id == target_id) {
                let old = self.interfaces.remove(index);
                let metadata = old.metadata.clone();
                previous = Some(old);
                metadata
            } else {
                ObjectMetadata {
                    stable_id: self.take_identity("dict-interface"),
                    ownership: Ownership::manual(),
                }
            };
        // Assign element ids where the caller left them empty.
        if interface
            .elements
            .iter()
            .any(|element| element.name.trim().is_empty())
        {
            if let Some(old) = previous {
                self.interfaces.push(old);
            }
            return Err("Every interface element needs a name.".into());
        }
        let mut next_element = self
            .interfaces
            .iter()
            .flat_map(|item| item.elements.iter().map(|element| element.id.get()))
            .max()
            .unwrap_or(0)
            + 1;
        for element in &mut interface.elements {
            if element.id.get() == 0 {
                element.id = DictionaryElementId(next_element);
                next_element += 1;
            }
        }
        interface.id = target_id;
        interface.metadata = metadata;
        self.interfaces.push(interface);
        let issues = self.validate();
        if !issues.is_empty() {
            self.interfaces.retain(|item| item.id != target_id);
            if let Some(old) = previous {
                self.interfaces.push(old);
            }
            return Err(issues.join("; "));
        }
        Ok(target_id)
    }

    pub fn delete_interface(&mut self, id: DictionaryInterfaceId) -> Result<(), String> {
        if self.interface(id).is_none() {
            return Err("That dictionary interface no longer exists.".into());
        }
        self.interfaces.retain(|item| item.id != id);
        Ok(())
    }

    pub fn rename_interface(
        &mut self,
        id: DictionaryInterfaceId,
        name: &str,
    ) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A dictionary interface needs a name.".into());
        }
        let Some(current) = self.interface(id).cloned() else {
            return Err("That dictionary interface no longer exists.".into());
        };
        if self.interfaces.iter().any(|item| {
            item.id != id
                && item.package.eq_ignore_ascii_case(&current.package)
                && item.name.eq_ignore_ascii_case(name)
        }) {
            return Err(format!("Dictionary interface {name} already exists."));
        }
        if let Some(item) = self.interface_mut(id) {
            item.name = name.to_string();
        }
        Ok(())
    }

    pub fn save_mapping_set(
        &mut self,
        id: Option<MappingSetId>,
        mut set: DataTypeMappingSet,
    ) -> Result<MappingSetId, String> {
        if set.name.trim().is_empty() {
            return Err("A data type mapping set needs a name.".into());
        }
        set.name = set.name.trim().to_string();
        if set.package.trim().is_empty() {
            set.package = "/DataDictionary/Mappings".into();
        }
        let target_id = id.unwrap_or_else(|| self.next_mapping_set_id());
        let mut previous = None;
        let metadata = if let Some(index) = self
            .mapping_sets
            .iter()
            .position(|item| item.id == target_id)
        {
            let old = self.mapping_sets.remove(index);
            let metadata = old.metadata.clone();
            previous = Some(old);
            metadata
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("dict-mapping-set"),
                ownership: Ownership::manual(),
            }
        };
        set.id = target_id;
        set.metadata = metadata;
        self.mapping_sets.push(set);
        let issues = self.validate();
        if !issues.is_empty() {
            self.mapping_sets.retain(|item| item.id != target_id);
            if let Some(old) = previous {
                self.mapping_sets.push(old);
            }
            return Err(issues.join("; "));
        }
        Ok(target_id)
    }

    pub fn delete_mapping_set(&mut self, id: MappingSetId) -> Result<(), String> {
        if self.mapping_set(id).is_none() {
            return Err("That data type mapping set no longer exists.".into());
        }
        self.mapping_sets.retain(|item| item.id != id);
        Ok(())
    }

    // --------------------- communication-generated sync -------------------

    fn incoming_from_if_type(&self, data_type: &super::DataType) -> DictionaryDataType {
        let category = if !data_type.values.is_empty() {
            DataTypeCategory::Enumeration
        } else if data_type.factor.is_some()
            || data_type.offset.is_some()
            || data_type.unit.is_some()
        {
            DataTypeCategory::FixedPoint
        } else {
            DataTypeCategory::Primitive
        };
        DictionaryDataType {
            id: DictionaryTypeId::NONE,
            metadata: ObjectMetadata {
                stable_id: StableId::new(format!(
                    "interface-generation:type:{}",
                    data_type.id.get()
                )),
                ownership: Ownership::generated("interface-generation", ""),
            },
            name: data_type.name.clone(),
            package: "/DataDictionary/Types".into(),
            description: data_type.comment.clone(),
            role: DataTypeRole::Application,
            category,
            base_type: data_type.impl_type.clone(),
            enum_values: data_type
                .values
                .iter()
                .map(|(value, name)| DictionaryEnumEntry {
                    name: name.clone(),
                    value: *value,
                })
                .collect(),
            factor: data_type.factor,
            offset: data_type.offset,
            unit: None,
            min: None,
            max: None,
            element_type: None,
            length: None,
            fields: vec![],
        }
    }

    /// Reconcile types derived from the generated interface model with the
    /// dictionary. Generated objects are updated only while unmodified; manual
    /// objects and locally changed generated objects are preserved and reported.
    pub fn sync_generated_from_if_model(
        &mut self,
        model: &IfModel,
        apply: bool,
    ) -> DictionarySyncReport {
        let mut report = DictionarySyncReport::default();
        let incoming: Vec<DictionaryDataType> = model
            .types
            .iter()
            .map(|data_type| self.incoming_from_if_type(data_type))
            .collect();
        let mut incoming_ids = std::collections::BTreeSet::new();
        for mut next in incoming {
            let source_id = next.metadata.stable_id.clone();
            // Find the existing generated object by stable identity, falling
            // back to the generated name for the first sync.
            let existing_index = self
                .data_types
                .iter()
                .position(|item| item.metadata.stable_id == source_id)
                .or_else(|| {
                    self.data_types.iter().position(|item| {
                        item.metadata.ownership.kind == super::ownership::OwnershipKind::Generated
                            && item.metadata.ownership.generator.as_deref()
                                == Some("interface-generation")
                            && item.name.eq_ignore_ascii_case(&next.name)
                    })
                });
            // Never collide with a manual type of the same name.
            if let Some(index) = existing_index {
                let existing = &self.data_types[index];
                let ownership = existing.metadata.ownership.clone();
                let local_modified = existing.content_fingerprint()
                    != ownership.baseline.clone().unwrap_or_default();
                let incoming_fp = next.content_fingerprint();
                next.metadata.ownership.baseline = Some(incoming_fp.clone());
                let decision = decide_update(Some(&ownership), local_modified, Some(&incoming_fp));
                let existing_id = existing.id;
                let existing_name = existing.name.clone();
                let existing_stable_id = existing.metadata.stable_id.clone();
                match decision {
                    UpdateDecision::NoChange => report.unchanged += 1,
                    UpdateDecision::Update => {
                        report.updated += 1;
                        if apply {
                            next.id = existing_id;
                            next.metadata.stable_id = existing_stable_id.clone();
                            next.metadata.ownership =
                                Ownership::generated("interface-generation", incoming_fp);
                            self.data_types[index] = next;
                        }
                    }
                    UpdateDecision::KeepLocal => {
                        report.kept += 1;
                        report.conflicts.push(DomainSyncIssue {
                            object: Some(existing_id),
                            name: existing_name.clone(),
                            message: format!(
                                "Generated type {existing_name} was modified locally; incoming definition matches the stored baseline, keeping the local version."
                            ),
                        });
                    }
                    UpdateDecision::Conflict => {
                        report.conflicts.push(DomainSyncIssue {
                            object: Some(existing_id),
                            name: existing_name.clone(),
                            message: format!(
                                "Generated type {existing_name} was modified locally and the matrix-derived definition also changed; resolve the conflict manually."
                            ),
                        });
                    }
                    UpdateDecision::Create | UpdateDecision::Orphan => {}
                }
                incoming_ids.insert(existing_stable_id);
                continue;
            }
            if self.data_types.iter().any(|item| {
                item.package.eq_ignore_ascii_case(&next.package)
                    && item.name.eq_ignore_ascii_case(&next.name)
            }) {
                report.conflicts.push(DomainSyncIssue {
                    object: None,
                    name: next.name.clone(),
                    message: format!(
                        "A manual dictionary type named {} already exists; the matrix-derived type was not created.",
                        next.name
                    ),
                });
                continue;
            }
            report.created += 1;
            if apply {
                let id = self.next_type_id();
                next.id = id;
                let fp = next.content_fingerprint();
                next.metadata.ownership = Ownership::generated("interface-generation", fp);
                self.data_types.push(next);
            }
            incoming_ids.insert(source_id);
        }
        for existing in &self.data_types {
            if existing.metadata.ownership.kind == super::ownership::OwnershipKind::Generated
                && existing.metadata.ownership.generator.as_deref() == Some("interface-generation")
                && !incoming_ids.contains(&existing.metadata.stable_id)
            {
                report.orphaned.push(DomainSyncIssue {
                    object: Some(existing.id),
                    name: existing.name.clone(),
                    message: format!(
                        "Generated type {} is no longer derived from the interface model; kept as orphaned for review.",
                        existing.name
                    ),
                });
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manual_type(
        state: &mut DictionaryState,
        name: &str,
        role: DataTypeRole,
        category: DataTypeCategory,
    ) -> DictionaryDataType {
        DictionaryDataType {
            id: DictionaryTypeId::NONE,
            metadata: ObjectMetadata {
                stable_id: state.take_identity("test-type"),
                ownership: Ownership::manual(),
            },
            name: name.into(),
            package: "/DataDictionary/Types".into(),
            description: None,
            role,
            category,
            base_type: "uint8".into(),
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
    }

    #[test]
    fn manual_types_survive_create_update_delete_and_roundtrip() {
        let mut state = DictionaryState::default();
        let unit_id = state
            .save_unit(
                None,
                DictionaryUnit {
                    id: DictionaryUnitId::NONE,
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("u"),
                        ownership: Ownership::manual(),
                    },
                    name: "kmh".into(),
                    display_name: "km/h".into(),
                    factor_si_to_unit: 3.6,
                    offset_si_to_unit: 0.0,
                    description: None,
                },
            )
            .expect("unit");
        let mut arr = manual_type(
            &mut state,
            "ByteArray4",
            DataTypeRole::Application,
            DataTypeCategory::FixedArray,
        );
        arr.element_type = Some(DictionaryTypeRef::Base("uint8".into()));
        arr.length = Some(4);
        let arr_id = state.save_type(None, arr).expect("array");
        let mut rec = manual_type(
            &mut state,
            "SpeedRecord",
            DataTypeRole::Application,
            DataTypeCategory::Record,
        );
        rec.fields = vec![
            DictionaryRecordField {
                name: "Speed".into(),
                ty: DictionaryTypeRef::Base("uint16".into()),
            },
            DictionaryRecordField {
                name: "Bytes".into(),
                ty: DictionaryTypeRef::Type(arr_id),
            },
        ];
        rec.unit = Some(unit_id);
        let rec_id = state.save_type(None, rec).expect("record");
        let mut enumeration = manual_type(
            &mut state,
            "Mode",
            DataTypeRole::Application,
            DataTypeCategory::Enumeration,
        );
        enumeration.enum_values = vec![
            DictionaryEnumEntry {
                name: "Off".into(),
                value: 0,
            },
            DictionaryEnumEntry {
                name: "On".into(),
                value: 1,
            },
        ];
        let enum_id = state.save_type(None, enumeration).expect("enum");
        let mut idt = manual_type(
            &mut state,
            "SpeedRecordIdt",
            DataTypeRole::Implementation,
            DataTypeCategory::Record,
        );
        idt.fields = vec![DictionaryRecordField {
            name: "Speed".into(),
            ty: DictionaryTypeRef::Base("uint16".into()),
        }];
        let idt_id = state.save_type(None, idt).expect("idt");

        let json = serde_json::to_string(&state).expect("serialize");
        let mut back: DictionaryState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, state);
        assert_eq!(
            back.data_type(rec_id).expect("record").fields[1].ty,
            DictionaryTypeRef::Type(arr_id)
        );
        assert_eq!(back.data_type(enum_id).expect("enum").enum_values.len(), 2);
        assert_eq!(
            back.data_type(idt_id).expect("idt").role,
            DataTypeRole::Implementation
        );
        assert_eq!(back.data_type(rec_id).expect("record").unit, Some(unit_id));

        back.rename_type(rec_id, "RecordRenamed").expect("rename");
        assert_eq!(
            back.data_type(rec_id).expect("record").name,
            "RecordRenamed"
        );
        assert_eq!(
            back.data_type(rec_id).expect("record").fields[1].ty,
            DictionaryTypeRef::Type(arr_id)
        );
        assert!(back.delete_type(rec_id).is_ok());
        assert!(back.data_type(rec_id).is_none());
        // Delete arr now succeeds after the record reference was removed.
        assert!(back.delete_type(arr_id).is_ok());
        // Unit references are cleaned on delete.
        back.delete_unit(unit_id).expect("delete unit");
        assert!(back.units.is_empty());
    }

    #[test]
    fn interfaces_and_mappings_validate_references() {
        let mut state = DictionaryState::default();
        let uint8 = {
            let mut t = manual_type(
                &mut state,
                "Byte",
                DataTypeRole::Application,
                DataTypeCategory::Primitive,
            );
            t.base_type = "uint8".into();
            state.save_type(None, t).expect("type")
        };
        let idt = {
            let mut t = manual_type(
                &mut state,
                "ByteIdt",
                DataTypeRole::Implementation,
                DataTypeCategory::Primitive,
            );
            t.base_type = "uint8".into();
            state.save_type(None, t).expect("type")
        };
        let interface = DictionaryInterface {
            id: DictionaryInterfaceId::NONE,
            metadata: ObjectMetadata {
                stable_id: StableId::new("iface"),
                ownership: Ownership::manual(),
            },
            name: "ByteInterface".into(),
            package: "/DataDictionary/Interfaces".into(),
            kind: DictionaryInterfaceKind::SenderReceiver,
            description: None,
            elements: vec![DictionaryElement {
                id: DictionaryElementId::NONE,
                name: "ByteValue".into(),
                ty: Some(DictionaryTypeRef::Type(uint8)),
                description: None,
            }],
            operations: vec![],
        };
        let iface_id = state.save_interface(None, interface).expect("interface");
        let set = DataTypeMappingSet {
            id: MappingSetId::NONE,
            metadata: ObjectMetadata {
                stable_id: StableId::new("set"),
                ownership: Ownership::manual(),
            },
            name: "Mappings".into(),
            package: "/DataDictionary/Mappings".into(),
            description: None,
            maps: vec![DataTypeMap {
                application: uint8,
                implementation: idt,
            }],
        };
        let set_id = state.save_mapping_set(None, set).expect("mapping");
        // Referenced type cannot be deleted while interface/mapping use it.
        assert!(state.delete_type(uint8).is_err());
        let iface = state.interface_mut(iface_id).expect("interface");
        iface.elements.clear();
        assert!(state.delete_type(uint8).is_ok());
        assert!(state.mapping_set(set_id).expect("set").maps.is_empty());
        assert_eq!(
            state.interface(iface_id).expect("iface").kind,
            DictionaryInterfaceKind::SenderReceiver
        );
    }

    #[test]
    fn generated_sync_updates_clean_types_and_preserves_local_changes() {
        let project = crate::mock::sample(None);
        let (model, _) = crate::model::build_generation(&project);
        let mut model = model.expect("generated model");
        let mut state = DictionaryState::default();
        let report = state.sync_generated_from_if_model(&model, true);
        assert_eq!(report.created, model.types.len());
        let first_name = model.types[0].name.clone();
        let first_id = state
            .data_types
            .iter()
            .find(|item| item.name == first_name)
            .expect("generated type")
            .id;
        // Change the source: an unmodified generated type is updated.
        model.types[0].impl_type = "float32".into();
        let report = state.sync_generated_from_if_model(&model, true);
        assert!(report.updated >= 1);
        assert_eq!(
            state.data_type(first_id).expect("updated").base_type,
            "float32"
        );
        // Edit the generated type locally, then change the source again: conflict
        // is reported and the local content is preserved.
        state.data_type_mut(first_id).expect("type").description = Some("local edit".into());
        model.types[0].impl_type = "sint32".into();
        let report = state.sync_generated_from_if_model(&model, true);
        assert!(
            report
                .conflicts
                .iter()
                .any(|issue| issue.object == Some(first_id)),
            "{:?}",
            report.conflicts
        );
        assert_eq!(
            state.data_type(first_id).expect("preserved").base_type,
            "float32"
        );
        let preview = state.sync_generated_from_if_model(&model, false);
        assert!(!preview.conflicts.is_empty());
    }

    #[test]
    fn generated_types_coexist_with_manual_types_and_report_conflicts() {
        let project = crate::mock::sample(None);
        let (model, _) = crate::model::build_generation(&project);
        let model = model.expect("generated model");
        let mut state = DictionaryState::default();
        let first = state.sync_generated_from_if_model(&model, false);
        assert_eq!(first.created, model.types.len());
        assert!(state.data_types.is_empty(), "preview must not mutate");
        let applied = state.sync_generated_from_if_model(&model, true);
        assert_eq!(applied.created, model.types.len());
        assert_eq!(state.data_types.len(), model.types.len());
        let manual = manual_type(
            &mut state,
            "ManualType",
            DataTypeRole::Application,
            DataTypeCategory::Primitive,
        );
        let manual_id = state.save_type(None, manual).expect("manual type");
        let mut model2 = model.clone();
        let mut colliding = model2.types[0].clone();
        colliding.id = crate::model::DataTypeId(model2.types.len() as u32 + 100);
        colliding.name = "ManualType".into();
        model2.types.push(colliding);
        let report = state.sync_generated_from_if_model(&model2, true);
        assert!(!report.conflicts.is_empty());
        assert_eq!(
            state.data_type(manual_id).expect("manual").name,
            "ManualType"
        );
        assert_eq!(
            state
                .data_types
                .iter()
                .filter(|item| item.name.eq_ignore_ascii_case("ManualType"))
                .count(),
            1
        );
    }
}
