//! Text-mode graphical trace view.
//!
//! The terminal workbench renders one selected cross-layer trace row as a
//! node/edge diagram. It is a pure projection of `CrossLayerTraceRow`; no
//! domain facts are invented here.

use crate::model::system_trace::CrossLayerTraceRow;

fn node(title: &str, value: &str) -> Vec<String> {
    let value = if value.trim().is_empty() {
        "—"
    } else {
        value
    };
    vec![
        format!("┌─ {title}"),
        format!("│  {value}"),
        "├─▼".to_string(),
    ]
}

pub fn trace_graph_lines(trace: &CrossLayerTraceRow) -> Vec<String> {
    let mut lines = vec![
        format!(
            "┌─ Trace lane [{}]  {}",
            trace.status,
            trace.mapping_name.as_deref().unwrap_or("no system mapping")
        ),
        "│".into(),
    ];
    let comm = [
        trace.network.as_deref().unwrap_or("—"),
        trace.frame.as_deref().unwrap_or("—"),
        trace.pdu.as_deref().unwrap_or("—"),
    ]
    .join(" / ");
    lines.extend(node("Communication: Network / Frame / PDU", &comm));
    lines.extend(node(
        "SystemSignal / I-Signal",
        &format!(
            "{} / {}  (SysID {})",
            trace.system_signal_name.as_deref().unwrap_or("—"),
            trace.signal_name.as_deref().unwrap_or("—"),
            trace
                .system_signal
                .map(|id| id.get().to_string())
                .unwrap_or_else(|| "—".into())
        ),
    ));
    let senders = if trace.senders.is_empty() {
        "—".into()
    } else {
        trace.senders.join(", ")
    };
    let receivers = if trace.receivers.is_empty() {
        "—".into()
    } else {
        trace.receivers.join(", ")
    };
    lines.extend(node(
        "Communication endpoints",
        &format!("TX: {senders}   RX: {receivers}"),
    ));
    let interface = match (
        &trace.interface_name,
        &trace.element_name,
        &trace.data_type_name,
    ) {
        (Some(interface), Some(element), Some(data_type)) => {
            format!("{interface}.{element} : {data_type}")
        }
        (Some(interface), Some(element), None) => format!("{interface}.{element}"),
        _ => trace.mapping_name.clone().unwrap_or_else(|| "—".into()),
    };
    lines.extend(node("Dictionary Interface / DataElement", &interface));
    let endpoint = match (&trace.component_name, &trace.port_name) {
        (Some(component), Some(port)) => format!(
            "{component}.{port} ({})",
            trace.port_direction.as_deref().unwrap_or("?")
        ),
        (Some(component), None) => component.clone(),
        _ => trace.prototype_name.clone().unwrap_or_else(|| "—".into()),
    };
    lines.extend(node("SWC Component / Port", &endpoint));
    let instance = match (
        &trace.composition_name,
        &trace.prototype_name,
        &trace.component_name,
    ) {
        (Some(composition), Some(prototype), Some(component)) => {
            format!("{composition}.{prototype} : {component}")
        }
        (Some(composition), Some(prototype), None) => format!("{composition}.{prototype}"),
        _ => trace.component_name.clone().unwrap_or_else(|| "—".into()),
    };
    lines.extend(node("Composition / Prototype Instance", &instance));
    let behavior = match (&trace.runnable_name, &trace.data_access_name) {
        (Some(runnable), Some(access)) => format!("{runnable} → {access}"),
        (Some(runnable), None) => runnable.clone(),
        _ => "—".into(),
    };
    lines.extend(node("Runnable / DataAccess", &behavior));
    // Final fan-out node has no trailing edge.
    lines.push("┌─ Simulink / ECU targets".into());
    lines.push(format!(
        "│  Simulink: {}",
        trace.simulink_element.as_deref().unwrap_or("—")
    ));
    let ecus = if trace.ecus.is_empty() {
        "—".into()
    } else {
        trace.ecus.join(", ")
    };
    lines.push(format!("│  ECUs: {ecus}"));
    if trace.status != "Mapped" {
        lines.push("│  ! Unmapped SystemSignal: create a SystemMapping to reach software.".into());
    }
    lines.push("└────────────────".into());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_projects_all_layers_and_fanout() {
        let project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        let rows = crate::model::system_trace::cross_layer_trace(&project);
        let mapped = rows
            .iter()
            .find(|row| row.status == "Mapped")
            .expect("mapped row");
        let lines = trace_graph_lines(mapped).join("\n");
        assert!(lines.contains("Network / Frame / PDU"), "{lines}");
        assert!(lines.contains("SystemSignal / I-Signal"), "{lines}");
        assert!(
            lines.contains("Dictionary Interface / DataElement"),
            "{lines}"
        );
        assert!(lines.contains("SWC Component / Port"), "{lines}");
        assert!(
            lines.contains("Composition / Prototype Instance"),
            "{lines}"
        );
        assert!(lines.contains("Runnable / DataAccess"), "{lines}");
        assert!(lines.contains("Simulink / ECU targets"), "{lines}");
        assert!(
            lines.contains("SpeedOut") || lines.contains("SpeedIn"),
            "{lines}"
        );
        assert!(lines.contains("EngineControl"), "{lines}");
        let mut unmapped = mapped.clone();
        unmapped.status = "Unmapped".into();
        let lines = trace_graph_lines(&unmapped).join("\n");
        assert!(lines.contains("Unmapped SystemSignal"), "{lines}");
    }
}
