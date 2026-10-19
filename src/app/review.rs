//! The review queue and data-type confirmations.

use super::*;

impl Workbench {
    /// Batch adjustment: one decision for every data type the rules only guessed
    /// from bit length. The dialog is the preview of what that changes.
    ///
    /// Its button calls back through the view handle rather than dispatching an
    /// action: a dialog renders outside the workbench node tree, so an action
    /// dispatched from it never reaches the handlers registered on the window.
    pub(crate) fn confirm_types_dialog(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let flagged = model::reviewable_types(&self.project);
        if flagged.is_empty() {
            window.push_notification(
                Notification::info("No data type is flagged for review.")
                    .title("Confirm data types"),
                cx,
            );
            return;
        }
        let elements: usize = flagged.iter().map(|(_, _, used)| *used).sum();
        let lines: Vec<String> = flagged
            .iter()
            .map(|(_, name, used)| format!("{name} — {}", plural(*used, "data element")))
            .collect();
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            dialog
                .title("Confirm data types")
                .child(
                    v_flex()
                        .gap_2()
                        .child(format!(
                            "The rules derived {} from bit length alone. Confirming {} clears the review flag on the {} that use them.",
                            plural(flagged.len(), "data type"),
                            if flagged.len() == 1 { "it" } else { "them" },
                            plural(elements, "data element")
                        ))
                        .children(lines.iter().map(|line| style::hint(line.clone())))
                        .child(style::caption(
                            "Regenerate keeps the confirmation, so the flag stays cleared.",
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().child(
                            Button::new("types-cancel").label("Keep reviewing"),
                        ))
                        .child(DialogAction::new().child(
                            Button::new("types-confirm")
                                .label("Confirm and regenerate")
                                .primary()
                                .on_click(move |_event, window, cx| {
                                    window.close_dialog(cx);
                                    workbench.clone().update(cx, |this, cx| {
                                        this.apply_type_confirmations(window, cx);
                                    });
                                }),
                        )),
                )
        });
    }

    /// Walk the queue of objects still waiting for a decision. `F3` starts at the
    /// most serious one and keeps going; the walk wraps so the operator never has
    /// to wonder whether they have seen everything.
    pub(crate) fn step_review(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Workbench>) {
        let queue = model::review_queue(&self.project);
        if queue.is_empty() {
            window.push_notification(
                Notification::info("Nothing is waiting for a decision.").title("Review queue"),
                cx,
            );
            return;
        }
        let next = match (self.review_index, forward) {
            (Some(at), _) if at < queue.len() => {
                if forward {
                    (at + 1) % queue.len()
                } else {
                    (at + queue.len() - 1) % queue.len()
                }
            }
            _ => 0,
        };
        self.review_index = Some(next);
        let (key, action) = &queue[next];
        self.jump_to(*key, window, cx);
        window.push_notification(
            Notification::info(format!("{} of {}: {}", next + 1, queue.len(), action))
                .title("Review queue"),
            cx,
        );
    }

    /// Confirm every type the rules flagged, then regenerate so the report and
    /// the statuses on screen match the decision.
    pub(crate) fn apply_type_confirmations(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let ids: Vec<u32> = model::reviewable_types(&self.project)
            .iter()
            .map(|(id, _, _)| *id)
            .collect();
        self.begin_edit("confirm data types");
        let names = model::confirm_data_types(&mut self.project, &ids);
        if names.is_empty() {
            window.push_notification(
                Notification::info("No data type is flagged for review.")
                    .title("Confirm data types"),
                cx,
            );
            return;
        }
        self.project.log(
            Phase::Generation,
            format!("Confirmed data types: {}", names.join(", ")),
        );
        self.regenerate_now(window, cx);
    }

    /// One data type at a time, from its row in the Data types table.
    pub(crate) fn toggle_type_confirmation(
        &mut self,
        id: u32,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let Some(data_type) = self.project.model.data_type(id) else {
            return;
        };
        let name = data_type.name.clone();
        let flagged = data_type.needs_review;
        self.begin_edit(&format!("review flag on data type {name}"));
        let confirmed = if flagged {
            model::confirm_data_types(&mut self.project, &[id])
        } else {
            model::clear_type_confirmation(&mut self.project, &name);
            vec![]
        };
        self.regenerate_now(window, cx);
        let text = if !confirmed.is_empty() {
            format!("{name} is confirmed; its review flag is cleared.")
        } else {
            format!("{name} is flagged for review again.")
        };
        window.push_notification(Notification::info(text).title("Data type"), cx);
    }
}
