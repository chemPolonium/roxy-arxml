//! Software architecture domain: SWC types, ports, ComSpec basics, compositions,
//! connectors and ECU deployment relations.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::dictionary::{DictionaryInterfaceKind, DictionaryState};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum SwcPortOwner {
    Component(SwcComponentId),
    Composition(SwCompositionId),
}

impl SwcPortOwner {
    pub fn label(self) -> String {
        match self {
            Self::Component(id) => format!("component #{}", id.get()),
            Self::Composition(id) => format!("composition #{}", id.get()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwcPort {
    pub id: SwcPortId,
    pub metadata: ObjectMetadata,
    pub owner: SwcPortOwner,
    pub name: String,
    pub direction: SwcPortDirection,
    pub interface: Option<DictionaryInterfaceId>,
    pub description: Option<String>,
    pub com_spec: SwcPortComSpec,
}

impl SwcPort {
    pub fn component(&self) -> Option<SwcComponentId> {
        match self.owner {
            SwcPortOwner::Component(id) => Some(id),
            SwcPortOwner::Composition(_) => None,
        }
    }

    pub fn composition(&self) -> Option<SwCompositionId> {
        match self.owner {
            SwcPortOwner::Composition(id) => Some(id),
            SwcPortOwner::Component(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum SwComponentTypeRef {
    Component(SwcComponentId),
    Composition(SwCompositionId),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwComponentPrototype {
    pub id: SwComponentPrototypeId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub ty: SwComponentTypeRef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortEndpoint {
    pub prototype: SwComponentPrototypeId,
    pub port: SwcPortId,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SwConnector {
    Assembly {
        id: SwConnectorId,
        metadata: ObjectMetadata,
        name: String,
        provider: PortEndpoint,
        requester: PortEndpoint,
    },
    Delegation {
        id: SwConnectorId,
        metadata: ObjectMetadata,
        name: String,
        outer_port: SwcPortId,
        inner: PortEndpoint,
    },
}

impl SwConnector {
    pub fn id(&self) -> SwConnectorId {
        match self {
            Self::Assembly { id, .. } | Self::Delegation { id, .. } => *id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Assembly { name, .. } | Self::Delegation { name, .. } => name,
        }
    }

    pub fn metadata(&self) -> &ObjectMetadata {
        match self {
            Self::Assembly { metadata, .. } | Self::Delegation { metadata, .. } => metadata,
        }
    }

    pub fn metadata_mut(&mut self) -> &mut ObjectMetadata {
        match self {
            Self::Assembly { metadata, .. } | Self::Delegation { metadata, .. } => metadata,
        }
    }

    pub fn references_prototype(&self, prototype: SwComponentPrototypeId) -> bool {
        match self {
            Self::Assembly {
                provider,
                requester,
                ..
            } => provider.prototype == prototype || requester.prototype == prototype,
            Self::Delegation { inner, .. } => inner.prototype == prototype,
        }
    }

    pub fn references_port(&self, port: SwcPortId) -> bool {
        match self {
            Self::Assembly {
                provider,
                requester,
                ..
            } => provider.port == port || requester.port == port,
            Self::Delegation {
                outer_port, inner, ..
            } => *outer_port == port || inner.port == port,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwComposition {
    pub id: SwCompositionId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub package: String,
    pub description: Option<String>,
    pub prototypes: Vec<SwComponentPrototype>,
    pub connectors: Vec<SwConnector>,
}

impl SwComposition {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!(
            "{}|{}|{:?}|{:?}",
            self.name, self.package, self.description, self.prototypes
        ))
    }

    pub fn prototype(
        &self,
        id: impl Into<SwComponentPrototypeId>,
    ) -> Option<&SwComponentPrototype> {
        let id = id.into();
        self.prototypes.iter().find(|item| item.id == id)
    }

    pub fn prototype_mut(
        &mut self,
        id: impl Into<SwComponentPrototypeId>,
    ) -> Option<&mut SwComponentPrototype> {
        let id = id.into();
        self.prototypes.iter_mut().find(|item| item.id == id)
    }

    pub fn connector(&self, id: impl Into<SwConnectorId>) -> Option<&SwConnector> {
        let id = id.into();
        self.connectors.iter().find(|item| item.id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SwcDeploymentTarget {
    Component { component: SwcComponentId },
    Composition { composition: SwCompositionId },
    Prototype { prototype: SwComponentPrototypeId },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwcDeployment {
    pub id: SwcDeploymentId,
    pub metadata: ObjectMetadata,
    pub name: String,
    pub target: SwcDeploymentTarget,
    pub ecu: EcuId,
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
    #[serde(default)]
    pub compositions: Vec<SwComposition>,
    #[serde(default)]
    pub deployments: Vec<SwcDeployment>,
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

    pub fn next_composition_id(&self) -> SwCompositionId {
        SwCompositionId(
            self.compositions
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_prototype_id(&self) -> SwComponentPrototypeId {
        SwComponentPrototypeId(
            self.compositions
                .iter()
                .flat_map(|composition| composition.prototypes.iter().map(|item| item.id.get()))
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_connector_id(&self) -> SwConnectorId {
        SwConnectorId(
            self.compositions
                .iter()
                .flat_map(|composition| {
                    composition
                        .connectors
                        .iter()
                        .map(|connector| connector.id().get())
                })
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_deployment_id(&self) -> SwcDeploymentId {
        SwcDeploymentId(
            self.deployments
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

    pub fn composition(&self, id: impl Into<SwCompositionId>) -> Option<&SwComposition> {
        let id = id.into();
        self.compositions.iter().find(|item| item.id == id)
    }

    pub fn composition_mut(
        &mut self,
        id: impl Into<SwCompositionId>,
    ) -> Option<&mut SwComposition> {
        let id = id.into();
        self.compositions.iter_mut().find(|item| item.id == id)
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
            .filter(|port| port.component() == Some(component))
            .collect()
    }

    pub fn ports_of_composition(&self, composition: impl Into<SwCompositionId>) -> Vec<&SwcPort> {
        let composition = composition.into();
        self.ports
            .iter()
            .filter(|port| port.composition() == Some(composition))
            .collect()
    }

    pub fn prototype(
        &self,
        id: impl Into<SwComponentPrototypeId>,
    ) -> Option<(&SwComposition, &SwComponentPrototype)> {
        let id = id.into();
        self.compositions.iter().find_map(|composition| {
            composition
                .prototype(id)
                .map(|prototype| (composition, prototype))
        })
    }

    pub fn prototype_type_ref(
        &self,
        prototype: &SwComponentPrototype,
    ) -> Option<SwComponentTypeRef> {
        match prototype.ty {
            SwComponentTypeRef::Component(id) if self.component(id).is_some() => Some(prototype.ty),
            SwComponentTypeRef::Composition(id) if self.composition(id).is_some() => {
                Some(prototype.ty)
            }
            _ => None,
        }
    }

    pub fn ports_of_type(&self, ty: SwComponentTypeRef) -> Vec<&SwcPort> {
        match ty {
            SwComponentTypeRef::Component(id) => self.ports_of(id),
            SwComponentTypeRef::Composition(id) => self.ports_of_composition(id),
        }
    }

    pub fn port_owned_by_type(&self, ty: SwComponentTypeRef, port: SwcPortId) -> bool {
        match ty {
            SwComponentTypeRef::Component(id) => {
                self.port(port).and_then(SwcPort::component) == Some(id)
            }
            SwComponentTypeRef::Composition(id) => {
                self.port(port).and_then(SwcPort::composition) == Some(id)
            }
        }
    }

    pub fn deployment(&self, id: impl Into<SwcDeploymentId>) -> Option<&SwcDeployment> {
        let id = id.into();
        self.deployments.iter().find(|item| item.id == id)
    }

    pub fn deployment_mut(&mut self, id: impl Into<SwcDeploymentId>) -> Option<&mut SwcDeployment> {
        let id = id.into();
        self.deployments.iter_mut().find(|item| item.id == id)
    }

    pub fn deployments_of_ecu(&self, ecu: EcuId) -> Vec<&SwcDeployment> {
        self.deployments
            .iter()
            .filter(|deployment| deployment.ecu == ecu)
            .collect()
    }

    /// Whether a composition is reachable from itself through nested prototypes.
    fn composition_cycle(&self, start: SwCompositionId) -> bool {
        fn visit(
            state: &SoftwareState,
            current: SwCompositionId,
            start: SwCompositionId,
            seen: &mut BTreeSet<SwCompositionId>,
        ) -> bool {
            let Some(composition) = state.composition(current) else {
                return false;
            };
            for prototype in &composition.prototypes {
                if let SwComponentTypeRef::Composition(next) = prototype.ty {
                    if next == start {
                        return true;
                    }
                    if seen.insert(next) && visit(state, next, start, seen) {
                        return true;
                    }
                }
            }
            false
        }
        visit(self, start, start, &mut BTreeSet::new())
    }

    /// Validate component/port/composition/connector/deployment references and
    /// basic consistency.
    pub fn validate(&self, dictionary: &DictionaryState) -> Vec<String> {
        self.validate_inner(dictionary, true)
    }

    /// Validate references without requiring every composition port to be wired.
    pub fn validate_basic(&self, dictionary: &DictionaryState) -> Vec<String> {
        self.validate_inner(dictionary, false)
    }

    fn validate_inner(&self, dictionary: &DictionaryState, check_unconnected: bool) -> Vec<String> {
        let mut issues = vec![];
        let mut type_names = BTreeSet::new();
        for component in &self.components {
            if !type_names.insert(format!(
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
        for composition in &self.compositions {
            if !type_names.insert(format!(
                "{}::{}",
                composition.package.trim().to_ascii_lowercase(),
                composition.name.trim().to_ascii_lowercase()
            )) {
                issues.push(format!(
                    "Duplicate software type {} in {}",
                    composition.name, composition.package
                ));
            }
            if self.composition_cycle(composition.id) {
                issues.push(format!(
                    "Composition {} contains a recursive prototype cycle",
                    composition.name
                ));
            }
            let mut prototype_names = BTreeSet::new();
            for prototype in &composition.prototypes {
                if !prototype_names.insert(prototype.name.trim().to_ascii_lowercase()) {
                    issues.push(format!(
                        "Composition {} has duplicate prototype name {}",
                        composition.name, prototype.name
                    ));
                }
                if self.prototype_type_ref(prototype).is_none() {
                    issues.push(format!(
                        "Prototype {} of composition {} references a missing component type",
                        prototype.name, composition.name
                    ));
                }
            }
        }
        for port in &self.ports {
            match port.owner {
                SwcPortOwner::Component(id) => {
                    if self.component(id).is_none() {
                        issues.push(format!(
                            "Port {} references missing component #{}",
                            port.name,
                            id.get()
                        ));
                    }
                }
                SwcPortOwner::Composition(id) => {
                    if self.composition(id).is_none() {
                        issues.push(format!(
                            "Port {} references missing composition #{}",
                            port.name,
                            id.get()
                        ));
                    }
                }
            }
            if let Some(interface) = port.interface
                && dictionary.interface(interface).is_none()
            {
                issues.push(format!(
                    "Port {} references missing dictionary interface #{}",
                    port.name,
                    interface.get()
                ));
            }
            let sibling_duplicate = self.ports.iter().any(|other| {
                other.id != port.id
                    && other.owner == port.owner
                    && other.name.eq_ignore_ascii_case(&port.name)
            });
            if sibling_duplicate {
                issues.push(format!(
                    "{} has duplicate port name {}",
                    port.owner.label(),
                    port.name
                ));
            }
        }
        for composition in &self.compositions {
            self.validate_composition(composition, dictionary, &mut issues, check_unconnected);
        }
        for deployment in &self.deployments {
            match deployment.target {
                SwcDeploymentTarget::Component { component } => {
                    if self.component(component).is_none() {
                        issues.push(format!(
                            "Deployment {} references missing component #{}",
                            deployment.name,
                            component.get()
                        ));
                    }
                }
                SwcDeploymentTarget::Composition { composition } => {
                    if self.composition(composition).is_none() {
                        issues.push(format!(
                            "Deployment {} references missing composition #{}",
                            deployment.name,
                            composition.get()
                        ));
                    }
                }
                SwcDeploymentTarget::Prototype { prototype } => {
                    if self.prototype(prototype).is_none() {
                        issues.push(format!(
                            "Deployment {} references missing prototype #{}",
                            deployment.name,
                            prototype.get()
                        ));
                    }
                }
            }
        }
        let mut seen_deployment_targets: Vec<(SwcDeploymentTarget, EcuId, &str)> = vec![];
        for deployment in &self.deployments {
            if let Some((_, ecu, other)) = seen_deployment_targets
                .iter()
                .find(|(target, ecu, _)| *target == deployment.target && *ecu == deployment.ecu)
            {
                let _ = ecu;
                issues.push(format!(
                    "Deployment target is assigned to ECU #{} more than once ({} and {})",
                    deployment.ecu.get(),
                    other,
                    deployment.name
                ));
            } else {
                seen_deployment_targets.push((
                    deployment.target,
                    deployment.ecu,
                    deployment.name.as_str(),
                ));
            }
            if let Some((_, other_ecu, other)) =
                seen_deployment_targets.iter().find(|(target, ecu, name)| {
                    *target == deployment.target
                        && *ecu != deployment.ecu
                        && *name != deployment.name
                })
            {
                issues.push(format!(
                    "Deployment conflict: target is mapped to both ECU #{} ({}) and ECU #{} ({})",
                    other_ecu.get(),
                    other,
                    deployment.ecu.get(),
                    deployment.name
                ));
            }
        }
        issues
    }

    fn validate_composition(
        &self,
        composition: &SwComposition,
        dictionary: &DictionaryState,
        issues: &mut Vec<String>,
        check_unconnected: bool,
    ) {
        let mut connector_names = BTreeSet::new();
        let mut connected_ports: BTreeSet<SwcPortId> = BTreeSet::new();
        let mut delegated_outer: BTreeSet<SwcPortId> = BTreeSet::new();
        for connector in &composition.connectors {
            if !connector_names.insert(connector.name().trim().to_ascii_lowercase()) {
                issues.push(format!(
                    "Composition {} has duplicate connector name {}",
                    composition.name,
                    connector.name()
                ));
            }
            match connector {
                SwConnector::Assembly {
                    name,
                    provider,
                    requester,
                    ..
                } => {
                    let provider_port =
                        self.validate_endpoint(composition, provider, name, true, issues);
                    let requester_port =
                        self.validate_endpoint(composition, requester, name, false, issues);
                    connected_ports.insert(provider.port);
                    connected_ports.insert(requester.port);
                    if let (Some(provider_port), Some(requester_port)) =
                        (provider_port, requester_port)
                    {
                        if !matches!(
                            provider_port.direction,
                            SwcPortDirection::Provide | SwcPortDirection::ProvideRequire
                        ) {
                            issues.push(format!(
                                "Assembly connector {} provider port {} is not a P/PR port",
                                name, provider_port.name
                            ));
                        }
                        if !matches!(
                            requester_port.direction,
                            SwcPortDirection::Require | SwcPortDirection::ProvideRequire
                        ) {
                            issues.push(format!(
                                "Assembly connector {} requester port {} is not an R/PR port",
                                name, requester_port.name
                            ));
                        }
                        if provider_port.interface.is_none() || requester_port.interface.is_none() {
                            issues.push(format!(
                                "Assembly connector {} has a port without an interface",
                                name
                            ));
                        } else if provider_port.interface != requester_port.interface {
                            issues.push(format!(
                                "Assembly connector {} connects incompatible interfaces",
                                name
                            ));
                        }
                        if let Some(interface) = provider_port
                            .interface
                            .and_then(|id| dictionary.interface(id))
                        {
                            if interface.kind != DictionaryInterfaceKind::SenderReceiver
                                && !matches!(
                                    (provider_port.direction, requester_port.direction),
                                    (SwcPortDirection::Provide, SwcPortDirection::Require)
                                        | (SwcPortDirection::ProvideRequire, _)
                                        | (_, SwcPortDirection::ProvideRequire)
                                )
                            {
                                issues.push(format!(
                                    "Assembly connector {} has an incompatible service port direction",
                                    name
                                ));
                            }
                        }
                    }
                }
                SwConnector::Delegation {
                    name,
                    outer_port,
                    inner,
                    ..
                } => {
                    let Some(outer) = self.port(*outer_port) else {
                        issues.push(format!(
                            "Delegation connector {} references missing outer port #{}",
                            name,
                            outer_port.get()
                        ));
                        continue;
                    };
                    if outer.composition() != Some(composition.id) {
                        issues.push(format!(
                            "Delegation connector {} outer port {} does not belong to composition {}",
                            name, outer.name, composition.name
                        ));
                    }
                    if !delegated_outer.insert(*outer_port) {
                        issues.push(format!(
                            "Composition {} delegates outer port {} more than once",
                            composition.name, outer.name
                        ));
                    }
                    let inner_port = self.validate_endpoint(composition, inner, name, true, issues);
                    connected_ports.insert(inner.port);
                    if let Some(inner_port) = inner_port {
                        if outer.interface.is_none() || inner_port.interface.is_none() {
                            issues.push(format!(
                                "Delegation connector {} has a port without an interface",
                                name
                            ));
                        } else if outer.interface != inner_port.interface {
                            issues.push(format!(
                                "Delegation connector {} connects incompatible interfaces",
                                name
                            ));
                        }
                        if !matches!(outer.direction, SwcPortDirection::Provide)
                            && !matches!(
                                (outer.direction, inner_port.direction),
                                (SwcPortDirection::Require, SwcPortDirection::Require)
                                    | (
                                        SwcPortDirection::ProvideRequire,
                                        SwcPortDirection::ProvideRequire
                                    )
                                    | (SwcPortDirection::ProvideRequire, SwcPortDirection::Provide)
                                    | (SwcPortDirection::ProvideRequire, SwcPortDirection::Require)
                            )
                        {
                            issues.push(format!(
                                "Delegation connector {} outer port {} direction is incompatible with inner port {}",
                                name, outer.name, inner_port.name
                            ));
                        }
                        let _ = name;
                    }
                }
            }
        }
        if check_unconnected {
            for prototype in &composition.prototypes {
                for port in self.ports_of_type(prototype.ty) {
                    // Parameter ports represent calibration parameters and do
                    // not need an assembly connector to another prototype.
                    let is_parameter = port
                        .interface
                        .and_then(|id| dictionary.interface(id))
                        .is_some_and(|interface| {
                            interface.kind == DictionaryInterfaceKind::Parameter
                        });
                    if !connected_ports.contains(&port.id) && !is_parameter {
                        issues.push(format!(
                            "Unconnected port {}.{} in composition {}",
                            prototype.name, port.name, composition.name
                        ));
                    }
                }
            }
            for port in self.ports_of_composition(composition.id) {
                if !delegated_outer.contains(&port.id) {
                    issues.push(format!(
                        "Unconnected composition outer port {}.{} in composition {}",
                        composition.name, port.name, composition.name
                    ));
                }
            }
        }
    }

    fn validate_endpoint(
        &self,
        composition: &SwComposition,
        endpoint: &PortEndpoint,
        connector: &str,
        provider_side: bool,
        issues: &mut Vec<String>,
    ) -> Option<&SwcPort> {
        let Some(prototype) = composition.prototype(endpoint.prototype) else {
            issues.push(format!(
                "Connector {} references missing prototype #{}",
                connector,
                endpoint.prototype.get()
            ));
            return None;
        };
        let Some(ty) = self.prototype_type_ref(prototype) else {
            issues.push(format!(
                "Connector {} prototype {} has a missing type",
                connector, prototype.name
            ));
            return None;
        };
        let Some(port) = self.port(endpoint.port) else {
            issues.push(format!(
                "Connector {} references missing port #{}",
                connector,
                endpoint.port.get()
            ));
            return None;
        };
        if !self.port_owned_by_type(ty, endpoint.port) {
            issues.push(format!(
                "Connector {} port {} does not belong to prototype {} ({})",
                connector,
                port.name,
                prototype.name,
                if provider_side {
                    "provider"
                } else {
                    "requester"
                }
            ));
            return None;
        }
        Some(port)
    }

    pub fn validate_deployments_against_comm(&self, comm: &crate::model::Comm) -> Vec<String> {
        self.deployments
            .iter()
            .filter(|deployment| comm.ecu(deployment.ecu).is_none())
            .map(|deployment| {
                format!(
                    "Deployment {} references missing ECU #{}",
                    deployment.name,
                    deployment.ecu.get()
                )
            })
            .collect()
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
        let duplicate = self.components.iter().any(|item| {
            item.id != target_id
                && item.package.eq_ignore_ascii_case(&component.package)
                && item.name.eq_ignore_ascii_case(&component.name)
        }) || self.compositions.iter().any(|item| {
            item.package.eq_ignore_ascii_case(&component.package)
                && item.name.eq_ignore_ascii_case(&component.name)
        });
        if duplicate {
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
        if let Some((composition, prototype)) = self.compositions.iter().find_map(|composition| {
            composition
                .prototypes
                .iter()
                .find(|prototype| prototype.ty == SwComponentTypeRef::Component(id))
                .map(|prototype| (composition, prototype))
        }) {
            return Err(format!(
                "Software component {} is referenced by prototype {} of composition {}.",
                self.component(id)
                    .map(|item| item.name.as_str())
                    .unwrap_or("?"),
                prototype.name,
                composition.name
            ));
        }
        let before = self.ports.len();
        self.ports.retain(|port| port.component() != Some(id));
        self.deployments.retain(|deployment| {
            deployment.target != (SwcDeploymentTarget::Component { component: id })
        });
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
        let duplicate = self.components.iter().any(|item| {
            item.id != id
                && item.package.eq_ignore_ascii_case(&current.package)
                && item.name.eq_ignore_ascii_case(name)
        }) || self.compositions.iter().any(|item| {
            item.package.eq_ignore_ascii_case(&current.package)
                && item.name.eq_ignore_ascii_case(name)
        });
        if duplicate {
            return Err(format!("Software component {name} already exists."));
        }
        if let Some(item) = self.component_mut(id) {
            item.name = name.to_string();
        }
        Ok(())
    }

    pub fn save_composition(
        &mut self,
        id: Option<SwCompositionId>,
        mut composition: SwComposition,
    ) -> Result<SwCompositionId, String> {
        if composition.name.trim().is_empty() {
            return Err("A composition needs a name.".into());
        }
        composition.name = composition.name.trim().to_string();
        if composition.package.trim().is_empty() {
            composition.package = "/SoftwareComponents".into();
        }
        let target_id = id.unwrap_or_else(|| self.next_composition_id());
        let duplicate = self.compositions.iter().any(|item| {
            item.id != target_id
                && item.package.eq_ignore_ascii_case(&composition.package)
                && item.name.eq_ignore_ascii_case(&composition.name)
        }) || self.components.iter().any(|item| {
            item.package.eq_ignore_ascii_case(&composition.package)
                && item.name.eq_ignore_ascii_case(&composition.name)
        });
        if duplicate {
            return Err(format!(
                "Software type {} already exists.",
                composition.name
            ));
        }
        let metadata = if let Some(index) = self
            .compositions
            .iter()
            .position(|item| item.id == target_id)
        {
            let old = self.compositions[index].metadata.clone();
            self.compositions.remove(index);
            old
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("sw-composition"),
                ownership: Ownership::manual(),
            }
        };
        let mut next_prototype = self.next_prototype_id().get();
        for prototype in &mut composition.prototypes {
            if prototype.id.get() == 0 {
                prototype.id = SwComponentPrototypeId(next_prototype);
                next_prototype += 1;
            }
            prototype.name = prototype.name.trim().to_string();
            if prototype.metadata.stable_id.as_str().is_empty() {
                prototype.metadata = ObjectMetadata {
                    stable_id: self.take_identity("sw-prototype"),
                    ownership: Ownership::manual(),
                };
            }
        }
        let mut next_connector = self.next_connector_id().get();
        for connector in &mut composition.connectors {
            let id_missing = connector.id().get() == 0;
            if id_missing {
                match connector {
                    SwConnector::Assembly { id, .. } | SwConnector::Delegation { id, .. } => {
                        *id = SwConnectorId(next_connector);
                        next_connector += 1;
                    }
                }
            }
            if connector.metadata().stable_id.as_str().is_empty() {
                *connector.metadata_mut() = ObjectMetadata {
                    stable_id: self.take_identity("sw-connector"),
                    ownership: Ownership::manual(),
                };
            }
        }
        composition.id = target_id;
        composition.metadata = metadata;
        self.compositions.push(composition);
        Ok(target_id)
    }

    pub fn delete_composition(&mut self, id: SwCompositionId) -> Result<(), String> {
        if self.composition(id).is_none() {
            return Err("That composition no longer exists.".into());
        }
        if let Some((parent, prototype)) = self.compositions.iter().find_map(|composition| {
            if composition.id == id {
                return None;
            }
            composition
                .prototypes
                .iter()
                .find(|prototype| prototype.ty == SwComponentTypeRef::Composition(id))
                .map(|prototype| (composition, prototype))
        }) {
            return Err(format!(
                "Composition {} is referenced by prototype {} of composition {}.",
                self.composition(id)
                    .map(|item| item.name.as_str())
                    .unwrap_or("?"),
                prototype.name,
                parent.name
            ));
        }
        let prototype_ids: BTreeSet<u32> = self
            .composition(id)
            .map(|composition| {
                composition
                    .prototypes
                    .iter()
                    .map(|prototype| prototype.id.get())
                    .collect()
            })
            .unwrap_or_default();
        if self
            .deployments
            .iter()
            .any(|deployment| match deployment.target {
                SwcDeploymentTarget::Composition { composition } => composition == id,
                SwcDeploymentTarget::Prototype { prototype } => {
                    prototype_ids.contains(&prototype.get())
                }
                SwcDeploymentTarget::Component { .. } => false,
            })
        {
            return Err("Delete deployments that reference this composition first.".into());
        }
        self.ports.retain(|port| port.composition() != Some(id));
        self.compositions.retain(|item| item.id != id);
        Ok(())
    }

    pub fn rename_composition(&mut self, id: SwCompositionId, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A composition needs a name.".into());
        }
        let Some(current) = self.composition(id).cloned() else {
            return Err("That composition no longer exists.".into());
        };
        let duplicate = self.compositions.iter().any(|item| {
            item.id != id
                && item.package.eq_ignore_ascii_case(&current.package)
                && item.name.eq_ignore_ascii_case(name)
        }) || self.components.iter().any(|item| {
            item.package.eq_ignore_ascii_case(&current.package)
                && item.name.eq_ignore_ascii_case(name)
        });
        if duplicate {
            return Err(format!("Software type {name} already exists."));
        }
        if let Some(item) = self.composition_mut(id) {
            item.name = name.to_string();
        }
        Ok(())
    }

    pub fn save_prototype(
        &mut self,
        composition: SwCompositionId,
        id: Option<SwComponentPrototypeId>,
        mut prototype: SwComponentPrototype,
    ) -> Result<SwComponentPrototypeId, String> {
        if prototype.name.trim().is_empty() {
            return Err("A component prototype needs a name.".into());
        }
        prototype.name = prototype.name.trim().to_string();
        if self.composition(composition).is_none() {
            return Err("That composition no longer exists.".into());
        }
        let target_id = id.unwrap_or_else(|| self.next_prototype_id());
        if prototype.ty == SwComponentTypeRef::Composition(composition) {
            return Err("A composition cannot contain itself.".into());
        }
        if self.prototype_type_ref(&prototype).is_none() {
            return Err("Prototype type does not exist.".into());
        }
        let existing = self
            .composition(composition)
            .and_then(|item| item.prototype(target_id))
            .cloned();
        if self
            .composition(composition)
            .is_some_and(|composition_item| {
                composition_item.prototypes.iter().any(|item| {
                    item.id != target_id && item.name.eq_ignore_ascii_case(&prototype.name)
                })
            })
        {
            return Err(format!(
                "Prototype {} already exists in this composition.",
                prototype.name
            ));
        }
        let metadata = existing
            .map(|item| item.metadata)
            .unwrap_or_else(|| ObjectMetadata {
                stable_id: self.take_identity("sw-prototype"),
                ownership: Ownership::manual(),
            });
        prototype.id = target_id;
        prototype.metadata = metadata;
        let composition_item = self
            .composition_mut(composition)
            .ok_or_else(|| "That composition no longer exists.".to_string())?;
        if let Some(slot) = composition_item
            .prototypes
            .iter_mut()
            .find(|item| item.id == target_id)
        {
            *slot = prototype;
        } else {
            composition_item.prototypes.push(prototype);
        }
        Ok(target_id)
    }

    pub fn delete_prototype(
        &mut self,
        composition: SwCompositionId,
        prototype: SwComponentPrototypeId,
    ) -> Result<usize, String> {
        let Some(composition_item) = self.composition_mut(composition) else {
            return Err("That composition no longer exists.".into());
        };
        if composition_item.prototype(prototype).is_none() {
            return Err("That prototype no longer exists.".into());
        }
        let before = composition_item.connectors.len();
        composition_item
            .connectors
            .retain(|connector| !connector.references_prototype(prototype));
        let removed = before - composition_item.connectors.len();
        composition_item
            .prototypes
            .retain(|item| item.id != prototype);
        self.deployments.retain(|deployment| {
            deployment.target != (SwcDeploymentTarget::Prototype { prototype })
        });
        Ok(removed)
    }

    pub fn rename_prototype(
        &mut self,
        composition: SwCompositionId,
        prototype: SwComponentPrototypeId,
        name: &str,
    ) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A component prototype needs a name.".into());
        }
        let Some(composition_item) = self.composition(composition) else {
            return Err("That composition no longer exists.".into());
        };
        if composition_item.prototype(prototype).is_none() {
            return Err("That prototype no longer exists.".into());
        }
        if composition_item
            .prototypes
            .iter()
            .any(|item| item.id != prototype && item.name.eq_ignore_ascii_case(name))
        {
            return Err(format!(
                "Prototype {name} already exists in this composition."
            ));
        }
        if let Some(item) = self
            .composition_mut(composition)
            .and_then(|item| item.prototype_mut(prototype))
        {
            item.name = name.to_string();
        }
        Ok(())
    }

    pub fn save_connector(
        &mut self,
        composition: SwCompositionId,
        id: Option<SwConnectorId>,
        mut connector: SwConnector,
    ) -> Result<SwConnectorId, String> {
        if connector.name().trim().is_empty() {
            return Err("A connector needs a name.".into());
        }
        let name = connector.name().trim().to_string();
        match &mut connector {
            SwConnector::Assembly {
                name: value,
                provider,
                requester,
                ..
            } => {
                *value = name.clone();
                let _ = (provider, requester);
            }
            SwConnector::Delegation { name: value, .. } => {
                *value = name.clone();
            }
        }
        if self.composition(composition).is_none() {
            return Err("That composition no longer exists.".into());
        }
        let target_id = id.unwrap_or_else(|| self.next_connector_id());
        if self.composition(composition).is_some_and(|item| {
            item.connectors
                .iter()
                .any(|other| other.id() != target_id && other.name().eq_ignore_ascii_case(&name))
        }) {
            return Err(format!(
                "Connector {name} already exists in this composition."
            ));
        }
        let existing = self
            .composition(composition)
            .and_then(|item| item.connector(target_id))
            .cloned();
        let metadata = existing
            .map(|item| item.metadata().clone())
            .unwrap_or_else(|| ObjectMetadata {
                stable_id: self.take_identity("sw-connector"),
                ownership: Ownership::manual(),
            });
        match &mut connector {
            SwConnector::Assembly {
                id: connector_id,
                metadata: connector_metadata,
                ..
            }
            | SwConnector::Delegation {
                id: connector_id,
                metadata: connector_metadata,
                ..
            } => {
                *connector_id = target_id;
                *connector_metadata = metadata;
            }
        }
        let composition_item = self
            .composition_mut(composition)
            .ok_or_else(|| "That composition no longer exists.".to_string())?;
        if let Some(slot) = composition_item
            .connectors
            .iter_mut()
            .find(|item| item.id() == target_id)
        {
            *slot = connector;
        } else {
            composition_item.connectors.push(connector);
        }
        Ok(target_id)
    }

    pub fn delete_connector(
        &mut self,
        composition: SwCompositionId,
        connector: SwConnectorId,
    ) -> Result<(), String> {
        let Some(composition_item) = self.composition_mut(composition) else {
            return Err("That composition no longer exists.".into());
        };
        let before = composition_item.connectors.len();
        composition_item
            .connectors
            .retain(|item| item.id() != connector);
        if composition_item.connectors.len() == before {
            return Err("That connector no longer exists.".into());
        }
        Ok(())
    }

    pub fn rename_connector(
        &mut self,
        composition: SwCompositionId,
        connector: SwConnectorId,
        name: &str,
    ) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A connector needs a name.".into());
        }
        let Some(composition_item) = self.composition(composition) else {
            return Err("That composition no longer exists.".into());
        };
        if composition_item.connector(connector).is_none() {
            return Err("That connector no longer exists.".into());
        }
        if composition_item
            .connectors
            .iter()
            .any(|item| item.id() != connector && item.name().eq_ignore_ascii_case(name))
        {
            return Err(format!(
                "Connector {name} already exists in this composition."
            ));
        }
        if let Some(item) = self.composition_mut(composition).and_then(|item| {
            item.connectors
                .iter_mut()
                .find(|item| item.id() == connector)
        }) {
            match item {
                SwConnector::Assembly { name: value, .. }
                | SwConnector::Delegation { name: value, .. } => *value = name.to_string(),
            }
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
        match port.owner {
            SwcPortOwner::Component(component) => {
                if self.component(component).is_none() {
                    return Err("A software port needs an existing component.".into());
                }
            }
            SwcPortOwner::Composition(composition) => {
                if self.composition(composition).is_none() {
                    return Err("A composition port needs an existing composition.".into());
                }
            }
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
                && item.owner == port.owner
                && item.name.eq_ignore_ascii_case(&port.name)
        }) {
            return Err(format!("Port {} already exists on this owner.", port.name));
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
        for composition in &mut self.compositions {
            for connector in &mut composition.connectors {
                match connector {
                    SwConnector::Assembly { .. } => {}
                    SwConnector::Delegation { inner, .. } => {
                        if inner.port == id {
                            inner.port = SwcPortId(0);
                        }
                    }
                }
            }
            composition
                .connectors
                .retain(|connector| !connector.references_port(id));
        }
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
            item.id != id && item.owner == current.owner && item.name.eq_ignore_ascii_case(name)
        }) {
            return Err(format!("Port {name} already exists on this owner."));
        }
        if let Some(item) = self.port_mut(id) {
            item.name = name.to_string();
        }
        Ok(())
    }

    pub fn save_deployment(
        &mut self,
        id: Option<SwcDeploymentId>,
        mut deployment: SwcDeployment,
    ) -> Result<SwcDeploymentId, String> {
        if deployment.name.trim().is_empty() {
            return Err("A deployment needs a name.".into());
        }
        deployment.name = deployment.name.trim().to_string();
        match deployment.target {
            SwcDeploymentTarget::Component { component } => {
                if self.component(component).is_none() {
                    return Err("Deployment component does not exist.".into());
                }
            }
            SwcDeploymentTarget::Composition { composition } => {
                if self.composition(composition).is_none() {
                    return Err("Deployment composition does not exist.".into());
                }
            }
            SwcDeploymentTarget::Prototype { prototype } => {
                if self.prototype(prototype).is_none() {
                    return Err("Deployment prototype does not exist.".into());
                }
            }
        }
        let target_id = id.unwrap_or_else(|| self.next_deployment_id());
        if self
            .deployments
            .iter()
            .any(|item| item.id != target_id && item.name.eq_ignore_ascii_case(&deployment.name))
        {
            return Err(format!("Deployment {} already exists.", deployment.name));
        }
        let metadata = if let Some(index) = self
            .deployments
            .iter()
            .position(|item| item.id == target_id)
        {
            let old = self.deployments[index].metadata.clone();
            self.deployments.remove(index);
            old
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("sw-deployment"),
                ownership: Ownership::manual(),
            }
        };
        deployment.id = target_id;
        deployment.metadata = metadata;
        self.deployments.push(deployment);
        Ok(target_id)
    }

    pub fn delete_deployment(&mut self, id: SwcDeploymentId) -> Result<(), String> {
        if self.deployment(id).is_none() {
            return Err("That deployment no longer exists.".into());
        }
        self.deployments.retain(|item| item.id != id);
        Ok(())
    }

    pub fn rename_deployment(&mut self, id: SwcDeploymentId, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A deployment needs a name.".into());
        }
        let Some(current) = self.deployment(id).cloned() else {
            return Err("That deployment no longer exists.".into());
        };
        if self
            .deployments
            .iter()
            .any(|item| item.id != id && item.name.eq_ignore_ascii_case(name))
        {
            return Err(format!("Deployment {name} already exists."));
        }
        if let Some(item) = self.deployment_mut(id) {
            item.name = name.to_string();
        }
        let _ = current;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::dictionary::{
        DictionaryElement, DictionaryInterface, DictionaryInterfaceKind, DictionaryState,
    };

    fn component(name: &str, kind: SwcKind) -> SwcComponent {
        SwcComponent {
            id: SwcComponentId::NONE,
            metadata: ObjectMetadata {
                stable_id: StableId::new(format!("test-component-{name}")),
                ownership: Ownership::manual(),
            },
            name: name.into(),
            package: "/SoftwareComponents".into(),
            kind,
            description: None,
        }
    }

    fn port(
        owner: SwcPortOwner,
        name: &str,
        direction: SwcPortDirection,
        interface: Option<DictionaryInterfaceId>,
    ) -> SwcPort {
        SwcPort {
            id: SwcPortId::NONE,
            metadata: ObjectMetadata {
                stable_id: StableId::new(format!("test-port-{name}")),
                ownership: Ownership::manual(),
            },
            owner,
            name: name.into(),
            direction,
            interface,
            description: None,
            com_spec: SwcPortComSpec::default(),
        }
    }

    #[test]
    fn component_and_port_lifecycle_roundtrips() {
        let mut software = SoftwareState::default();
        let mut dictionary = DictionaryState::default();
        let iface = dictionary
            .save_interface(
                None,
                DictionaryInterface {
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
        let draft = component("BodyControl", SwcKind::Application);
        let comp_id = software.save_component(None, draft).expect("component");
        let port_id = software
            .save_port(
                None,
                &dictionary,
                port(
                    SwcPortOwner::Component(comp_id),
                    "SpeedOut",
                    SwcPortDirection::Provide,
                    Some(iface),
                ),
            )
            .expect("port");
        assert!(software.validate(&dictionary).is_empty());
        let json = serde_json::to_string(&software).expect("serialize");
        let back: SoftwareState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, software);
        assert_eq!(back.port(port_id).expect("port").component(), Some(comp_id));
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
                    port(
                        SwcPortOwner::Component(SwcComponentId::new(99)),
                        "Broken",
                        SwcPortDirection::Require,
                        None,
                    ),
                )
                .is_err()
        );
    }

    #[test]
    fn composition_connectors_and_deployments_roundtrip_with_diagnostics() {
        let mut software = SoftwareState::default();
        let mut dictionary = DictionaryState::default();
        let iface = dictionary
            .save_interface(
                None,
                DictionaryInterface {
                    id: crate::model::DictionaryInterfaceId::NONE,
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("iface"),
                        ownership: Ownership::manual(),
                    },
                    name: "SpeedIf".into(),
                    package: "/DataDictionary/Interfaces".into(),
                    kind: DictionaryInterfaceKind::SenderReceiver,
                    description: None,
                    elements: vec![DictionaryElement {
                        id: crate::model::DictionaryElementId(0),
                        name: "Speed".into(),
                        ty: None,
                        description: None,
                    }],
                    operations: vec![],
                },
            )
            .expect("interface");
        let producer = software
            .save_component(None, component("Producer", SwcKind::Application))
            .expect("producer");
        let consumer = software
            .save_component(None, component("Consumer", SwcKind::Application))
            .expect("consumer");
        let producer_port = software
            .save_port(
                None,
                &dictionary,
                port(
                    SwcPortOwner::Component(producer),
                    "SpeedOut",
                    SwcPortDirection::Provide,
                    Some(iface),
                ),
            )
            .expect("producer port");
        let consumer_port = software
            .save_port(
                None,
                &dictionary,
                port(
                    SwcPortOwner::Component(consumer),
                    "SpeedIn",
                    SwcPortDirection::Require,
                    Some(iface),
                ),
            )
            .expect("consumer port");
        let composition = software
            .save_composition(
                None,
                SwComposition {
                    id: SwCompositionId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("comp"),
                        ownership: Ownership::manual(),
                    },
                    name: "Vehicle".into(),
                    package: "/SoftwareComponents".into(),
                    description: None,
                    prototypes: vec![],
                    connectors: vec![],
                },
            )
            .expect("composition");
        let producer_proto = software
            .save_prototype(
                composition,
                None,
                SwComponentPrototype {
                    id: SwComponentPrototypeId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("proto-p"),
                        ownership: Ownership::manual(),
                    },
                    name: "ProducerInstance".into(),
                    ty: SwComponentTypeRef::Component(producer),
                },
            )
            .expect("producer prototype");
        let consumer_proto = software
            .save_prototype(
                composition,
                None,
                SwComponentPrototype {
                    id: SwComponentPrototypeId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("proto-c"),
                        ownership: Ownership::manual(),
                    },
                    name: "ConsumerInstance".into(),
                    ty: SwComponentTypeRef::Component(consumer),
                },
            )
            .expect("consumer prototype");
        let connector = software
            .save_connector(
                composition,
                None,
                SwConnector::Assembly {
                    id: SwConnectorId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("conn"),
                        ownership: Ownership::manual(),
                    },
                    name: "SpeedConnection".into(),
                    provider: PortEndpoint {
                        prototype: producer_proto,
                        port: producer_port,
                    },
                    requester: PortEndpoint {
                        prototype: consumer_proto,
                        port: consumer_port,
                    },
                },
            )
            .expect("connector");
        let deployment = software
            .save_deployment(
                None,
                SwcDeployment {
                    id: SwcDeploymentId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("dep"),
                        ownership: Ownership::manual(),
                    },
                    name: "DeployProducer".into(),
                    target: SwcDeploymentTarget::Prototype {
                        prototype: producer_proto,
                    },
                    ecu: crate::model::EcuId(1),
                },
            )
            .expect("deployment");
        assert!(software.validate(&dictionary).is_empty());
        let json = serde_json::to_string(&software).expect("serialize");
        let back: SoftwareState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, software);
        assert_eq!(back.compositions.len(), 1);
        assert!(
            back.composition(composition)
                .expect("comp")
                .connector(connector)
                .is_some()
        );
        assert_eq!(back.deployments_of_ecu(crate::model::EcuId(1)).len(), 1);

        let mut renamed = back.clone();
        renamed
            .rename_connector(composition, connector, "SpeedLink")
            .expect("rename connector");
        assert_eq!(
            renamed
                .composition(composition)
                .and_then(|item| item.connector(connector))
                .map(SwConnector::name),
            Some("SpeedLink")
        );
        let mut deleted = renamed.clone();
        deleted
            .delete_connector(composition, connector)
            .expect("delete connector");
        assert!(
            deleted
                .composition(composition)
                .expect("comp")
                .connectors
                .is_empty()
        );
        assert!(!deleted.validate(&dictionary).is_empty());
        deleted
            .delete_deployment(deployment)
            .expect("delete deployment");
        assert!(deleted.deployments.is_empty());

        let mut mismatch = back.clone();
        mismatch.port_mut(producer_port).expect("port").interface = None;
        assert!(
            mismatch
                .validate(&dictionary)
                .iter()
                .any(|issue| issue.contains("without an interface"))
        );

        let mut duplicate = back.clone();
        duplicate
            .save_deployment(
                None,
                SwcDeployment {
                    id: SwcDeploymentId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("dep2"),
                        ownership: Ownership::manual(),
                    },
                    name: "DeployProducerAgain".into(),
                    target: SwcDeploymentTarget::Prototype {
                        prototype: producer_proto,
                    },
                    ecu: crate::model::EcuId(2),
                },
            )
            .expect("second deployment");
        assert!(
            duplicate
                .validate(&dictionary)
                .iter()
                .any(|issue| issue.contains("Deployment conflict"))
        );
    }

    #[test]
    fn nested_compositions_detect_cycles() {
        let mut software = SoftwareState::default();
        let dictionary = DictionaryState::default();
        let a = software
            .save_composition(
                None,
                SwComposition {
                    id: SwCompositionId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("a"),
                        ownership: Ownership::manual(),
                    },
                    name: "Outer".into(),
                    package: "/SoftwareComponents".into(),
                    description: None,
                    prototypes: vec![],
                    connectors: vec![],
                },
            )
            .expect("outer");
        let b = software
            .save_composition(
                None,
                SwComposition {
                    id: SwCompositionId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("b"),
                        ownership: Ownership::manual(),
                    },
                    name: "Inner".into(),
                    package: "/SoftwareComponents".into(),
                    description: None,
                    prototypes: vec![],
                    connectors: vec![],
                },
            )
            .expect("inner");
        software
            .save_prototype(
                a,
                None,
                SwComponentPrototype {
                    id: SwComponentPrototypeId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("p1"),
                        ownership: Ownership::manual(),
                    },
                    name: "InnerInstance".into(),
                    ty: SwComponentTypeRef::Composition(b),
                },
            )
            .expect("nested prototype");
        assert!(software.validate(&dictionary).is_empty());
        software
            .save_prototype(
                b,
                None,
                SwComponentPrototype {
                    id: SwComponentPrototypeId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("p2"),
                        ownership: Ownership::manual(),
                    },
                    name: "OuterInstance".into(),
                    ty: SwComponentTypeRef::Composition(a),
                },
            )
            .expect("cycle prototype");
        assert!(
            software
                .validate(&dictionary)
                .iter()
                .any(|issue| issue.contains("recursive prototype cycle"))
        );
    }
}
