//! SWC InternalBehavior domain: runnables, events and basic data access.
//!
//! Algorithm implementation stays in Simulink; this domain stores the AUTOSAR
//! behavioral contract and its explicit references.

use serde::{Deserialize, Serialize};

use super::dictionary::{DictionaryState, DictionaryTypeRef};
use super::ids::*;
use super::ownership::{ObjectMetadata, Ownership, StableId};
use super::software::{SoftwareState, SwcPortDirection};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataAccessKind {
    Read,
    Write,
    Send,
    Receive,
}

impl DataAccessKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::Write => "Write",
            Self::Send => "Send",
            Self::Receive => "Receive",
        }
    }

    pub const ALL: [Self; 4] = [Self::Read, Self::Write, Self::Send, Self::Receive];
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunnableDataAccess {
    pub id: DataAccessId,
    pub name: String,
    pub kind: DataAccessKind,
    pub port: SwcPortId,
    pub data_element: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunnableEventKind {
    Init,
    Timing {
        period_ms: f64,
    },
    DataReceived {
        port: SwcPortId,
        data_element: Option<String>,
    },
    OperationInvoked {
        port: SwcPortId,
        operation: Option<String>,
    },
}

impl RunnableEventKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Init => "InitEvent",
            Self::Timing { .. } => "TimingEvent",
            Self::DataReceived { .. } => "DataReceivedEvent",
            Self::OperationInvoked { .. } => "OperationInvokedEvent",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunnableEvent {
    pub id: RunnableEventId,
    pub name: String,
    pub kind: RunnableEventKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerCallKind {
    Synchronous,
    Asynchronous,
}

impl ServerCallKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Synchronous => "Synchronous",
            Self::Asynchronous => "Asynchronous",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServerCallPoint {
    pub id: ServerCallPointId,
    pub name: String,
    pub kind: ServerCallKind,
    pub port: SwcPortId,
    pub operation: Option<String>,
    pub timeout_ms: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParameterAccess {
    pub id: ParameterAccessId,
    pub name: String,
    pub kind: DataAccessKind,
    pub port: SwcPortId,
    pub data_element: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunnableEntity {
    pub id: RunnableId,
    pub metadata: ObjectMetadata,
    pub component: SwcComponentId,
    pub name: String,
    pub description: Option<String>,
    pub events: Vec<RunnableEvent>,
    pub data_accesses: Vec<RunnableDataAccess>,
    #[serde(default)]
    pub server_call_points: Vec<ServerCallPoint>,
    #[serde(default)]
    pub parameter_accesses: Vec<ParameterAccess>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PerInstanceMemory {
    pub id: PerInstanceMemoryId,
    pub metadata: ObjectMetadata,
    pub component: SwcComponentId,
    pub name: String,
    pub description: Option<String>,
    pub ty: Option<DictionaryTypeRef>,
    pub init_value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InterRunnableVariable {
    pub id: InterRunnableVariableId,
    pub metadata: ObjectMetadata,
    pub component: SwcComponentId,
    pub name: String,
    pub description: Option<String>,
    pub ty: Option<DictionaryTypeRef>,
    pub init_value: Option<String>,
    pub explicit: bool,
    /// Runnables that read this explicit/inter-runnable variable.
    pub read_by: Vec<RunnableId>,
    /// Runnables that write this explicit/inter-runnable variable.
    pub written_by: Vec<RunnableId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BswServiceNeed {
    pub id: BswServiceNeedId,
    pub metadata: ObjectMetadata,
    pub component: SwcComponentId,
    pub name: String,
    pub service: String,
}

fn fingerprint(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

impl RunnableEntity {
    pub fn content_fingerprint(&self) -> String {
        fingerprint(&format!(
            "{}|{:?}|{:?}|{:?}|{:?}|{:?}",
            self.name,
            self.description,
            self.events,
            self.data_accesses,
            self.server_call_points,
            self.parameter_accesses
        ))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BehaviorState {
    pub runnables: Vec<RunnableEntity>,
    #[serde(default)]
    pub per_instance_memories: Vec<PerInstanceMemory>,
    #[serde(default)]
    pub inter_runnable_variables: Vec<InterRunnableVariable>,
    #[serde(default)]
    pub bsw_service_needs: Vec<BswServiceNeed>,
    /// Monotonic allocator for persisted stable identities; never reused.
    pub next_identity: u64,
}

impl BehaviorState {
    pub fn take_identity(&mut self, prefix: &str) -> StableId {
        self.next_identity += 1;
        StableId::new(format!("{prefix}:{}", self.next_identity))
    }

    pub fn next_runnable_id(&self) -> RunnableId {
        RunnableId(
            self.runnables
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_per_instance_memory_id(&self) -> PerInstanceMemoryId {
        PerInstanceMemoryId(
            self.per_instance_memories
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_inter_runnable_variable_id(&self) -> InterRunnableVariableId {
        InterRunnableVariableId(
            self.inter_runnable_variables
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn next_bsw_service_need_id(&self) -> BswServiceNeedId {
        BswServiceNeedId(
            self.bsw_service_needs
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    pub fn per_instance_memory(
        &self,
        id: impl Into<PerInstanceMemoryId>,
    ) -> Option<&PerInstanceMemory> {
        let id = id.into();
        self.per_instance_memories.iter().find(|item| item.id == id)
    }

    pub fn inter_runnable_variable(
        &self,
        id: impl Into<InterRunnableVariableId>,
    ) -> Option<&InterRunnableVariable> {
        let id = id.into();
        self.inter_runnable_variables
            .iter()
            .find(|item| item.id == id)
    }

    pub fn bsw_service_need(&self, id: impl Into<BswServiceNeedId>) -> Option<&BswServiceNeed> {
        let id = id.into();
        self.bsw_service_needs.iter().find(|item| item.id == id)
    }

    pub fn runnable(&self, id: impl Into<RunnableId>) -> Option<&RunnableEntity> {
        let id = id.into();
        self.runnables.iter().find(|item| item.id == id)
    }

    pub fn runnable_mut(&mut self, id: impl Into<RunnableId>) -> Option<&mut RunnableEntity> {
        let id = id.into();
        self.runnables.iter_mut().find(|item| item.id == id)
    }

    pub fn runnables_of(&self, component: impl Into<SwcComponentId>) -> Vec<&RunnableEntity> {
        let component = component.into();
        self.runnables
            .iter()
            .filter(|item| item.component == component)
            .collect()
    }

    pub fn validate(&self, dictionary: &DictionaryState, software: &SoftwareState) -> Vec<String> {
        let mut issues = vec![];
        for runnable in &self.runnables {
            if software.component(runnable.component).is_none() {
                issues.push(format!(
                    "Runnable {} references missing component #{}",
                    runnable.name, runnable.component
                ));
            }
            let duplicate_event = runnable.events.iter().enumerate().any(|(index, event)| {
                runnable
                    .events
                    .iter()
                    .enumerate()
                    .any(|(other, candidate)| {
                        other != index && candidate.name.eq_ignore_ascii_case(&event.name)
                    })
            });
            if duplicate_event {
                issues.push(format!(
                    "Runnable {} has duplicate event names",
                    runnable.name
                ));
            }
            for event in &runnable.events {
                match &event.kind {
                    RunnableEventKind::Init => {}
                    RunnableEventKind::Timing { period_ms } => {
                        if !period_ms.is_finite() || *period_ms <= 0.0 {
                            issues.push(format!(
                                "Timing event {} of runnable {} needs a positive period",
                                event.name, runnable.name
                            ));
                        }
                    }
                    RunnableEventKind::DataReceived { port, data_element } => {
                        let Some(port) = software.port(*port) else {
                            issues.push(format!(
                                "DataReceived event {} references missing port #{}",
                                event.name, port
                            ));
                            continue;
                        };
                        if port.component() != Some(runnable.component) {
                            issues.push(format!(
                                "DataReceived event {} uses port {} from another component",
                                event.name, port.name
                            ));
                        }
                        if port.direction != SwcPortDirection::Require {
                            issues.push(format!(
                                "DataReceived event {} needs an R port, not {}",
                                event.name,
                                port.direction.label()
                            ));
                        }
                        if let Some(interface) =
                            port.interface.and_then(|id| dictionary.interface(id))
                        {
                            if interface.kind
                                != crate::model::dictionary::DictionaryInterfaceKind::SenderReceiver
                            {
                                issues.push(format!(
                                    "DataReceived event {} needs a Sender-Receiver interface",
                                    event.name
                                ));
                            }
                        }
                        if let (Some(interface), Some(element)) = (
                            port.interface.and_then(|id| dictionary.interface(id)),
                            data_element,
                        ) {
                            if !interface
                                .elements
                                .iter()
                                .any(|candidate| candidate.name.eq_ignore_ascii_case(element))
                            {
                                issues.push(format!(
                                    "DataReceived event {} names missing interface element {element}",
                                    event.name
                                ));
                            }
                        }
                    }
                    RunnableEventKind::OperationInvoked { port, operation } => {
                        let Some(port) = software.port(*port) else {
                            issues.push(format!(
                                "OperationInvoked event {} references missing port #{}",
                                event.name, port
                            ));
                            continue;
                        };
                        if port.component() != Some(runnable.component) {
                            issues.push(format!(
                                "OperationInvoked event {} uses port {} from another component",
                                event.name, port.name
                            ));
                        }
                        let provider = matches!(port.direction, SwcPortDirection::Provide);
                        let interface_kind = port
                            .interface
                            .and_then(|id| dictionary.interface(id))
                            .map(|interface| interface.kind);
                        if !provider
                            || interface_kind
                                != Some(
                                    crate::model::dictionary::DictionaryInterfaceKind::ClientServer,
                                )
                        {
                            issues.push(format!(
                                "OperationInvoked event {} needs a P port on a Client-Server interface",
                                event.name
                            ));
                        }
                        if let (Some(interface), Some(operation)) = (
                            port.interface.and_then(|id| dictionary.interface(id)),
                            operation,
                        ) {
                            if !interface
                                .operations
                                .iter()
                                .any(|candidate| candidate.name.eq_ignore_ascii_case(operation))
                            {
                                issues.push(format!(
                                    "OperationInvoked event {} names missing operation {operation}",
                                    event.name
                                ));
                            }
                        }
                    }
                }
            }
            let duplicate_access =
                runnable
                    .data_accesses
                    .iter()
                    .enumerate()
                    .any(|(index, access)| {
                        runnable
                            .data_accesses
                            .iter()
                            .enumerate()
                            .any(|(other, candidate)| {
                                other != index && candidate.name.eq_ignore_ascii_case(&access.name)
                            })
                    });
            if duplicate_access {
                issues.push(format!(
                    "Runnable {} has duplicate data access names",
                    runnable.name
                ));
            }
            for access in &runnable.data_accesses {
                let Some(port) = software.port(access.port) else {
                    issues.push(format!(
                        "Data access {} references missing port #{}",
                        access.name, access.port
                    ));
                    continue;
                };
                if port.component() != Some(runnable.component) {
                    issues.push(format!(
                        "Data access {} uses port {} from another component",
                        access.name, port.name
                    ));
                }
                let expected = match access.kind {
                    DataAccessKind::Read | DataAccessKind::Receive => SwcPortDirection::Require,
                    DataAccessKind::Write | DataAccessKind::Send => SwcPortDirection::Provide,
                };
                if port.direction != expected {
                    issues.push(format!(
                        "Data access {} ({}) needs an {} port, not {}",
                        access.name,
                        access.kind.label(),
                        match expected {
                            SwcPortDirection::Require => "R",
                            _ => "P",
                        },
                        port.direction.label()
                    ));
                }
                if let Some(interface) = port.interface.and_then(|id| dictionary.interface(id)) {
                    if interface.kind
                        != crate::model::dictionary::DictionaryInterfaceKind::SenderReceiver
                    {
                        issues.push(format!(
                            "Data access {} needs a Sender-Receiver interface",
                            access.name
                        ));
                    }
                }
                if let (Some(interface), Some(element)) = (
                    port.interface.and_then(|id| dictionary.interface(id)),
                    access.data_element.as_deref(),
                ) {
                    if !interface
                        .elements
                        .iter()
                        .any(|candidate| candidate.name.eq_ignore_ascii_case(element))
                    {
                        issues.push(format!(
                            "Data access {} names missing interface element {element}",
                            access.name
                        ));
                    }
                }
            }
            for call in &runnable.server_call_points {
                let Some(port) = software.port(call.port) else {
                    issues.push(format!(
                        "Server call point {} references missing port #{}",
                        call.name,
                        call.port.get()
                    ));
                    continue;
                };
                if port.component() != Some(runnable.component) {
                    issues.push(format!(
                        "Server call point {} uses port {} from another component",
                        call.name, port.name
                    ));
                }
                if port.direction != SwcPortDirection::Require {
                    issues.push(format!(
                        "Server call point {} needs an R port, not {}",
                        call.name,
                        port.direction.label()
                    ));
                }
                if let Some(interface) = port.interface.and_then(|id| dictionary.interface(id)) {
                    if interface.kind
                        != crate::model::dictionary::DictionaryInterfaceKind::ClientServer
                    {
                        issues.push(format!(
                            "Server call point {} needs a Client-Server interface",
                            call.name
                        ));
                    }
                    if let Some(operation) = &call.operation
                        && !interface
                            .operations
                            .iter()
                            .any(|candidate| candidate.name.eq_ignore_ascii_case(operation))
                    {
                        issues.push(format!(
                            "Server call point {} names missing operation {operation}",
                            call.name
                        ));
                    }
                }
                if let Some(timeout) = call.timeout_ms
                    && (!timeout.is_finite() || timeout <= 0.0)
                {
                    issues.push(format!(
                        "Server call point {} needs a positive timeout",
                        call.name
                    ));
                }
            }
            for access in &runnable.parameter_accesses {
                let Some(port) = software.port(access.port) else {
                    issues.push(format!(
                        "Parameter access {} references missing port #{}",
                        access.name,
                        access.port.get()
                    ));
                    continue;
                };
                if port.component() != Some(runnable.component) {
                    issues.push(format!(
                        "Parameter access {} uses port {} from another component",
                        access.name, port.name
                    ));
                }
                if !matches!(access.kind, DataAccessKind::Read | DataAccessKind::Write) {
                    issues.push(format!(
                        "Parameter access {} must be Read or Write",
                        access.name
                    ));
                }
                let expected = match access.kind {
                    DataAccessKind::Write => SwcPortDirection::Provide,
                    _ => SwcPortDirection::Require,
                };
                if port.direction != expected {
                    issues.push(format!(
                        "Parameter access {} has incompatible port direction {}",
                        access.name,
                        port.direction.label()
                    ));
                }
                if let Some(interface) = port.interface.and_then(|id| dictionary.interface(id)) {
                    if interface.kind
                        != crate::model::dictionary::DictionaryInterfaceKind::Parameter
                    {
                        issues.push(format!(
                            "Parameter access {} needs a Parameter interface",
                            access.name
                        ));
                    }
                    if let Some(element) = &access.data_element
                        && !interface
                            .elements
                            .iter()
                            .any(|candidate| candidate.name.eq_ignore_ascii_case(element))
                    {
                        issues.push(format!(
                            "Parameter access {} names missing interface element {element}",
                            access.name
                        ));
                    }
                }
            }
        }
        let type_ref_valid = |reference: &DictionaryTypeRef| match reference {
            DictionaryTypeRef::Type(id) => dictionary.data_type(*id).is_some(),
            DictionaryTypeRef::Base(name) => !name.trim().is_empty(),
        };
        let mut pim_names = std::collections::BTreeSet::new();
        for memory in &self.per_instance_memories {
            if software.component(memory.component).is_none() {
                issues.push(format!(
                    "Per-instance memory {} references missing component #{}",
                    memory.name,
                    memory.component.get()
                ));
            }
            if !pim_names.insert((
                memory.component.get(),
                memory.name.trim().to_ascii_lowercase(),
            )) {
                issues.push(format!(
                    "Component has duplicate per-instance memory name {}",
                    memory.name
                ));
            }
            if let Some(ty) = &memory.ty
                && !type_ref_valid(ty)
            {
                issues.push(format!(
                    "Per-instance memory {} references a missing type",
                    memory.name
                ));
            }
        }
        let mut irv_names = std::collections::BTreeSet::new();
        for variable in &self.inter_runnable_variables {
            if software.component(variable.component).is_none() {
                issues.push(format!(
                    "Inter-runnable variable {} references missing component #{}",
                    variable.name,
                    variable.component.get()
                ));
            }
            if !irv_names.insert((
                variable.component.get(),
                variable.name.trim().to_ascii_lowercase(),
            )) {
                issues.push(format!(
                    "Component has duplicate inter-runnable variable name {}",
                    variable.name
                ));
            }
            if let Some(ty) = &variable.ty
                && !type_ref_valid(ty)
            {
                issues.push(format!(
                    "Inter-runnable variable {} references a missing type",
                    variable.name
                ));
            }
            for runnable_id in variable.read_by.iter().chain(variable.written_by.iter()) {
                match self.runnable(*runnable_id) {
                    None => issues.push(format!(
                        "Inter-runnable variable {} references missing runnable #{}",
                        variable.name,
                        runnable_id.get()
                    )),
                    Some(runnable) if runnable.component != variable.component => {
                        issues.push(format!(
                            "Inter-runnable variable {} is accessed by runnable {} of another component",
                            variable.name, runnable.name
                        ));
                    }
                    _ => {}
                }
            }
            if variable.explicit {
                if variable.written_by.is_empty() || variable.read_by.is_empty() {
                    issues.push(format!(
                        "Explicit inter-runnable variable {} needs at least one writer and one reader runnable",
                        variable.name
                    ));
                }
                let mut accessors: std::collections::BTreeSet<u32> =
                    std::collections::BTreeSet::new();
                accessors.extend(variable.read_by.iter().map(|id| id.get()));
                accessors.extend(variable.written_by.iter().map(|id| id.get()));
                if accessors.len() < 2 {
                    issues.push(format!(
                        "Explicit inter-runnable variable {} must be accessed by at least two runnables",
                        variable.name
                    ));
                }
            }
        }
        let mut service_names = std::collections::BTreeSet::new();
        for need in &self.bsw_service_needs {
            if software.component(need.component).is_none() {
                issues.push(format!(
                    "BSW service need {} references missing component #{}",
                    need.name,
                    need.component.get()
                ));
            }
            if !service_names.insert((need.component.get(), need.name.trim().to_ascii_lowercase()))
            {
                issues.push(format!(
                    "Component has duplicate BSW service need name {}",
                    need.name
                ));
            }
            if need.service.trim().is_empty() {
                issues.push(format!(
                    "BSW service need {} needs a service name",
                    need.name
                ));
            }
        }
        issues
    }

    pub fn save_runnable(
        &mut self,
        id: Option<RunnableId>,
        mut runnable: RunnableEntity,
    ) -> Result<RunnableId, String> {
        if runnable.name.trim().is_empty() {
            return Err("A runnable needs a name.".into());
        }
        runnable.name = runnable.name.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_runnable_id());
        if self.runnables.iter().any(|item| {
            item.id != target_id
                && item.component == runnable.component
                && item.name.eq_ignore_ascii_case(&runnable.name)
        }) {
            return Err(format!(
                "Runnable {} already exists on this component.",
                runnable.name
            ));
        }
        let metadata =
            if let Some(index) = self.runnables.iter().position(|item| item.id == target_id) {
                let old = self.runnables[index].metadata.clone();
                self.runnables.remove(index);
                old
            } else {
                ObjectMetadata {
                    stable_id: self.take_identity("runnable"),
                    ownership: Ownership::manual(),
                }
            };
        // Assign ids to events/accesses where needed.
        let mut next_event = self
            .runnables
            .iter()
            .flat_map(|item| item.events.iter().map(|event| event.id.get()))
            .max()
            .unwrap_or(0)
            + 1;
        for event in &mut runnable.events {
            if event.id.get() == 0 {
                event.id = RunnableEventId(next_event);
                next_event += 1;
            }
        }
        let mut next_access = self
            .runnables
            .iter()
            .flat_map(|item| item.data_accesses.iter().map(|access| access.id.get()))
            .max()
            .unwrap_or(0)
            + 1;
        for access in &mut runnable.data_accesses {
            if access.id.get() == 0 {
                access.id = DataAccessId(next_access);
                next_access += 1;
            }
        }
        let mut next_call = self
            .runnables
            .iter()
            .flat_map(|item| item.server_call_points.iter().map(|call| call.id.get()))
            .max()
            .unwrap_or(0)
            + 1;
        for call in &mut runnable.server_call_points {
            if call.id.get() == 0 {
                call.id = ServerCallPointId(next_call);
                next_call += 1;
            }
        }
        let mut next_parameter = self
            .runnables
            .iter()
            .flat_map(|item| item.parameter_accesses.iter().map(|access| access.id.get()))
            .max()
            .unwrap_or(0)
            + 1;
        for access in &mut runnable.parameter_accesses {
            if access.id.get() == 0 {
                access.id = ParameterAccessId(next_parameter);
                next_parameter += 1;
            }
        }
        runnable.id = target_id;
        runnable.metadata = metadata;
        self.runnables.push(runnable);
        Ok(target_id)
    }

    pub fn delete_runnable(&mut self, id: RunnableId) -> Result<(), String> {
        if self.runnable(id).is_none() {
            return Err("That runnable no longer exists.".into());
        }
        self.runnables.retain(|item| item.id != id);
        Ok(())
    }

    pub fn rename_runnable(&mut self, id: RunnableId, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A runnable needs a name.".into());
        }
        let Some(current) = self.runnable(id).cloned() else {
            return Err("That runnable no longer exists.".into());
        };
        if self.runnables.iter().any(|item| {
            item.id != id
                && item.component == current.component
                && item.name.eq_ignore_ascii_case(name)
        }) {
            return Err(format!("Runnable {name} already exists on this component."));
        }
        if let Some(item) = self.runnable_mut(id) {
            item.name = name.to_string();
        }
        Ok(())
    }

    pub fn save_per_instance_memory(
        &mut self,
        id: Option<PerInstanceMemoryId>,
        mut memory: PerInstanceMemory,
    ) -> Result<PerInstanceMemoryId, String> {
        if memory.name.trim().is_empty() {
            return Err("A per-instance memory needs a name.".into());
        }
        memory.name = memory.name.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_per_instance_memory_id());
        if self.per_instance_memories.iter().any(|item| {
            item.id != target_id
                && item.component == memory.component
                && item.name.eq_ignore_ascii_case(&memory.name)
        }) {
            return Err(format!(
                "Per-instance memory {} already exists on this component.",
                memory.name
            ));
        }
        let metadata = if let Some(index) = self
            .per_instance_memories
            .iter()
            .position(|item| item.id == target_id)
        {
            let old = self.per_instance_memories[index].metadata.clone();
            self.per_instance_memories.remove(index);
            old
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("pim"),
                ownership: Ownership::manual(),
            }
        };
        memory.id = target_id;
        memory.metadata = metadata;
        self.per_instance_memories.push(memory);
        Ok(target_id)
    }

    pub fn delete_per_instance_memory(&mut self, id: PerInstanceMemoryId) -> Result<(), String> {
        if self.per_instance_memory(id).is_none() {
            return Err("That per-instance memory no longer exists.".into());
        }
        self.per_instance_memories.retain(|item| item.id != id);
        Ok(())
    }

    pub fn save_inter_runnable_variable(
        &mut self,
        id: Option<InterRunnableVariableId>,
        mut variable: InterRunnableVariable,
    ) -> Result<InterRunnableVariableId, String> {
        if variable.name.trim().is_empty() {
            return Err("An inter-runnable variable needs a name.".into());
        }
        variable.name = variable.name.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_inter_runnable_variable_id());
        if self.inter_runnable_variables.iter().any(|item| {
            item.id != target_id
                && item.component == variable.component
                && item.name.eq_ignore_ascii_case(&variable.name)
        }) {
            return Err(format!(
                "Inter-runnable variable {} already exists on this component.",
                variable.name
            ));
        }
        let metadata = if let Some(index) = self
            .inter_runnable_variables
            .iter()
            .position(|item| item.id == target_id)
        {
            let old = self.inter_runnable_variables[index].metadata.clone();
            self.inter_runnable_variables.remove(index);
            old
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("irv"),
                ownership: Ownership::manual(),
            }
        };
        variable.id = target_id;
        variable.metadata = metadata;
        self.inter_runnable_variables.push(variable);
        Ok(target_id)
    }

    pub fn delete_inter_runnable_variable(
        &mut self,
        id: InterRunnableVariableId,
    ) -> Result<(), String> {
        if self.inter_runnable_variable(id).is_none() {
            return Err("That inter-runnable variable no longer exists.".into());
        }
        self.inter_runnable_variables.retain(|item| item.id != id);
        Ok(())
    }

    pub fn save_bsw_service_need(
        &mut self,
        id: Option<BswServiceNeedId>,
        mut need: BswServiceNeed,
    ) -> Result<BswServiceNeedId, String> {
        if need.name.trim().is_empty() {
            return Err("A BSW service need needs a name.".into());
        }
        if need.service.trim().is_empty() {
            return Err("A BSW service need requires a service name.".into());
        }
        need.name = need.name.trim().to_string();
        need.service = need.service.trim().to_string();
        let target_id = id.unwrap_or_else(|| self.next_bsw_service_need_id());
        if self.bsw_service_needs.iter().any(|item| {
            item.id != target_id
                && item.component == need.component
                && item.name.eq_ignore_ascii_case(&need.name)
        }) {
            return Err(format!(
                "BSW service need {} already exists on this component.",
                need.name
            ));
        }
        let metadata = if let Some(index) = self
            .bsw_service_needs
            .iter()
            .position(|item| item.id == target_id)
        {
            let old = self.bsw_service_needs[index].metadata.clone();
            self.bsw_service_needs.remove(index);
            old
        } else {
            ObjectMetadata {
                stable_id: self.take_identity("bsw-need"),
                ownership: Ownership::manual(),
            }
        };
        need.id = target_id;
        need.metadata = metadata;
        self.bsw_service_needs.push(need);
        Ok(target_id)
    }

    pub fn delete_bsw_service_need(&mut self, id: BswServiceNeedId) -> Result<(), String> {
        if self.bsw_service_need(id).is_none() {
            return Err("That BSW service need no longer exists.".into());
        }
        self.bsw_service_needs.retain(|item| item.id != id);
        Ok(())
    }

    pub fn delete_for_component(&mut self, component: SwcComponentId) {
        self.runnables.retain(|item| item.component != component);
        self.per_instance_memories
            .retain(|item| item.component != component);
        self.inter_runnable_variables
            .retain(|item| item.component != component);
        self.bsw_service_needs
            .retain(|item| item.component != component);
    }

    pub fn delete_for_port(&mut self, port: SwcPortId) {
        for runnable in &mut self.runnables {
            runnable.events.retain(|event| match &event.kind {
                RunnableEventKind::DataReceived { port: p, .. }
                | RunnableEventKind::OperationInvoked { port: p, .. } => *p != port,
                RunnableEventKind::Init | RunnableEventKind::Timing { .. } => true,
            });
            runnable.data_accesses.retain(|access| access.port != port);
            runnable.server_call_points.retain(|call| call.port != port);
            runnable
                .parameter_accesses
                .retain(|access| access.port != port);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::dictionary::{
        DictionaryArgumentDirection, DictionaryInterface, DictionaryInterfaceKind,
        DictionaryOperation,
    };
    use crate::model::software::SwcPortOwner;

    #[test]
    fn runnable_events_and_data_access_validate_and_roundtrip() {
        let mut dictionary = DictionaryState::default();
        let mut software = SoftwareState::default();
        let sr = dictionary
            .save_interface(
                None,
                DictionaryInterface {
                    id: DictionaryInterfaceId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("sr"),
                        ownership: Ownership::manual(),
                    },
                    name: "SpeedIf".into(),
                    package: "/DataDictionary/Interfaces".into(),
                    kind: DictionaryInterfaceKind::SenderReceiver,
                    description: None,
                    elements: vec![crate::model::dictionary::DictionaryElement {
                        id: DictionaryElementId(0),
                        name: "Speed".into(),
                        ty: None,
                        description: None,
                    }],
                    operations: vec![],
                },
            )
            .expect("sr");
        let cs = dictionary
            .save_interface(
                None,
                DictionaryInterface {
                    id: DictionaryInterfaceId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("cs"),
                        ownership: Ownership::manual(),
                    },
                    name: "SpeedService".into(),
                    package: "/DataDictionary/Interfaces".into(),
                    kind: DictionaryInterfaceKind::ClientServer,
                    description: None,
                    elements: vec![],
                    operations: vec![DictionaryOperation {
                        name: "GetSpeed".into(),
                        return_type: None,
                        arguments: vec![crate::model::dictionary::DictionaryArgument {
                            name: "Request".into(),
                            direction: DictionaryArgumentDirection::In,
                            ty: None,
                        }],
                        description: None,
                    }],
                },
            )
            .expect("cs");
        let component = software
            .save_component(
                None,
                crate::model::software::SwcComponent {
                    id: SwcComponentId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("c"),
                        ownership: Ownership::manual(),
                    },
                    name: "Controller".into(),
                    package: "/SoftwareComponents".into(),
                    kind: crate::model::software::SwcKind::Application,
                    description: None,
                },
            )
            .expect("component");
        let r_port = software
            .save_port(
                None,
                &dictionary,
                crate::model::software::SwcPort {
                    id: SwcPortId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("rp"),
                        ownership: Ownership::manual(),
                    },
                    owner: SwcPortOwner::Component(component),
                    name: "SpeedIn".into(),
                    direction: SwcPortDirection::Require,
                    interface: Some(sr),
                    description: None,
                    com_spec: Default::default(),
                },
            )
            .expect("r port");
        let p_port = software
            .save_port(
                None,
                &dictionary,
                crate::model::software::SwcPort {
                    id: SwcPortId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("pp"),
                        ownership: Ownership::manual(),
                    },
                    owner: SwcPortOwner::Component(component),
                    name: "ServiceOut".into(),
                    direction: SwcPortDirection::Provide,
                    interface: Some(cs),
                    description: None,
                    com_spec: Default::default(),
                },
            )
            .expect("p port");
        let sender_port = software
            .save_port(
                None,
                &dictionary,
                crate::model::software::SwcPort {
                    id: SwcPortId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("sp"),
                        ownership: Ownership::manual(),
                    },
                    owner: SwcPortOwner::Component(component),
                    name: "SpeedOut".into(),
                    direction: SwcPortDirection::Provide,
                    interface: Some(sr),
                    description: None,
                    com_spec: Default::default(),
                },
            )
            .expect("sender port");
        let mut behavior = BehaviorState::default();
        let id = behavior
            .save_runnable(
                None,
                RunnableEntity {
                    id: RunnableId(0),
                    metadata: ObjectMetadata {
                        stable_id: StableId::new("r"),
                        ownership: Ownership::manual(),
                    },
                    component,
                    name: "SpeedRunnable".into(),
                    description: None,
                    events: vec![
                        RunnableEvent {
                            id: RunnableEventId(0),
                            name: "Init".into(),
                            kind: RunnableEventKind::Init,
                        },
                        RunnableEvent {
                            id: RunnableEventId(0),
                            name: "Cyclic".into(),
                            kind: RunnableEventKind::Timing { period_ms: 10.0 },
                        },
                        RunnableEvent {
                            id: RunnableEventId(0),
                            name: "SpeedUpdated".into(),
                            kind: RunnableEventKind::DataReceived {
                                port: r_port,
                                data_element: Some("Speed".into()),
                            },
                        },
                        RunnableEvent {
                            id: RunnableEventId(0),
                            name: "GetSpeedCalled".into(),
                            kind: RunnableEventKind::OperationInvoked {
                                port: p_port,
                                operation: Some("GetSpeed".into()),
                            },
                        },
                    ],
                    server_call_points: vec![],

                    parameter_accesses: vec![],

                    data_accesses: vec![
                        RunnableDataAccess {
                            id: DataAccessId(0),
                            name: "ReadSpeed".into(),
                            kind: DataAccessKind::Receive,
                            port: r_port,
                            data_element: Some("Speed".into()),
                        },
                        RunnableDataAccess {
                            id: DataAccessId(0),
                            name: "WriteSpeed".into(),
                            kind: DataAccessKind::Send,
                            port: sender_port,
                            data_element: Some("Speed".into()),
                        },
                    ],
                },
            )
            .expect("runnable");
        assert!(behavior.validate(&dictionary, &software).is_empty());
        let text = serde_json::to_string(&behavior).expect("serialize");
        let back: BehaviorState = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back, behavior);
        assert_eq!(back.runnable(id).expect("runnable").events.len(), 4);
        let mut bad = back.clone();
        bad.runnable_mut(id)
            .expect("runnable")
            .events
            .push(RunnableEvent {
                id: RunnableEventId(0),
                name: "BadTiming".into(),
                kind: RunnableEventKind::Timing { period_ms: 0.0 },
            });
        assert!(!bad.validate(&dictionary, &software).is_empty());

        let mut wrong_direction = back.clone();
        wrong_direction
            .runnable_mut(id)
            .expect("runnable")
            .data_accesses[0]
            .port = p_port;
        assert!(
            wrong_direction
                .validate(&dictionary, &software)
                .iter()
                .any(|issue| issue.contains("needs an R port"))
        );

        let mut cleaned = back.clone();
        cleaned.delete_for_port(r_port);
        let runnable = cleaned.runnable(id).expect("runnable");
        assert_eq!(runnable.events.len(), 3);
        assert_eq!(runnable.data_accesses.len(), 1);
        assert!(cleaned.validate(&dictionary, &software).is_empty());
    }

    #[test]
    fn server_calls_parameters_memories_and_service_needs_validate_and_cascade() {
        let project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        let behavior = &project.domains.behavior;
        assert!(
            behavior
                .validate(&project.domains.dictionary, &project.domains.software)
                .is_empty()
        );
        assert_eq!(behavior.per_instance_memories.len(), 1);
        assert_eq!(behavior.inter_runnable_variables.len(), 1);
        assert_eq!(behavior.bsw_service_needs.len(), 1);

        let mut bad = behavior.clone();
        let speed = bad
            .runnables
            .iter()
            .position(|runnable| runnable.name == "SpeedRunnable")
            .expect("SpeedRunnable");
        bad.runnables[speed].server_call_points[0].timeout_ms = Some(0.0);
        bad.runnables[speed].parameter_accesses[0].data_element = Some("MissingElement".into());
        let issues = bad.validate(&project.domains.dictionary, &project.domains.software);
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("positive timeout"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("missing interface element MissingElement"))
        );

        let mut duplicate = behavior.clone();
        let existing = duplicate.per_instance_memories[0].clone();
        assert!(duplicate.save_per_instance_memory(None, existing).is_err());
        let mut cleaned = behavior.clone();
        cleaned.delete_for_port(crate::model::SwcPortId(2));
        assert!(
            cleaned
                .runnables
                .iter()
                .all(|runnable| runnable.server_call_points.is_empty())
        );
        cleaned.delete_for_port(crate::model::SwcPortId(12));
        assert!(
            cleaned
                .runnables
                .iter()
                .all(|runnable| runnable.parameter_accesses.is_empty())
        );
        cleaned.delete_for_component(crate::model::SwcComponentId(1));
        assert!(
            cleaned
                .runnables
                .iter()
                .all(|runnable| runnable.component == crate::model::SwcComponentId(4))
        );
        assert!(cleaned.per_instance_memories.is_empty());
        assert!(cleaned.inter_runnable_variables.is_empty());
        assert!(cleaned.bsw_service_needs.is_empty());
        let _ = DataAccessKind::Write;
    }
}
