//! Matrix behaviour.

use super::*;

/// A matrix rename is an edit of the source model, so the interfaces must be
/// rebuilt from it, the project must read as unsaved, and Undo must put the old
/// name back without a second command.
#[gpui_kit::test]
fn a_matrix_rename_reaches_the_interfaces_and_undo_puts_it_back(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate_now(window, cx);
        });
    })
    .expect("the sample");

    let (key, before) = view.read_with(cx, |view, _| {
        let signal = view
            .project
            .comm
            .signals
            .iter()
            .find(|signal| signal.duplicate_of.is_none())
            .expect("the sample has signals");
        (Key::new(Kind::Signal, signal.id), signal.name.clone())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.apply_rename(key, "RenamedByHand", window, cx);
        });
        window.render_frame(cx);
    })
    .expect("rename the signal");

    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project
                .comm
                .signal(key.id)
                .map(|signal| signal.name.as_str()),
            Some("RenamedByHand"),
            "the matrix object must carry the new name"
        );
        assert!(
            view.project.matrix_edited,
            "the project must know its matrix was edited"
        );
        assert!(view.project.dirty, "the project must read as unsaved");
        assert_eq!(
            view.project.origin_name(key),
            Some(before.as_str()),
            "the name it was read under has to be kept"
        );
        assert!(
            view.project
                .model
                .elements
                .iter()
                .any(|element| element.name == "RenamedByHand"),
            "the interface model must be rebuilt from the renamed signal"
        );
    });

    // A name another signal already answers to is refused, not applied.
    let taken = view.read_with(cx, |view, _| {
        view.project
            .comm
            .signals
            .iter()
            .find(|signal| signal.id != key.id)
            .map(|signal| signal.name.clone())
            .expect("the sample has more than one signal")
    });
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.apply_rename(key, &taken, window, cx);
        });
    })
    .expect("refuse the taken name");
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project
                .comm
                .signal(key.id)
                .map(|signal| signal.name.as_str()),
            Some("RenamedByHand"),
            "the refused rename must leave the name alone"
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.step_back(Step::Back, window, cx));
        window.render_frame(cx);
    })
    .expect("undo the rename");
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project
                .comm
                .signal(key.id)
                .map(|signal| signal.name.as_str()),
            Some(before.as_str()),
            "undo must put the source name back"
        );
        assert!(
            !view.project.matrix_edited,
            "the project is what it was read as again"
        );
    });
}

/// Deleting a PDU is a destructive edit of the source model: its signals go with
/// it, the interface model is rebuilt without them, and Undo brings it all back.
/// The button the dialog says is the button that runs.
#[gpui_kit::test]
fn a_matrix_delete_from_the_dialog_takes_its_signals_and_undo_restores_them(
    cx: &mut TestAppContext,
) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate_now(window, cx);
        });
    })
    .expect("the sample");

    let (key, signals, pdus) = view.read_with(cx, |view, _| {
        let pdu = view
            .project
            .comm
            .pdus
            .iter()
            .find(|pdu| !pdu.signals.is_empty())
            .expect("the sample has a PDU with signals");
        (
            Key::new(Kind::Pdu, pdu.id),
            view.project.comm.signals.len(),
            view.project.comm.pdus.len(),
        )
    });
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.show_page(Page::Pdus, window, cx);
            this.selected = Some(key);
            this.refresh_all(window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("show the PDU page with the row selected");
    view.read_with(cx, |this, _| {
        assert_eq!(this.page, Page::Pdus, "the PDU page must be the one shown");
        assert_eq!(
            this.selected,
            Some(key),
            "the PDU row must stay selected, or its header command is disabled"
        );
    });
    let header_button = cx
        .update_window(handle.into(), |_, window, _cx| {
            window
                .try_find(gpui_kit::ElementId::Name("matrix-delete".into()))
                .map(|found| found.bounds())
        })
        .expect("measure the header command");
    let header_button = header_button.expect("the Delete command is on the page header");
    assert!(
        header_button.size.width.as_f32() >= 40.0,
        "the header command must be a real button, got {:?}",
        header_button.size
    );

    // The harness cannot deliver a click into the page header (it does not route
    // through that subtree), so the dialog is opened the way the command does;
    // the button itself was measured above, and the live path was checked by hand.
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.action_delete_object(&DeleteObject { key }, window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("delete-ok", cx);
        window.render_frame(cx);
    })
    .expect("delete the PDU");

    view.read_with(cx, |view, _| {
        assert!(
            view.project.matrix_edited,
            "the confirmed dialog must have run the delete"
        );
        assert!(
            view.project.comm.pdu(key.id).is_none(),
            "the PDU must be gone"
        );
        assert_eq!(view.project.comm.pdus.len(), pdus - 1);
        assert!(
            view.project.comm.signals.len() < signals,
            "its signals go with it"
        );
        assert!(
            view.project
                .comm
                .signals
                .iter()
                .all(|signal| view.project.comm.pdu(signal.pdu).is_some()),
            "no signal may be left pointing at the deleted PDU"
        );
        assert!(
            view.project.generation.as_ref().is_some_and(|report| report
                .lines
                .iter()
                .any(|line| line.kind == model::ReportKind::Removed)),
            "generation must report the data elements the delete dropped"
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.step_back(Step::Back, window, cx));
        window.render_frame(cx);
    })
    .expect("undo the delete");
    view.read_with(cx, |view, _| {
        assert!(
            view.project.comm.pdu(key.id).is_some(),
            "undo brings the PDU back"
        );
        assert_eq!(
            view.project.comm.signals.len(),
            signals,
            "and every signal it carried"
        );
    });
}

/// The form's submit path: an encoding change rewrites the signal and the interface
/// model is regenerated from it, so the type on the data element follows the bits.
#[gpui_kit::test]
fn a_matrix_field_edit_reaches_the_generated_type(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type_now(this, window, cx);
        });
    })
    .expect("the sample");

    let (key, element) = view.read_with(cx, |view, _| {
        let signal = view
            .project
            .comm
            .signals
            .iter()
            .find(|signal| signal.length > 8 && signal.duplicate_of.is_none())
            .expect("the sample has a signal wider than one byte");
        let element = view
            .project
            .model
            .elements
            .iter()
            .find(|element| element.source_signal == Some(signal.id))
            .map(|element| element.id)
            .expect("its data element");
        (Key::new(Kind::Signal, signal.id), element)
    });
    let length = view.read_with(cx, |view, _| {
        view.project.comm.signal(key.id).unwrap().length
    });

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            let edit = matrix::MatrixEdit {
                length: Some(8),
                ..Default::default()
            };
            this.apply_matrix_edit(key, &edit, window, cx)
                .expect("8 bits fit the same PDU");
        });
        window.render_frame(cx);
    })
    .expect("edit the signal");

    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.comm.signal(key.id).unwrap().length,
            8,
            "the matrix must carry the new bit length"
        );
        let data_type = view
            .project
            .model
            .element(element)
            .and_then(|element| element.data_type)
            .and_then(|id| view.project.model.data_type(id))
            .expect("the element keeps a type");
        assert_eq!(
            data_type.size_bits, 8,
            "the data element's type must follow the new width"
        );
    });

    // Undo is one step: the old width and the old type come back together.
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.step_back(Step::Back, window, cx));
        window.render_frame(cx);
    })
    .expect("undo the edit");
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.comm.signal(key.id).unwrap().length,
            length,
            "undo must put the source width back"
        );
    });
}

/// The form's create path adds the object, selects it and lets generation see it.
#[gpui_kit::test]
fn a_new_matrix_object_is_added_selected_and_generated(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate_now(window, cx);
        });
    })
    .expect("the sample");
    let (pdu, before) = view.read_with(cx, |view, _| {
        let pdu = view
            .project
            .comm
            .pdus
            .iter()
            .find(|pdu| !pdu.signals.is_empty())
            .map(|pdu| pdu.id)
            .expect("a PDU with signals");
        (pdu, view.project.comm.signals.len())
    });

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            let edit = matrix::MatrixEdit {
                name: Some("BrakeLamp".into()),
                pdu: Some(pdu),
                start_bit: Some(0),
                length: Some(1),
                ..Default::default()
            };
            this.create_matrix_object(Kind::Signal, &edit, window, cx)
                .expect("a fresh signal");
        });
        window.render_frame(cx);
    })
    .expect("create the signal");

    view.read_with(cx, |view, _| {
        assert_eq!(view.project.comm.signals.len(), before + 1);
        let key = view.selected.expect("the new signal is selected");
        assert_eq!(key.kind, Kind::Signal);
        assert_eq!(
            matrix::object_name(&view.project.comm, key).as_deref(),
            Some("BrakeLamp"),
            "the selection must be the object that was just made"
        );
        assert!(
            view.project
                .model
                .elements
                .iter()
                .any(|element| element.source_signal == Some(key.id)),
            "the new signal must reach the interface model"
        );
        assert_eq!(view.page, Page::Signals, "the operator stays on the page");
    });

    // A refused name changes nothing and leaves no undo step behind.
    let steps = view.read_with(cx, |view, _| view.history.can_undo());
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            let edit = matrix::MatrixEdit {
                name: Some("BrakeLamp".into()),
                pdu: Some(pdu),
                ..Default::default()
            };
            assert!(
                this.create_matrix_object(Kind::Signal, &edit, window, cx)
                    .is_err(),
                "a second signal called BrakeLamp must be refused"
            );
        });
    })
    .expect("refuse the duplicate");
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.comm.signals.len(),
            before + 1,
            "the refused create must not add anything"
        );
        assert_eq!(
            view.history.can_undo(),
            steps,
            "a refused create must not leave an undo step"
        );
    });
}

/// The form's Create button adds the object under the name it opened with, selects
/// it, regenerates, and stays on its page; reopening it and applying the shown
/// values changes nothing else.
#[gpui_kit::test]
fn the_matrix_form_creates_the_object_it_shows(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate_now(window, cx);
        });
    })
    .expect("the sample");
    let count = view.read_with(cx, |view, _| view.project.comm.signals.len());

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.matrix_form(Kind::Signal, None, window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("matrix-form-ok", cx);
        window.render_frame(cx);
    })
    .expect("create the prefilled signal");

    view.read_with(cx, |view, _| {
        assert_eq!(view.project.comm.signals.len(), count + 1);
        let key = view.selected.expect("the new signal is selected");
        assert_eq!(
            matrix::object_name(&view.project.comm, key).as_deref(),
            Some("NewSignal"),
            "the form creates the name it showed"
        );
        assert!(view.project.dirty);
        assert_eq!(view.page, Page::Signals);
        assert!(
            view.project
                .model
                .elements
                .iter()
                .any(|element| element.source_signal == Some(key.id)),
            "the new signal reaches the interface model"
        );
    });

    // Reopening the object shows its values, and applying them is one undo step.
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            let key = this.selected.expect("still selected");
            this.matrix_form(key.kind, Some(key), window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("matrix-form-ok", cx);
        window.render_frame(cx);
    })
    .expect("apply the untouched edit");
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.comm.signals.len(),
            count + 1,
            "an edit adds nothing"
        );
        assert!(view.history.can_undo(), "the applied form is an undo step");
    });
}

/// The naming guide is a page, not a gate: it is reachable before any matrix
/// is imported and renders without needing a project.
#[gpui_kit::test]
fn the_help_page_opens_on_an_empty_workbench(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.action_open_help(&OpenHelp, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("open the help page");
    view.read_with(cx, |this, _| {
        assert_eq!(this.page, Page::Help);
        assert!(this.project.is_empty());
    });
}

/// A DBC goes through the same import surface as ARXML and lands on the
/// Signals page with its source path remembered.
#[gpui_kit::test]
fn importing_a_dbc_loads_the_matrix(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    let dir = std::env::temp_dir().join(format!("roxy-arxml-app-dbc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("UiProtocol.dbc");
    std::fs::write(
        &path,
        "VERSION \"\"\nBU_: Sender Receiver\nBO_ 100 Status: 8 Sender\n SG_ Speed : 0|16@1+ (0.1,0) [0|0] \"km/h\" Receiver\n",
    )
    .expect("write the DBC");
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            assert!(this.open_matrix(&[path.clone()], window, cx));
        });
    })
    .expect("import the DBC");
    view.read_with(cx, |this, _| {
        assert!(!this.project.mock);
        assert_eq!(this.project.comm.frames.len(), 1);
        assert_eq!(this.project.comm.pdus.len(), 1);
        assert_eq!(this.project.comm.signals.len(), 1);
        assert_eq!(this.project.comm.networks[0].name, "UiProtocol");
        assert_eq!(this.project.source_paths, vec![path.clone()]);
        assert_eq!(this.page, Page::Signals);
        assert!(
            this.project
                .diagnostics
                .iter()
                .any(|line| line.code == "RXA-1001" && line.message.contains("DBC")),
            "the import summary must name the DBC format"
        );
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// The PDU form's receiver checkboxes and the signal-group form's member
/// checkboxes write the checked set, not a one-item relation.
#[gpui_kit::test]
fn the_form_edits_pdu_receivers_and_group_members(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate_now(window, cx);
        });
    })
    .expect("the sample");
    let (pdu, receiver) = view.read_with(cx, |view, _| {
        let pdu = view
            .project
            .comm
            .pdus
            .iter()
            .find(|pdu| pdu.sender != u32::MAX)
            .expect("a PDU with a sender")
            .clone();
        let receiver = view
            .project
            .comm
            .ecus
            .iter()
            .find(|ecu| ecu.id != pdu.sender && !pdu.receivers.contains(&ecu.id))
            .expect("an ECU not in the relation yet")
            .id;
        (pdu, receiver)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.matrix_form(Kind::Pdu, Some(Key::new(Kind::Pdu, pdu.id)), window, cx);
        });
        for _ in 0..3 {
            window.render_frame(cx);
        }
        window.click(("member", receiver), cx);
        for _ in 0..2 {
            window.render_frame(cx);
        }
        window.click("matrix-form-ok", cx);
        window.render_frame(cx);
    })
    .expect("add a receiver");
    view.read_with(cx, |view, _| {
        let after = view.project.comm.pdu(pdu.id).expect("the PDU");
        assert!(
            after.receivers.contains(&receiver),
            "the checked ECU must be written as a receiver"
        );
        assert_eq!(after.sender, pdu.sender, "the sender stays untouched");
    });

    let (group, member) = view.read_with(cx, |view, _| {
        let group = view.project.comm.groups[0].clone();
        let member = view
            .project
            .comm
            .signals
            .iter()
            .take(8)
            .find(|signal| !group.signals.contains(&signal.id))
            .expect("a visible signal that is not a member")
            .id;
        (group, member)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.matrix_form(
                Kind::SignalGroup,
                Some(Key::new(Kind::SignalGroup, group.id)),
                window,
                cx,
            );
        });
        for _ in 0..3 {
            window.render_frame(cx);
        }
        window.click(("member", member), cx);
        for _ in 0..2 {
            window.render_frame(cx);
        }
        window.click("matrix-form-ok", cx);
        window.render_frame(cx);
    })
    .expect("add a group member");
    view.read_with(cx, |view, _| {
        let after = view.project.comm.group(group.id).expect("the group");
        assert!(
            after.signals.contains(&member),
            "the checked signal must be written as a member"
        );
    });
}

/// Saving the matrix writes the file, stores its report, and leaves the
/// operator on the Matrix Log.
#[gpui_kit::test]
fn saving_the_matrix_writes_a_new_file_and_shows_its_report(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    let dir = std::env::temp_dir().join(format!("roxy-matrix-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let target = dir.join("VehiclePlatform_Matrix.arxml");
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.project = mock::sample(Some("VehiclePlatform_Communication.arxml".into()));
            let (text, report) = crate::matrix_write::arxml(&this.project);
            this.finish_matrix_save(target.clone(), text, report, window, cx);
        });
    })
    .expect("save the matrix");
    let text = std::fs::read_to_string(&target).expect("the written matrix");
    assert!(text.contains("<CAN-CLUSTER>"));
    view.read_with(cx, |this, _| {
        let report = this.project.matrix_report.as_ref().expect("the report");
        assert!(!report.blocked(), "{}", report.headline());
        assert_eq!(report.path.as_deref(), target.to_str());
        assert_eq!(this.bottom_tab, 4, "the Matrix Log is shown");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// The imported file is never a legal target, even when the operator picks
/// exactly that path in the dialog.
#[gpui_kit::test]
fn saving_over_the_imported_matrix_is_refused(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    let dir = std::env::temp_dir().join(format!("roxy-matrix-source-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let source = dir.join("source_matrix.arxml");
    std::fs::write(&source, "the source").expect("write the source");
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.project = mock::sample(Some("VehiclePlatform_Communication.arxml".into()));
            this.project.source_paths = vec![source.clone()];
            let (text, report) = crate::matrix_write::arxml(&this.project);
            this.finish_matrix_save(source.clone(), text, report, window, cx);
        });
    })
    .expect("try to overwrite");
    assert_eq!(
        std::fs::read_to_string(&source).expect("the source"),
        "the source",
        "a source file must never be overwritten"
    );
    view.read_with(cx, |this, _| {
        let report = this.project.matrix_report.as_ref().expect("the report");
        assert!(report.blocked());
        assert!(report.path.is_none());
        assert!(
            report
                .lines
                .iter()
                .any(|line| line.code == "RXA-3310"),
            "the refusal must be named"
        );
    });
    let _ = std::fs::remove_dir_all(&dir);
}

