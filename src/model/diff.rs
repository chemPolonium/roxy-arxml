//! Semantic project diff used by the native diff view and the CLI.
//!
//! The diff compares named domain objects rather than raw JSON or file bytes,
//! so stable ids and ownership metadata do not create noise while meaningful
//! changes to communication, dictionary, software, deployment, mapping and
//! behavior objects stay reviewable.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    Project, behavior::BehaviorState, dictionary::DictionaryState, software::SoftwareState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffStatus {
    Added,
    Removed,
    Changed,
}

impl DiffStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Removed => "Removed",
            Self::Changed => "Changed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffEntry {
    pub area: String,
    pub kind: String,
    pub name: String,
    pub status: DiffStatus,
    pub details: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectDiff {
    pub stamp: String,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub unchanged: usize,
    pub entries: Vec<DiffEntry>,
}

impl ProjectDiff {
    pub fn has_changes(&self) -> bool {
        !self.entries.is_empty()
    }

    pub fn headline(&self) -> String {
        format!(
            "Project diff: {} added, {} changed, {} removed, {} unchanged",
            self.added, self.changed, self.removed, self.unchanged
        )
    }

    pub fn to_csv(&self) -> String {
        let mut out = String::from("Area,Kind,Name,Status,Details\n");
        for entry in &self.entries {
            let row = [
                entry.area.clone(),
                entry.kind.clone(),
                entry.name.clone(),
                entry.status.label().to_string(),
                entry.details.join("; "),
            ];
            out.push_str(
                &row.iter()
                    .map(|value| {
                        if value.contains(',')
                            || value.contains('"')
                            || value.contains('\n')
                            || value.contains('\r')
                        {
                            format!("\"{}\"", value.replace('"', "\"\""))
                        } else {
                            value.clone()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            );
            out.push('\n');
        }
        out
    }
}

pub fn diff_projects(before: &Project, after: &Project) -> ProjectDiff {
    let mut old = BTreeMap::<(String, String, String), Value>::new();
    let mut new = BTreeMap::<(String, String, String), Value>::new();
    collect_project(before, &mut old);
    collect_project(after, &mut new);

    let mut entries = vec![];
    let mut unchanged = 0usize;
    for key in old.keys().chain(new.keys()) {
        if old.contains_key(key) && new.contains_key(key) {
            let left = &old[key];
            let right = &new[key];
            if left == right {
                unchanged += 1;
            } else {
                entries.push(DiffEntry {
                    area: key.0.clone(),
                    kind: key.1.clone(),
                    name: key.2.clone(),
                    status: DiffStatus::Changed,
                    details: changed_fields(left, right),
                });
            }
        } else if let Some(value) = new.get(key) {
            entries.push(DiffEntry {
                area: key.0.clone(),
                kind: key.1.clone(),
                name: key.2.clone(),
                status: DiffStatus::Added,
                details: summary(value),
            });
        } else if let Some(value) = old.get(key) {
            entries.push(DiffEntry {
                area: key.0.clone(),
                kind: key.1.clone(),
                name: key.2.clone(),
                status: DiffStatus::Removed,
                details: summary(value),
            });
        }
    }
    entries.sort_by(|left, right| {
        left.status
            .cmp(&right.status)
            .then_with(|| left.area.cmp(&right.area))
            .then_with(|| left.kind.cmp(&right.kind))
            .then_with(|| left.name.cmp(&right.name))
    });
    let added = entries
        .iter()
        .filter(|entry| entry.status == DiffStatus::Added)
        .count();
    let removed = entries
        .iter()
        .filter(|entry| entry.status == DiffStatus::Removed)
        .count();
    let changed = entries
        .iter()
        .filter(|entry| entry.status == DiffStatus::Changed)
        .count();
    ProjectDiff {
        stamp: crate::stamp(),
        added,
        removed,
        changed,
        unchanged,
        entries,
    }
}

fn collect_project(project: &Project, out: &mut BTreeMap<(String, String, String), Value>) {
    let comm = &project.comm;
    for (kind, values) in [
        ("Ecu", to_values(&comm.ecus)),
        ("Network", to_values(&comm.networks)),
        ("Pdu", to_values(&comm.pdus)),
        ("Unit", to_values(&comm.units)),
        ("CompuMethod", to_values(&comm.compu_methods)),
        ("SystemSignal", to_values(&comm.system_signals)),
        ("SocketAddress", to_values(&comm.socket_addresses)),
        ("SoAdBundle", to_values(&comm.soad_bundles)),
        ("GatewayRoute", to_values(&comm.gateway_routes)),
        ("SomeIpService", to_values(&comm.someip_services)),
    ] {
        insert_named("communication", kind, values, out);
    }
    for frame in &comm.frames {
        out.insert(
            ("communication".into(), "Frame".into(), frame.name.clone()),
            clean(&serde_json::json!({
                "name": frame.name,
                "can_id": frame.can_id,
                "network": frame.network.get(),
                "length": frame.length,
                "cycle_ms": frame.cycle_ms,
                "extended": frame.extended,
                "can_fd": frame.can_fd,
                "ethernet": frame.ethernet.as_ref().map(|item| format!("{item:?}")),
                "flexray": frame.flexray.as_ref().map(|item| format!("{item:?}")),
                "vlan_id": frame.vlan_id,
            })),
        );
    }
    for signal in &comm.signals {
        out.insert(
            ("communication".into(), "Signal".into(), signal.name.clone()),
            clean(&serde_json::json!({
                "name": signal.name,
                "system_signal": signal.system_signal.map(|id| id.get()),
                "length": signal.length,
                "init_value": signal.init_value,
                "signed": signal.signed,
                "factor": signal.factor,
                "offset": signal.offset,
                "min": signal.min,
                "max": signal.max,
                "unit": signal.unit,
                "compu_method": signal.compu_method.map(|id| id.get()),
                "values": signal.values,
                "base_type": signal.base_type.map(|id| id.get()),
                "structured_type": signal.structured_type,
                "comment": signal.comment,
                "duplicate_of": signal.duplicate_of.map(|id| id.get()),
            })),
        );
    }
    collect_dictionary(&project.domains.dictionary, out);
    collect_software(&project.domains.software, out);
    for (index, mapping) in project.domains.mapping.mappings.iter().enumerate() {
        let name = mapping.name.clone();
        let key = ("mapping".into(), "SystemMapping".into(), name);
        let mut value = clean(&serde_json::to_value(mapping).unwrap_or(Value::Null));
        if let Value::Object(map) = &mut value {
            map.insert("index".into(), Value::from(index));
        }
        out.insert(key, value);
    }
    collect_behavior(&project.domains.behavior, &project.domains.software, out);
}

fn collect_dictionary(
    dictionary: &DictionaryState,
    out: &mut BTreeMap<(String, String, String), Value>,
) {
    for (kind, values) in [
        ("DataType", to_values(&dictionary.data_types)),
        ("Interface", to_values(&dictionary.interfaces)),
        ("Unit", to_values(&dictionary.units)),
        ("CompuMethod", to_values(&dictionary.compu_methods)),
        ("Constraint", to_values(&dictionary.constraints)),
        ("Constant", to_values(&dictionary.constants)),
        ("Parameter", to_values(&dictionary.parameters)),
        ("MappingSet", to_values(&dictionary.mapping_sets)),
    ] {
        insert_named("dictionary", kind, values, out);
    }
}

fn collect_software(software: &SoftwareState, out: &mut BTreeMap<(String, String, String), Value>) {
    for component in &software.components {
        out.insert(
            (
                "software".into(),
                "Component".into(),
                format!("{}.{}", component.package, component.name),
            ),
            clean(&serde_json::to_value(component).unwrap_or(Value::Null)),
        );
    }
    for port in &software.ports {
        let owner = match port.owner {
            super::software::SwcPortOwner::Component(id) => software
                .component(id)
                .map(|item| format!("component:{}", item.name))
                .unwrap_or_else(|| format!("component:#{}", id.get())),
            super::software::SwcPortOwner::Composition(id) => software
                .composition(id)
                .map(|item| format!("composition:{}", item.name))
                .unwrap_or_else(|| format!("composition:#{}", id.get())),
        };
        out.insert(
            (
                "software".into(),
                "Port".into(),
                format!("{owner}.{}", port.name),
            ),
            clean(&serde_json::to_value(port).unwrap_or(Value::Null)),
        );
    }
    for composition in &software.compositions {
        out.insert(
            (
                "software".into(),
                "Composition".into(),
                format!("{}.{}", composition.package, composition.name),
            ),
            clean(&serde_json::to_value(composition).unwrap_or(Value::Null)),
        );
        for prototype in &composition.prototypes {
            out.insert(
                (
                    "software".into(),
                    "Prototype".into(),
                    format!("{}.{}", composition.name, prototype.name),
                ),
                clean(&serde_json::to_value(prototype).unwrap_or(Value::Null)),
            );
        }
        for connector in &composition.connectors {
            out.insert(
                (
                    "software".into(),
                    "Connector".into(),
                    format!("{}.{}", composition.name, connector.name()),
                ),
                clean(&serde_json::to_value(connector).unwrap_or(Value::Null)),
            );
        }
    }
    for deployment in &software.deployments {
        out.insert(
            (
                "software".into(),
                "Deployment".into(),
                deployment.name.clone(),
            ),
            clean(&serde_json::to_value(deployment).unwrap_or(Value::Null)),
        );
    }
}

fn collect_behavior(
    behavior: &BehaviorState,
    software: &SoftwareState,
    out: &mut BTreeMap<(String, String, String), Value>,
) {
    let component_name = |id: super::SwcComponentId| {
        software
            .component(id)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| format!("#{}", id.get()))
    };
    for runnable in &behavior.runnables {
        let owner = format!("{}.{}", component_name(runnable.component), runnable.name);
        out.insert(
            ("behavior".into(), "Runnable".into(), owner.clone()),
            clean(&serde_json::to_value(runnable).unwrap_or(Value::Null)),
        );
        for event in &runnable.events {
            out.insert(
                (
                    "behavior".into(),
                    "Event".into(),
                    format!("{owner}.{}", event.name),
                ),
                clean(&serde_json::to_value(event).unwrap_or(Value::Null)),
            );
        }
        for access in &runnable.data_accesses {
            out.insert(
                (
                    "behavior".into(),
                    "DataAccess".into(),
                    format!("{owner}.{}", access.name),
                ),
                clean(&serde_json::to_value(access).unwrap_or(Value::Null)),
            );
        }
        for call in &runnable.server_call_points {
            out.insert(
                (
                    "behavior".into(),
                    "ServerCall".into(),
                    format!("{owner}.{}", call.name),
                ),
                clean(&serde_json::to_value(call).unwrap_or(Value::Null)),
            );
        }
        for access in &runnable.parameter_accesses {
            out.insert(
                (
                    "behavior".into(),
                    "ParameterAccess".into(),
                    format!("{owner}.{}", access.name),
                ),
                clean(&serde_json::to_value(access).unwrap_or(Value::Null)),
            );
        }
    }
    for memory in &behavior.per_instance_memories {
        out.insert(
            (
                "behavior".into(),
                "PerInstanceMemory".into(),
                format!("{}.{}", component_name(memory.component), memory.name),
            ),
            clean(&serde_json::to_value(memory).unwrap_or(Value::Null)),
        );
    }
    for variable in &behavior.inter_runnable_variables {
        out.insert(
            (
                "behavior".into(),
                "InterRunnableVariable".into(),
                format!("{}.{}", component_name(variable.component), variable.name),
            ),
            clean(&serde_json::to_value(variable).unwrap_or(Value::Null)),
        );
    }
    for need in &behavior.bsw_service_needs {
        out.insert(
            (
                "behavior".into(),
                "BswServiceNeed".into(),
                format!("{}.{}", component_name(need.component), need.name),
            ),
            clean(&serde_json::to_value(need).unwrap_or(Value::Null)),
        );
    }
}

fn to_values<T: Serialize>(items: &[T]) -> Vec<(String, Value)> {
    items
        .iter()
        .filter_map(|item| {
            let value = clean(&serde_json::to_value(item).ok()?);
            let name = value
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string)?;
            Some((name, value))
        })
        .collect()
}

fn insert_named(
    area: &str,
    kind: &str,
    values: Vec<(String, Value)>,
    out: &mut BTreeMap<(String, String, String), Value>,
) {
    for (name, value) in values {
        out.insert((area.into(), kind.into(), name), value);
    }
}

fn clean(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, child) in map {
                if key == "metadata" {
                    continue;
                }
                out.insert(key.clone(), clean(child));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(clean).collect()),
        other => other.clone(),
    }
}

fn changed_fields(left: &Value, right: &Value) -> Vec<String> {
    match (left, right) {
        (Value::Object(left), Value::Object(right)) => {
            let mut keys: Vec<&String> = left.keys().chain(right.keys()).collect();
            keys.sort();
            keys.dedup();
            let mut details = vec![];
            for key in keys {
                let before = left.get(key);
                let after = right.get(key);
                if before != after {
                    details.push(format!("{key}: {} → {}", short(before), short(after)));
                }
            }
            details
        }
        _ => vec![format!("{} → {}", short(Some(left)), short(Some(right)))],
    }
}

fn summary(value: &Value) -> Vec<String> {
    value
        .as_object()
        .map(|map| {
            let mut keys: Vec<&String> = map
                .keys()
                .filter(|key| !matches!(key.as_str(), "id"))
                .collect();
            keys.sort();
            keys.into_iter()
                .take(4)
                .map(|key| format!("{key}={}", short(map.get(key))))
                .collect()
        })
        .unwrap_or_default()
}

fn short(value: Option<&Value>) -> String {
    let Some(value) = value else {
        return "—".into();
    };
    let text = match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if text.chars().count() > 64 {
        format!("{}…", text.chars().take(63).collect::<String>())
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SchemaVersion;

    #[test]
    fn semantic_diff_reports_added_removed_and_changed_domains() {
        let before = crate::domain_export::sample_system_project(SchemaVersion::R21_11);
        let mut after = before.clone();
        after
            .domains
            .software
            .components
            .iter_mut()
            .find(|item| item.name == "Display")
            .expect("Display")
            .description = Some("updated".into());
        after
            .domains
            .behavior
            .runnables
            .retain(|item| item.name != "SpeedRunnable");
        after
            .domains
            .mapping
            .mappings
            .iter_mut()
            .next()
            .expect("mapping")
            .name = "RenamedMap".into();
        after
            .domains
            .dictionary
            .data_types
            .retain(|item| item.name != "Speed");
        let diff = diff_projects(&before, &after);
        assert!(diff.has_changes());
        assert!(diff.entries.iter().any(|entry| {
            entry.area == "software"
                && entry.kind == "Component"
                && entry.name.ends_with(".Display")
                && entry.status == DiffStatus::Changed
                && entry
                    .details
                    .iter()
                    .any(|detail| detail.contains("description"))
        }));
        assert!(diff.entries.iter().any(|entry| {
            entry.area == "behavior"
                && entry.kind == "Runnable"
                && entry.name.ends_with(".SpeedRunnable")
                && entry.status == DiffStatus::Removed
        }));
        assert!(diff.entries.iter().any(|entry| {
            entry.area == "dictionary"
                && entry.kind == "DataType"
                && entry.name == "Speed"
                && entry.status == DiffStatus::Removed
        }));
        assert!(
            diff.entries
                .iter()
                .any(|entry| { entry.area == "mapping" && entry.status == DiffStatus::Added })
        );
        let csv = diff.to_csv();
        assert!(csv.starts_with("Area,Kind,Name,Status,Details\n"));
        assert!(csv.contains("Changed"));
    }

    #[test]
    fn identical_projects_have_no_diff() {
        let project = crate::domain_export::sample_system_project(SchemaVersion::R21_11);
        let diff = diff_projects(&project, &project.clone());
        assert!(!diff.has_changes());
        assert_eq!(diff.added, 0);
        assert_eq!(diff.removed, 0);
        assert_eq!(diff.changed, 0);
    }
}
