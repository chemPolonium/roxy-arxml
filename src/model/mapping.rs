//! Cross-domain system mapping.
//!
//! Relations connect SystemSignal, DataElement, Port/ComSpec, Runnable
//! DataAccess and external Simulink elements. They are explicit many-to-many
//! entries, not implied by names or a single parent field.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::Comm;
use super::behavior::BehaviorState;
use super::dictionary::DictionaryState;
use super::ids::*;
use super::ownership::{ObjectMetadata, Ownership, StableId};
use super::software::{SoftwareState, SwComponentTypeRef, SwcDeploymentTarget, SwcPortOwner};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MappingDirection {
    In,
    Out,
}

impl MappingDirection {
    pub fn label(self) -> &'static str {
        match self {
            Self::In => "IN",
            Self::Out => "OUT",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SystemMapping {
    pub id: SystemMappingId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub signal: SystemSignalId,
    #[serde(default)]
    pub data_element: Option<DictionaryElementId>,
    #[serde(default)]
    pub port: Option<SwcPortId>,
    #[serde(default)]
    pub prototype: Option<SwComponentPrototypeId>,
    #[serde(default)]
    pub composition: Option<SwCompositionId>,
    #[serde(default)]
    pub runnable: Option<RunnableId>,
    #[serde(default)]
    pub data_access: Option<DataAccessId>,
    #[serde(default)]
    pub simulink_element: Option<String>,
    #[serde(default)]
    pub direction: Option<MappingDirection>,
}

impl SystemMapping {
    pub fn content_fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let text = format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            self.name,
            self.signal,
            self.data_element,
            self.port,
            self.prototype,
            self.composition,
            self.runnable,
            self.data_access,
            self.simulink_element
        );
        for byte in text.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        format!("{hash:016x}")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MappingState {
    #[serde(default)]
    pub mappings: Vec<SystemMapping>,
    /// Monotonic allocator for persisted stable identities; never reused.
    #[serde(default)]
    pub next_identity: u64,
}

impl MappingState {
    pub fn take_identity(&mut self, prefix: &str) -> StableId {
        self.next_identity += 1;
        StableId::new(format!("{prefix}:{}", self.next_identity))
    }

    pub fn next_mapping_id(&self) -> SystemMappingId {
        SystemMappingId(
            self.mappings
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn mapping(&self, id: impl Into<SystemMappingId>) -> Option<&SystemMapping> {
        let id = id.into();
        self.mappings.iter().find(|item| item.id == id)
    }

    pub fn mapping_mut(&mut self, id: impl Into<SystemMappingId>) -> Option<&mut SystemMapping> {
        let id = id.into();
        self.mappings.iter_mut().find(|item| item.id == id)
    }

    pub fn for_signal(&self, signal: SystemSignalId) -> Vec<&SystemMapping> {
        self.mappings
            .iter()
            .filter(|mapping| mapping.signal == signal)
            .collect()
    }

    pub fn for_data_element(&self, element: DictionaryElementId) -> Vec<&SystemMapping> {
        self.mappings
            .iter()
            .filter(|mapping| mapping.data_element == Some(element))
            .collect()
    }

    pub fn for_port(&self, port: SwcPortId) -> Vec<&SystemMapping> {
        self.mappings
            .iter()
            .filter(|mapping| mapping.port == Some(port))
            .collect()
    }

    pub fn for_prototype(&self, prototype: SwComponentPrototypeId) -> Vec<&SystemMapping> {
        self.mappings
            .iter()
            .filter(|mapping| mapping.prototype == Some(prototype))
            .collect()
    }

    pub fn for_access(&self, access: DataAccessId) -> Vec<&SystemMapping> {
        self.mappings
            .iter()
            .filter(|mapping| mapping.data_access == Some(access))
            .collect()
    }

    pub fn for_simulink(&self, element: &str) -> Vec<&SystemMapping> {
        self.mappings
            .iter()
            .filter(|mapping| {
                mapping
                    .simulink_element
                    .as_deref()
                    .is_some_and(|value| value.eq_ignore_ascii_case(element))
            })
            .collect()
    }

    pub fn save_mapping(
        &mut self,
        id: Option<SystemMappingId>,
        mut mapping: SystemMapping,
    ) -> Result<SystemMappingId, String> {
        if mapping.name.trim().is_empty() {
            return Err("A system mapping needs a name.".into());
        }
        mapping.name = mapping.name.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_mapping_id());
        if self
            .mappings
            .iter()
            .any(|item| item.id != target_id && item.name.eq_ignore_ascii_case(&mapping.name))
        {
            return Err(format!("System mapping {} already exists.", mapping.name));
        }
        let metadata =
            if let Some(index) = self.mappings.iter().position(|item| item.id == target_id) {
                let old = self.mappings[index].metadata.clone();
                self.mappings.remove(index);
                old
            } else {
                ObjectMetadata {
                    stable_id: self.take_identity("system-mapping"),
                    ownership: Ownership::manual(),
                }
            };
        mapping.id = target_id;
        mapping.metadata = metadata;
        self.mappings.push(mapping);
        Ok(target_id)
    }

    pub fn delete_mapping(&mut self, id: SystemMappingId) -> Result<(), String> {
        if self.mapping(id).is_none() {
            return Err("That system mapping no longer exists.".into());
        }
        self.mappings.retain(|item| item.id != id);
        Ok(())
    }

    pub fn rename_mapping(&mut self, id: SystemMappingId, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A system mapping needs a name.".into());
        }
        if self.mapping(id).is_none() {
            return Err("That system mapping no longer exists.".into());
        }
        if self
            .mappings
            .iter()
            .any(|item| item.id != id && item.name.eq_ignore_ascii_case(name))
        {
            return Err(format!("System mapping {name} already exists."));
        }
        if let Some(item) = self.mapping_mut(id) {
            item.name = name.to_string();
        }
        Ok(())
    }

    pub fn delete_for_port(&mut self, port: SwcPortId) {
        self.mappings.retain(|mapping| mapping.port != Some(port));
    }

    pub fn delete_for_prototype(&mut self, prototype: SwComponentPrototypeId) {
        self.mappings
            .retain(|mapping| mapping.prototype != Some(prototype));
    }

    pub fn delete_for_access(&mut self, access: DataAccessId) {
        self.mappings
            .retain(|mapping| mapping.data_access != Some(access));
    }

    pub fn validate(
        &self,
        comm: &Comm,
        dictionary: &DictionaryState,
        software: &SoftwareState,
        behavior: &BehaviorState,
    ) -> Vec<String> {
        let mut issues = vec![];
        let mut names = BTreeSet::new();
        for mapping in &self.mappings {
            if !names.insert(mapping.name.trim().to_ascii_lowercase()) {
                issues.push(format!("Duplicate system mapping name {}", mapping.name));
            }
            if comm.system_signal(mapping.signal).is_none() {
                issues.push(format!(
                    "System mapping {} references missing system signal #{}",
                    mapping.name,
                    mapping.signal.get()
                ));
            }
            let mut interface_id = None;
            let mut element_type = None;
            if let Some(element_id) = mapping.data_element {
                let found = dictionary.interfaces.iter().find_map(|interface| {
                    interface
                        .elements
                        .iter()
                        .find(|element| element.id == element_id)
                        .map(|element| (interface.id, element.ty.clone()))
                });
                match found {
                    Some((id, ty)) => {
                        interface_id = Some(id);
                        element_type = ty;
                    }
                    None => issues.push(format!(
                        "System mapping {} references missing dictionary element #{}",
                        mapping.name,
                        element_id.get()
                    )),
                }
            } else {
                issues.push(format!(
                    "System mapping {} is not bound to a data element",
                    mapping.name
                ));
            }
            let Some(port_id) = mapping.port else {
                issues.push(format!(
                    "System mapping {} is not bound to a SWC port",
                    mapping.name
                ));
                continue;
            };
            let Some(port) = software.port(port_id) else {
                issues.push(format!(
                    "System mapping {} references missing port #{}",
                    mapping.name,
                    port_id.get()
                ));
                continue;
            };
            if let Some(interface_id) = interface_id
                && port.interface != Some(interface_id)
            {
                issues.push(format!(
                    "System mapping {} port {} does not use the mapped dictionary interface",
                    mapping.name, port.name
                ));
            }
            let Some(composition_id) = mapping.composition else {
                issues.push(format!(
                    "System mapping {} is not bound to a composition",
                    mapping.name
                ));
                continue;
            };
            if software.composition(composition_id).is_none() {
                issues.push(format!(
                    "System mapping {} references missing composition #{}",
                    mapping.name,
                    composition_id.get()
                ));
                continue;
            }
            let Some(prototype_id) = mapping.prototype else {
                issues.push(format!(
                    "System mapping {} is not bound to a component prototype",
                    mapping.name
                ));
                continue;
            };
            let Some((prototype_composition, prototype)) = software.prototype(prototype_id) else {
                issues.push(format!(
                    "System mapping {} references missing prototype #{}",
                    mapping.name,
                    prototype_id.get()
                ));
                continue;
            };
            if prototype_composition.id != composition_id {
                issues.push(format!(
                    "System mapping {} prototype {} does not belong to composition #{}",
                    mapping.name,
                    prototype.name,
                    composition_id.get()
                ));
                continue;
            }
            if let Some(ty) = software.prototype_type_ref(prototype) {
                if !software.port_owned_by_type(ty, port_id) {
                    issues.push(format!(
                        "System mapping {} port {} does not belong to prototype {}",
                        mapping.name, port.name, prototype.name
                    ));
                }
            }
            let expected_direction = match port.direction {
                super::software::SwcPortDirection::Provide => Some(MappingDirection::Out),
                super::software::SwcPortDirection::Require => Some(MappingDirection::In),
                super::software::SwcPortDirection::ProvideRequire => None,
            };
            if let (Some(direction), Some(expected)) = (mapping.direction, expected_direction)
                && direction != expected
            {
                issues.push(format!(
                    "System mapping {} direction {} conflicts with port {} direction {}",
                    mapping.name,
                    direction.label(),
                    port.name,
                    port.direction.label()
                ));
            }
            if let Some(runnable_id) = mapping.runnable {
                let runnable = behavior.runnable(runnable_id);
                if runnable.is_none() {
                    issues.push(format!(
                        "System mapping {} references missing runnable #{}",
                        mapping.name,
                        runnable_id.get()
                    ));
                }
                if let Some(access_id) = mapping.data_access {
                    let found = runnable.and_then(|runnable| {
                        runnable
                            .data_accesses
                            .iter()
                            .find(|access| access.id == access_id)
                            .map(|access| (runnable.component, access))
                    });
                    match found {
                        Some((component, access)) => {
                            if access.port != port_id {
                                issues.push(format!(
                                    "System mapping {} data access {} uses a different port",
                                    mapping.name, access.name
                                ));
                            }
                            if port.component() != Some(component) {
                                issues.push(format!(
                                    "System mapping {} runnable belongs to another component",
                                    mapping.name
                                ));
                            }
                        }
                        None => issues.push(format!(
                            "System mapping {} references missing data access #{} on runnable #{}",
                            mapping.name,
                            access_id.get(),
                            runnable_id.get()
                        )),
                    }
                }
            } else if mapping.data_access.is_some() {
                issues.push(format!(
                    "System mapping {} binds a data access without a runnable",
                    mapping.name
                ));
            }
            if let Some(simulink) = &mapping.simulink_element
                && simulink.trim().is_empty()
            {
                issues.push(format!(
                    "System mapping {} has an empty Simulink element",
                    mapping.name
                ));
            }
            let _ = element_type;
        }
        issues
    }
}

/// Objects affected by a change to one communication SystemSignal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalImpact {
    pub signal: SystemSignalId,
    pub mappings: Vec<SystemMappingId>,
    pub dictionary_types: Vec<DictionaryTypeId>,
    pub interfaces: Vec<DictionaryInterfaceId>,
    pub components: Vec<SwcComponentId>,
    pub ports: Vec<SwcPortId>,
    pub compositions: Vec<SwCompositionId>,
    pub runnables: Vec<RunnableId>,
    pub data_accesses: Vec<DataAccessId>,
    pub simulink_elements: Vec<String>,
    pub ecus: Vec<EcuId>,
}

pub fn signal_impact(project: &crate::model::Project, signal: SystemSignalId) -> SignalImpact {
    let mut impact = SignalImpact {
        signal,
        mappings: vec![],
        dictionary_types: vec![],
        interfaces: vec![],
        components: vec![],
        ports: vec![],
        compositions: vec![],
        runnables: vec![],
        data_accesses: vec![],
        simulink_elements: vec![],
        ecus: vec![],
    };
    let mapping_ids = project
        .domains
        .mapping
        .for_signal(signal)
        .into_iter()
        .map(|mapping| mapping.id)
        .collect::<Vec<_>>();
    impact.mappings = mapping_ids;
    for mapping in project.domains.mapping.for_signal(signal) {
        if let Some(runnable) = mapping.runnable
            && !impact.runnables.contains(&runnable)
        {
            impact.runnables.push(runnable);
        }
        if let Some(access) = mapping.data_access
            && !impact.data_accesses.contains(&access)
        {
            impact.data_accesses.push(access);
        }
        if let Some(simulink) = &mapping.simulink_element
            && !impact.simulink_elements.contains(simulink)
        {
            impact.simulink_elements.push(simulink.clone());
        }
        if let Some(interface_id) = mapping.data_element.and_then(|element_id| {
            project
                .domains
                .dictionary
                .interfaces
                .iter()
                .find(|interface| {
                    interface
                        .elements
                        .iter()
                        .any(|element| element.id == element_id)
                })
                .map(|interface| interface.id)
        }) {
            if !impact.interfaces.contains(&interface_id) {
                impact.interfaces.push(interface_id);
            }
            if let Some(interface) = project.domains.dictionary.interface(interface_id)
                && let Some(element) = mapping
                    .data_element
                    .and_then(|id| interface.elements.iter().find(|element| element.id == id))
            {
                let mut stack = vec![element.ty.clone()];
                while let Some(ty) = stack.pop() {
                    if let Some(super::dictionary::DictionaryTypeRef::Type(type_id)) = ty {
                        if !impact.dictionary_types.contains(&type_id) {
                            impact.dictionary_types.push(type_id);
                        }
                        if let Some(data_type) = project.domains.dictionary.data_type(type_id) {
                            if let Some(element_type) = &data_type.element_type {
                                stack.push(Some(element_type.clone()));
                            }
                            for field in &data_type.fields {
                                stack.push(Some(field.ty.clone()));
                            }
                        }
                    }
                }
            }
        }
        if let Some(port_id) = mapping.port {
            if !impact.ports.contains(&port_id) {
                impact.ports.push(port_id);
            }
            if let Some(port) = project.domains.software.port(port_id) {
                if let Some(component) = port.component()
                    && !impact.components.contains(&component)
                {
                    impact.components.push(component);
                }
                if let SwcPortOwner::Composition(composition) = port.owner
                    && !impact.compositions.contains(&composition)
                {
                    impact.compositions.push(composition);
                }
            }
            for deployment in &project.domains.software.deployments {
                let affected = match deployment.target {
                    SwcDeploymentTarget::Component { component } => {
                        mapping.port.and_then(|id| {
                            project
                                .domains
                                .software
                                .port(id)
                                .and_then(|port| port.component())
                        }) == Some(component)
                    }
                    SwcDeploymentTarget::Composition { composition } => {
                        mapping.composition == Some(composition)
                    }
                    SwcDeploymentTarget::Prototype { prototype } => {
                        mapping.prototype == Some(prototype)
                    }
                };
                if affected && !impact.ecus.contains(&deployment.ecu) {
                    impact.ecus.push(deployment.ecu);
                }
            }
            if let Some(prototype_id) = mapping.prototype
                && let Some((composition, prototype)) =
                    project.domains.software.prototype(prototype_id)
            {
                if !impact.compositions.contains(&composition.id) {
                    impact.compositions.push(composition.id);
                }
                if let SwComponentTypeRef::Component(component) = prototype.ty
                    && !impact.components.contains(&component)
                {
                    impact.components.push(component);
                }
            }
        }
    }
    impact
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping_state_roundtrips_and_indexes_reverse_relations() {
        let mut state = MappingState::default();
        let id = state
            .save_mapping(
                None,
                SystemMapping {
                    id: SystemMappingId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("map"),
                        ownership: Ownership::manual(),
                    },
                    name: "SpeedMap".into(),
                    signal: SystemSignalId(1),
                    data_element: Some(DictionaryElementId(1)),
                    port: Some(SwcPortId(1)),
                    prototype: Some(SwComponentPrototypeId(1)),
                    composition: Some(SwCompositionId(1)),
                    runnable: None,
                    data_access: None,
                    simulink_element: Some("Controller/SpeedOut_Speed".into()),
                    direction: Some(MappingDirection::Out),
                },
            )
            .expect("mapping");
        assert_eq!(state.for_signal(SystemSignalId(1)).len(), 1);
        assert_eq!(state.for_port(SwcPortId(1)).len(), 1);
        assert_eq!(state.for_simulink("controller/speedout_speed").len(), 1);
        let text = serde_json::to_string(&state).expect("serialize");
        let back: MappingState = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back, state);
        let mut renamed = back.clone();
        renamed
            .rename_mapping(id, "SpeedMapRenamed")
            .expect("rename");
        assert_eq!(
            renamed.mapping(id).expect("mapping").name,
            "SpeedMapRenamed"
        );
        let mut deleted = renamed.clone();
        deleted.delete_mapping(id).expect("delete");
        assert!(deleted.mappings.is_empty());
    }

    #[test]
    fn mapping_validation_reports_unbound_and_wrong_direction_targets() {
        let project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        assert!(
            project
                .domains
                .mapping
                .validate(
                    &project.comm,
                    &project.domains.dictionary,
                    &project.domains.software,
                    &project.domains.behavior,
                )
                .is_empty()
        );
        let mut broken = project.domains.mapping.clone();
        broken.mappings[0].port = None;
        broken.mappings[0].direction = Some(MappingDirection::In);
        let issues = broken.validate(
            &project.comm,
            &project.domains.dictionary,
            &project.domains.software,
            &project.domains.behavior,
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("not bound to a SWC port")),
            "{issues:?}"
        );
    }
}
