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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<ModelComposition>,
    #[serde(default)]
    pub parameter_accesses: Vec<ModelNamedObject>,
    #[serde(default)]
    pub per_instance_memories: Vec<ModelNamedObject>,
    #[serde(default)]
    pub service_needs: Vec<ModelNamedObject>,
    #[serde(default)]
    pub irv_accesses: Vec<ModelNamedObject>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelNamedObject {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPrototype {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub type_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelConnector {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDeployment {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub ecu: String,
    #[serde(default)]
    pub components: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelComposition {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub prototypes: Vec<ModelPrototype>,
    #[serde(default)]
    pub connectors: Vec<ModelConnector>,
    #[serde(default)]
    pub deployments: Vec<ModelDeployment>,
    #[serde(default)]
    pub system_mappings: Vec<String>,
    #[serde(default)]
    pub root: String,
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
    let imported = crate::import::parse_entries(&[(name, text)])?;
    let changes = compute_changes(&imported.domains, &snapshot)?;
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
    if let Some(composition) = &snapshot.composition {
        return compute_composition_changes(domains, snapshot, composition);
    }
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
    compare_extended_behavior(domains, component, snapshot, &mut changes);
    Ok(changes)
}

fn composition_path(composition: &crate::model::software::SwComposition) -> String {
    format!(
        "{}/{}",
        composition.package.trim_end_matches('/'),
        composition.name
    )
}

fn prototype_type_name(
    software: &crate::model::software::SoftwareState,
    prototype: &crate::model::software::SwComponentPrototype,
) -> String {
    match prototype.ty {
        crate::model::software::SwComponentTypeRef::Component(id) => software
            .component(id)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| format!("#{}", id.get())),
        crate::model::software::SwComponentTypeRef::Composition(id) => software
            .composition(id)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| format!("#{}", id.get())),
    }
}

fn select_composition<'a>(
    domains: &'a ProjectDomains,
    snapshot: &ModelSnapshot,
    composition: &ModelComposition,
) -> Result<&'a crate::model::software::SwComposition, String> {
    let wanted = if composition.name.is_empty() {
        composition
            .path
            .rsplit('/')
            .next()
            .unwrap_or(&snapshot.component_path)
            .to_string()
    } else {
        composition.name.clone()
    };
    if !wanted.is_empty()
        && let Some(found) = domains
            .software
            .compositions
            .iter()
            .find(|item| item.name.eq_ignore_ascii_case(&wanted))
    {
        return Ok(found);
    }
    if domains.software.compositions.len() == 1 {
        return Ok(&domains.software.compositions[0]);
    }
    Err(format!(
        "Composition '{wanted}' was not found in the ARXML design."
    ))
}

fn compute_composition_changes(
    domains: &ProjectDomains,
    snapshot: &ModelSnapshot,
    model_composition: &ModelComposition,
) -> Result<Vec<PreviewChange>, String> {
    let composition = select_composition(domains, snapshot, model_composition)?;
    let base = composition_path(composition);
    let mut changes = vec![];
    // Prototypes.
    for prototype in &composition.prototypes {
        let path = format!("{base}/{}", prototype.name);
        let expected_type = prototype_type_name(&domains.software, prototype);
        match model_composition
            .prototypes
            .iter()
            .find(|item| item.name.eq_ignore_ascii_case(&prototype.name))
        {
            None => push_change(
                &mut changes,
                "added",
                "prototype",
                path,
                format!("Prototype {} : {expected_type}", prototype.name),
            ),
            Some(actual) => {
                if !actual.type_name.is_empty()
                    && !actual.type_name.eq_ignore_ascii_case(&expected_type)
                {
                    push_change(
                        &mut changes,
                        "changed",
                        "prototype",
                        path,
                        format!("type {} → {expected_type}", actual.type_name),
                    );
                }
            }
        }
    }
    for prototype in &model_composition.prototypes {
        if !composition
            .prototypes
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(&prototype.name))
        {
            push_change(
                &mut changes,
                "removed",
                "prototype",
                if prototype.path.is_empty() {
                    format!("{base}/{}", prototype.name)
                } else {
                    prototype.path.clone()
                },
                format!("Model prototype {} is not in the design.", prototype.name),
            );
        }
    }
    // Connectors.
    for connector in &composition.connectors {
        let path = format!("{base}/{}", connector.name());
        let kind = match connector {
            crate::model::software::SwConnector::Assembly { .. } => "Assembly",
            crate::model::software::SwConnector::Delegation { .. } => "Delegation",
        };
        match model_composition
            .connectors
            .iter()
            .find(|item| item.name.eq_ignore_ascii_case(connector.name()))
        {
            None => push_change(
                &mut changes,
                "added",
                "connector",
                path,
                format!("{kind} connector {}", connector.name()),
            ),
            Some(actual) if !actual.kind.is_empty() && actual.kind != kind => push_change(
                &mut changes,
                "changed",
                "connector",
                path,
                format!("kind {} → {kind}", actual.kind),
            ),
            _ => {}
        }
    }
    for connector in &model_composition.connectors {
        if !composition
            .connectors
            .iter()
            .any(|item| item.name().eq_ignore_ascii_case(&connector.name))
        {
            push_change(
                &mut changes,
                "removed",
                "connector",
                if connector.path.is_empty() {
                    format!("{base}/{}", connector.name)
                } else {
                    connector.path.clone()
                },
                format!(
                    "Model {} connector {} is not in the design.",
                    connector.kind, connector.name
                ),
            );
        }
    }
    // ECU deployments.
    for deployment in &domains.software.deployments {
        match model_composition
            .deployments
            .iter()
            .find(|item| item.name.eq_ignore_ascii_case(&deployment.name))
        {
            None => push_change(
                &mut changes,
                "added",
                "deployment",
                format!("/System/SystemMapping/{}", deployment.name),
                format!("SWC-to-ECU deployment {}", deployment.name),
            ),
            _ => {}
        }
    }
    for deployment in &model_composition.deployments {
        if !domains
            .software
            .deployments
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(&deployment.name))
        {
            push_change(
                &mut changes,
                "removed",
                "deployment",
                if deployment.path.is_empty() {
                    format!("/System/SystemMapping/{}", deployment.name)
                } else {
                    deployment.path.clone()
                },
                format!(
                    "Model SWC-to-ECU deployment {} is not in the design.",
                    deployment.name
                ),
            );
        }
    }
    Ok(changes)
}

fn compare_extended_behavior(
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
    let mut parameter_names = std::collections::BTreeSet::new();
    for runnable in domains.behavior.runnables_of(component.id) {
        for access in &runnable.parameter_accesses {
            parameter_names.insert(access.name.clone());
            let path = format!(
                "{component_path}/{}Behavior/{}/{}",
                component.name, runnable.name, access.name
            );
            if !snapshot
                .parameter_accesses
                .iter()
                .any(|item| item.name.eq_ignore_ascii_case(&access.name))
            {
                push_change(
                    changes,
                    "added",
                    "parameter_access",
                    path,
                    format!("Parameter access {} on {}", access.name, runnable.name),
                );
            }
        }
    }
    for item in &snapshot.parameter_accesses {
        if !parameter_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&item.name))
        {
            push_change(
                changes,
                "removed",
                "parameter_access",
                if item.path.is_empty() {
                    format!("{component_path}/{}Behavior/{}", component.name, item.name)
                } else {
                    item.path.clone()
                },
                format!("Model parameter access {} is not in the design.", item.name),
            );
        }
    }
    let mut pim_names = std::collections::BTreeSet::new();
    for memory in domains
        .behavior
        .per_instance_memories
        .iter()
        .filter(|item| item.component == component.id)
    {
        pim_names.insert(memory.name.clone());
        let path = format!(
            "{component_path}/{}Behavior/{}",
            component.name, memory.name
        );
        if !snapshot
            .per_instance_memories
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(&memory.name))
        {
            push_change(
                changes,
                "added",
                "per_instance_memory",
                path,
                format!("Per-instance memory {}", memory.name),
            );
        }
    }
    for item in &snapshot.per_instance_memories {
        if !pim_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&item.name))
        {
            push_change(
                changes,
                "removed",
                "per_instance_memory",
                if item.path.is_empty() {
                    format!("{component_path}/{}Behavior/{}", component.name, item.name)
                } else {
                    item.path.clone()
                },
                format!(
                    "Model per-instance memory {} is not in the design.",
                    item.name
                ),
            );
        }
    }
    let mut need_names = std::collections::BTreeSet::new();
    for need in domains
        .behavior
        .bsw_service_needs
        .iter()
        .filter(|item| item.component == component.id)
    {
        need_names.insert(need.name.clone());
        let path = format!("{component_path}/{}Behavior/{}", component.name, need.name);
        if !snapshot
            .service_needs
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(&need.name))
        {
            push_change(
                changes,
                "added",
                "service_need",
                path,
                format!("SWC service dependency {}", need.name),
            );
        }
    }
    for item in &snapshot.service_needs {
        if !need_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&item.name))
        {
            push_change(
                changes,
                "removed",
                "service_need",
                if item.path.is_empty() {
                    format!("{component_path}/{}Behavior/{}", component.name, item.name)
                } else {
                    item.path.clone()
                },
                format!(
                    "Model service dependency {} is not in the design.",
                    item.name
                ),
            );
        }
    }
    let mut irv_access_names = std::collections::BTreeSet::new();
    for variable in domains
        .behavior
        .inter_runnable_variables
        .iter()
        .filter(|item| item.component == component.id)
    {
        for (is_write, runnable_id) in variable
            .read_by
            .iter()
            .map(|id| (false, *id))
            .chain(variable.written_by.iter().map(|id| (true, *id)))
        {
            let runnable_name = domains
                .behavior
                .runnable(runnable_id)
                .map(|runnable| runnable.name.clone())
                .unwrap_or_else(|| format!("#{}", runnable_id.get()));
            let access_name = format!(
                "{}{}{}",
                if is_write { "Write" } else { "Read" },
                runnable_name,
                variable.name
            );
            irv_access_names.insert(access_name.clone());
            let path = format!(
                "{component_path}/{}Behavior/{}/{}",
                component.name, runnable_name, access_name
            );
            if !snapshot
                .irv_accesses
                .iter()
                .any(|item| item.name.eq_ignore_ascii_case(&access_name))
            {
                push_change(
                    changes,
                    "added",
                    "irv_access",
                    path,
                    format!(
                        "{} access {} for IRV {}",
                        if is_write { "Write" } else { "Read" },
                        runnable_name,
                        variable.name
                    ),
                );
            }
        }
    }
    for item in &snapshot.irv_accesses {
        if !irv_access_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&item.name))
        {
            push_change(
                changes,
                "removed",
                "irv_access",
                if item.path.is_empty() {
                    format!("{component_path}/{}Behavior/{}", component.name, item.name)
                } else {
                    item.path.clone()
                },
                format!("Model IRV access {} is not in the design.", item.name),
            );
        }
    }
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
    if let Some(model_composition) = &snapshot.composition {
        let composition = select_composition(&project.domains, snapshot, model_composition)?.id;
        for change in &changes {
            if selected.contains(&change.id) {
                continue;
            }
            keep_model_composition_change(&mut project, composition, model_composition, change)?;
        }
    } else {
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

fn keep_model_composition_change(
    project: &mut crate::model::Project,
    composition_id: crate::model::SwCompositionId,
    model_composition: &ModelComposition,
    change: &PreviewChange,
) -> Result<(), String> {
    let name = change_tail(change).to_string();
    match change.area.as_str() {
        "prototype" => match change.kind.as_str() {
            "added" => {
                let software = &mut project.domains.software;
                let Some(removed) = software
                    .composition_mut(composition_id)
                    .map(|composition| {
                        composition
                            .prototypes
                            .iter()
                            .find(|prototype| prototype.name.eq_ignore_ascii_case(&name))
                            .map(|prototype| prototype.id)
                            .map(|prototype_id| {
                                composition.connectors.retain(|connector| {
                                    !connector.references_prototype(prototype_id)
                                });
                                composition
                                    .prototypes
                                    .retain(|prototype| prototype.id != prototype_id);
                                prototype_id
                            })
                    })
                    .flatten()
                else {
                    return Ok(());
                };
                software.deployments.retain(|deployment| {
                    deployment.target
                        != crate::model::software::SwcDeploymentTarget::Prototype {
                            prototype: removed,
                        }
                });
                project.domains.mapping.delete_for_prototype(removed);
                Ok(())
            }
            "removed" => {
                let exists = project
                    .domains
                    .software
                    .composition(composition_id)
                    .is_some_and(|composition| {
                        composition
                            .prototypes
                            .iter()
                            .any(|prototype| prototype.name.eq_ignore_ascii_case(&name))
                    });
                if exists {
                    return Ok(());
                }
                let model_proto = model_composition
                    .prototypes
                    .iter()
                    .find(|prototype| prototype.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| {
                        format!("Model prototype {name} is missing from the snapshot.")
                    })?;
                let type_name = if model_proto.type_name.is_empty() {
                    name.clone()
                } else {
                    model_proto.type_name.clone()
                };
                let ty = if let Some(component) = project
                    .domains
                    .software
                    .components
                    .iter()
                    .find(|component| component.name.eq_ignore_ascii_case(&type_name))
                {
                    crate::model::software::SwComponentTypeRef::Component(component.id)
                } else if let Some(nested) = project
                    .domains
                    .software
                    .compositions
                    .iter()
                    .find(|composition| composition.name.eq_ignore_ascii_case(&type_name))
                {
                    crate::model::software::SwComponentTypeRef::Composition(nested.id)
                } else {
                    return Err(format!(
                        "Cannot keep model prototype {name}: component type {type_name} is not in the design."
                    ));
                };
                let software = &mut project.domains.software;
                let id = software.next_prototype_id();
                let metadata = crate::model::ownership::ObjectMetadata {
                    stable_id: software.take_identity("sw-prototype"),
                    ownership: crate::model::ownership::Ownership::external_sync(
                        "matlab-bridge",
                        "",
                    ),
                };
                software
                    .composition_mut(composition_id)
                    .ok_or_else(|| "Composition disappeared.".to_string())?
                    .prototypes
                    .push(crate::model::software::SwComponentPrototype {
                        id,
                        metadata,
                        name: model_proto.name.clone(),
                        ty,
                    });
                Ok(())
            }
            "changed" => {
                let model_proto = model_composition
                    .prototypes
                    .iter()
                    .find(|prototype| prototype.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| {
                        format!("Model prototype {name} is missing from the snapshot.")
                    })?;
                let ty = if let Some(component) = project
                    .domains
                    .software
                    .components
                    .iter()
                    .find(|component| component.name.eq_ignore_ascii_case(&model_proto.type_name))
                {
                    crate::model::software::SwComponentTypeRef::Component(component.id)
                } else if let Some(nested) =
                    project
                        .domains
                        .software
                        .compositions
                        .iter()
                        .find(|composition| {
                            composition
                                .name
                                .eq_ignore_ascii_case(&model_proto.type_name)
                        })
                {
                    crate::model::software::SwComponentTypeRef::Composition(nested.id)
                } else {
                    return Err(format!(
                        "Cannot keep model prototype {name}: component type {} is not in the design.",
                        model_proto.type_name
                    ));
                };
                let prototype = project
                    .domains
                    .software
                    .composition_mut(composition_id)
                    .and_then(|composition| {
                        composition
                            .prototypes
                            .iter_mut()
                            .find(|prototype| prototype.name.eq_ignore_ascii_case(&name))
                    })
                    .ok_or_else(|| format!("Design prototype {name} was not found."))?;
                prototype.ty = ty;
                Ok(())
            }
            _ => Ok(()),
        },
        "connector" => match change.kind.as_str() {
            "added" => {
                if let Some(composition) = project.domains.software.composition_mut(composition_id)
                {
                    composition
                        .connectors
                        .retain(|connector| !connector.name().eq_ignore_ascii_case(&name));
                }
                Ok(())
            }
            "removed" | "changed" => Err(format!(
                "Cannot reconstruct model-only connector {name} from the snapshot; select this conflict to apply the design or edit the model first."
            )),
            _ => Ok(()),
        },
        "deployment" => match change.kind.as_str() {
            "added" => {
                project
                    .domains
                    .software
                    .deployments
                    .retain(|deployment| !deployment.name.eq_ignore_ascii_case(&name));
                Ok(())
            }
            "removed" => {
                let existing = project
                    .domains
                    .software
                    .deployments
                    .iter()
                    .any(|deployment| deployment.name.eq_ignore_ascii_case(&name));
                if existing {
                    return Ok(());
                }
                let model_deployment = model_composition
                    .deployments
                    .iter()
                    .find(|deployment| deployment.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| {
                        format!("Model deployment {name} is missing from the snapshot.")
                    })?;
                let ecu = project
                    .comm
                    .ecus
                    .iter()
                    .find(|ecu| ecu.name.eq_ignore_ascii_case(&model_deployment.ecu))
                    .map(|ecu| ecu.id)
                    .ok_or_else(|| {
                        format!(
                            "Cannot keep model deployment {name}: ECU {} is not in the communication matrix.",
                            model_deployment.ecu
                        )
                    })?;
                let target_proto_name = model_deployment
                    .components
                    .iter()
                    .filter_map(|component| component.rsplit('/').next())
                    .find(|segment| !segment.trim().is_empty())
                    .ok_or_else(|| {
                        format!("Cannot keep model deployment {name}: target component is missing.")
                    })?;
                let prototype = project
                    .domains
                    .software
                    .compositions
                    .iter()
                    .flat_map(|composition| composition.prototypes.iter())
                    .find(|prototype| prototype.name.eq_ignore_ascii_case(target_proto_name))
                    .map(|prototype| prototype.id)
                    .ok_or_else(|| {
                        format!(
                            "Cannot keep model deployment {name}: prototype {target_proto_name} is not in the design."
                        )
                    })?;
                let software = &mut project.domains.software;
                let id = software.next_deployment_id();
                let metadata = crate::model::ownership::ObjectMetadata {
                    stable_id: software.take_identity("sw-deployment"),
                    ownership: crate::model::ownership::Ownership::external_sync(
                        "matlab-bridge",
                        "",
                    ),
                };
                software
                    .deployments
                    .push(crate::model::software::SwcDeployment {
                        id,
                        metadata,
                        name: model_deployment.name.clone(),
                        target: crate::model::software::SwcDeploymentTarget::Prototype {
                            prototype,
                        },
                        ecu,
                    });
                Ok(())
            }
            _ => Ok(()),
        },
        "system_mapping" => match change.kind.as_str() {
            "added" => {
                project
                    .domains
                    .mapping
                    .mappings
                    .retain(|mapping| !mapping.name.eq_ignore_ascii_case(&name));
                Ok(())
            }
            "removed" => Err(format!(
                "Cannot reconstruct model-only system mapping {name} from the snapshot; select this conflict to apply the design or edit the model first."
            )),
            _ => Ok(()),
        },
        other => Err(format!(
            "Unsupported selective composition sync area '{other}'."
        )),
    }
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
            composition: None,
            parameter_accesses: vec![],
            per_instance_memories: vec![],
            service_needs: vec![],
            irv_accesses: vec![],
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
    fn composition_preview_and_selective_merge_track_prototypes_and_connectors() {
        let project = crate::domain_export::sample_system_project(SchemaVersion::R21_11);
        let composition = &project.domains.software.compositions[0];
        let mut prototypes: Vec<ModelPrototype> = composition
            .prototypes
            .iter()
            .map(|prototype| ModelPrototype {
                name: prototype.name.clone(),
                path: format!("/SoftwareComponents/VehicleComposition/{}", prototype.name),
                type_name: match prototype.ty {
                    crate::model::software::SwComponentTypeRef::Component(id) => project
                        .domains
                        .software
                        .component(id)
                        .map(|item| item.name.clone())
                        .unwrap_or_default(),
                    crate::model::software::SwComponentTypeRef::Composition(id) => project
                        .domains
                        .software
                        .composition(id)
                        .map(|item| item.name.clone())
                        .unwrap_or_default(),
                },
            })
            .collect();
        prototypes.push(ModelPrototype {
            name: "ExtraProto".into(),
            path: "/SoftwareComponents/VehicleComposition/ExtraProto".into(),
            type_name: "Display".into(),
        });
        let connectors = composition
            .connectors
            .iter()
            .filter(|connector| connector.name() != "ModeLink")
            .map(|connector| ModelConnector {
                name: connector.name().to_string(),
                path: format!(
                    "/SoftwareComponents/VehicleComposition/{}",
                    connector.name()
                ),
                kind: match connector {
                    crate::model::software::SwConnector::Assembly { .. } => "Assembly".into(),
                    crate::model::software::SwConnector::Delegation { .. } => "Delegation".into(),
                },
            })
            .collect();
        let deployments = project
            .domains
            .software
            .deployments
            .iter()
            .map(|deployment| ModelDeployment {
                name: deployment.name.clone(),
                path: format!(
                    "/System/VehiclePlatformSystem/SystemMapping/{}",
                    deployment.name
                ),
                ecu: project
                    .comm
                    .ecu(deployment.ecu)
                    .map(|ecu| ecu.name.clone())
                    .unwrap_or_default(),
                components: vec![],
            })
            .collect();
        let snapshot = ModelSnapshot {
            model: "VehicleComposition".into(),
            model_path: "VehicleComposition.slx".into(),
            component_path: "/SoftwareComponents/VehicleComposition".into(),
            composition: Some(ModelComposition {
                name: "VehicleComposition".into(),
                path: "/SoftwareComponents/VehicleComposition".into(),
                prototypes,
                connectors,
                deployments,
                system_mappings: vec!["SystemMapping".into()],
                root: "/System/VehiclePlatformSystem/VehicleCompositionRoot".into(),
            }),
            ..Default::default()
        };
        let changes = compute_changes(&project.domains, &snapshot).expect("changes");
        let added_connector = changes
            .iter()
            .find(|change| change.area == "connector" && change.kind == "added")
            .expect("added connector");
        let removed_prototype = changes
            .iter()
            .find(|change| change.area == "prototype" && change.kind == "removed")
            .expect("removed prototype");
        assert!(removed_prototype.conflict);
        assert_eq!(changes.len(), 2, "{changes:?}");

        let dir =
            std::env::temp_dir().join(format!("roxy-bridge-composition-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let arxml_path = dir.join("system.arxml");
        let (text, report) = crate::system_export::arxml(&project);
        assert!(!report.blocked(), "{}", report.headline());
        std::fs::write(&arxml_path, text).expect("write arxml");

        let keep_model = std::collections::BTreeSet::new();
        let merged = selective_arxml(&arxml_path, &snapshot, &keep_model).expect("keep model");
        let imported =
            crate::import::parse_entries(&[("selective.arxml".into(), merged)]).expect("parse");
        let composition = &imported.domains.software.compositions[0];
        assert!(
            composition
                .prototypes
                .iter()
                .any(|prototype| prototype.name == "ExtraProto")
        );
        assert!(
            !composition
                .connectors
                .iter()
                .any(|connector| connector.name() == "ModeLink")
        );
        assert_eq!(composition.connectors.len(), 5);

        let selected: std::collections::BTreeSet<String> =
            [added_connector.id.clone(), removed_prototype.id.clone()]
                .into_iter()
                .collect();
        let merged = selective_arxml(&arxml_path, &snapshot, &selected).expect("select all");
        let imported =
            crate::import::parse_entries(&[("selective.arxml".into(), merged)]).expect("parse");
        let composition = &imported.domains.software.compositions[0];
        assert!(
            !composition
                .prototypes
                .iter()
                .any(|prototype| prototype.name == "ExtraProto")
        );
        assert!(
            composition
                .connectors
                .iter()
                .any(|connector| connector.name() == "ModeLink")
        );
        assert_eq!(composition.connectors.len(), 6);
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
