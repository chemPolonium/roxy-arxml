//! Find, undo/redo, review and clipboard actions.

use super::*;

impl Workbench {
    /// `Find in Model…` puts the caret in the object filter, which is what
    /// searches the model: it matches any object name in the tree and keeps its
    /// parents visible. A second entry point would only drift from it.
    pub(crate) fn action_find(&mut self, _: &FindInModel, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.filter.read(cx).focus_handle(cx).clone();
        window.focus(&handle, cx);
        self.status = "Type to find an object.".into();
        cx.notify();
    }

    pub(crate) fn action_undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.step_back(Step::Back, window, cx);
    }

    pub(crate) fn action_redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        self.step_back(Step::Forward, window, cx);
    }

    pub(crate) fn action_review_next(&mut self, _: &ReviewNext, window: &mut Window, cx: &mut Context<Self>) {
        self.step_review(true, window, cx);
    }

    pub(crate) fn action_review_prev(&mut self, _: &ReviewPrev, window: &mut Window, cx: &mut Context<Self>) {
        self.step_review(false, window, cx);
    }

    pub(crate) fn action_confirm_types(
        &mut self,
        _: &ConfirmTypes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.confirm_types_dialog(window, cx);
    }

    pub(crate) fn action_toggle_type_confirmation(
        &mut self,
        action: &ToggleTypeConfirmation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_type_confirmation(action.id, window, cx);
    }

    pub(crate) fn action_copy_problems(
        &mut self,
        _: &CopyProblems,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.visible_list_text(cx);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        window.push_notification(
            Notification::info("The list on this tab is on the clipboard.").title("Copy list"),
            cx,
        );
    }
}
