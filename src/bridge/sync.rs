//! Compare a MATLAB model snapshot with the SWC design exported to ARXML.
//!
//! MATLAB reads the model through official APIs; Rust owns the AUTOSAR design
//! parse and produces a deterministic, reviewable change list.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::protocol::{BridgeResponse, BridgeStatus};
use crate::model::ProjectDomains;
use crate::model::behavior::{BehaviorState, RunnableEventKind};
use crate::model::dictionary::DictionaryState;
use crate::model::software::{SwcComponent, SwcPortDirection};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelSnapshot {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub model_path: String,
    #[serde(default)]
    pub component_path: String,
    #[serde(default)]
    pub ports: Vec<ModelPort>,
    #[serde(default)]
    pub runnables: Vec<ModelRunnable>,
    #[serde(default)]
    pub events: Vec<ModelEvent>,
    #[serde(default)]
    pub data_accesses: Vec<ModelDataAccess>,
    #[serde(default)]
    pub mappings: Vec<ModelMapping>,
    #[serde(default)]
    pub validation: Vec<ModelValidation>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelPort {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub direction: String,
    #[serde(default)]
    pub interface: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelRunnable {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub symbol: String,
    #[serde(default)]
    pub can_be_invoked_concurrently: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelEvent {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub start_on_event: String,
    #[serde(default)]
    pub period: f64,
    #[serde(default)]
    pub trigger: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelDataAccess {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelMapping {
    #[serde(default)]
    pub simulink_port: String,
    #[serde(default)]
    pub ar_port: String,
    #[serde(default)]
    pub direction: String,
    #[serde(default)]
    pub data_element: String,
    #[serde(default)]
    pub access_mode: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelValidation {
    #[serde(default)]
    pub severity: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewChange {
    /// Stable id used by selective apply commands (`--select` / `--keep-model`).
    #[serde(default)]
    pub id: String,
    pub kind: String,
    pub area: String,
    pub path: String,
    pub detail: String,
    /// A destructive change that may discard manual work in the model.
    #[serde(default)]
    pub conflict: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreviewSummary {
    pub component_path: String,
    pub preview_token: String,
    pub changes: Vec<PreviewChange>,
    pub requires_review: bool,
    #[serde(default)]
    pub conflicts: usize,
    pub model_state: ModelSnapshot,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

pub fn change_id(kind: &str, area: &str, path: &str) -> String {
    let text = format!("{area}|{kind}|{path}");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("chg-{:08x}", hash as u32)
}

pub fn preview_from_response(
    arxml_path: &Path,
    response: &BridgeResponse,
) -> Result<PreviewSummary, String> {
    if response.status != BridgeStatus::Ok && response.status != BridgeStatus::NeedsReview {
        return Err(response
            .diagnostics
            .first()
            .map(|diagnostic| diagnostic.message.clone())
            .unwrap_or_else(|| "The MATLAB Bridge preview did not succeed.".into()));
    }
    let payload = response
        .payload
        .as_ref()
        .ok_or_else(|| "The MATLAB Bridge preview returned no payload.".to_string())?;
    let token = payload
        .get("preview_token")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "The MATLAB Bridge preview returned no preview token.".to_string())?;
    let state_value = payload
        .get("model_state")
        .cloned()
        .ok_or_else(|| "The MATLAB Bridge preview returned no model state.".to_string())?;
    let snapshot: ModelSnapshot = serde_json::from_value(state_value)
        .map_err(|error| format!("The MATLAB model state could not be decoded: {error}"))?;
    let name = arxml_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "design.arxml".into());
    let text = std::fs::read_to_string(arxml_path)
        .map_err(|error| format!("Could not read {}: {error}", arxml_path.display()))?;
    let domains = crate::arxml::domains::parse_entries(&[(name, text)]);
    let changes = compute_changes(&domains, &snapshot)?;
    let conflicts = changes.iter().filter(|change| change.conflict).count();
    let requires_review = conflicts > 0
        || snapshot
            .validation
            .iter()
            .any(|entry| entry.severity.eq_ignore_ascii_case("error"));
    let component_path = snapshot.component_path.clone();
    Ok(PreviewSummary {
        component_path,
        preview_token: token.to_string(),
        changes,
        requires_review,
        conflicts,
        model_state: snapshot,
        note: None,
    })
}

pub fn compute_changes(
    domains: &ProjectDomains,
    snapshot: &ModelSnapshot,
) -> Result<Vec<PreviewChange>, String> {
    let component = select_component(&domains.dictionary, &domains.software.components, snapshot)?;
    let mut changes = vec![];
    compare_ports(domains, component, snapshot, &mut changes);
    compare_runnables(
        &domains.behavior,
        &domains.dictionary,
        &domains.software,
        component,
        snapshot,
        &mut changes,
    );
    compare_data_accesses(&domains.behavior, component, snapshot, &mut changes);
    Ok(changes)
}

fn select_component<'a>(
    dictionary: &DictionaryState,
    components: &'a [SwcComponent],
    snapshot: &ModelSnapshot,
) -> Result<&'a SwcComponent, String> {
    let _ = dictionary;
    let wanted = snapshot
        .component_path
        .rsplit('/')
        .next()
        .unwrap_or_default();
    if !wanted.is_empty() {
        if let Some(component) = components
            .iter()
            .find(|component| component.name.eq_ignore_ascii_case(wanted))
        {
            return Ok(component);
        }
    }
    if components.len() == 1 {
        return Ok(&components[0]);
    }
    Err(format!(
        "Model component '{}' was not found in the ARXML design.",
        snapshot.component_path
    ))
}

fn push_change(
    changes: &mut Vec<PreviewChange>,
    kind: &str,
    area: &str,
    path: impl Into<String>,
    detail: impl Into<String>,
) {
    let path = path.into();
    let conflict = kind == "removed";
    changes.push(PreviewChange {
        id: change_id(kind, area, &path),
        kind: kind.to_string(),
        area: area.to_string(),
        path,
        detail: detail.into(),
        conflict,
        conflict_reason: conflict.then(|| {
            "The model has an object the design does not contain; applying this change removes it from the model."
                .to_string()
        }),
    });
}

fn direction_label(direction: SwcPortDirection) -> &'static str {
    match direction {
        SwcPortDirection::Provide => "Provide",
        SwcPortDirection::Require => "Require",
        SwcPortDirection::ProvideRequire => "ProvideRequire",
    }
}

fn compare_ports(
    domains: &ProjectDomains,
    component: &SwcComponent,
    snapshot: &ModelSnapshot,
    changes: &mut Vec<PreviewChange>,
) {
    let component_path = if snapshot.component_path.is_empty() {
        format!("/SoftwareComponents/{}", component.name)
    } else {
        snapshot.component_path.clone()
    };
    let expected: Vec<_> = domains.software.ports_of(component.id);
    for port in &expected {
        let path = format!("{component_path}/{}", port.name);
        let interface = port
            .interface
            .and_then(|id| domains.dictionary.interface(id))
            .map(|interface| interface.name.as_str())
            .unwrap_or("");
        let Some(actual) = snapshot.ports.iter().find(|item| item.name == port.name) else {
            push_change(
                changes,
                "added",
                "port",
                path,
                format!(
                    "{} port on interface {}",
                    direction_label(port.direction),
                    if interface.is_empty() {
                        "—"
                    } else {
                        interface
                    }
                ),
            );
            continue;
        };
        let mut differences = vec![];
        if !actual
            .direction
            .eq_ignore_ascii_case(direction_label(port.direction))
        {
            differences.push(format!(
                "direction {} → {}",
                actual.direction,
                direction_label(port.direction)
            ));
        }
        if !actual.interface.eq_ignore_ascii_case(interface)
            && !(actual.interface.is_empty() && interface.is_empty())
        {
            differences.push(format!(
                "interface {} → {}",
                if actual.interface.is_empty() {
                    "—"
                } else {
                    actual.interface.as_str()
                },
                if interface.is_empty() {
                    "—"
                } else {
                    interface
                }
            ));
        }
        if !differences.is_empty() {
            push_change(changes, "changed", "port", path, differences.join("; "));
        }
    }
    for port in &snapshot.ports {
        if !expected.iter().any(|item| item.name == port.name) {
            push_change(
                changes,
                "removed",
                "port",
                if port.path.is_empty() {
                    format!("{component_path}/{}", port.name)
                } else {
                    port.path.clone()
                },
                format!("Model port {} is not in the design.", port.name),
            );
        }
    }
}

fn compare_runnables(
    behavior: &BehaviorState,
    dictionary: &DictionaryState,
    software: &crate::model::software::SoftwareState,
    component: &SwcComponent,
    snapshot: &ModelSnapshot,
    changes: &mut Vec<PreviewChange>,
) {
    let component_path = if snapshot.component_path.is_empty() {
        format!("/SoftwareComponents/{}", component.name)
    } else {
        snapshot.component_path.clone()
    };
    let runnables = behavior.runnables_of(component.id);
    for runnable in &runnables {
        if !snapshot
            .runnables
            .iter()
            .any(|item| item.name == runnable.name)
        {
            push_change(
                changes,
                "added",
                "runnable",
                format!(
                    "{component_path}/{}Behavior/{}",
                    component.name, runnable.name
                ),
                format!(
                    "Runnable {} with {} event(s)",
                    runnable.name,
                    runnable.events.len()
                ),
            );
        }
        for event in &runnable.events {
            let path = format!("{component_path}/{}Behavior/{}", component.name, event.name);
            let Some(actual) = snapshot.events.iter().find(|item| item.name == event.name) else {
                push_change(
                    changes,
                    "added",
                    "event",
                    path,
                    format!("{} for runnable {}", event.kind.label(), runnable.name),
                );
                continue;
            };
            let mut differences = vec![];
            let expected_kind = match &event.kind {
                RunnableEventKind::Init => "Init",
                RunnableEventKind::Timing { .. } => "Timing",
                RunnableEventKind::DataReceived { .. } => "DataReceived",
                RunnableEventKind::OperationInvoked { .. } => "OperationInvoked",
            };
            if !actual.kind.eq_ignore_ascii_case(expected_kind) {
                differences.push(format!("kind {} → {expected_kind}", actual.kind));
            }
            if !actual.start_on_event.eq_ignore_ascii_case(&runnable.name) {
                differences.push(format!(
                    "runnable {} → {}",
                    if actual.start_on_event.is_empty() {
                        "—"
                    } else {
                        actual.start_on_event.as_str()
                    },
                    runnable.name
                ));
            }
            if let RunnableEventKind::Timing { period_ms } = &event.kind {
                let expected_period = period_ms / 1000.0;
                if (actual.period - expected_period).abs() > 1.0e-9 {
                    differences.push(format!("period {} s → {expected_period} s", actual.period));
                }
            }
            if let Some(expected_trigger) = event_trigger(dictionary, software, component, event) {
                if !actual.trigger.eq_ignore_ascii_case(&expected_trigger) {
                    differences.push(format!(
                        "trigger {} → {}",
                        if actual.trigger.is_empty() {
                            "—"
                        } else {
                            actual.trigger.as_str()
                        },
                        expected_trigger
                    ));
                }
            }
            if !differences.is_empty() {
                push_change(changes, "changed", "event", path, differences.join("; "));
            }
        }
    }
    let generated_init = format!("{}_Init", component.name);
    for runnable in &snapshot.runnables {
        if runnable.name.eq_ignore_ascii_case(&generated_init) {
            // Simulink creates an initialization wrapper runnable for InitEvent.
            continue;
        }
        if !runnables.iter().any(|item| item.name == runnable.name) {
            push_change(
                changes,
                "removed",
                "runnable",
                runnable.path.clone(),
                format!("Model runnable {} is not in the design.", runnable.name),
            );
        }
    }
    for event in &snapshot.events {
        let expected = runnables
            .iter()
            .flat_map(|runnable| runnable.events.iter())
            .any(|item| item.name == event.name);
        if !expected {
            push_change(
                changes,
                "removed",
                "event",
                event.path.clone(),
                format!("Model event {} is not in the design.", event.name),
            );
        }
    }
}

fn event_trigger(
    dictionary: &DictionaryState,
    software: &crate::model::software::SoftwareState,
    component: &SwcComponent,
    event: &crate::model::behavior::RunnableEvent,
) -> Option<String> {
    let _ = (dictionary, component);
    match &event.kind {
        RunnableEventKind::DataReceived {
            port, data_element, ..
        } => {
            let port = software.port(*port)?;
            let element = data_element.clone()?;
            Some(format!("{}.{element}", port.name))
        }
        RunnableEventKind::OperationInvoked { port, operation } => {
            let port = software.port(*port)?;
            let operation = operation.clone()?;
            Some(format!("{}.{operation}", port.name))
        }
        RunnableEventKind::Init | RunnableEventKind::Timing { .. } => None,
    }
}

fn compare_data_accesses(
    behavior: &BehaviorState,
    component: &SwcComponent,
    snapshot: &ModelSnapshot,
    changes: &mut Vec<PreviewChange>,
) {
    let component_path = if snapshot.component_path.is_empty() {
        format!("/SoftwareComponents/{}", component.name)
    } else {
        snapshot.component_path.clone()
    };
    for runnable in behavior.runnables_of(component.id) {
        for access in &runnable.data_accesses {
            let path = format!(
                "{component_path}/{}Behavior/{}/{}",
                component.name, runnable.name, access.name
            );
            if !snapshot
                .data_accesses
                .iter()
                .any(|item| item.name == access.name)
            {
                push_change(
                    changes,
                    "added",
                    "data_access",
                    path,
                    format!("{} data access {}", access.kind.label(), access.name),
                );
            }
        }
    }
    let expected: Vec<String> = behavior
        .runnables_of(component.id)
        .iter()
        .flat_map(|runnable| {
            runnable
                .data_accesses
                .iter()
                .map(|access| access.name.clone())
        })
        .collect();
    for access in &snapshot.data_accesses {
        if !expected.iter().any(|name| name == &access.name) {
            push_change(
                changes,
                "removed",
                "data_access",
                access.path.clone(),
                format!("Model data access {} is not in the design.", access.name),
            );
        }
    }
}

/// Build a selective-update ARXML document for MATLAB.
///
/// Selected change ids keep the design value; every other change is reverted
/// to the current model snapshot, so the full `updateModel` call only changes
/// the selected items. Conflicts are `removed` changes (model objects absent
/// from the design); leaving one unselected keeps the model object instead of
/// deleting it.
pub fn selective_arxml(
    arxml_path: &Path,
    snapshot: &ModelSnapshot,
    selected: &std::collections::BTreeSet<String>,
) -> Result<String, String> {
    let name = arxml_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "design.arxml".into());
    let text = std::fs::read_to_string(arxml_path)
        .map_err(|error| format!("Could not read {}: {error}", arxml_path.display()))?;
    let imported = crate::import::parse_entries(&[(name, text)])?;
    let mut project = crate::model::Project::default();
    project.schema = if imported.schema.contains("AUTOSAR_00052") {
        crate::model::SchemaVersion::R23_11
    } else if imported.schema.contains("AUTOSAR_00044") {
        crate::model::SchemaVersion::R4_3_1
    } else {
        crate::model::SchemaVersion::R21_11
    };
    project.comm = imported.comm;
    project.domains = imported.domains;
    let changes = compute_changes(&project.domains, snapshot)?;
    let known: std::collections::BTreeSet<&str> =
        changes.iter().map(|change| change.id.as_str()).collect();
    for id in selected {
        if !known.contains(id.as_str()) {
            return Err(format!("Unknown MATLAB change id '{id}'."));
        }
    }
    let component = select_component(
        &project.domains.dictionary,
        &project.domains.software.components,
        snapshot,
    )?
    .id;
    for change in &changes {
        if selected.contains(&change.id) {
            continue;
        }
        keep_model_change(&mut project, component, snapshot, change)?;
    }
    let (text, report) = crate::domain_export::arxml_fragment(&project, false);
    if report.blocked() || text.is_empty() {
        return Err(format!(
            "Could not generate selective MATLAB ARXML: {}",
            report.headline()
        ));
    }
    Ok(text)
}

fn change_tail(change: &PreviewChange) -> &str {
    change.path.rsplit('/').next().unwrap_or("")
}

fn parse_port_direction(value: &str) -> Result<SwcPortDirection, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "provide" => Ok(SwcPortDirection::Provide),
        "require" => Ok(SwcPortDirection::Require),
        "providerequire" => Ok(SwcPortDirection::ProvideRequire),
        other => Err(format!("Unknown model port direction '{other}'.")),
    }
}

fn lookup_interface(
    dictionary: &DictionaryState,
    name: &str,
) -> Result<Option<crate::model::DictionaryInterfaceId>, String> {
    if name.trim().is_empty() {
        return Ok(None);
    }
    dictionary
        .interfaces
        .iter()
        .find(|interface| interface.name.eq_ignore_ascii_case(name.trim()))
        .map(|interface| Some(interface.id))
        .ok_or_else(|| {
            format!(
                "Cannot keep model interface '{name}' because it is not in the design dictionary; select the conflict to apply the design instead."
            )
        })
}

fn keep_model_change(
    project: &mut crate::model::Project,
    component: crate::model::SwcComponentId,
    snapshot: &ModelSnapshot,
    change: &PreviewChange,
) -> Result<(), String> {
    let name = change_tail(change).to_string();
    match change.area.as_str() {
        "port" => match change.kind.as_str() {
            "added" => {
                let port = project
                    .domains
                    .software
                    .ports
                    .iter()
                    .find(|port| {
                        port.component() == Some(component) && port.name.eq_ignore_ascii_case(&name)
                    })
                    .map(|port| port.id);
                if let Some(port) = port {
                    project.domains.software.delete_port(port)?;
                    project.domains.mapping.delete_for_port(port);
                }
                Ok(())
            }
            "changed" => {
                let actual = snapshot
                    .ports
                    .iter()
                    .find(|port| port.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| format!("Model port {name} is missing from the snapshot."))?;
                let direction = parse_port_direction(&actual.direction)?;
                let interface = lookup_interface(&project.domains.dictionary, &actual.interface)?;
                let port = project
                    .domains
                    .software
                    .ports
                    .iter_mut()
                    .find(|port| {
                        port.component() == Some(component) && port.name.eq_ignore_ascii_case(&name)
                    })
                    .ok_or_else(|| format!("Design port {name} was not found."))?;
                port.direction = direction;
                port.interface = interface;
                Ok(())
            }
            "removed" => {
                let exists = project.domains.software.ports.iter().any(|port| {
                    port.component() == Some(component) && port.name.eq_ignore_ascii_case(&name)
                });
                if exists {
                    return Ok(());
                }
                let actual = snapshot
                    .ports
                    .iter()
                    .find(|port| port.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| format!("Model port {name} is missing from the snapshot."))?;
                let direction = parse_port_direction(&actual.direction)?;
                let interface = lookup_interface(&project.domains.dictionary, &actual.interface)?;
                let id = project.domains.software.next_port_id();
                let metadata = crate::model::ownership::ObjectMetadata {
                    stable_id: project.domains.software.take_identity("sw-port"),
                    ownership: crate::model::ownership::Ownership::external_sync(
                        "matlab-bridge",
                        "",
                    ),
                };
                project
                    .domains
                    .software
                    .ports
                    .push(crate::model::software::SwcPort {
                        id,
                        metadata,
                        owner: crate::model::software::SwcPortOwner::Component(component),
                        name: actual.name.clone(),
                        direction,
                        interface,
                        description: None,
                        com_spec: crate::model::software::SwcPortComSpec::default(),
                    });
                Ok(())
            }
            _ => Ok(()),
        },
        "runnable" => match change.kind.as_str() {
            "added" => {
                let runnable = project
                    .domains
                    .behavior
                    .runnables
                    .iter()
                    .find(|runnable| {
                        runnable.component == component && runnable.name.eq_ignore_ascii_case(&name)
                    })
                    .map(|runnable| runnable.id);
                if let Some(runnable) = runnable {
                    project.domains.behavior.delete_runnable(runnable)?;
                }
                Ok(())
            }
            "removed" => {
                let exists = project.domains.behavior.runnables.iter().any(|runnable| {
                    runnable.component == component && runnable.name.eq_ignore_ascii_case(&name)
                });
                if exists {
                    return Ok(());
                }
                let actual = snapshot
                    .runnables
                    .iter()
                    .find(|runnable| runnable.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| {
                        format!("Model runnable {name} is missing from the snapshot.")
                    })?;
                let id = project.domains.behavior.next_runnable_id();
                let metadata = crate::model::ownership::ObjectMetadata {
                    stable_id: project.domains.behavior.take_identity("runnable"),
                    ownership: crate::model::ownership::Ownership::external_sync(
                        "matlab-bridge",
                        "",
                    ),
                };
                project
                    .domains
                    .behavior
                    .runnables
                    .push(crate::model::behavior::RunnableEntity {
                        id,
                        metadata,
                        component,
                        name: actual.name.clone(),
                        description: None,
                        events: vec![],
                        data_accesses: vec![],
                        server_call_points: vec![],
                        parameter_accesses: vec![],
                    });
                Ok(())
            }
            _ => Ok(()),
        },
        "event" => match change.kind.as_str() {
            "added" => {
                for runnable in &mut project.domains.behavior.runnables {
                    if runnable.component == component {
                        runnable
                            .events
                            .retain(|event| !event.name.eq_ignore_ascii_case(&name));
                    }
                }
                Ok(())
            }
            "changed" => {
                let actual = snapshot
                    .events
                    .iter()
                    .find(|event| event.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| format!("Model event {name} is missing from the snapshot."))?;
                let kind = model_event_kind(project, component, actual)?;
                let mut found = false;
                for runnable in &mut project.domains.behavior.runnables {
                    if runnable.component != component {
                        continue;
                    }
                    if let Some(event) = runnable
                        .events
                        .iter_mut()
                        .find(|event| event.name.eq_ignore_ascii_case(&name))
                    {
                        event.kind = kind.clone();
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Err(format!("Design event {name} was not found."));
                }
                Ok(())
            }
            "removed" => {
                let actual = snapshot
                    .events
                    .iter()
                    .find(|event| event.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| format!("Model event {name} is missing from the snapshot."))?;
                let kind = model_event_kind(project, component, actual)?;
                let target_runnable = if !actual.start_on_event.is_empty() {
                    project
                        .domains
                        .behavior
                        .runnables
                        .iter()
                        .find(|runnable| {
                            runnable.component == component
                                && runnable
                                    .name
                                    .eq_ignore_ascii_case(actual.start_on_event.trim())
                        })
                        .map(|runnable| runnable.id)
                } else {
                    None
                };
                let target = target_runnable
                    .or_else(|| {
                        project
                            .domains
                            .behavior
                            .runnables
                            .iter()
                            .find(|runnable| runnable.component == component)
                            .map(|runnable| runnable.id)
                    })
                    .ok_or_else(|| {
                        format!("Cannot keep model event {name}: its runnable is missing.")
                    })?;
                let runnable = project
                    .domains
                    .behavior
                    .runnable_mut(target)
                    .ok_or_else(|| "Target runnable disappeared.".to_string())?;
                if runnable
                    .events
                    .iter()
                    .any(|event| event.name.eq_ignore_ascii_case(&name))
                {
                    return Ok(());
                }
                let next = runnable
                    .events
                    .iter()
                    .map(|event| event.id.get())
                    .max()
                    .unwrap_or(0)
                    + 1;
                runnable.events.push(crate::model::behavior::RunnableEvent {
                    id: crate::model::RunnableEventId(next),
                    name: actual.name.clone(),
                    kind,
                });
                Ok(())
            }
            _ => Ok(()),
        },
        "data_access" => match change.kind.as_str() {
            "added" => {
                for runnable in &mut project.domains.behavior.runnables {
                    if runnable.component == component {
                        runnable
                            .data_accesses
                            .retain(|access| !access.name.eq_ignore_ascii_case(&name));
                    }
                }
                Ok(())
            }
            "removed" => Err(format!(
                "Cannot reconstruct model-only DataAccess {name} from the snapshot; select this conflict to apply the design removal or edit the model first."
            )),
            _ => Ok(()),
        },
        "mapping" => Ok(()),
        other => Err(format!("Unsupported selective sync area '{other}'.")),
    }
}

fn model_event_kind(
    project: &crate::model::Project,
    component: crate::model::SwcComponentId,
    actual: &ModelEvent,
) -> Result<RunnableEventKind, String> {
    match actual.kind.to_ascii_lowercase().as_str() {
        "init" => Ok(RunnableEventKind::Init),
        "timing" | "periodic" => Ok(RunnableEventKind::Timing {
            period_ms: actual.period * 1000.0,
        }),
        "datareceived" | "data_received" => {
            let (port_name, element) = split_trigger(&actual.trigger);
            let port = find_component_port(project, component, &port_name)?;
            Ok(RunnableEventKind::DataReceived {
                port,
                data_element: element,
            })
        }
        "operationinvoked" | "operation_invoked" => {
            let (port_name, operation) = split_trigger(&actual.trigger);
            let port = find_component_port(project, component, &port_name)?;
            Ok(RunnableEventKind::OperationInvoked { port, operation })
        }
        other => Err(format!("Unknown model event kind '{other}'.")),
    }
}

fn split_trigger(trigger: &str) -> (String, Option<String>) {
    let trigger = trigger.trim();
    match trigger.split_once('.') {
        Some((port, rest)) => (
            port.trim().to_string(),
            (!rest.trim().is_empty()).then(|| rest.trim().to_string()),
        ),
        None => (trigger.to_string(), None),
    }
}

fn find_component_port(
    project: &crate::model::Project,
    component: crate::model::SwcComponentId,
    port_name: &str,
) -> Result<crate::model::SwcPortId, String> {
    project
        .domains
        .software
        .ports
        .iter()
        .find(|port| {
            port.component() == Some(component) && port.name.eq_ignore_ascii_case(port_name.trim())
        })
        .map(|port| port.id)
        .ok_or_else(|| {
            format!(
                "Model event refers to port '{port_name}', which is not in the design component."
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::protocol::{
        BridgeDiagnostic, BridgeResponse, BridgeSeverity, BridgeStatus, PROTOCOL_VERSION,
    };
    use crate::model::SchemaVersion;

    fn sample_snapshot() -> ModelSnapshot {
        ModelSnapshot {
            model: "Controller".into(),
            model_path: "Controller.slx".into(),
            component_path: "/SoftwareComponents/Controller".into(),
            ports: vec![
                ModelPort {
                    name: "SpeedOut".into(),
                    path: "/SoftwareComponents/Controller/SpeedOut".into(),
                    direction: "Provide".into(),
                    interface: "SpeedInterface".into(),
                },
                ModelPort {
                    name: "ServiceClient".into(),
                    path: "/SoftwareComponents/Controller/ServiceClient".into(),
                    direction: "Require".into(),
                    interface: "SpeedService".into(),
                },
                ModelPort {
                    name: "ModePort".into(),
                    path: "/SoftwareComponents/Controller/ModePort".into(),
                    direction: "ProvideRequire".into(),
                    interface: "SpeedInterface".into(),
                },
                ModelPort {
                    name: "ServiceServer".into(),
                    path: "/SoftwareComponents/Controller/ServiceServer".into(),
                    direction: "Provide".into(),
                    interface: "SpeedService".into(),
                },
                ModelPort {
                    name: "SpeedIn".into(),
                    path: "/SoftwareComponents/Controller/SpeedIn".into(),
                    direction: "Require".into(),
                    interface: "SpeedInterface".into(),
                },
            ],
            runnables: vec![
                ModelRunnable {
                    name: "SpeedRunnable".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/SpeedRunnable".into(),
                    symbol: "SpeedRunnable".into(),
                    can_be_invoked_concurrently: false,
                },
                ModelRunnable {
                    name: "ServiceRunnable".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/ServiceRunnable".into(),
                    symbol: "ServiceRunnable".into(),
                    can_be_invoked_concurrently: false,
                },
                ModelRunnable {
                    name: "Controller_Init".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/Controller_Init".into(),
                    symbol: "Controller_Init".into(),
                    can_be_invoked_concurrently: false,
                },
            ],
            events: vec![
                ModelEvent {
                    name: "InitEvent".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/InitEvent".into(),
                    kind: "Init".into(),
                    start_on_event: "SpeedRunnable".into(),
                    period: 0.0,
                    trigger: String::new(),
                },
                ModelEvent {
                    name: "CyclicEvent".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/CyclicEvent".into(),
                    kind: "Timing".into(),
                    start_on_event: "SpeedRunnable".into(),
                    period: 0.01,
                    trigger: String::new(),
                },
                ModelEvent {
                    name: "SpeedReceived".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/SpeedReceived".into(),
                    kind: "DataReceived".into(),
                    start_on_event: "SpeedRunnable".into(),
                    period: 0.0,
                    trigger: "SpeedIn.Speed".into(),
                },
                ModelEvent {
                    name: "GetSpeedInvoked".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/GetSpeedInvoked"
                        .into(),
                    kind: "OperationInvoked".into(),
                    start_on_event: "ServiceRunnable".into(),
                    period: 0.0,
                    trigger: "ServiceServer.GetSpeed".into(),
                },
            ],
            data_accesses: vec![
                ModelDataAccess {
                    name: "ReadSpeed".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/SpeedRunnable/ReadSpeed"
                        .into(),
                    kind: "ExplicitReadByValue".into(),
                },
                ModelDataAccess {
                    name: "WriteSpeed".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/SpeedRunnable/WriteSpeed"
                        .into(),
                    kind: "ExplicitWrite".into(),
                },
                ModelDataAccess {
                    name: "ReadSpeedForService".into(),
                    path: "/SoftwareComponents/Controller/ControllerBehavior/ServiceRunnable/ReadSpeedForService"
                        .into(),
                    kind: "ImplicitRead".into(),
                },
            ],
            mappings: vec![],
            validation: vec![],
        }
    }

    #[test]
    fn matching_model_snapshot_has_no_changes() {
        let project = crate::domain_export::sample_domain_project(SchemaVersion::R21_11);
        let snapshot = sample_snapshot();
        let changes = compute_changes(&project.domains, &snapshot).expect("changes");
        assert!(changes.is_empty(), "{changes:?}");
    }

    #[test]
    fn changed_period_and_missing_event_are_reported() {
        let project = crate::domain_export::sample_domain_project(SchemaVersion::R21_11);
        let mut snapshot = sample_snapshot();
        snapshot.events[1].period = 0.02;
        snapshot
            .events
            .retain(|event| event.name != "GetSpeedInvoked");
        let changes = compute_changes(&project.domains, &snapshot).expect("changes");
        assert!(
            changes.iter().any(|change| change.area == "event"
                && change.kind == "changed"
                && change.detail.contains("period")),
            "{changes:?}"
        );
        assert!(
            changes
                .iter()
                .any(|change| change.name_matches("GetSpeedInvoked")),
            "{changes:?}"
        );
    }

    impl PreviewChange {
        fn name_matches(&self, name: &str) -> bool {
            self.path.ends_with(name) && self.kind == "added"
        }
    }

    #[test]
    fn extra_model_port_requires_review() {
        let project = crate::domain_export::sample_domain_project(SchemaVersion::R21_11);
        let mut snapshot = sample_snapshot();
        snapshot.ports.push(ModelPort {
            name: "ManualPort".into(),
            path: "/SoftwareComponents/Controller/ManualPort".into(),
            direction: "Provide".into(),
            interface: "SpeedInterface".into(),
        });
        let changes = compute_changes(&project.domains, &snapshot).expect("changes");
        assert!(
            changes.iter().any(|change| change.area == "port"
                && change.kind == "removed"
                && change.path.ends_with("ManualPort")),
            "{changes:?}"
        );
    }

    #[test]
    fn selective_arxml_keeps_unselected_model_state_and_applies_selected_changes() {
        let dir =
            std::env::temp_dir().join(format!("roxy-bridge-selective-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let arxml_path = dir.join("Controller.arxml");
        let project = crate::domain_export::sample_domain_project(SchemaVersion::R21_11);
        let (text, report) = crate::domain_export::arxml(&project);
        assert!(!report.blocked(), "{}", report.headline());
        std::fs::write(&arxml_path, text).expect("write arxml");
        let mut snapshot = sample_snapshot();
        snapshot.events[1].period = 0.02; // design 10 ms -> model 20 ms
        snapshot
            .events
            .retain(|event| event.name != "GetSpeedInvoked");
        snapshot.ports.push(ModelPort {
            name: "ManualPort".into(),
            path: "/SoftwareComponents/Controller/ManualPort".into(),
            direction: "Provide".into(),
            interface: "SpeedInterface".into(),
        });
        let changes = compute_changes(&project.domains, &snapshot).expect("changes");
        assert!(
            changes
                .iter()
                .any(|change| change.area == "port" && change.kind == "removed" && change.conflict)
        );
        let changed_event = changes
            .iter()
            .find(|change| change.area == "event" && change.kind == "changed")
            .expect("changed event")
            .id
            .clone();
        let removed_port = changes
            .iter()
            .find(|change| change.area == "port" && change.kind == "removed")
            .expect("removed port")
            .id
            .clone();
        let added_event = changes
            .iter()
            .find(|change| change.area == "event" && change.kind == "added")
            .expect("added event")
            .id
            .clone();

        let keep_all = std::collections::BTreeSet::new();
        let merged = selective_arxml(&arxml_path, &snapshot, &keep_all).expect("selective");
        let imported =
            crate::import::parse_entries(&[("selective.arxml".into(), merged)]).expect("parse");
        let controller = imported
            .domains
            .software
            .components
            .iter()
            .find(|component| component.name == "Controller")
            .expect("Controller");
        assert!(
            imported
                .domains
                .software
                .ports
                .iter()
                .any(|port| port.component() == Some(controller.id) && port.name == "ManualPort")
        );
        let cyclic = imported
            .domains
            .behavior
            .runnables
            .iter()
            .flat_map(|runnable| runnable.events.iter())
            .find(|event| event.name == "CyclicEvent")
            .expect("CyclicEvent");
        assert!(matches!(
            cyclic.kind,
            RunnableEventKind::Timing { period_ms } if (period_ms - 20.0).abs() < 1e-9
        ));
        assert!(
            !imported
                .domains
                .behavior
                .runnables
                .iter()
                .flat_map(|runnable| runnable.events.iter())
                .any(|event| event.name == "GetSpeedInvoked")
        );

        let selected: std::collections::BTreeSet<String> =
            [changed_event, removed_port, added_event]
                .into_iter()
                .collect();
        let merged = selective_arxml(&arxml_path, &snapshot, &selected).expect("selected");
        let imported =
            crate::import::parse_entries(&[("selective.arxml".into(), merged)]).expect("parse");
        let controller = imported
            .domains
            .software
            .components
            .iter()
            .find(|component| component.name == "Controller")
            .expect("Controller");
        assert!(
            !imported
                .domains
                .software
                .ports
                .iter()
                .any(|port| port.component() == Some(controller.id) && port.name == "ManualPort")
        );
        let cyclic = imported
            .domains
            .behavior
            .runnables
            .iter()
            .flat_map(|runnable| runnable.events.iter())
            .find(|event| event.name == "CyclicEvent")
            .expect("CyclicEvent");
        assert!(matches!(
            cyclic.kind,
            RunnableEventKind::Timing { period_ms } if (period_ms - 10.0).abs() < 1e-9
        ));
        assert!(
            imported
                .domains
                .behavior
                .runnables
                .iter()
                .flat_map(|runnable| runnable.events.iter())
                .any(|event| event.name == "GetSpeedInvoked")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_response_requires_payload_and_token() {
        let response = BridgeResponse {
            protocol_version: PROTOCOL_VERSION,
            request_id: "r1".into(),
            status: BridgeStatus::Failed,
            environment: None,
            diagnostics: vec![BridgeDiagnostic {
                code: "RXB-1001".into(),
                severity: BridgeSeverity::Error,
                message: "AUTOSAR Blockset missing".into(),
                object_path: None,
                suggestion: None,
            }],
            payload: None,
        };
        let error = preview_from_response(Path::new("missing.arxml"), &response)
            .expect_err("failed response");
        assert!(error.contains("AUTOSAR Blockset missing"), "{error}");
    }
}
