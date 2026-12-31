//! Cross-layer traceability from communication to software behavior and
//! Simulink mappings. Rows are built from explicit SystemMapping relations and
//! provide text/table query support for forward and reverse navigation.

use serde::{Deserialize, Serialize};

use super::software::{SwComponentTypeRef, SwcDeploymentTarget, SwcPortDirection};
use super::{
    DataAccessId, DictionaryElementId, DictionaryInterfaceId, DictionaryTypeId, Kind, Project,
    RunnableId, SwComponentPrototypeId, SwCompositionId, SwcComponentId, SwcPortId,
    SystemMappingId, SystemSignalId,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossLayerTraceRow {
    pub status: String,
    pub signal: Option<super::Key>,
    pub signal_name: Option<String>,
    pub system_signal: Option<SystemSignalId>,
    pub system_signal_name: Option<String>,
    pub pdu: Option<String>,
    pub frame: Option<String>,
    pub network: Option<String>,
    pub senders: Vec<String>,
    pub receivers: Vec<String>,
    pub mapping: Option<SystemMappingId>,
    pub mapping_name: Option<String>,
    pub element: Option<DictionaryElementId>,
    pub element_name: Option<String>,
    pub interface: Option<DictionaryInterfaceId>,
    pub interface_name: Option<String>,
    pub data_type: Option<DictionaryTypeId>,
    pub data_type_name: Option<String>,
    pub port: Option<SwcPortId>,
    pub port_name: Option<String>,
    pub port_direction: Option<String>,
    pub component: Option<SwcComponentId>,
    pub component_name: Option<String>,
    pub prototype: Option<SwComponentPrototypeId>,
    pub prototype_name: Option<String>,
    pub composition: Option<SwCompositionId>,
    pub composition_name: Option<String>,
    pub runnable: Option<RunnableId>,
    pub runnable_name: Option<String>,
    pub data_access: Option<DataAccessId>,
    pub data_access_name: Option<String>,
    pub simulink_element: Option<String>,
    pub ecus: Vec<String>,
}

pub fn cross_layer_trace(project: &Project) -> Vec<CrossLayerTraceRow> {
    let mut rows = vec![];
    let mut mapped_system_signals = std::collections::BTreeSet::new();
    for mapping in &project.domains.mapping.mappings {
        mapped_system_signals.insert(mapping.signal);
        rows.push(mapping_row(project, mapping));
    }
    for signal in &project.comm.signals {
        let Some(system_signal) = signal.system_signal else {
            continue;
        };
        if mapped_system_signals.contains(&system_signal) {
            continue;
        }
        let Some(comm_signal) = project.comm.signal(signal.id) else {
            continue;
        };
        let pdu_id = project.comm.pdu_of(comm_signal.id);
        let pdu = pdu_id.and_then(|id| project.comm.pdu(id));
        let frame = pdu_id
            .and_then(|id| project.comm.carrying_frame(id))
            .and_then(|id| project.comm.frame(id));
        let network = frame.and_then(|frame| project.comm.network(frame.network));
        let senders = pdu_id
            .map(|id| project.comm.pdu_senders(id))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| project.comm.ecu(id).map(|ecu| ecu.name.clone()))
            .collect::<Vec<_>>();
        let receivers = pdu_id
            .map(|id| project.comm.pdu_receivers(id))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| project.comm.ecu(id).map(|ecu| ecu.name.clone()))
            .collect::<Vec<_>>();
        rows.push(CrossLayerTraceRow {
            status: "Unmapped".into(),
            signal: Some(super::Key::new(Kind::Signal, comm_signal.id)),
            signal_name: Some(comm_signal.name.clone()),
            system_signal: Some(system_signal),
            system_signal_name: project
                .comm
                .system_signal(system_signal)
                .map(|signal| signal.name.clone()),
            pdu: pdu.map(|item| item.name.clone()),
            frame: frame.map(|item| item.name.clone()),
            network: network.map(|item| item.name.clone()),
            senders,
            receivers,
            mapping: None,
            mapping_name: None,
            element: None,
            element_name: None,
            interface: None,
            interface_name: None,
            data_type: None,
            data_type_name: None,
            port: None,
            port_name: None,
            port_direction: None,
            component: None,
            component_name: None,
            prototype: None,
            prototype_name: None,
            composition: None,
            composition_name: None,
            runnable: None,
            runnable_name: None,
            data_access: None,
            data_access_name: None,
            simulink_element: None,
            ecus: vec![],
        });
    }
    rows.sort_by(|left, right| {
        (
            left.system_signal_name.as_deref().unwrap_or(""),
            left.signal_name.as_deref().unwrap_or(""),
            left.mapping_name.as_deref().unwrap_or(""),
        )
            .cmp(&(
                right.system_signal_name.as_deref().unwrap_or(""),
                right.signal_name.as_deref().unwrap_or(""),
                right.mapping_name.as_deref().unwrap_or(""),
            ))
    });
    rows
}

fn mapping_row(project: &Project, mapping: &super::mapping::SystemMapping) -> CrossLayerTraceRow {
    let comm_signal = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.system_signal == Some(mapping.signal));
    let pdu_id = comm_signal.and_then(|signal| project.comm.pdu_of(signal.id));
    let pdu = pdu_id.and_then(|id| project.comm.pdu(id));
    let frame = pdu_id
        .and_then(|id| project.comm.carrying_frame(id))
        .and_then(|id| project.comm.frame(id));
    let network = frame.and_then(|frame| project.comm.network(frame.network));
    let senders = comm_signal
        .map(|signal| {
            let overrides = project.comm.signal_relation_senders(signal.id);
            if !overrides.is_empty() {
                overrides
            } else {
                pdu_id
                    .map(|id| project.comm.pdu_senders(id))
                    .unwrap_or_default()
            }
        })
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| project.comm.ecu(id).map(|ecu| ecu.name.clone()))
        .collect::<Vec<_>>();
    let receivers = pdu_id
        .map(|id| project.comm.pdu_receivers(id))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| project.comm.ecu(id).map(|ecu| ecu.name.clone()))
        .collect::<Vec<_>>();
    let mut element_name = None;
    let mut interface_id = None;
    let mut interface_name = None;
    let mut data_type = None;
    let mut data_type_name = None;
    if let Some(element_id) = mapping.data_element {
        for interface in &project.domains.dictionary.interfaces {
            if let Some(element) = interface.elements.iter().find(|item| item.id == element_id) {
                element_name = Some(element.name.clone());
                interface_id = Some(interface.id);
                interface_name = Some(interface.name.clone());
                if let Some(super::dictionary::DictionaryTypeRef::Type(type_id)) = &element.ty {
                    data_type = Some(*type_id);
                    data_type_name = project
                        .domains
                        .dictionary
                        .data_type(*type_id)
                        .map(|item| item.name.clone());
                }
                break;
            }
        }
    }
    let port = mapping
        .port
        .and_then(|id| project.domains.software.port(id));
    let component = port.and_then(|port| port.component());
    let component_name = component
        .and_then(|id| project.domains.software.component(id))
        .map(|item| item.name.clone());
    let prototype = mapping.prototype;
    let (prototype_name, composition, composition_name) =
        match (mapping.prototype, mapping.composition) {
            (Some(prototype_id), Some(composition_id)) => {
                let proto = project
                    .domains
                    .software
                    .prototype(prototype_id)
                    .map(|(_, prototype)| prototype.name.clone());
                let comp = project
                    .domains
                    .software
                    .composition(composition_id)
                    .map(|composition| composition.name.clone());
                (proto, Some(composition_id), comp)
            }
            _ => (None, mapping.composition, None),
        };
    let runnable = mapping.runnable.and_then(|id| {
        project
            .domains
            .behavior
            .runnable(id)
            .map(|item| (id, item.name.clone()))
    });
    let data_access = mapping.data_access.and_then(|id| {
        project
            .domains
            .behavior
            .runnables
            .iter()
            .flat_map(|runnable| runnable.data_accesses.iter())
            .find(|item| item.id == id)
            .map(|item| (id, item.name.clone()))
    });
    let ecus = project
        .domains
        .software
        .deployments
        .iter()
        .filter(|deployment| match deployment.target {
            SwcDeploymentTarget::Prototype { prototype } => mapping.prototype == Some(prototype),
            SwcDeploymentTarget::Composition { composition } => {
                mapping.composition == Some(composition)
            }
            SwcDeploymentTarget::Component {
                component: deployed,
            } => component == Some(deployed),
        })
        .filter_map(|deployment| project.comm.ecu(deployment.ecu).map(|ecu| ecu.name.clone()))
        .collect::<Vec<_>>();
    CrossLayerTraceRow {
        status: "Mapped".into(),
        signal: comm_signal.map(|signal| super::Key::new(Kind::Signal, signal.id)),
        signal_name: comm_signal.map(|signal| signal.name.clone()),
        system_signal: Some(mapping.signal),
        system_signal_name: project
            .comm
            .system_signal(mapping.signal)
            .map(|signal| signal.name.clone()),
        pdu: pdu.map(|item| item.name.clone()),
        frame: frame.map(|item| item.name.clone()),
        network: network.map(|item| item.name.clone()),
        senders,
        receivers,
        mapping: Some(mapping.id),
        mapping_name: Some(mapping.name.clone()),
        element: mapping.data_element,
        element_name,
        interface: interface_id,
        interface_name,
        data_type,
        data_type_name,
        port: mapping.port,
        port_name: port.map(|port| port.name.clone()),
        port_direction: port.map(|port| match port.direction {
            SwcPortDirection::Provide => "P-Port".into(),
            SwcPortDirection::Require => "R-Port".into(),
            SwcPortDirection::ProvideRequire => "PR-Port".into(),
        }),
        component,
        component_name,
        prototype,
        prototype_name,
        composition,
        composition_name,
        runnable: runnable.as_ref().map(|(id, _)| *id),
        runnable_name: runnable.map(|(_, name)| name),
        data_access: data_access.as_ref().map(|(id, _)| *id),
        data_access_name: data_access.map(|(_, name)| name),
        simulink_element: mapping.simulink_element.clone(),
        ecus,
    }
}

pub fn trace_for_ecu(project: &Project, ecu_name: &str) -> Vec<CrossLayerTraceRow> {
    cross_layer_trace(project)
        .into_iter()
        .filter(|row| {
            row.ecus
                .iter()
                .any(|ecu| ecu.eq_ignore_ascii_case(ecu_name))
        })
        .collect()
}

pub fn trace_for_component(
    project: &Project,
    component: SwcComponentId,
) -> Vec<CrossLayerTraceRow> {
    cross_layer_trace(project)
        .into_iter()
        .filter(|row| row.component == Some(component))
        .collect()
}

pub fn trace_for_simulink(project: &Project, needle: &str) -> Vec<CrossLayerTraceRow> {
    cross_layer_trace(project)
        .into_iter()
        .filter(|row| {
            row.simulink_element.as_deref().is_some_and(|value| {
                value
                    .to_ascii_lowercase()
                    .contains(&needle.to_ascii_lowercase())
            })
        })
        .collect()
}

pub fn trace_for_prototype(
    project: &Project,
    prototype: SwComponentPrototypeId,
) -> Vec<CrossLayerTraceRow> {
    cross_layer_trace(project)
        .into_iter()
        .filter(|row| row.prototype == Some(prototype))
        .collect()
}

pub fn prototype_component_type(
    project: &Project,
    prototype: SwComponentPrototypeId,
) -> Option<SwComponentTypeRef> {
    project
        .domains
        .software
        .prototype(prototype)
        .map(|(_, item)| item.ty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_layer_trace_joins_comm_software_behavior_and_simulink() {
        let project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        let rows = cross_layer_trace(&project);
        let controller = rows
            .iter()
            .find(|row| row.mapping_name.as_deref() == Some("ControllerSpeedOutMap"))
            .expect("Controller mapping");
        assert_eq!(controller.status, "Mapped");
        assert_eq!(
            controller.system_signal_name.as_deref(),
            Some("EngineSpeed")
        );
        assert_eq!(controller.frame.as_deref(), Some("EngineStatus"));
        assert_eq!(controller.network.as_deref(), Some("CanPt"));
        assert_eq!(controller.port_name.as_deref(), Some("SpeedOut"));
        assert_eq!(controller.element_name.as_deref(), Some("Speed"));
        assert_eq!(controller.interface_name.as_deref(), Some("SpeedInterface"));
        assert_eq!(controller.data_type_name.as_deref(), Some("Speed"));
        assert_eq!(controller.component_name.as_deref(), Some("Controller"));
        assert_eq!(
            controller.prototype_name.as_deref(),
            Some("ControllerInstance")
        );
        assert_eq!(controller.runnable_name.as_deref(), Some("SpeedRunnable"));
        assert_eq!(controller.data_access_name.as_deref(), Some("WriteSpeed"));
        assert_eq!(
            controller.simulink_element.as_deref(),
            Some("Controller/SpeedOut_Speed")
        );
        assert_eq!(controller.ecus, vec!["EngineControl"]);
        assert_eq!(
            trace_for_ecu(&project, "EngineControl")
                .iter()
                .filter(|row| row.mapping_name.is_some())
                .count(),
            1
        );
        assert_eq!(trace_for_simulink(&project, "display/speedin").len(), 1);
        assert_eq!(
            trace_for_component(&project, crate::model::SwcComponentId(1)).len(),
            1
        );
    }

    #[test]
    fn unmapped_system_signal_is_reported_in_trace() {
        let mut project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        project.domains.mapping.mappings.clear();
        let rows = cross_layer_trace(&project);
        assert!(rows.iter().any(|row| row.status == "Unmapped"
            && row.system_signal_name.as_deref() == Some("EngineSpeed")));
    }
}
