//! Matrix edit tests: ids, relations, refusal paths and generation after an edit.

use super::soad::SoAdRouteEdit;
use super::*;
use crate::model;

fn project() -> Project {
    let mut project = crate::mock::sample(None);
    model::apply_generation(&mut project);
    project
}

#[test]
fn soad_sockets_and_bundles_are_created_validated_and_deleted() {
    let mut project = project();
    let network = project
        .comm
        .networks
        .iter()
        .find(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
        .cloned()
        .expect("the sample has an Ethernet network");
    let ecu = project
        .comm
        .ecus_of_network(network.id)
        .first()
        .copied()
        .expect("the sample has an ECU on Ethernet");
    let vlan = network.vlans.first().copied();

    let client = save_socket(
        &mut project,
        &SoAdSocketEdit {
            name: "TestClient".into(),
            network: Some(network.id.get()),
            vlan_id: vlan,
            ecu: Some(ecu.get()),
            endpoint: Some("clientAep".into()),
            ip_address: Some("10.20.0.1".into()),
            network_mask: Some("255.255.255.0".into()),
            address_source: Some("FIXED".into()),
            default_gateway: Some("10.20.0.254".into()),
            transport: "UDP".into(),
            port: Some(40000),
            ..Default::default()
        },
    )
    .expect("the socket is valid");
    let server = save_socket(
        &mut project,
        &SoAdSocketEdit {
            name: "TestServer".into(),
            network: Some(network.id.get()),
            vlan_id: vlan,
            ecu: Some(ecu.get()),
            endpoint: Some("serverAep".into()),
            ip_address: Some("10.20.0.2".into()),
            network_mask: Some("255.255.255.0".into()),
            address_source: Some("FIXED".into()),
            default_gateway: None,
            transport: "TCP".into(),
            port: Some(40001),
            ..Default::default()
        },
    )
    .expect("the second socket is valid");
    assert!(
        save_socket(
            &mut project,
            &SoAdSocketEdit {
                name: "DuplicateAddress".into(),
                network: Some(network.id.get()),
                vlan_id: vlan,
                ecu: Some(ecu.get()),
                ip_address: Some("10.20.0.1".into()),
                transport: "UDP".into(),
                port: Some(40002),
                ..Default::default()
            },
        )
        .is_err(),
        "a duplicate IPv4 address must be refused"
    );

    let pdu = project.comm.pdus[0].id;
    let bundle = save_bundle(
        &mut project,
        &SoAdBundleEdit {
            name: "TestBundle".into(),
            network: Some(network.id.get()),
            vlan_id: vlan,
            client: Some(client),
            server: Some(server),
            pdus: vec![SoAdRouteEdit {
                pdu: pdu.get(),
                header_id: Some(7),
                routing_groups: vec!["/Test/Routing".into()],
            }],
            ..Default::default()
        },
    )
    .expect("the bundle is valid");
    assert!(
        project.comm.soad_diagnostics().is_empty(),
        "{:?}",
        project.comm.soad_diagnostics()
    );
    assert_eq!(
        rename_routing_group(&mut project, "Routing", "RenamedGroup").expect("the group is routed"),
        1
    );
    assert_eq!(
        project.comm.soad_bundle(bundle).expect("bundle").pdus[0].routing_groups,
        vec!["/Test/RenamedGroup".to_string()]
    );
    assert!(rename_routing_group(&mut project, "Missing", "Other").is_err());
    assert_eq!(
        delete_routing_group(&mut project, "RenamedGroup").expect("the group is routed"),
        1
    );
    assert!(
        project.comm.soad_bundle(bundle).expect("bundle").pdus[0]
            .routing_groups
            .is_empty()
    );

    assert!(delete_socket(&mut project, client));
    assert_eq!(
        project
            .comm
            .soad_bundle(bundle)
            .and_then(|bundle| bundle.client),
        None,
        "deleting the client must clear the bundle reference"
    );
    assert!(
        project
            .comm
            .soad_diagnostics()
            .iter()
            .any(|issue| issue.code == "RXA-1154"),
        "the now-incomplete bundle is reported"
    );
    assert!(delete_bundle(&mut project, bundle));
    assert!(project.comm.soad_bundle(bundle).is_none());
}

#[test]
fn an_added_object_takes_an_id_nothing_else_holds() {
    let mut project = project();
    let pdu = project.comm.pdus[0].id;
    let first = add_signal(&mut project, "AddedSignal", pdu.get(), 0, 8).expect("the PDU is there");
    let second = add_signal(&mut project, "AddedAgain", pdu.get(), 8, 8).expect("the PDU is there");
    assert!(
        second > first,
        "ids must climb above what the matrix already used"
    );
    let ids: BTreeSet<model::IsignalId> = project.comm.signals.iter().map(|s| s.id).collect();
    assert_eq!(
        ids.len(),
        project.comm.signals.len(),
        "two signals share one id"
    );
    assert!(
        project
            .comm
            .pdus
            .iter()
            .find(|carried| carried.id == pdu)
            .is_some_and(|carried| {
                project
                    .comm
                    .pdu_signal_ids(carried.id)
                    .contains(&model::IsignalId(second))
            }),
        "an added signal must sit in its PDU's list too, or generation never sees it"
    );
}

/// Deleting a PDU has to take its signals; a signal with no PDU cannot be reached
/// by any later step, so leaving it behind would be inventing an object.
#[test]
fn deleting_a_pdu_takes_its_signals_and_leaves_no_reference_behind() {
    let mut project = project();
    let pdu = project
        .comm
        .pdus
        .iter()
        .find(|carried| !project.comm.pdu_signal_ids(carried.id).is_empty())
        .map(|carried| Key::new(Kind::Pdu, carried.id))
        .expect("the sample has a PDU with signals");
    let impact = delete_impact(&project, pdu);
    assert_eq!(impact.pdus, 1);
    assert!(
        impact.signals > 0,
        "the dialog must count the signals: {impact:?}"
    );

    let removal = delete(&mut project, pdu);
    assert_eq!(removal.signals, impact.signals);
    assert_eq!(
        project.comm.pdus.iter().filter(|c| c.id == pdu.id).count(),
        0,
        "the PDU must be gone"
    );
    assert!(
        project
            .comm
            .signals
            .iter()
            .all(|signal| project.comm.pdu_of(signal.id).is_some()),
        "a signal was left pointing at the deleted PDU"
    );
    assert!(
        project.comm.pdus.iter().all(|carried| project
            .comm
            .pdu_signal_ids(carried.id)
            .iter()
            .all(|id| project.comm.signal(*id).is_some())),
        "a PDU still lists a signal that is gone"
    );
    assert!(
        project.comm.groups.iter().all(|group| project
            .comm
            .group_members(group.id)
            .iter()
            .all(|id| project.comm.signal(*id).is_some())),
        "a signal group still lists a signal that is gone"
    );
}

#[test]
fn a_removal_names_everything_it_takes() {
    let project = project();
    let frame = project.comm.frames[0].name.clone();
    let impact = delete_impact(&project, Key::new(Kind::Frame, project.comm.frames[0].id));
    let sentence = impact.sentence();
    assert!(
        sentence.contains(&frame) && sentence.contains("frame"),
        "the sentence must name the object: {sentence}"
    );
    let gone = delete_impact(
        &project,
        Key::new(Kind::Network, project.comm.networks[0].id),
    );
    assert!(
        gone.frames > 0,
        "a network delete must count the frames that lose it"
    );
    let ghost = delete_impact(&project, Key::new(Kind::Signal, u32::MAX - 3));
    assert!(
        ghost.is_nothing() && ghost.sentence().contains("no longer in the matrix"),
        "an id that is not in the matrix must say so, not count zero of everything: {}",
        ghost.sentence()
    );
}

/// Deleting the last ECU of a PDU must not leave a sender id that nothing answers.
#[test]
fn deleting_an_ecu_clears_the_relations_it_was_in() {
    let mut project = project();
    let sender = project
        .comm
        .pdus
        .iter()
        .find(|carried| {
            !project.comm.pdu_relation_senders(carried.id).is_empty()
                && !project.comm.pdu_relation_receivers(carried.id).is_empty()
        })
        .cloned()
        .expect("the sample has a PDU with a sender and receivers");
    let ecu = Key::new(Kind::Ecu, project.comm.pdu_relation_senders(sender.id)[0]);
    let removal = delete(&mut project, ecu);
    assert!(!removal.is_nothing());
    let after = project.comm.pdu(sender.id).expect("the PDU is still there");
    assert!(
        project.comm.pdu_relation_senders(after.id).is_empty(),
        "the deleted ECU is still the sender"
    );
    assert!(
        project
            .comm
            .pdu_relation_receivers(after.id)
            .iter()
            .all(|id| project.comm.ecu(*id).is_some()),
        "a receiver points at the deleted ECU"
    );
    assert!(
        project.comm.networks.iter().all(|network| project
            .comm
            .ecus_of_network(network.id)
            .iter()
            .all(|id| project.comm.ecu(*id).is_some())),
        "a network still lists the deleted ECU"
    );
    assert!(
        !project.export_ecus.contains(&model::EcuId(ecu.id)),
        "the export scope still ticks an ECU that is gone"
    );
}

/// Regeneration after a delete is what proves the matrix is still consistent: it
/// must neither panic nor lose a signal that is still there.
#[test]
fn the_matrix_still_generates_after_a_delete() {
    let mut project = project();
    let signal = project.comm.signals[2].id;
    delete(&mut project, Key::new(Kind::Signal, signal));
    let report = model::apply_generation(&mut project);
    let remaining = project.comm.signals.len();
    assert_eq!(
        project
            .model
            .elements
            .iter()
            .filter(|element| element
                .source_signal
                .is_some_and(|id| project.comm.signal(id).is_some()))
            .count(),
        project
            .model
            .elements
            .iter()
            .filter(|element| element.source_signal.is_some())
            .count(),
        "a data element traces to a signal the matrix no longer has"
    );
    assert!(remaining > 0, "the delete must not empty the matrix");
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.kind == model::ReportKind::Removed
                || line.kind == model::ReportKind::Skipped),
        "generation owes a line for what the delete took away: {:?}",
        report.headline()
    );
}

#[test]
fn a_relation_is_only_moved_when_both_ends_exist() {
    let mut project = project();
    let signal = project.comm.signals[0].id;
    assert!(
        !move_signal(&mut project, signal.get(), u32::MAX - 7),
        "moving a signal into a PDU that is not in the matrix must be refused"
    );
    let current = project
        .comm
        .signal_pdu_id(signal)
        .expect("the signal mapping");
    let target = project
        .comm
        .pdus
        .iter()
        .find(|carried| carried.id != current)
        .map(|carried| carried.id)
        .expect("the sample has more than one PDU");
    assert!(move_signal(&mut project, signal.get(), target.get()));
    assert_eq!(project.comm.signal_pdu_id(signal), Some(target));
    assert!(
        project
            .comm
            .pdu(target)
            .is_some_and(|carried| project.comm.pdu_signal_ids(carried.id).contains(&signal)),
        "the new PDU must list the signal it now carries"
    );
    assert!(
        project
            .comm
            .pdus
            .iter()
            .filter(|carried| carried.id != target)
            .all(|carried| !project.comm.pdu_signal_ids(carried.id).contains(&signal)),
        "the old PDU still lists the moved signal"
    );
}

/// Two objects of one kind cannot share an ARXML name, and an empty one cannot be
/// written at all, so a new object is refused rather than made un-writable.
/// The point of adding matrix objects is that generation sees them, so this checks
/// every kind reaches the interface model, and that a name a sibling already holds
/// cannot be taken.
#[test]
fn each_kind_can_be_added_renamed_and_generated_from() {
    let mut project = project();
    let ecu = add_ecu(&mut project, "TrailerController").expect("a fresh name");
    let network = add_network(&mut project, "TrailerBus").expect("a fresh name");
    let frame = add_frame(&mut project, "TrailerStatus", network).expect("the network is there");
    let pdu = add_pdu(&mut project, "TrailerData").expect("a fresh name");
    let signal = add_signal(&mut project, "TrailerLamp", pdu, 0, 8).expect("the PDU is there");
    let group = add_group(&mut project, "TrailerLamps").expect("a fresh name");
    assert!(
        add_frame(&mut project, "Orphan", 777_777).is_none(),
        "no such network"
    );

    assert!(link_pdu_frame(&mut project, pdu, Some(frame)));
    assert!(set_pdu_ecus(&mut project, pdu, ecu, &[]));
    let before = project.model.elements.len();
    let report = model::apply_generation(&mut project);
    assert_eq!(
        project.model.elements.len(),
        before + 1,
        "the new signal must add one data element, and no other: {}",
        report.headline()
    );
    let made = project
        .model
        .elements
        .iter()
        .find(|element| element.source_signal == Some(model::IsignalId(signal)))
        .expect("the new signal must produce a data element");
    let interface = project
        .model
        .interface(made.interface_id)
        .expect("its interface");
    assert_eq!(
        interface.name, "TrailerStatus",
        "a frame added to the matrix must group its signals the same way"
    );

    let sibling = project
        .comm
        .ecus
        .iter()
        .find(|other| other.id != ecu)
        .map(|other| other.name.clone())
        .expect("the sample has other ECUs");
    assert!(
        !rename(&mut project, Key::new(Kind::Ecu, ecu), &sibling),
        "two ECUs cannot answer to {sibling}"
    );
    assert_eq!(project.comm.ecu(ecu).unwrap().name, "TrailerController");
    assert!(rename(
        &mut project,
        Key::new(Kind::Ecu, ecu),
        "  TractorUnit  "
    ));
    assert_eq!(project.comm.ecu(ecu).unwrap().name, "TractorUnit");
    assert!(
        !rename(&mut project, Key::new(Kind::SignalGroup, group), " "),
        "an empty name cannot be written"
    );
    assert_eq!(
        project.comm.groups.len(),
        6,
        "the sample's five groups plus the new one"
    );
}

#[test]
fn an_added_object_must_have_a_name_the_matrix_does_not_already_use() {
    let mut project = project();
    let taken = project.comm.pdus[0].name.clone();
    assert!(
        add_pdu(&mut project, &taken).is_none(),
        "a second PDU called {taken:?} must be refused"
    );
    assert!(
        add_pdu(&mut project, "   ").is_none(),
        "a PDU with no name must be refused"
    );
    assert_eq!(
        add_pdu(&mut project, " NewOne ").expect("a fresh name is accepted"),
        project
            .comm
            .pdus
            .iter()
            .map(|carried| carried.id)
            .max()
            .unwrap_or(model::PduId::NONE),
        "the accepted PDU must be the last one in the matrix"
    );
    assert_eq!(
        project
            .comm
            .pdus
            .last()
            .map(|carried| carried.name.as_str()),
        Some("NewOne"),
        "the name must be written without the padding"
    );
    assert_eq!(
        project
            .comm
            .pdus
            .iter()
            .filter(|carried| carried.name == taken)
            .count(),
        1,
        "the refused add must not have created a second {taken}"
    );
}

/// Deleting a signal is only half the story: the data element it produced must not
/// go on claiming a signal the matrix no longer holds.
#[test]
fn a_deleted_signal_leaves_a_named_orphan_behind() {
    let mut project = project();
    let signal = project
        .model
        .elements
        .iter()
        .find_map(|element| element.source_signal)
        .expect("the sample maps signals into elements");
    let removal = delete(&mut project, Key::new(Kind::Signal, signal));
    assert!(!removal.is_nothing());
    assert!(
        removal.elements > 0,
        "the dialog must count the elements that lose their signal: {removal:?}"
    );
    let report = model::apply_generation(&mut project);
    let removed: Vec<&model::ReportLine> = report
        .lines
        .iter()
        .filter(|line| line.kind == model::ReportKind::Removed)
        .collect();
    assert!(
        !removed.is_empty()
            && removed
                .iter()
                .all(|line| line.reason.contains("no longer in the imported matrix")),
        "generation must name the element it drops with the signal: {:?}",
        removed.iter().map(|line| &line.reason).collect::<Vec<_>>()
    );
    assert!(
        project.model.elements.iter().all(|element| element
            .source_signal
            .is_none_or(|id| project.comm.signal(id).is_some())),
        "an element was left tracing to a signal the matrix no longer has"
    );
}

/// A delete frees an id, and the next object added takes the highest id back. If a
/// tick list still holds the dead id, the new object is silently pre-ticked.
#[test]
fn a_deleted_object_frees_its_id_from_every_list_that_holds_ids() {
    let mut project = project();
    let ecu = project
        .comm
        .ecus
        .iter()
        .map(|other| other.id)
        .max()
        .expect("ECUs");
    let pdu = project
        .comm
        .pdus
        .iter()
        .map(|other| other.id)
        .max()
        .expect("PDUs");
    project.export_ecus = project.comm.ecus.iter().map(|other| other.id).collect();
    project.rules.excluded_pdus.push(pdu);

    delete(&mut project, Key::new(Kind::Ecu, ecu));
    delete(&mut project, Key::new(Kind::Pdu, pdu));
    assert!(
        !project.export_ecus.contains(&ecu),
        "a dead ECU is still ticked"
    );
    assert!(
        !project.rules.excluded_pdus.contains(&pdu),
        "a dead PDU is still excluded"
    );

    let again = add_ecu(&mut project, "ReusedSlot").expect("a fresh name");
    assert_eq!(again, ecu, "the freed id is handed out again");
    assert!(
        !project.export_ecus.contains(&model::EcuId(again)),
        "a brand new ECU must not inherit the tick list of the one it replaced"
    );
    let pdu_again = add_pdu(&mut project, "ReusedPdu").expect("a fresh name");
    assert_eq!(pdu_again, pdu);
    assert!(
        !project
            .rules
            .excluded_pdus
            .contains(&model::PduId(pdu_again)),
        "a brand new PDU must not inherit the exclusions of the one it replaced"
    );
}

#[test]
fn choosing_a_base_type_sets_signedness_and_checks_width() {
    let mut project = project();
    let narrow = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.length == 2)
        .cloned()
        .expect("the sample has a 2-bit signal");
    let sint8 = project
        .comm
        .base_type_by_name("sint8")
        .expect("the platform catalog")
        .id;
    apply_edit(
        &mut project,
        Key::new(Kind::Signal, narrow.id),
        &MatrixEdit {
            base_type: Some(Some(sint8.get())),
            ..Default::default()
        },
    )
    .expect("a 2-bit signal fits sint8");
    let updated = project.comm.signal(narrow.id).expect("the signal");
    assert_eq!(updated.base_type, Some(sint8));
    assert!(
        updated.signed,
        "the base type's encoding decides signedness"
    );

    let wide = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.length == 16)
        .cloned()
        .expect("the sample has a 16-bit signal");
    let uint8 = project
        .comm
        .base_type_by_name("uint8")
        .expect("the platform catalog")
        .id;
    let error = apply_edit(
        &mut project,
        Key::new(Kind::Signal, wide.id),
        &MatrixEdit {
            base_type: Some(Some(uint8.get())),
            ..Default::default()
        },
    )
    .expect_err("16 bits do not fit uint8");
    assert!(error.contains("does not fit base type"), "{error}");
    assert_eq!(
        project.comm.signal(wide.id).unwrap().base_type,
        wide.base_type
    );
}

#[test]
fn a_signal_range_that_cannot_fit_is_saved_as_a_warning() {
    let mut project = project();
    let signal = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineTemperature")
        .cloned()
        .expect("the sample has a scaled temperature signal");
    let key = Key::new(Kind::Signal, signal.id);
    apply_edit(
        &mut project,
        key,
        &MatrixEdit {
            min: Some(Some(0.0)),
            max: Some(Some(300.0)),
            ..Default::default()
        },
    )
    .expect("an out-of-domain range is reviewable, not a refused edit");
    let warnings: Vec<&model::Diagnostic> = project
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "RXA-1149" && diagnostic.object == Some(key))
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:#?}");
    assert_eq!(warnings[0].phase, model::Phase::Validation);
    assert!(
        warnings[0].message.contains("8-bit unsigned"),
        "{}",
        warnings[0].message
    );

    apply_edit(
        &mut project,
        key,
        &MatrixEdit {
            max: Some(Some(80.0)),
            ..Default::default()
        },
    )
    .expect("the range now fits the signal");
    assert!(
        !project
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "RXA-1149" && diagnostic.object == Some(key)),
        "fixing the range must clear the warning"
    );

    apply_edit(
        &mut project,
        key,
        &MatrixEdit {
            init_value: Some(Some(250.0)),
            ..Default::default()
        },
    )
    .expect("the raw initial value fits the signal width");
    let warning = project
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "RXA-1149" && diagnostic.object == Some(key))
        .expect("the raw initial value maps outside the physical range");
    assert!(
        warning.message.contains("physical 85"),
        "{}",
        warning.message
    );
}

#[test]
fn deleting_a_signal_drops_its_range_warning() {
    let mut project = project();
    let signal = project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == "EngineTemperature")
        .cloned()
        .expect("the sample has a scaled temperature signal");
    let key = Key::new(Kind::Signal, signal.id);
    apply_edit(
        &mut project,
        key,
        &MatrixEdit {
            min: Some(Some(0.0)),
            max: Some(Some(300.0)),
            ..Default::default()
        },
    )
    .expect("the range is reviewable");
    delete(&mut project, key);
    assert!(
        !project
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "RXA-1149" && diagnostic.object == Some(key)),
        "a warning about a deleted signal must not survive it"
    );
}

#[test]
fn a_frame_and_its_pdu_agree_in_both_directions() {
    let mut project = project();
    let pdu = project.comm.pdus[0].id;
    let frame = project.comm.frames[0].id;
    assert!(link_pdu_frame(&mut project, pdu.get(), Some(frame.get())));
    assert_eq!(project.comm.pdu_frame(pdu), Some(frame));
    assert_eq!(project.comm.frame_pdu_id(frame), Some(pdu));
    // Moving the PDU to another frame must release the first one.
    let other = project.comm.frames[1].id;
    assert!(link_pdu_frame(&mut project, pdu.get(), Some(other.get())));
    assert_eq!(
        project.comm.frame_pdu_id(frame),
        None,
        "the frame the PDU left still points at it"
    );
    assert!(link_pdu_frame(&mut project, pdu.get(), None));
    assert!(
        project
            .comm
            .frames
            .iter()
            .all(|f| project.comm.frame_pdu_id(f.id) != Some(pdu))
    );
}

/// A new object is only worth having if generation sees it, so the form's create
/// path is checked through to the interface model.
#[test]
fn a_new_signal_lands_in_its_pdu_and_generates() {
    let mut project = project();
    let pdu = project
        .comm
        .pdus
        .iter()
        .find(|pdu| !project.comm.pdu_signal_ids(pdu.id).is_empty())
        .map(|pdu| pdu.id)
        .expect("a PDU with signals");
    let id = create(
        &mut project,
        Kind::Signal,
        &MatrixEdit {
            name: Some("BrakeLamp".into()),
            pdu: Some(pdu.get()),
            start_bit: Some(56),
            length: Some(1),
            ..Default::default()
        },
    )
    .expect("a fresh signal");
    assert!(project.comm.signal(model::IsignalId(id)).is_some());
    assert!(
        project
            .comm
            .pdu_signal_ids(pdu)
            .contains(&model::IsignalId(id)),
        "the PDU must list the signal it now carries"
    );
    assert!(project.matrix_edited);
    model::apply_generation(&mut project);
    assert!(
        project
            .model
            .elements
            .iter()
            .any(|element| element.source_signal == Some(model::IsignalId(id))),
        "the new signal must produce a data element"
    );
}

#[test]
fn an_edit_that_does_not_fit_is_refused_and_writes_nothing() {
    let mut project = project();
    let signal = project.comm.signals[0].clone();
    let before = project.comm.signal_start_bit(signal.id);
    let error = apply_edit(
        &mut project,
        Key::new(Kind::Signal, signal.id),
        &MatrixEdit {
            start_bit: Some(60),
            length: Some(8),
            ..Default::default()
        },
    )
    .expect_err("8 bits at bit 60 cannot fit an 8-byte PDU");
    assert!(error.contains("do not fit"), "{error}");
    let after = project.comm.signal_start_bit(signal.id);
    assert_eq!(
        (after, signal.length),
        (before, signal.length),
        "the refused edit must leave the signal as it was"
    );
    assert!(!project.matrix_edited, "a refused edit is not an edit");
}

#[test]
fn a_pdu_cannot_shrink_over_the_signals_it_carries() {
    let mut project = project();
    let pdu = project
        .comm
        .pdus
        .iter()
        .find(|pdu| {
            project.comm.pdu_signal_ids(pdu.id).iter().any(|id| {
                project.comm.signal(*id).is_some_and(|signal| {
                    project.comm.signal_start_bit(*id).unwrap_or(0) + signal.length > 8
                })
            })
        })
        .cloned()
        .expect("the sample has a PDU whose signals need more than one byte");
    let error = apply_edit(
        &mut project,
        Key::new(Kind::Pdu, pdu.id),
        &MatrixEdit {
            length: Some(1),
            ..Default::default()
        },
    )
    .expect_err("one byte cannot hold signals that end past bit 8");
    assert!(error.contains("needs at least"), "{error}");
    assert_eq!(
        project.comm.pdu(pdu.id).unwrap().length,
        pdu.length,
        "the refused length must not be written"
    );
}

#[test]
fn two_frames_on_one_network_cannot_share_a_can_identifier() {
    let mut project = project();
    let first = project
        .comm
        .frames
        .iter()
        .find(|frame| frame.can_id != 0)
        .cloned()
        .expect("a frame with an identifier");
    let second = project
        .comm
        .frames
        .iter()
        .find(|frame| frame.id != first.id && frame.network == first.network)
        .map(|frame| frame.id)
        .expect("two frames on one network");
    let error = apply_edit(
        &mut project,
        Key::new(Kind::Frame, second),
        &MatrixEdit {
            can_id: Some(first.can_id),
            ..Default::default()
        },
    )
    .expect_err("two frames on one network cannot answer to one identifier");
    assert!(error.contains("already used"), "{error}");
}

#[test]
fn a_refused_create_leaves_no_object_behind() {
    let mut project = project();
    let count = project.comm.signals.len();
    let pdu = project.comm.pdus[0].id;
    let error = create(
        &mut project,
        Kind::Signal,
        &MatrixEdit {
            name: Some("TooWide".into()),
            pdu: Some(pdu.get()),
            start_bit: Some(0),
            length: Some(65),
            ..Default::default()
        },
    )
    .expect_err("a 65-bit signal is not a thing");
    assert!(error.contains("1 to 64"), "{error}");
    assert_eq!(project.comm.signals.len(), count);
    assert!(
        !project
            .comm
            .signals
            .iter()
            .any(|signal| signal.name == "TooWide"),
        "the refused object must be rolled back, not left half-made"
    );
    assert!(!project.matrix_edited);
}

/// The PDU form writes the whole receiver list; the sender stays what it was
/// and can never appear in the receivers.
#[test]
fn the_pdu_form_replaces_the_receiver_list() {
    let mut project = project();
    let pdu = project
        .comm
        .pdus
        .iter()
        .find(|pdu| !project.comm.pdu_relation_senders(pdu.id).is_empty())
        .cloned()
        .expect("a PDU with a sender");
    let pdu_sender = project.comm.pdu_relation_senders(pdu.id)[0];
    let candidate = project
        .comm
        .ecus
        .iter()
        .find(|ecu| {
            ecu.id != pdu_sender
                && !project
                    .comm
                    .pdu_relation_receivers(pdu.id)
                    .contains(&ecu.id)
        })
        .map(|ecu| ecu.id)
        .expect("an ECU that is neither sender nor receiver yet");
    let key = Key::new(Kind::Pdu, pdu.id);

    apply_edit(
        &mut project,
        key,
        &MatrixEdit {
            receivers: Some(vec![candidate.get()]),
            ..Default::default()
        },
    )
    .expect("one existing ECU is a valid receiver list");
    let after = project.comm.pdu(pdu.id).expect("the PDU");
    assert_eq!(
        project.comm.pdu_relation_receivers(after.id),
        vec![candidate]
    );
    assert_eq!(
        project.comm.pdu_relation_senders(after.id),
        vec![pdu_sender],
        "receivers must not move the sender"
    );

    let error = apply_edit(
        &mut project,
        key,
        &MatrixEdit {
            receivers: Some(vec![pdu_sender.get()]),
            ..Default::default()
        },
    )
    .expect_err("the sender cannot receive its own PDU");
    assert!(error.contains("cannot also receive"), "{error}");

    let error = apply_edit(
        &mut project,
        key,
        &MatrixEdit {
            receivers: Some(vec![u32::MAX - 1]),
            ..Default::default()
        },
    )
    .expect_err("an ECU that is not in the matrix cannot receive");
    assert!(error.contains("not in the matrix"), "{error}");
}

/// Signal-group membership is the whole member list, kept sorted and unique;
/// creating a group with members does not leave it empty.
#[test]
fn the_group_form_replaces_and_sorts_its_members() {
    let mut project = project();
    let group = project.comm.groups[0].id;
    let ids: Vec<model::IsignalId> = project
        .comm
        .signals
        .iter()
        .take(3)
        .map(|signal| signal.id)
        .collect();
    apply_edit(
        &mut project,
        Key::new(Kind::SignalGroup, group),
        &MatrixEdit {
            signals: Some(vec![ids[2].get(), ids[0].get(), ids[2].get()]),
            ..Default::default()
        },
    )
    .expect("existing signals are valid members");
    assert_eq!(
        project.comm.group_members(group),
        vec![ids[0], ids[2]],
        "members are sorted and deduplicated"
    );

    let created = create(
        &mut project,
        Kind::SignalGroup,
        &MatrixEdit {
            name: Some("AddedMembers".into()),
            signals: Some(vec![ids[1].get()]),
            ..Default::default()
        },
    )
    .expect("a group with one member");
    assert_eq!(
        project.comm.group_members(created),
        vec![ids[1]],
        "create must write the membership, not leave the group empty"
    );

    let error = apply_edit(
        &mut project,
        Key::new(Kind::SignalGroup, group),
        &MatrixEdit {
            signals: Some(vec![u32::MAX - 1]),
            ..Default::default()
        },
    )
    .expect_err("a missing signal cannot be a member");
    assert!(error.contains("not a signal"), "{error}");
}

/// The built-in sample is also the naming example the Help page points at: a
/// frame and its PDU share one content stem, the sender is part of that stem,
/// no PDU keeps the old `P_` prefix, and a network carries a real CAN speed
/// description instead of an opaque `PT1`. Every name is CamelCase without
/// underscores, as the AUTOSAR SW-C naming guide asks.
#[test]
fn the_sample_uses_the_documented_naming_conventions() {
    let project = project();
    for frame in &project.comm.frames {
        let pdu = project
            .comm
            .frame_pdu_id(frame.id)
            .and_then(|id| project.comm.pdu(id))
            .expect("every sample frame carries its PDU");
        assert_eq!(
            frame.name, pdu.name,
            "frame and PDU must share one content stem"
        );
        assert!(
            !frame.name.contains('_'),
            "the sample frame {} must not use underscores",
            frame.name
        );
        assert!(
            !pdu.name.starts_with("P_"),
            "the element class already says PDU; {} must not use the old prefix",
            pdu.name
        );
        assert!(
            !frame.name.contains("Telltaib"),
            "the sample must not keep the Telltaib typo"
        );
    }
    for group in &project.comm.groups {
        assert!(
            !group.name.ends_with("Group") && !group.name.contains('_'),
            "the signal group {} must name its contents, without a kind suffix",
            group.name
        );
    }
    for ecu in &project.comm.ecus {
        assert!(
            !ecu.name.contains('_'),
            "the ECU {} must not use underscores",
            ecu.name
        );
    }
    let mut signal_names = std::collections::HashSet::new();
    for signal in &project.comm.signals {
        assert!(
            !signal.name.contains('_'),
            "the signal {} must not use underscores",
            signal.name
        );
        assert!(
            signal_names.insert(signal.name.as_str()),
            "the sample signal name {} must be unique",
            signal.name
        );
        assert!(
            signal.base_type.is_some(),
            "the sample signal {} must declare its storage type",
            signal.name
        );
    }
    assert!(
        project
            .comm
            .networks
            .iter()
            .any(|network| network.can_fd && network.data_rate.is_some())
            && project
                .comm
                .networks
                .iter()
                .any(|network| network.medium == "Ethernet"),
        "the sample must exercise CAN FD and Ethernet networks"
    );
    assert!(
        project
            .comm
            .frames
            .iter()
            .any(|frame| frame.ethernet.is_some() && frame.length > 8),
        "the sample must carry an Ethernet frame"
    );
    assert!(
        project
            .comm
            .frames
            .iter()
            .any(|frame| frame.extended && frame.length > 8),
        "the sample must carry an extended CAN FD frame"
    );
    assert!(
        project
            .comm
            .signals
            .iter()
            .any(|signal| !signal.values.is_empty()),
        "the sample must carry text-table encodings"
    );
    assert!(
        project.comm.units.len() >= 8 && !project.comm.compu_methods.is_empty(),
        "the sample must exercise the Unit and CompuMethod catalogs"
    );
    for network in &project.comm.networks {
        assert!(
            !network.name.contains('_'),
            "the sample network {} must use a descriptive CamelCase name",
            network.name
        );
        let expected = match network.medium.as_str() {
            "Ethernet" => "Ethernet, ",
            "CAN FD" => "CAN FD, ",
            _ => "CAN, ",
        };
        assert!(
            network.cluster.starts_with(expected) && network.cluster.ends_with(" bit/s"),
            "the sample cluster text {} must state the link speed",
            network.cluster
        );
    }
}

#[test]
fn ethernet_vlan_and_mac_edits_are_validated_and_normalized() {
    let mut project = project();
    let network = project
        .comm
        .networks
        .iter()
        .find(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
        .expect("the sample Ethernet network")
        .id;
    apply_edit(
        &mut project,
        Key::new(Kind::Network, network),
        &MatrixEdit {
            vlans: Some(vec![200, 100]),
            ..Default::default()
        },
    )
    .expect("add a VLAN without dropping the one a frame uses");
    assert_eq!(project.comm.network(network).unwrap().vlans, vec![100, 200]);
    for ecu in project.comm.ecus_of_network(network) {
        assert_eq!(
            project.comm.ecu_vlans(ecu, network),
            vec![100, 200],
            "a new VLAN is added to every ECU already on the network"
        );
        assert_eq!(
            project.comm.default_vlan(ecu, network),
            Some(100),
            "the first VLAN is the default for an unconfigured ECU"
        );
    }
    assert!(
        apply_edit(
            &mut project,
            Key::new(Kind::Network, network),
            &MatrixEdit {
                vlans: Some(vec![5000]),
                ..Default::default()
            },
        )
        .is_err(),
        "a VLAN above 4095 must be refused"
    );

    let camera_frame = project
        .comm
        .frames
        .iter()
        .find(|frame| frame.name == "CameraStatus")
        .expect("the sample Ethernet frame")
        .id;
    apply_edit(
        &mut project,
        Key::new(Kind::Frame, camera_frame),
        &MatrixEdit {
            frame_vlan: Some(Some(200)),
            ..Default::default()
        },
    )
    .expect("move the frame to the second VLAN");
    assert_eq!(project.comm.frame(camera_frame).unwrap().vlan_id, Some(200));
    assert!(
        apply_edit(
            &mut project,
            Key::new(Kind::Network, network),
            &MatrixEdit {
                vlans: Some(vec![100]),
                ..Default::default()
            },
        )
        .is_err(),
        "a VLAN still used by a frame cannot be removed"
    );
    assert!(
        apply_edit(
            &mut project,
            Key::new(Kind::Frame, camera_frame),
            &MatrixEdit {
                frame_vlan: Some(Some(300)),
                ..Default::default()
            },
        )
        .is_err(),
        "a frame cannot use a VLAN the network does not configure"
    );

    let camera = project
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "CameraSensor")
        .expect("the sample Ethernet ECU")
        .id;
    apply_edit(
        &mut project,
        Key::new(Kind::Ecu, camera),
        &MatrixEdit {
            ethernet_mac: Some(Some("02:00:00:00:00:0A".into())),
            ..Default::default()
        },
    )
    .expect("set a MAC with colons");
    assert_eq!(
        project.comm.ecu(camera).unwrap().ethernet_mac.as_deref(),
        Some("02:00:00:00:00:0A")
    );

    let cluster_display = project
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "ClusterDisplay")
        .expect("another Ethernet ECU")
        .id;
    assert!(
        apply_edit(
            &mut project,
            Key::new(Kind::Ecu, cluster_display),
            &MatrixEdit {
                ethernet_mac: Some(Some("02-00-00-00-00-0A".into())),
                ..Default::default()
            },
        )
        .is_err(),
        "two ECUs cannot share a MAC"
    );

    let engine = project
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "EngineControl")
        .expect("the CAN-only ECU")
        .id;
    assert!(
        apply_edit(
            &mut project,
            Key::new(Kind::Ecu, engine),
            &MatrixEdit {
                ethernet_mac: Some(Some("02-00-00-00-00-99".into())),
                ..Default::default()
            },
        )
        .is_err(),
        "a MAC needs an Ethernet network"
    );

    apply_edit(
        &mut project,
        Key::new(Kind::Ecu, camera),
        &MatrixEdit {
            vlan_configs: Some(vec![EcuVlanConfigEdit {
                network: network.get(),
                vlans: vec![200],
                default_vlan: Some(200),
            }]),
            ..Default::default()
        },
    )
    .expect("restrict the ECU to VLAN 200");
    assert_eq!(project.comm.ecu_vlans(camera, network), vec![200]);
    assert_eq!(project.comm.default_vlan(camera, network), Some(200));
    assert!(
        apply_edit(
            &mut project,
            Key::new(Kind::Ecu, camera),
            &MatrixEdit {
                vlan_configs: Some(vec![EcuVlanConfigEdit {
                    network: network.get(),
                    vlans: vec![200],
                    default_vlan: Some(100),
                }]),
                ..Default::default()
            },
        )
        .is_err(),
        "the default VLAN must also be a membership"
    );
    assert!(
        apply_edit(
            &mut project,
            Key::new(Kind::Ecu, camera),
            &MatrixEdit {
                vlan_configs: Some(vec![EcuVlanConfigEdit {
                    network: network.get(),
                    vlans: vec![300],
                    default_vlan: None,
                }]),
                ..Default::default()
            },
        )
        .is_err(),
        "a membership cannot name a VLAN the network does not configure"
    );

    apply_edit(
        &mut project,
        Key::new(Kind::Network, network),
        &MatrixEdit {
            vlans: Some(vec![100, 200, 300]),
            ..Default::default()
        },
    )
    .expect("add a third VLAN to the network");
    assert_eq!(
        project.comm.ecu_vlans(camera, network),
        vec![200, 300],
        "a new network VLAN is added to an ECU that already participates"
    );
    assert_eq!(project.comm.default_vlan(camera, network), Some(200));
    apply_edit(
        &mut project,
        Key::new(Kind::Network, network),
        &MatrixEdit {
            vlans: Some(vec![100, 200]),
            ..Default::default()
        },
    )
    .expect("remove the unused VLAN again");
    assert_eq!(project.comm.ecu_vlans(camera, network), vec![200]);
    assert_eq!(project.comm.default_vlan(camera, network), Some(200));
}

/// A gateway route must name a gateway on both networks and PDUs that actually
/// reach those networks; the sample route is valid, duplicates and wrong sides
/// are refused, and deleting it drops it.
#[test]
fn gateway_routes_are_validated_created_and_deleted() {
    let mut project = project();
    assert!(
        project.comm.gateway_diagnostics().is_empty(),
        "the sample gateway route must be consistent: {:?}",
        project.comm.gateway_diagnostics()
    );
    let route = project.comm.gateway_routes[0].clone();
    let edit = GatewayEdit {
        id: None,
        gateway: route.gateway.get(),
        source_network: route.source_network.get(),
        source_pdu: route.source_pdu.get(),
        target_network: route.target_network.get(),
        target_pdu: route.target_pdu.get(),
        signal_mappings: vec![],
    };
    assert!(
        save_gateway(&mut project, &edit).is_err(),
        "the same route twice must be refused"
    );
    let swapped = GatewayEdit {
        source_network: route.target_network.get(),
        source_pdu: route.target_pdu.get(),
        target_network: route.source_network.get(),
        target_pdu: route.source_pdu.get(),
        signal_mappings: vec![],
        ..edit.clone()
    };
    assert!(
        save_gateway(&mut project, &swapped).is_ok(),
        "the reverse direction is a different route"
    );
    let wrong_side = GatewayEdit {
        id: None,
        source_network: route.target_network.get(),
        source_pdu: route.source_pdu.get(),
        signal_mappings: vec![],
        ..edit.clone()
    };
    assert!(
        save_gateway(&mut project, &wrong_side).is_err(),
        "a source PDU that does not reach the source network must be refused"
    );
    let updated = save_gateway(
        &mut project,
        &GatewayEdit {
            id: Some(route.id.get()),
            signal_mappings: vec![],
            ..edit
        },
    );
    assert_eq!(updated, Ok(route.id.get()));
    assert!(delete_gateway(&mut project, route.id.get()));
    assert!(!delete_gateway(&mut project, route.id.get()));
    assert!(
        project.comm.gateway_diagnostics().is_empty(),
        "{:?}",
        project.comm.gateway_diagnostics()
    );
}

#[test]
fn gateway_signal_mappings_are_validated_and_saved() {
    let mut project = project();
    let route = project.comm.gateway_routes[0].clone();
    let source_signals = project.comm.pdu_signal_ids(route.source_pdu);
    let target_signals = project.comm.pdu_signal_ids(route.target_pdu);
    assert!(
        !source_signals.is_empty() && !target_signals.is_empty(),
        "the sample route needs signals on both sides"
    );
    let edit = |source: u32, target: u32, factor: f64| GatewayEdit {
        id: Some(route.id.get()),
        gateway: route.gateway.get(),
        source_network: route.source_network.get(),
        source_pdu: route.source_pdu.get(),
        target_network: route.target_network.get(),
        target_pdu: route.target_pdu.get(),
        signal_mappings: vec![GatewaySignalEdit {
            source,
            target,
            factor,
            offset: 1.0,
        }],
    };
    let id = save_gateway(
        &mut project,
        &edit(source_signals[0].get(), target_signals[0].get(), 0.5),
    )
    .expect("a signal-level mapping is valid");
    let saved = project
        .comm
        .gateway_routes
        .iter()
        .find(|route| route.id.get() == id)
        .expect("saved route");
    assert_eq!(saved.signal_mappings.len(), 1);
    assert_eq!(saved.signal_mappings[0].factor, 0.5);
    assert!(
        project.comm.gateway_diagnostics().is_empty(),
        "{:?}",
        project.comm.gateway_diagnostics()
    );

    let outside = project
        .comm
        .signals
        .iter()
        .find(|signal| !source_signals.contains(&signal.id))
        .map(|signal| signal.id.get())
        .expect("a signal outside the source PDU");
    assert!(
        save_gateway(&mut project, &edit(outside, target_signals[0].get(), 1.0)).is_err(),
        "a source signal outside the source PDU must be refused"
    );
    assert!(
        save_gateway(
            &mut project,
            &edit(source_signals[0].get(), target_signals[0].get(), 0.0)
        )
        .is_err(),
        "a zero factor must be refused"
    );
}

/// A route whose network is deleted cannot survive, because no gateway can
/// forward between a network that is gone and the one that remains.
#[test]
fn deleting_a_network_drops_gateway_routes_that_referenced_it() {
    let mut project = project();
    let route = project.comm.gateway_routes[0].clone();
    delete(
        &mut project,
        Key::new(Kind::Network, route.source_network.get()),
    );
    assert!(
        project
            .comm
            .gateway_routes
            .iter()
            .all(|item| item.id != route.id),
        "the route referencing the deleted network is gone"
    );
}

/// A target frame that is slower than the source frame drops forwarded messages;
/// the route stays valid but is reported, and the export plan lists both sides.
#[test]
fn a_slower_gateway_target_is_reported_and_exported() {
    let mut project = project();
    let gateway = project
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name == "ClusterDisplay")
        .expect("gateway ECU")
        .id;
    let source = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "EngineStatus")
        .expect("source PDU")
        .id;
    let target = project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == "DoorLayout")
        .expect("target PDU")
        .id;
    let id = save_gateway(
        &mut project,
        &GatewayEdit {
            id: None,
            gateway: gateway.get(),
            source_network: 0,
            source_pdu: source.get(),
            target_network: 1,
            target_pdu: target.get(),
            signal_mappings: vec![],
        },
    )
    .expect("the gateway connects both CAN networks");

    let issues = project.comm.gateway_diagnostics();
    assert!(
        issues.iter().any(|issue| issue.code == "RXA-1155"
            && issue.message.contains("dropped")
            && issue.message.contains("10 ms")
            && issue.message.contains("100 ms")),
        "the slower target frame is reported: {issues:?}"
    );

    let plan = model::plan_export(&project);
    let route = plan
        .gateway_routes
        .iter()
        .find(|route| route.source_pdu == "EngineStatus" && route.target_pdu == "DoorLayout")
        .expect("the route is listed in the export plan");
    assert_eq!(route.source_cycle_ms, Some(10));
    assert_eq!(route.target_cycle_ms, Some(100));
    assert_eq!(route.gateway, "ClusterDisplay");

    delete_gateway(&mut project, id);
}

/// SOME/IP service instances can be created, edited and deleted; duplicate
/// service/instance pairs and unknown signals are refused.
#[test]
fn someip_services_are_created_edited_and_deleted() {
    let mut project = project();
    let signal = project.comm.signals[0].id;
    let edit = SomeIpServiceEdit {
        id: None,
        name: "DiagnosticsService".into(),
        network: Some(3),
        provider: Some(5),
        service_id: 0x2001,
        instance_id: 1,
        major_version: 1,
        minor_version: 0,
        event_groups: vec![SomeIpEventGroupEdit {
            id: 1,
            name: "DiagnosticsEvents".into(),
            events: vec![SomeIpEventEdit {
                id: 0x8001,
                name: "DiagnosticsEvent".into(),
                signal: Some(signal.get()),
            }],
        }],
        methods: vec![SomeIpMethodEdit {
            id: 1,
            name: "ReadStatus".into(),
            arguments: vec![SomeIpArgumentEdit {
                name: "Status".into(),
                signal: Some(signal.get()),
                direction: model::SomeIpArgumentDirection::In,
            }],
        }],
        fields: vec![SomeIpFieldEdit {
            id: 1,
            name: "Status".into(),
            signal: Some(signal.get()),
            getter_id: Some(1),
            setter_id: Some(2),
            notifier_id: None,
        }],
        consumers: vec![SomeIpConsumerEdit {
            ecu: 4,
            socket: Some(1),
            event_groups: vec![1],
        }],
        sd: SomeIpSdConfigEdit {
            multicast_address: Some("239.0.0.1".into()),
            multicast_port: Some(30490),
            ttl: Some(3),
            ..Default::default()
        },
    };
    let id = save_service(&mut project, &edit).expect("the service is valid");
    assert_eq!(project.comm.someip_services.len(), 3);
    let service = project
        .comm
        .someip_services
        .iter()
        .find(|service| service.id.get() == id)
        .expect("the service exists");
    assert_eq!(service.service_id, 0x2001);
    assert_eq!(service.event_groups[0].events.len(), 1);
    assert_eq!(service.methods[0].arguments.len(), 1);

    assert!(
        save_service(
            &mut project,
            &SomeIpServiceEdit {
                id: None,
                name: "Duplicate".into(),
                service_id: 0x2001,
                instance_id: 1,
                ..edit.clone()
            }
        )
        .is_err(),
        "the same service/instance pair cannot be defined twice"
    );
    assert!(
        save_service(
            &mut project,
            &SomeIpServiceEdit {
                name: "BadSignal".into(),
                service_id: 0x2002,
                event_groups: vec![SomeIpEventGroupEdit {
                    id: 1,
                    name: "Events".into(),
                    events: vec![SomeIpEventEdit {
                        id: 1,
                        name: "Bad".into(),
                        signal: Some(9999),
                    }],
                }],
                ..edit.clone()
            }
        )
        .is_err(),
        "an event cannot point at a missing signal"
    );
    assert!(
        save_service(
            &mut project,
            &SomeIpServiceEdit {
                id: Some(id),
                minor_version: 7,
                ..edit.clone()
            }
        )
        .is_ok()
    );
    assert_eq!(
        project
            .comm
            .someip_services
            .iter()
            .find(|service| service.id.get() == id)
            .expect("the service exists")
            .minor_version,
        7
    );
    assert!(delete_service(&mut project, id));
    assert!(!delete_service(&mut project, id));
}
