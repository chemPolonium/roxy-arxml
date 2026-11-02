//! End-to-end traceability from a signal to the interface material that carries
//! it. This is the report a reviewer uses to check that no matrix signal was
//! lost and that every data element can be traced back to its frame and ECUs.

use super::*;

#[derive(Clone, Debug, Serialize)]
pub struct TraceRow {
    pub signal: Key,
    pub signal_name: String,
    pub pdu: Option<String>,
    pub frame: Option<String>,
    pub network: Option<String>,
    pub senders: Vec<String>,
    pub receivers: Vec<String>,
    pub interface: Option<Key>,
    pub interface_name: Option<String>,
    pub element: Option<Key>,
    pub element_name: Option<String>,
    pub data_type: Option<Key>,
    pub data_type_name: Option<String>,
    pub status: String,
    pub exported: bool,
}

pub fn traceability(project: &Project) -> Vec<TraceRow> {
    let plan = export::plan_export(project);
    let exported: std::collections::HashSet<Key> =
        plan.elements.iter().map(|item| item.key).collect();
    let mut rows: Vec<TraceRow> = project
        .comm
        .signals
        .iter()
        .map(|signal| {
            let pdu_id = project.comm.pdu_of(signal.id);
            let root = pdu_id.map(|id| root_pdu(&project.comm, id));
            let pdu = pdu_id.and_then(|id| project.comm.pdu(id));
            let frame = root.and_then(|id| project.comm.carrying_frame(id));
            let frame_row = frame.and_then(|id| project.comm.frame(id));
            let network = frame_row.and_then(|frame| project.comm.network(frame.network));
            let senders = effective_senders(project, signal, root);
            let receivers = root
                .map(|id| project.comm.pdu_receivers(id))
                .unwrap_or_default();
            let element = project
                .model
                .elements
                .iter()
                .find(|element| element.source_signal == Some(signal.id));
            let interface =
                element.and_then(|element| project.model.interface(element.interface_id));
            let data_type = element
                .and_then(|element| element.data_type)
                .and_then(|id| project.model.data_type(id));
            let status = if pdu_id.is_none() {
                "No PDU"
            } else if signal.duplicate_of.is_some() && project.rules.skip_duplicate_signals {
                "Skipped duplicate"
            } else if element.is_none() {
                "Unmapped"
            } else if element.is_some_and(|element| element.status == GenStatus::Conflict) {
                "Conflict"
            } else {
                "Mapped"
            };
            TraceRow {
                signal: Key::new(Kind::Signal, signal.id),
                signal_name: signal.name.clone(),
                pdu: pdu.map(|pdu| pdu.name.clone()),
                frame: frame_row.map(|frame| frame.name.clone()),
                network: network.map(|network| network.name.clone()),
                senders: names(project, &senders),
                receivers: names(project, &receivers),
                interface: interface.map(|interface| Key::new(Kind::Interface, interface.id)),
                interface_name: interface.map(|interface| interface.name.clone()),
                element: element.map(|element| Key::new(Kind::DataElement, element.id)),
                element_name: element.map(|element| element.name.clone()),
                data_type: data_type.map(|data_type| Key::new(Kind::DataType, data_type.id)),
                data_type_name: data_type.map(|data_type| data_type.name.clone()),
                status: status.into(),
                exported: element.is_some_and(|element| {
                    exported.contains(&Key::new(Kind::DataElement, element.id))
                }),
            }
        })
        .collect();
    rows.sort_by(|left, right| left.signal_name.cmp(&right.signal_name));
    rows
}

fn root_pdu(comm: &Comm, id: PduId) -> PduId {
    let mut current = id;
    while let Some(parent) = comm
        .secured_parent(current)
        .or_else(|| comm.multiplexed_parent(current))
        .or_else(|| comm.pdu_container(current))
    {
        if parent == current {
            break;
        }
        current = parent;
    }
    current
}

fn effective_senders(project: &Project, signal: &Signal, root: Option<PduId>) -> Vec<EcuId> {
    let overrides = project.comm.signal_relation_senders(signal.id);
    if !overrides.is_empty() {
        return overrides;
    }
    let Some(root) = root else {
        return vec![];
    };
    let mut senders = project.comm.pdu_senders(root);
    if senders.is_empty()
        && let Some(frame) = project.comm.carrying_frame(root)
    {
        senders = project.comm.frame_relation_senders(frame);
    }
    senders
}

fn names(project: &Project, ids: &[EcuId]) -> Vec<String> {
    let mut names: Vec<String> = ids
        .iter()
        .filter_map(|id| project.comm.ecu(*id))
        .map(|ecu| ecu.name.clone())
        .collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mock, model};

    fn generated() -> Project {
        let mut project = mock::sample(None);
        model::apply_generation(&mut project);
        project
    }

    #[test]
    fn a_signal_traces_to_its_frame_ecus_and_interface_material() {
        let project = generated();
        let rows = traceability(&project);
        let engine = rows
            .iter()
            .find(|row| row.signal_name == "EngineSpeed")
            .expect("EngineSpeed");
        assert_eq!(engine.pdu.as_deref(), Some("EngineStatus"));
        assert_eq!(engine.frame.as_deref(), Some("EngineStatus"));
        assert_eq!(engine.network.as_deref(), Some("CanPt"));
        assert_eq!(engine.senders, vec!["EngineControl"]);
        assert!(
            engine
                .receivers
                .contains(&"TransmissionControl".to_string())
                && engine.receivers.contains(&"ClusterDisplay".to_string())
        );
        assert_eq!(engine.interface_name.as_deref(), Some("EngineStatus"));
        assert_eq!(engine.element_name.as_deref(), Some("EngineSpeed"));
        assert_eq!(engine.data_type_name.as_deref(), Some("EngineSpeed"));
        assert_eq!(engine.status, "Mapped");
        assert!(engine.exported);
    }

    #[test]
    fn a_signal_without_a_data_element_is_unmapped() {
        let mut project = generated();
        let signal = project
            .comm
            .signals
            .iter()
            .find(|signal| signal.name == "EngineSpeed")
            .expect("EngineSpeed")
            .id;
        project
            .model
            .elements
            .retain(|element| element.source_signal != Some(signal));
        let rows = traceability(&project);
        let engine = rows
            .iter()
            .find(|row| row.signal_name == "EngineSpeed")
            .expect("EngineSpeed");
        assert_eq!(engine.status, "Unmapped");
        assert!(!engine.exported);
        assert!(engine.element_name.is_none());
    }
}
