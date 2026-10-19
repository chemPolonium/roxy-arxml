//! The Export Preview page: target ECUs, path and what the export would write.

use super::*;

impl Workbench {
    pub fn render_export(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let plan = self.plan();
        let blocked = plan.is_blocked();

        let left = v_flex()
            .w(px(260.))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .gap_3()
            .p_3()
            .border_r_1()
            .border_color(cx.theme().border)
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .gap_1()
                    .child(style::caption("TARGET ECUS"))
                    .children(self.project.comm.ecus.iter().map(|ecu| {
                        let on = plan_touches(&plan, &self.project, ecu.id);
                        let ecu_id = ecu.id;
                        Checkbox::new(("preview-ecu", ecu_id as usize))
                            .label(ecu.name.clone())
                            .checked(on)
                            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                                this.set_export_ecu(ecu_id, *on, window, cx);
                            }))
                            .into_any_element()
                    })),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(style::caption("OUTPUT"))
                    .child(
                        h_flex()
                            .w_full()
                            .text_xs()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(
                                self.export_path
                                    .as_ref()
                                    .map(|path| path.display().to_string())
                                    .unwrap_or_else(|| {
                                        "not chosen yet — pick a file when you export".into()
                                    }),
                            ),
                    )
                    .child(
                        Button::new("export-choose")
                            .label("Choose file…")
                            .icon(IconName::FilePlus)
                            .outline()
                            .small()
                            .tooltip("Pick where the export should be written")
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.choose_export_path(window, cx);
                            })),
                    ),
            );

        self.sync_preview_table(cx);
        let (summary, _) = self.preview_rows();
        let sections = v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .gap_1()
            .child(div().px_1().child(style::caption(summary)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(DataTable::new(&self.preview_table).bordered(true)),
            );

        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(style::page_header(
                "Export Preview",
                vec![
                    if blocked {
                        style::pill("Blocked by errors", Tone::Danger)
                    } else {
                        style::pill("Ready", Tone::Success)
                    },
                    Button::new("export-refresh")
                        .label("Refresh")
                        .icon(IconName::RefreshCw)
                        .ghost()
                        .tooltip("Recompute the dependency closure from the current model")
                        .on_click(cx.listener(|this, _event, window, cx| {
                            this.project
                                .log(Phase::Export, "Recomputed the export plan.");
                            this.refresh_all(window, cx);
                        }))
                        .into_any_element(),
                    Button::new("export-write")
                        .label(if blocked {
                            "Export anyway…"
                        } else {
                            "Export ARXML"
                        })
                        .icon(IconName::Upload)
                        .with_variant(if blocked {
                            ButtonVariant::Danger
                        } else {
                            ButtonVariant::Primary
                        })
                        .disabled(self.project.model.elements.is_empty())
                        .tooltip(if blocked {
                            "Errors remain; exporting now writes an incomplete model"
                        } else {
                            "Write the selected objects and their dependencies"
                        })
                        .on_click(cx.listener(move |this, _event, window, cx| {
                            if blocked {
                                let plan = this.plan();
                                this.confirm_blocked_export(&plan, window, cx);
                            } else {
                                this.write_export(window, cx);
                            }
                        }))
                        .into_any_element(),
                ],
            ))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .items_stretch()
                    .overflow_hidden()
                    .child(left)
                    .child(sections),
            )
            .into_any_element()
    }

    /// An export with known errors must be an explicit decision, never silent.
    fn confirm_blocked_export(
        &mut self,
        plan: &ExportPlan,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let errors = plan
            .blockers
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .count();
        // The button calls back through the view handle: an action dispatched
        // from a dialog stays inside the dialog's node tree.
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            dialog
                .title("Export with unresolved errors?")
                .child(
                    v_flex()
                        .gap_2()
                        .child(format!(
                            "{errors} blocking error(s) remain. The file would miss the objects those data elements depend on."
                        ))
                        .child(style::hint(
                            "Fixing them first is usually a data type or a renamed data element.",
                        )),
                )
                .footer(
                    gpui_kit::component::dialog::DialogFooter::new()
                        .child(gpui_kit::component::dialog::DialogClose::new().trigger(|button| {
                            button.label("Cancel")
                        }))
                        .child(
                            gpui_kit::component::dialog::DialogAction::new().child(
                                Button::new("do-export")
                                    .label("Export anyway")
                                    .danger()
                                    .on_click(move |_event, window, cx| {
                                        window.close_dialog(cx);
                                        workbench.clone().update(cx, |this, cx| {
                                            this.write_export(window, cx);
                                        });
                                    }),
                            ),
                        ),
                )
        });
    }

    fn choose_export_path(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let suggested = crate::export::default_name(&self.project.name);
        match rfd::FileDialog::new()
            .set_title("Choose the ARXML file to write")
            .add_filter("AUTOSAR ARXML", &["arxml"])
            .set_file_name(suggested)
            .save_file()
        {
            Some(path) => {
                self.export_path = Some(path.clone());
                self.status = format!("Export target set to {}", path.display()).into();
                self.project.log(
                    Phase::Export,
                    format!("Export target set to {}.", path.display()),
                );
                let _ = window;
                cx.notify();
            }
            None => {
                self.status = "Export target unchanged".into();
                cx.notify();
            }
        }
    }
}
