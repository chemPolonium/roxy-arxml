//! Software architecture domain: SWC types, ports, ComSpec basics and their
//! references to the independent data dictionary.

use serde::{Deserialize, Serialize};

use super::dictionary::DictionaryState;
use super::ids::*;
use super::ownership::{ObjectMetadata, Ownership, StableId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwcKind {
    Application,
    SensorActuator,
    Service,
}

impl SwcKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Application => "Application",
            Self::SensorActuator => "SensorActuator",
            Self::Service => "Service",
        }
    }

    pub const ALL: [Self; 3] = [Self::Application, Self::SensorActuator, Self::Service];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwcPortDirection {
    Provide,
    Require,
    ProvideRequire,
}

impl SwcPortDirection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Provide => "P-Port",
            Self::Require => "R-Port",
            Self::ProvideRequire => "PR-Port",
        }
    }

    pub fn xml_tag(self) -> &'static str {
        match self {
            Self::Provide => "P-PORT-PROTOTYPE",
            Self::Require => "R-PORT-PROTOTYPE",
            Self::ProvideRequire => "PR-PORT-PROTOTYPE",
        }
    }

    pub const ALL: [Self; 3] = [Self::Provide, Self::Require, Self::ProvideRequire];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwcPortComSpec {
    pub init_value: Option<f64>,
    pub is_queued: bool,
}

impl Default for SwcPortComSpec {
    fn default() -> Self {
        Self {
            init_value: None,
            is_queued: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwcComponent {
    pub id: SwcComponentId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub package: String,
    pub kind: SwcKind,
    pub description: Option<String>,
}

impl SwcComponent {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!(
            "{:?}|{}|{}|{:?}",
            self.kind, self.name, self.package, self.description
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwcPort {
    pub id: SwcPortId,
    pub metadata: ObjectMetadata,
    pub component: SwcComponentId,
    pub name: String,
    pub direction: SwcPortDirection,
    pub interface: Option<DictionaryInterfaceId>,
    pub description: Option<String>,
    pub com_spec: SwcPortComSpec,
}

fn fingerprint(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SoftwareState {
    pub components: Vec<SwcComponent>,
    pub ports: Vec<SwcPort>,
    /// Monotonic allocator for persisted stable identities; never reused.
    pub next_identity: u64,
}

impl SoftwareState {
    pub fn take_identity(&mut self, prefix: &str) -> StableId {
        self.next_identity += 1;
        StableId::new(format!("{prefix}:{}", self.next_identity))
    }

    pub fn next_component_id(&self) -> SwcComponentId {
        SwcComponentId(
            self.components
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_port_id(&self) -> SwcPortId {
        SwcPortId(
            self.ports
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn component(&self, id: impl Into<SwcComponentId>) -> Option<&SwcComponent> {
        let id = id.into();
        self.components.iter().find(|item| item.id == id)
    }

    pub fn component_mut(&mut self, id: impl Into<SwcComponentId>) -> Option<&mut SwcComponent> {
        let id = id.into();
        self.components.iter_mut().find(|item| item.id == id)
    }

    pub fn port(&self, id: impl Into<SwcPortId>) -> Option<&SwcPort> {
        let id = id.into();
        self.ports.iter().find(|item| item.id == id)
    }

    pub fn port_mut(&mut self, id: impl Into<SwcPortId>) -> Option<&mut SwcPort> {
        let id = id.into();
        self.ports.iter_mut().find(|item| item.id == id)
    }

    pub fn ports_of(&self, component: impl Into<SwcComponentId>) -> Vec<&SwcPort> {
        let component = component.into();
        self.ports
            .iter()
            .filter(|port| port.component == component)
            .collect()
    }

    /// Validate component/port names, references and ComSpec content.
    pub fn validate(&self, dictionary: &DictionaryState) -> Vec<String> {
        let mut issues = vec![];
        let mut names = std::collections::BTreeSet::new();
        for component in &self.components {
            if !names.insert(format!(
                "{}::{}",
                component.package.trim().to_ascii_lowercase(),
                component.name.trim().to_ascii_lowercase()
            )) {
                issues.push(format!(
                    "Duplicate software component {} in {}",
                    component.name, component.package
                ));
            }
        }
        for port in &self.ports {
            if self.component(port.component).is_none() {
                issues.push(format!(
                    "Port {} references missing component #{}",
                    port.name, port.component
                ));
            }
            if let Some(interface) = port.interface
                && dictionary.interface(interface).is_none()
            {
                issues.push(format!(
                    "Port {} references missing dictionary interface #{}",
                    port.name, interface
                ));
            }
            let sibling_duplicate = self.ports.iter().any(|other| {
                other.id != port.id
                    && other.component == port.component
                    && other.name.eq_ignore_ascii_case(&port.name)
            });
            if sibling_duplicate {
                issues.push(format!("Component has duplicate port name {}", port.name));
            }
        }
        issues
    }

    pub fn save_component(
        &mut self,
        id: Option<SwcComponentId>,
        mut component: SwcComponent,
    ) -> Result<SwcComponentId, String> {
        if component.name.trim().is_empty() {
            return Err("A software component needs a name.".into());
        }
        component.name = component.name.trim().to_string();
        if component.package.trim().is_empty() {
            component.package = "/SoftwareComponents".into();
        }
        let target_id = id.unwrap_or_else(|| self.next_component_id());
        if self.components.iter().any(|item| {
            item.id != target_id
                && item.package.eq_ignore_ascii_case(&component.package)
                && item.name.eq_ignore_ascii_case(&component.name)
        }) {
            return Err(format!(
                "Software component {} already exists.",
                component.name
            ));
        }
        let metadata =
            if let Some(index) = self.components.iter().position(|item| item.id == target_id) {
                let old = self.components[index].metadata.clone();
                self.components.remove(index);
                old
            } else {
                ObjectMetadata {
                    stable_id: self.take_identity("sw-component"),
                    ownership: Ownership::manual(),
                }
            };
        component.id = target_id;
        component.metadata = metadata;
        self.components.push(component);
        Ok(target_id)
    }

    pub fn delete_component(&mut self, id: SwcComponentId) -> Result<usize, String> {
        if self.component(id).is_none() {
            return Err("That software component no longer exists.".into());
        }
        let before = self.ports.len();
        self.ports.retain(|port| port.component != id);
        self.components.retain(|item| item.id != id);
        Ok(before - self.ports.len())
    }

    pub fn rename_component(&mut self, id: SwcComponentId, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A software component needs a name.".into());
        }
        let Some(current) = self.component(id).cloned() else {
            return Err("That software component no longer exists.".into());
        };
        if self.components.iter().any(|item| {
            item.id != id
                && item.package.eq_ignore_ascii_case(&current.package)
                && item.name.eq_ignore_ascii_case(name)
        }) {
            return Err(format!("Software component {name} already exists."));
        }
        if let Some(item) = self.component_mut(id) {
            item.name = name.to_string();
        }
        Ok(())
    }

    pub fn save_port(
        &mut self,
        id: Option<SwcPortId>,
        dictionary: &DictionaryState,
        mut port: SwcPort,
    ) -> Result<SwcPortId, String> {
        if port.name.trim().is_empty() {
            return Err("A software port needs a name.".into());
        }
        port.name = port.name.trim().to_string();
        if self.component(port.component).is_none() {
            return Err("A software port needs an existing component.".into());
        }
        if let Some(interface) = port.interface
            && dictionary.interface(interface).is_none()
        {
            return Err("Port interface does not exist.".into());
        }
        if let Some(value) = port.com_spec.init_value
            && !value.is_finite()
        {
            return Err("Port init value must be finite.".into());
        }
        let target_id = id.unwrap_or_else(|| self.next_port_id());
        if self.ports.iter().any(|item| {
            item.id != target_id
                && item.component == port.component
                && item.name.eq_ignore_ascii_case(&port.name)
        }) {
            return Err(format!(
                "Port {} already exists on this component.",
                port.name
            ));
        }
        let metadata = if let Some(index) = self.ports.iter().position(|item| item.id == target_id)
        {
            let old = self.ports[index].metadata.clone();
            self.ports.remove(index);
            old
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("sw-port"),
                ownership: Ownership::manual(),
            }
        };
        port.id = target_id;
        port.metadata = metadata;
        self.ports.push(port);
        Ok(target_id)
    }

    pub fn delete_port(&mut self, id: SwcPortId) -> Result<(), String> {
        if self.port(id).is_none() {
            return Err("That software port no longer exists.".into());
        }
        self.ports.retain(|item| item.id != id);
        Ok(())
    }

    pub fn rename_port(&mut self, id: SwcPortId, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A software port needs a name.".into());
        }
        let Some(current) = self.port(id).cloned() else {
            return Err("That software port no longer exists.".into());
        };
        if self.ports.iter().any(|item| {
            item.id != id
                && item.component == current.component
                && item.name.eq_ignore_ascii_case(name)
        }) {
            return Err(format!("Port {name} already exists on this component."));
        }
        if let Some(item) = self.port_mut(id) {
            item.name = name.to_string();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::dictionary::{DictionaryInterfaceKind, DictionaryState};

    fn component(state: &mut SoftwareState, name: &str, kind: SwcKind) -> SwcComponent {
        SwcComponent {
            id: SwcComponentId::NONE,
            metadata: ObjectMetadata {
                stable_id: state.take_identity("test-component"),
                ownership: Ownership::manual(),
            },
            name: name.into(),
            package: "/SoftwareComponents".into(),
            kind,
            description: None,
        }
    }

    #[test]
    fn component_and_port_lifecycle_roundtrips() {
        let mut software = SoftwareState::default();
        let mut dictionary = DictionaryState::default();
        let iface = dictionary
            .save_interface(
                None,
                crate::model::dictionary::DictionaryInterface {
                    id: crate::model::DictionaryInterfaceId::NONE,
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("iface"),
                        ownership: Ownership::manual(),
                    },
                    name: "SpeedIf".into(),
                    package: "/DataDictionary/Interfaces".into(),
                    kind: DictionaryInterfaceKind::SenderReceiver,
                    description: None,
                    elements: vec![],
                    operations: vec![],
                },
            )
            .expect("interface");
        let draft = component(&mut software, "BodyControl", SwcKind::Application);
        let comp_id = software.save_component(None, draft).expect("component");
        let port_id = software
            .save_port(
                None,
                &dictionary,
                SwcPort {
                    id: SwcPortId::NONE,
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("port"),
                        ownership: Ownership::manual(),
                    },
                    component: comp_id,
                    name: "SpeedOut".into(),
                    direction: SwcPortDirection::Provide,
                    interface: Some(iface),
                    description: None,
                    com_spec: SwcPortComSpec {
                        init_value: Some(0.0),
                        is_queued: false,
                    },
                },
            )
            .expect("port");
        assert!(software.validate(&dictionary).is_empty());
        let json = serde_json::to_string(&software).expect("serialize");
        let back: SoftwareState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, software);
        assert_eq!(back.port(port_id).expect("port").component, comp_id);
        assert_eq!(back.ports_of(comp_id).len(), 1);
        let mut renamed = back.clone();
        renamed
            .rename_port(port_id, "SpeedOutRenamed")
            .expect("rename port");
        assert_eq!(renamed.port(port_id).expect("port").name, "SpeedOutRenamed");
        let mut deleted = renamed.clone();
        let removed = deleted.delete_component(comp_id).expect("delete component");
        assert_eq!(removed, 1);
        assert!(deleted.ports.is_empty());
    }

    #[test]
    fn invalid_port_references_are_rejected() {
        let mut software = SoftwareState::default();
        let dictionary = DictionaryState::default();
        assert!(
            software
                .save_port(
                    None,
                    &dictionary,
                    SwcPort {
                        id: SwcPortId::NONE,
                        metadata: ObjectMetadata {
                            stable_id: StableId::new("port"),
                            ownership: Ownership::manual(),
                        },
                        component: SwcComponentId::new(99),
                        name: "Broken".into(),
                        direction: SwcPortDirection::Require,
                        interface: None,
                        description: None,
                        com_spec: SwcPortComSpec::default(),
                    },
                )
                .is_err()
        );
    }
}
