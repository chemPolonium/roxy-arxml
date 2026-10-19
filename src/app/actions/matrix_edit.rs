//! Matrix editing actions and the edit form.

use super::*;

impl Workbench {
    /// One form for adding and editing matrix fields. The rows depend on the kind; a
    /// value the matrix cannot accept is refused with the field named and nothing is
    /// written. The model layer checks the same rules again, so the form cannot be the
    /// only guard.
    pub(crate) fn matrix_form(
        &mut self,
        kind: Kind,
        key: Option<Key>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let creating = key.is_none();
        let values = form_values(&self.project, kind, key);
        let pdus: Vec<(String, u32)> = self
            .project
            .comm
            .pdus
            .iter()
            .map(|pdu| (pdu.name.clone(), pdu.id))
            .collect();
        let frames: Vec<(String, u32)> = self
            .project
            .comm
            .frames
            .iter()
            .map(|frame| (frame.name.clone(), frame.id))
            .collect();
        let ecus: Vec<(String, u32)> = self
            .project
            .comm
            .ecus
            .iter()
            .map(|ecu| (ecu.name.clone(), ecu.id))
            .collect();
        let networks: Vec<(String, u32)> = self
            .project
            .comm
            .networks
            .iter()
            .map(|network| (network.name.clone(), network.id))
            .collect();
        let member_candidates: Vec<(String, u32)> = match kind {
            Kind::Pdu => ecus.clone(),
            Kind::SignalGroup => self
                .project
                .comm
                .signals
                .iter()
                .map(|signal| {
                    let pdu = self
                        .project
                        .comm
                        .pdu(signal.pdu)
                        .map(|pdu| pdu.name.as_str())
                        .unwrap_or("no PDU");
                    (format!("{}  ·  {pdu}", signal.name), signal.id)
                })
                .collect(),
            _ => vec![],
        };
        let initial_members = match kind {
            Kind::Pdu => values.receivers.clone(),
            Kind::SignalGroup => values.members.clone(),
            _ => vec![],
        };
        let member_selection = cx.new(|_| MemberSelection {
            ids: initial_members,
        });

        let name = cx.new(|cx| InputState::new(window, cx).default_value(values.name.clone()));
        let start = cx.new(|cx| InputState::new(window, cx).default_value(values.start_bit.clone()));
        let length =
            cx.new(|cx| InputState::new(window, cx).default_value(values.length.clone()));
        let factor =
            cx.new(|cx| InputState::new(window, cx).default_value(values.factor.clone()));
        let offset =
            cx.new(|cx| InputState::new(window, cx).default_value(values.offset.clone()));
        let min = cx.new(|cx| InputState::new(window, cx).default_value(values.min.clone()));
        let max = cx.new(|cx| InputState::new(window, cx).default_value(values.max.clone()));
        let unit = cx.new(|cx| InputState::new(window, cx).default_value(values.unit.clone()));
        let can_id =
            cx.new(|cx| InputState::new(window, cx).default_value(values.can_id.clone()));
        let cycle = cx.new(|cx| InputState::new(window, cx).default_value(values.cycle.clone()));
        let cluster =
            cx.new(|cx| InputState::new(window, cx).default_value(values.cluster.clone()));
        let medium = cx.new(|cx| InputState::new(window, cx).default_value(values.medium.clone()));

        let signed = cx.new(|cx| {
            SelectState::new(
                vec!["unsigned".to_string(), "signed".to_string()],
                Some(IndexPath::new(usize::from(values.signed))),
                window,
                cx,
            )
        });
        let order = cx.new(|cx| {
            SelectState::new(
                vec!["Motorola".to_string(), "Intel".to_string()],
                Some(IndexPath::new(usize::from(values.intel))),
                window,
                cx,
            )
        });
        let pdu_select = cx.new(|cx| {
            SelectState::new(
                related_items(&pdus, false),
                related_index(values.pdu, &pdus, false),
                window,
                cx,
            )
        });
        let frame_select = cx.new(|cx| {
            SelectState::new(
                related_items(&frames, true),
                related_index(values.frame, &frames, true),
                window,
                cx,
            )
        });
        let sender_select = cx.new(|cx| {
            SelectState::new(
                related_items(&ecus, true),
                related_index(values.sender.filter(|id| *id != u32::MAX), &ecus, true),
                window,
                cx,
            )
        });
        let network_select = cx.new(|cx| {
            SelectState::new(
                related_items(&networks, true),
                related_index(values.network.filter(|id| *id != u32::MAX), &networks, true),
                window,
                cx,
            )
        });

        let form = cx.new(|_| MatrixFormState { error: None });
        let workbench = cx.entity();
        let title = match key {
            Some(key) => format!(
                "Edit {} {}",
                matrix::label(key.kind),
                matrix::object_name(&self.project.comm, key).unwrap_or_default()
            ),
            None => format!("New {}", matrix::label(kind)),
        };
        window.open_dialog(cx, move |dialog, _window, cx| {
            let workbench = workbench.clone();
            let owner = form.clone();
            let mut body = v_flex().gap_2();
            body = body.child(form_row("Name", Input::new(&name).small().into_any_element()));
            match kind {
                Kind::Signal => {
                    body = body
                        .child(form_row(
                            "PDU",
                            Select::new(&pdu_select).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Start bit",
                            Input::new(&start).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Length (bit)",
                            Input::new(&length).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Byte order",
                            Select::new(&order).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Signed",
                            Select::new(&signed).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Factor",
                            Input::new(&factor).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Offset",
                            Input::new(&offset).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Minimum",
                            Input::new(&min).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Maximum",
                            Input::new(&max).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Unit",
                            Input::new(&unit).small().into_any_element(),
                        ));
                }
                Kind::Pdu => {
                    body = body
                        .child(form_row(
                            "Length (byte)",
                            Input::new(&length).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Frame",
                            Select::new(&frame_select).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Sending ECU",
                            Select::new(&sender_select).small().into_any_element(),
                        ))
                        .child(member_picker(
                            "Receiving ECUs",
                            &member_candidates,
                            &member_selection,
                            cx,
                        ));
                }
                Kind::Frame => {
                    body = body
                        .child(form_row(
                            "CAN id",
                            Input::new(&can_id).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Length (byte)",
                            Input::new(&length).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Cycle (ms)",
                            Input::new(&cycle).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Network",
                            Select::new(&network_select).small().into_any_element(),
                        ));
                }
                Kind::Network => {
                    body = body
                        .child(form_row(
                            "Cluster",
                            Input::new(&cluster).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Medium",
                            Input::new(&medium).small().into_any_element(),
                        ));
                }
                Kind::SignalGroup => {
                    body = body.child(member_picker(
                        "Members",
                        &member_candidates,
                        &member_selection,
                        cx,
                    ));
                }
                _ => {}
            }
            if let Some(error) = form.read(cx).error.clone() {
                body = body.child(Label::new(format!("Not applied: {error}")));
            }

            let click_name = name.clone();
            let click_start = start.clone();
            let click_length = length.clone();
            let click_factor = factor.clone();
            let click_offset = offset.clone();
            let click_min = min.clone();
            let click_max = max.clone();
            let click_unit = unit.clone();
            let click_can_id = can_id.clone();
            let click_cycle = cycle.clone();
            let click_cluster = cluster.clone();
            let click_medium = medium.clone();
            let click_signed = signed.clone();
            let click_order = order.clone();
            let click_pdu = pdu_select.clone();
            let click_frame = frame_select.clone();
            let click_sender = sender_select.clone();
            let click_network = network_select.clone();
            let click_pdus = pdus.clone();
            let click_frames = frames.clone();
            let click_ecus = ecus.clone();
            let click_networks = networks.clone();
            let click_members = member_selection.clone();
            dialog
                .title(title.clone())
                .child(body)
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new()
                                .child(Button::new("matrix-form-cancel").label("Cancel")),
                        )
                        .child(DialogAction::new().child(
                            Button::new("matrix-form-ok")
                                .label(if creating { "Create" } else { "Apply" })
                                .primary()
                                .on_click(move |_event, window, cx| {
                                    let text = |input: &Entity<InputState>| {
                                        input.read(cx).value().to_string()
                                    };
                                    let parsed = (|| -> Result<matrix::MatrixEdit, String> {
                                        let mut edit = matrix::MatrixEdit {
                                            name: Some(text(&click_name)),
                                            ..Default::default()
                                        };
                                        match kind {
                                            Kind::Signal => {
                                                edit.pdu = related_id(
                                                    click_pdu
                                                        .read(cx)
                                                        .selected_value()
                                                        .cloned()
                                                        .as_ref(),
                                                    &click_pdus,
                                                );
                                                edit.start_bit = Some(field_u32(
                                                    &text(&click_start),
                                                    "Start bit",
                                                )?);
                                                edit.length = Some(field_u32(
                                                    &text(&click_length),
                                                    "Length",
                                                )?);
                                                edit.byte_order =
                                                    Some(if click_order
                                                        .read(cx)
                                                        .selected_value()
                                                        .map(|value| value.as_str())
                                                        == Some("Intel")
                                                    {
                                                        model::ByteOrder::LeastSignificantFirst
                                                    } else {
                                                        model::ByteOrder::MostSignificantFirst
                                                    });
                                                edit.signed = Some(
                                                    click_signed
                                                        .read(cx)
                                                        .selected_value()
                                                        .map(|value| value.as_str())
                                                        == Some("signed"),
                                                );
                                                edit.factor = Some(field_f64(
                                                    &text(&click_factor),
                                                    "Factor",
                                                )?);
                                                edit.offset = Some(field_f64(
                                                    &text(&click_offset),
                                                    "Offset",
                                                )?);
                                                edit.min = Some(field_f64(
                                                    &text(&click_min),
                                                    "Minimum",
                                                )?);
                                                edit.max = Some(field_f64(
                                                    &text(&click_max),
                                                    "Maximum",
                                                )?);
                                                let unit = text(&click_unit);
                                                edit.unit = Some(
                                                    if unit.trim().is_empty() {
                                                        None
                                                    } else {
                                                        Some(unit.trim().to_string())
                                                    },
                                                );
                                                if edit.pdu.is_none() {
                                                    return Err(
                                                        "Pick the PDU the signal sits in."
                                                            .into(),
                                                    );
                                                }
                                            }
                                            Kind::Pdu => {
                                                edit.length = Some(field_u32(
                                                    &text(&click_length),
                                                    "Length",
                                                )?);
                                                edit.frame = Some(related_id(
                                                    click_frame
                                                        .read(cx)
                                                        .selected_value()
                                                        .cloned()
                                                        .as_ref(),
                                                    &click_frames,
                                                ));
                                                edit.sender = Some(
                                                    related_id(
                                                        click_sender
                                                            .read(cx)
                                                            .selected_value()
                                                            .cloned()
                                                            .as_ref(),
                                                        &click_ecus,
                                                    )
                                                    .unwrap_or(u32::MAX),
                                                );
                                                edit.receivers =
                                                    Some(click_members.read(cx).ids.clone());
                                            }
                                            Kind::Frame => {
                                                edit.can_id = Some(field_u32(
                                                    &text(&click_can_id),
                                                    "CAN id",
                                                )?);
                                                edit.length = Some(field_u32(
                                                    &text(&click_length),
                                                    "Length",
                                                )?);
                                                let cycle = text(&click_cycle);
                                                edit.cycle_ms = Some(
                                                    if cycle.trim().is_empty() {
                                                        None
                                                    } else {
                                                        Some(field_u32(&cycle, "Cycle")?)
                                                    },
                                                );
                                                edit.network = Some(
                                                    related_id(
                                                        click_network
                                                            .read(cx)
                                                            .selected_value()
                                                            .cloned()
                                                            .as_ref(),
                                                        &click_networks,
                                                    )
                                                    .unwrap_or(u32::MAX),
                                                );
                                            }
                                            Kind::Network => {
                                                edit.cluster = Some(text(&click_cluster));
                                                edit.medium = Some(text(&click_medium));
                                            }
                                            Kind::SignalGroup => {
                                                edit.signals =
                                                    Some(click_members.read(cx).ids.clone());
                                            }
                                            _ => {}
                                        }
                                        Ok(edit)
                                    })();
                                    let edit = match parsed {
                                        Ok(edit) => edit,
                                        Err(message) => {
                                            owner.update(cx, |form, cx| {
                                                form.error = Some(message);
                                                cx.notify();
                                            });
                                            return;
                                        }
                                    };
                                    let outcome = match key {
                                        Some(key) => workbench.clone().update(cx, |this, cx| {
                                            this.apply_matrix_edit(key, &edit, window, cx)
                                        }),
                                        None => workbench.clone().update(cx, |this, cx| {
                                            this.create_matrix_object(kind, &edit, window, cx)
                                        }),
                                    };
                                    match outcome {
                                        Ok(()) => window.close_dialog(cx),
                                        Err(message) => owner.update(cx, |form, cx| {
                                            form.error = Some(message);
                                            cx.notify();
                                        }),
                                    }
                                }),
                        )),
                )
        });
    }

    /// Apply the form to an existing object. The form is run on a copy first, so a
    /// refusal leaves the project and the undo history exactly as they were.
    pub(crate) fn apply_matrix_edit(
        &mut self,
        key: Key,
        edit: &matrix::MatrixEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let mut probe = self.project.clone();
        matrix::apply_edit(&mut probe, key, edit)?;
        self.begin_edit(&format!("edit {}", matrix::label(key.kind)));
        if let Err(error) = matrix::apply_edit(&mut self.project, key, edit) {
            return Err(error);
        }
        let name = matrix::object_name(&self.project.comm, key).unwrap_or_default();
        self.after_matrix_edit(
            format!("Changed {} {}.", matrix::label(key.kind), name),
            Some(key),
            window,
            cx,
        );
        Ok(())
    }

    /// Add one object from the form and select it, so the operator sees where it landed.
    pub(crate) fn create_matrix_object(
        &mut self,
        kind: Kind,
        edit: &matrix::MatrixEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let mut probe = self.project.clone();
        matrix::create(&mut probe, kind, edit)?;
        self.begin_edit(&format!("new {}", matrix::label(kind)));
        let id = match matrix::create(&mut self.project, kind, edit) {
            Ok(id) => id,
            Err(error) => return Err(error),
        };
        let key = Key::new(kind, id);
        let name = matrix::object_name(&self.project.comm, key).unwrap_or_default();
        self.after_matrix_edit(
            format!("Added {} {}.", matrix::label(kind), name),
            Some(key),
            window,
            cx,
        );
        // The object just made is on its own page; show it there, selected.
        self.show_page(page_for(kind), window, cx);
        Ok(())
    }

    pub(crate) fn apply_delete(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_edit(&format!("delete {}", matrix::label(key.kind)));
        let removal = matrix::delete(&mut self.project, key);
        if removal.is_nothing() {
            return;
        }
        self.after_matrix_edit(
            format!("Deleted {} {}.", matrix::label(key.kind), removal.name),
            None,
            window,
            cx,
        );
    }

    /// Every matrix edit runs back through generation before the page is trusted:
    /// the interface model is a function of the matrix, and a table that still lists
    /// a deleted signal's element would be showing something that no longer exists.
    pub(crate) fn after_matrix_edit(
        &mut self,
        what: String,
        keep: Option<Key>,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let report = model::apply_generation(&mut self.project);
        model::validate(&mut self.project);
        self.project.dirty = true;
        self.selected = keep;
        self.review_index = None;
        self.refresh_all(window, cx);
        let decisions = report
            .lines
            .iter()
            .filter(|line| line.issue() != model::Issue::Ok)
            .count();
        let note = if decisions > 0 {
            Notification::warning(format!("{what} {}", report.headline()))
        } else {
            Notification::success(format!("{what} {}", report.headline()))
        };
        window.push_notification(note.title("Communication matrix"), cx);
    }
}
