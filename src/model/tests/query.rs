//! The normalized query model and its reverse indices.

use super::*;
use crate::model::SystemSignalId;
use crate::model::query::{AutosarModel, SignalDirection};

#[test]
fn the_query_model_joins_ecu_signals_and_network_types() {
    let mut project = sample();
    apply_generation(&mut project);
    let model = AutosarModel::build(&project.comm, &project.model);

    let ecu = project.comm.ecus[0].id;
    let signals = model.get_signals_by_ecu(ecu);
    assert!(!signals.is_empty(), "the first sample ECU has signals");
    assert!(
        signals.iter().any(|signal| signal.data_element.is_some()),
        "generated elements are joined back to their I-Signals"
    );
    assert!(
        signals.iter().all(|signal| {
            matches!(
                signal.direction,
                SignalDirection::Sender | SignalDirection::Receiver | SignalDirection::Both
            )
        }),
        "every indexed signal has a direction"
    );

    let network = project.comm.networks[0].id;
    let physical = model.get_physical_signals_by_network(network);
    assert!(
        !physical.is_empty(),
        "the first sample network carries signals"
    );
    assert!(
        physical
            .iter()
            .any(|signal| signal.application_type.is_some() && signal.unit.is_some()),
        "the network query joins the application type and unit"
    );
}

#[test]
fn one_system_signal_can_have_several_i_signal_instances() {
    let mut project = sample();
    let first = project.comm.signals[0].id;
    let first_pdu = project.comm.pdu_of(first).expect("the first mapping");
    let second = project
        .comm
        .signals
        .iter()
        .find(|signal| {
            project
                .comm
                .pdu_of(signal.id)
                .is_some_and(|pdu| pdu != first_pdu)
        })
        .expect("a signal in another PDU")
        .id;
    let id = SystemSignalId(project.comm.system_signals.len() as u32);
    project.comm.system_signals.push(SystemSignal {
        id,
        name: "SharedLogicalSignal".into(),
    });
    project.comm.signal_mut(first).unwrap().system_signal = Some(id);
    project.comm.signal_mut(second).unwrap().system_signal = Some(id);
    apply_generation(&mut project);

    assert_eq!(
        project.comm.fanout_of(first).len(),
        2,
        "both I-Signals instantiate the logical signal"
    );
    let senders = project.comm.system_signal_senders(first);
    let receivers = project.comm.system_signal_receivers(first);
    assert!(!senders.is_empty() || !receivers.is_empty());

    let model = AutosarModel::build(&project.comm, &project.model);
    assert_eq!(
        model.isignals_by_system_signal[&id].len(),
        2,
        "the normalized table points both instances at one SystemSignal"
    );
    assert_eq!(model.system_signals[&id].name, "SharedLogicalSignal");
}
