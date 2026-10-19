//! Navigation and panel actions.

use super::*;

impl Workbench {
    // Handlers for the targets carried by cells, links and the tree.

    pub(crate) fn action_open_object(
        &mut self,
        action: &OpenObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.jump_to(action.key, window, cx);
    }

    pub(crate) fn action_select_panel_tab(
        &mut self,
        action: &SelectPanelTab,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bottom_tab = action.index;
        cx.notify();
    }

    pub(crate) fn action_filter_problems(
        &mut self,
        action: &FilterProblems,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.problem_filter = action.severity;
        self.bottom_tab = 0;
        grid::refresh_problems(&self.problems, &self.project, self.problem_filter, cx);
        cx.notify();
    }

    pub(crate) fn action_filter_report(
        &mut self,
        action: &FilterReport,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.report_filter = action.severity;
        cx.notify();
    }

    /// The button on a report row. A row whose object no longer waits for this
    /// fix says so instead of running the opposite command, because the report is
    /// a snapshot of one generation and the model may have moved on since.
    pub(crate) fn action_apply_fix(&mut self, action: &ApplyFix, window: &mut Window, cx: &mut Context<Self>) {
        let fix = action.fix;
        if !self.project.fix_applies(fix) {
            window.push_notification(
                Notification::info(format!(
                    "{} does not apply any more: this row is from an earlier generation.",
                    fix.label()
                ))
                .title("Report"),
                cx,
            );
            return;
        }
        match fix {
            model::Fix::ConfirmType(id) => self.toggle_type_confirmation(id, window, cx),
            model::Fix::ResetElement(id) => {
                self.action_reset_element(&ResetElement { id }, window, cx);
                // The row promised to resolve, so the report has to be rebuilt: the
                // command on its own only writes the element back.
                self.regenerate_now(window, cx);
            }
        }
    }

    pub(crate) fn action_edit_matrix_object(
        &mut self,
        action: &EditMatrixObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.matrix_form(action.key.kind, Some(action.key), window, cx);
    }

    pub(crate) fn action_new_matrix_object(
        &mut self,
        action: &NewMatrixObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.matrix_form(action.kind, None, window, cx);
    }

    pub(crate) fn action_edit_selected_matrix(
        &mut self,
        _: &EditSelectedMatrix,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.selected.filter(|key| key.kind.is_matrix()) else {
            window.push_notification(
                Notification::info("Select a matrix row first.").title("Communication matrix"),
                cx,
            );
            return;
        };
        self.matrix_form(key.kind, Some(key), window, cx);
    }

    pub(crate) fn action_rename_selected(
        &mut self,
        _: &RenameSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.selected.filter(|key| key.kind.is_matrix()) else {
            window.push_notification(
                Notification::info("Select a matrix row first.").title("Communication matrix"),
                cx,
            );
            return;
        };
        self.action_rename_object(&RenameObject { key }, window, cx);
    }

    pub(crate) fn action_delete_selected(
        &mut self,
        _: &DeleteSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.selected.filter(|key| key.kind.is_matrix()) else {
            window.push_notification(
                Notification::info("Select a matrix row first.").title("Communication matrix"),
                cx,
            );
            return;
        };
        self.action_delete_object(&DeleteObject { key }, window, cx);
    }

    pub(crate) fn action_rename_object(
        &mut self,
        action: &RenameObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = action.key;
        let Some(current) = matrix::object_name(&self.project.comm, key) else {
            window.push_notification(
                Notification::info("That object is no longer in the matrix.")
                    .title("Communication matrix"),
                cx,
            );
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current));
        let workbench = cx.entity();
        let kind = key.kind;
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            let field = input.clone();
            let read = input.clone();
            dialog
                .title(format!("Rename {}", matrix::label(kind)))
                .child(
                    v_flex()
                        .gap_2()
                        .child(Input::new(&field).small())
                        .child(style::caption(
                            "Undo puts the old name back; the matrix file on disk is not changed.",
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new().child(Button::new("rename-cancel").label("Cancel")),
                        )
                        .child(DialogAction::new().child(
                            Button::new("rename-ok")
                                .label("Rename")
                                .primary()
                                .on_click(move |_event, window, cx| {
                                    let value = read.read(cx).value();
                                    window.close_dialog(cx);
                                    workbench.clone().update(cx, |this, cx| {
                                        this.apply_rename(key, &value, window, cx);
                                    });
                                }),
                        )),
                )
        });
    }

    /// The name checks live here, not in the dialog: the same rules have to refuse a
    /// second object under one name wherever the rename is started from.
    pub(crate) fn apply_rename(&mut self, key: Key, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = matrix::object_name(&self.project.comm, key).unwrap_or_default();
        let name = value.trim();
        if name == current {
            return;
        }
        let label = matrix::label(key.kind);
        if name.is_empty() {
            window.push_notification(
                Notification::warning(format!("A {label} needs a name.")).title("Rename"),
                cx,
            );
            return;
        }
        if matrix::name_taken(&self.project.comm, key.kind, name, key.id) {
            window.push_notification(
                Notification::warning(format!("{name} is already used by another {label}."))
                    .title("Rename"),
                cx,
            );
            return;
        }
        self.begin_edit(&format!("rename {label}"));
        matrix::rename(&mut self.project, key, name);
        self.after_matrix_edit(
            format!("Renamed {label} {current} to {name}."),
            Some(key),
            window,
            cx,
        );
    }

    pub(crate) fn action_delete_object(
        &mut self,
        action: &DeleteObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = action.key;
        // The sentence the operator agrees to is produced by running the deletion on
        // a copy first, so it cannot describe something other than what will happen.
        let mut probe = self.project.clone();
        let removal = matrix::delete(&mut probe, key);
        if removal.is_nothing() {
            window.push_notification(
                Notification::info("That object is no longer in the matrix.")
                    .title("Communication matrix"),
                cx,
            );
            return;
        }
        let sentence = removal.sentence();
        let notes = removal.notes.clone();
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            let body = sentence.clone();
            let lines = notes.clone();
            dialog
                .title(format!("Delete {}", matrix::label(key.kind)))
                .child(
                    v_flex()
                        .gap_2()
                        .child(body)
                        .children(lines.iter().cloned().map(style::hint))
                        .child(style::caption(
                            "Undo puts it back; the matrix file on disk is not changed.",
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new().child(Button::new("delete-cancel").label("Cancel")),
                        )
                        .child(DialogAction::new().child(
                            Button::new("delete-ok")
                                .label("Delete")
                                .primary()
                                .on_click(move |_event, window, cx| {
                                    window.close_dialog(cx);
                                    workbench.clone().update(cx, |this, cx| {
                                        this.apply_delete(key, window, cx);
                                    });
                                }),
                        )),
                )
        });
    }
}
