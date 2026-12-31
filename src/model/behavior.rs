//! SWC InternalBehavior domain: runnables, events and basic data access.
//!
//! Algorithm implementation stays in Simulink; this domain stores the AUTOSAR
//! behavioral contract and its explicit references.

use serde::{Deserialize, Serialize};

use super::dictionary::DictionaryState;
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunnableEntity {
    pub id: RunnableId,
    pub metadata: ObjectMetadata,
    pub component: SwcComponentId,
    pub name: String,
    pub description: Option<String>,
    pub events: Vec<RunnableEvent>,
    pub data_accesses: Vec<RunnableDataAccess>,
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
            "{}|{:?}|{:?}|{:?}",
            self.name, self.description, self.events, self.data_accesses
        ))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BehaviorState {
    pub runnables: Vec<RunnableEntity>,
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

    pub fn delete_for_component(&mut self, component: SwcComponentId) {
        self.runnables.retain(|item| item.component != component);
    }

    pub fn delete_for_port(&mut self, port: SwcPortId) {
        for runnable in &mut self.runnables {
            runnable.events.retain(|event| match &event.kind {
                RunnableEventKind::DataReceived { port: p, .. }
                | RunnableEventKind::OperationInvoked { port: p, .. } => *p != port,
                RunnableEventKind::Init | RunnableEventKind::Timing { .. } => true,
            });
            runnable.data_accesses.retain(|access| access.port != port);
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
}
