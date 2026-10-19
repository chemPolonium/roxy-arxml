//! The root render: the frame around the current page.

use super::*;

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.pending_sample {
            self.pending_sample = false;
            self.load_sample(None, window, cx);
            self.select(Some(Key::new(Kind::Signal, 0)), window, cx);
            if self.pending_generate {
                self.pending_generate = false;
                self.regenerate(window, cx);
            }
        }
        if !self.pending_open.is_empty() {
            let paths = std::mem::take(&mut self.pending_open);
            if self.open_matrix(&paths, window, cx) && self.pending_generate {
                self.pending_generate = false;
                self.regenerate(window, cx);
            }
        }
        if self.pending_rules {
            self.pending_rules = false;
            self.show_page(Page::MappingRules, window, cx);
        }
        let view = cx.entity();
        let nav = self.render_nav(cx);
        let center = self.render_center(window, cx);
        let inspector = self.render_inspector(window, cx);
        let problems = self.render_problems(window, cx);

        let columns = h_resizable("columns")
            .child(
                resizable_panel()
                    .size(px(320.))
                    .flex_none()
                    .visible(self.show_explorer)
                    .child(nav),
            )
            .child(resizable_panel().child(center))
            .child(
                resizable_panel()
                    .size(px(272.))
                    .flex_none()
                    .visible(self.show_properties)
                    .child(inspector),
            );

        let body = v_resizable("rows")
            .child(resizable_panel().flex_1().child(columns))
            .child(
                resizable_panel()
                    .size(px(224.))
                    .flex_none()
                    .visible(self.show_problems)
                    .child(problems),
            );

        div()
            .id("workbench")
            .track_focus(&self.focus)
            .key_context("RoxyWorkbench")
            .size_full()
            .flex()
            .flex_col()
            .on_action(cx.listener(Self::action_import))
            .on_action(cx.listener(Self::action_import_dbc))
            .on_action(cx.listener(Self::action_load_sample))
            .on_action(cx.listener(Self::action_generate))
            .on_action(cx.listener(Self::action_validate))
            .on_action(cx.listener(Self::action_export))
            .on_action(cx.listener(Self::action_save_matrix))
            .on_action(cx.listener(Self::action_refresh))
            .on_action(cx.listener(Self::action_new_project))
            .on_action(cx.listener(Self::action_open_project))
            .on_action(cx.listener(Self::action_save_project))
            .on_action(cx.listener(Self::action_save_project_as))
            .on_action(cx.listener(Self::action_toggle_explorer))
            .on_action(cx.listener(Self::action_toggle_properties))
            .on_action(cx.listener(Self::action_toggle_problems))
            .on_action(cx.listener(Self::action_reset_layout))
            .on_action(cx.listener(Self::action_open_rules))
            .on_action(cx.listener(Self::action_open_help))
            .on_action(cx.listener(Self::action_browse_signals))
            .on_action(cx.listener(Self::action_browse_pdus))
            .on_action(cx.listener(Self::action_review_changes))
            .on_action(cx.listener(Self::action_open_object))
            .on_action(cx.listener(Self::action_select_panel_tab))
            .on_action(cx.listener(Self::action_filter_problems))
            .on_action(cx.listener(Self::action_filter_report))
            .on_action(cx.listener(Self::action_apply_fix))
            .on_action(cx.listener(Self::action_rename_object))
            .on_action(cx.listener(Self::action_delete_object))
            .on_action(cx.listener(Self::action_edit_matrix_object))
            .on_action(cx.listener(Self::action_new_matrix_object))
            .on_action(cx.listener(Self::action_edit_selected_matrix))
            .on_action(cx.listener(Self::action_rename_selected))
            .on_action(cx.listener(Self::action_delete_selected))
            .on_action(cx.listener(Self::action_review_next))
            .on_action(cx.listener(Self::action_review_prev))
            .on_action(cx.listener(Self::action_find))
            .on_action(cx.listener(Self::action_undo))
            .on_action(cx.listener(Self::action_redo))
            .on_action(cx.listener(Self::action_confirm_types))
            .on_action(cx.listener(Self::action_toggle_type_confirmation))
            .on_action(cx.listener(Self::action_reset_element))
            .on_action(cx.listener(Self::action_preferences))
            .on_action(cx.listener(Self::action_copy_problems))
            .on_action(cx.listener(Self::action_about))
            .on_action(cx.listener(Self::action_quit))
            .child(TitleBar::new().child(self.render_title()))
            .child(div().w_full().flex_shrink_0().child(self.menu_bar.clone()))
            .child(
                h_flex()
                    .w_full()
                    .flex_shrink_0()
                    .px_2()
                    .py_1()
                    .child(self.render_toolbar(&view)),
            )
            .child(div().flex_1().min_h_0().child(body))
            .child(self.render_status_bar(cx))
    }
}

// ---------------------------------------------------------------------------
// Action handlers
// ---------------------------------------------------------------------------
