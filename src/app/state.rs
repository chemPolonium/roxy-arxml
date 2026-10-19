//! Workbench state: pages, selection, the inspector fields and regeneration.

use super::*;

impl Workbench {
    // ------------------------------------------------------------------
    // Model state
    // ------------------------------------------------------------------

    pub(crate) fn refresh_menus(&self, cx: &mut Context<Workbench>) {
        let layout = LayoutFlags {
            explorer: self.show_explorer,
            properties: self.show_properties,
            problems: self.show_problems,
        };
        let menus = menu_items(
            &self.project,
            layout,
            &self.history,
            &model::review_queue(&self.project),
            self.selected,
        );
        GlobalState::global_mut(cx).set_app_menus(menus.into_iter().map(Menu::owned).collect());
        self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
    }

    /// The export plan for the current model, recomputed only when the model or
    /// the ECU selection moved.
    pub(crate) fn plan(&mut self) -> model::ExportPlan {
        let revision = self.project.revision;
        if let Some((cached, plan)) = &self.export_plan
            && *cached == revision
        {
            return plan.clone();
        }
        let plan = model::plan_export(&self.project);
        self.export_plan = Some((revision, plan.clone()));
        plan
    }

    /// The plan's rows and summary, built once per model revision.
    pub(crate) fn preview_rows(
        &mut self,
    ) -> (String, std::rc::Rc<Vec<crate::panels::PreviewRow>>) {
        let revision = self.project.revision;
        if let Some((cached, summary, rows)) = &self.export_rows
            && *cached == revision
        {
            return (summary.clone(), rows.clone());
        }
        let plan = self.plan();
        let (summary, rows) = crate::panels::build_preview_rows(&plan);
        let rows = std::rc::Rc::new(rows);
        self.export_rows = Some((revision, summary.clone(), rows.clone()));
        (summary, rows)
    }

    /// Hand the plan rows to the preview table when the model moved.
    pub(crate) fn sync_preview_table(&mut self, cx: &mut App) {
        let revision = self.project.revision;
        let (_, rows) = self.preview_rows();
        self.preview_table.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            if delegate.built == Some(revision) {
                return;
            }
            delegate.rows = rows;
            delegate.built = Some(revision);
            cx.notify();
        });
    }

    pub(crate) fn refresh_all(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let _ = window;
        let page = self.page;
        if let Some(state) = self.grids.get(&page).cloned() {
            grid::refresh(&state, &self.project, self.selected, cx);
        }
        grid::refresh_problems(&self.problems, &self.project, self.problem_filter, cx);
        self.sync_inspector(window, cx);
        self.sync_rule_inputs(window, cx);
        self.refresh_menus(cx);
        cx.notify();
    }

    // ------------------------------------------------------------------
    // Pages
    // ------------------------------------------------------------------

    /// Shows one page in the centre. There is no tab stack: the twelve
    /// destinations are fixed views over the same matrix, and the page list on
    /// the left is where the operator picks between them.
    pub(crate) fn show_page(
        &mut self,
        page: Page,
        _window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        self.page = page;
        self.refresh_grid(page, cx);
        cx.notify();
    }

    /// Grids are built once in `attach`; a page only needs its rows refreshed.
    pub(crate) fn refresh_grid(&mut self, page: Page, cx: &mut Context<Workbench>) {
        if let Some(state) = self.grids.get(&page).cloned() {
            grid::refresh(&state, &self.project, self.selected, cx);
        }
    }

    // ------------------------------------------------------------------
    // Selection and jumps
    // ------------------------------------------------------------------

    pub(crate) fn select(
        &mut self,
        key: Option<Key>,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        self.selected = key;
        if let Some(key) = key {
            let page = page_for(key.kind);
            if let Some(state) = self.grids.get(&page).cloned() {
                grid::set_selection(&state, Some(key), cx);
            }
        }
        let _ = window;
        self.sync_inspector(window, cx);
        cx.notify();
    }

    /// Used by every cross-reference link: show the object's page and select it.
    pub(crate) fn jump_to(&mut self, key: Key, window: &mut Window, cx: &mut Context<Workbench>) {
        let page = page_for(key.kind);
        self.show_page(page, window, cx);
        self.select(Some(key), window, cx);
        if let Some(state) = self.grids.get(&page).cloned() {
            grid::scroll_to_key(&state, key, cx);
        }
        if let Some(row) = row_of_diagnostic(&self.project, key) {
            self.bottom_tab = 0;
            grid::set_problem_row(&self.problems, row, cx);
        }
        cx.notify();
    }

    pub(crate) fn jump_to_diagnostic(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let Some(diagnostic) = self.project.diagnostics.get(index) else {
            return;
        };
        match diagnostic.object {
            Some(key) => self.jump_to(key, window, cx),
            None => {
                self.bottom_tab = 1;
                cx.notify();
            }
        }
    }

    // ------------------------------------------------------------------
    // Inspector and editing
    // ------------------------------------------------------------------

    pub(crate) fn sync_inspector(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let element = self
            .selected
            .filter(|key| key.kind == Kind::DataElement)
            .and_then(|key| self.project.model.element(key.id))
            .map(|element| {
                (
                    element.name.clone(),
                    element.note.clone().unwrap_or_default(),
                    element
                        .data_type
                        .and_then(|id| self.project.model.data_type(id))
                        .map(|data_type| data_type.name.clone()),
                )
            });
        self.field_error = None;

        let (name, note, current) = match element {
            Some(values) => values,
            None => (String::new(), String::new(), None),
        };
        self.name_input
            .update(cx, |state, cx| state.set_value(name, window, cx));
        self.note_input
            .update(cx, |state, cx| state.set_value(note, window, cx));

        let names: Vec<String> = self
            .project
            .model
            .types
            .iter()
            .map(|data_type| data_type.name.clone())
            .collect();
        let index = current
            .as_ref()
            .and_then(|wanted| names.iter().position(|name| name == wanted));
        self.type_select.update(cx, |state, cx| {
            state.set_items(names, window, cx);
            state.set_selected_index(index.map(IndexPath::new), window, cx);
        });
    }

    pub(crate) fn sync_rule_inputs(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let prefix = self.project.rules.interface_prefix.clone();
        let package = self.project.rules.package.clone();
        self.prefix_input
            .update(cx, |state, cx| state.set_value(prefix, window, cx));
        self.package_input
            .update(cx, |state, cx| state.set_value(package, window, cx));
    }

    pub(crate) fn commit_name(&mut self, input: &Entity<InputState>, cx: &mut Context<Workbench>) {
        let Some(key) = self.selected.filter(|key| key.kind == Kind::DataElement) else {
            return;
        };
        let value = input.read(cx).value().to_string();
        let taken = self
            .project
            .model
            .elements
            .iter()
            .any(|element| element.id != key.id && element.name == value);
        if value.trim().is_empty() {
            self.field_error = Some("A data element needs a name.".into());
        } else if taken {
            self.field_error = Some(format!("{value} is already used by another data element."));
        } else {
            self.field_error = None;
            let renamed = self
                .project
                .model
                .element(key.id)
                .is_some_and(|element| element.name != value);
            if renamed {
                self.begin_edit(&format!("name of data element {}", key.id));
            }
            if let Some(element) = self.project.model.element_mut(key.id)
                && element.name != value
            {
                element.name = value;
                if element.status == GenStatus::Generated {
                    element.status = GenStatus::Modified;
                }
                self.touch_rules(cx);
            }
        }
        if let Some(state) = self.grids.get(&Page::DataElements).cloned() {
            grid::refresh(&state, &self.project, self.selected, cx);
        }
        cx.notify();
    }

    pub(crate) fn commit_note(&mut self, input: &Entity<InputState>, cx: &mut Context<Workbench>) {
        let Some(key) = self.selected.filter(|key| key.kind == Kind::DataElement) else {
            return;
        };
        let value = input.read(cx).value().to_string();
        if self
            .project
            .model
            .element(key.id)
            .is_some_and(|element| element.note.clone().unwrap_or_default() != value)
        {
            self.begin_edit(&format!("note on data element {}", key.id));
        }
        if let Some(element) = self.project.model.element_mut(key.id) {
            element.note = if value.is_empty() { None } else { Some(value) };
            self.project.dirty = true;
            self.project.touch();
        }
        if let Some(state) = self.grids.get(&Page::DataElements).cloned() {
            grid::refresh(&state, &self.project, self.selected, cx);
        }
        cx.notify();
    }

    pub(crate) fn assign_type(&mut self, name: &str, window: &mut Window, cx: &mut Context<Workbench>) {
        let Some(key) = self.selected.filter(|key| key.kind == Kind::DataElement) else {
            return;
        };
        let Some(id) = self
            .project
            .model
            .types
            .iter()
            .find(|data_type| data_type.name == name)
            .map(|data_type| data_type.id)
        else {
            return;
        };
        if self
            .project
            .model
            .element(key.id)
            .is_some_and(|element| element.data_type != Some(id))
        {
            self.begin_edit(&format!("data type of element {}", key.id));
        }
        if let Some(element) = self.project.model.element_mut(key.id)
            && element.data_type != Some(id)
        {
            element.data_type = Some(id);
            if element.status == GenStatus::Generated {
                element.status = GenStatus::Modified;
            }
        }
        self.touch_rules(cx);
        self.refresh_all(window, cx);
    }

    /// Any rule or model edit makes the project unsaved and needs revalidation.
    pub(crate) fn touch_rules(&mut self, cx: &mut Context<Workbench>) {
        self.project.dirty = true;
        self.project.touch();
        if !self.project.model.elements.is_empty() {
            self.project.stage = Stage::Generated;
        }
        let _ = cx;
    }

    /// What each rule choice would produce on the matrix that is loaded. The
    /// numbers come from a trial generation, so they cannot disagree with what
    /// `Generate Interfaces` then reports. Nine of them are cheap, but they must
    /// not run on every repaint, so they are keyed on the model revision.
    pub(crate) fn rule_impact(&mut self) -> Vec<(&'static str, Vec<(String, String, bool)>)> {
        let revision = self.project.revision;
        if self
            .rule_impact
            .as_ref()
            .map_or(true, |(cached, _)| *cached != revision)
        {
            let lines = model::rule_options(&self.project)
                .into_iter()
                .map(|(title, options)| {
                    (
                        title,
                        options
                            .into_iter()
                            .map(|option| (option.name, option.result, option.current))
                            .collect(),
                    )
                })
                .collect();
            self.rule_impact = Some((revision, lines));
        }
        self.rule_impact
            .as_ref()
            .map(|(_, lines)| lines.clone())
            .unwrap_or_default()
    }

    /// Take the snapshot `Undo` returns to, before `label` changes the project.
    /// Call this at the top of an edit, while the project still shows what the
    /// operator is about to lose.
    pub(crate) fn begin_edit(&mut self, label: &str) {
        self.history.record(label, &self.project);
    }

    pub(crate) fn step_back(&mut self, direction: Step, window: &mut Window, cx: &mut Context<Workbench>) {
        let stepped = match direction {
            Step::Back => self.history.undo(&self.project),
            Step::Forward => self.history.redo(&self.project),
        };
        let Some((label, project)) = stepped else {
            let text = match direction {
                Step::Back => "Nothing to undo.",
                Step::Forward => "Nothing to redo.",
            };
            window.push_notification(Notification::info(text).title("History"), cx);
            return;
        };
        let title = match direction {
            Step::Back => "Undo",
            Step::Forward => "Redo",
        };
        let verb = match direction {
            Step::Back => "Undid",
            Step::Forward => "Redid",
        };
        let path = self.project.path.clone();
        self.project = project;
        self.project.path = path;
        self.project.dirty = true;
        self.project
            .log(Phase::Generation, format!("{verb} {label}."));
        self.project.touch();
        // A selection that no longer exists must not keep the Inspector blank.
        if self
            .selected
            .is_some_and(|key| self.project.describe(key).is_none())
        {
            self.selected = None;
        }
        self.sync_rule_inputs(window, cx);
        self.refresh_all(window, cx);
        window.push_notification(
            Notification::info(format!("{verb} {label}.")).title(title),
            cx,
        );
    }

    /// Switch one PDU in or out of generation.
    pub(crate) fn set_pdu_inclusion(&mut self, id: u32, on: bool, cx: &mut Context<Workbench>) {
        self.begin_edit(&format!(
            "PDU {} in generation",
            if on { "kept" } else { "dropped" }
        ));
        if on {
            self.project
                .rules
                .excluded_pdus
                .retain(|existing| *existing != id);
        } else if !self.project.rules.excluded_pdus.contains(&id) {
            self.project.rules.excluded_pdus.push(id);
            self.project.rules.excluded_pdus.sort();
        }
        self.touch_rules(cx);
        cx.notify();
    }

    /// Double-click in the Name column edits in place; the entity lives on the
    /// workbench so nothing is lost when the grid repaints.
    pub(crate) fn start_cell_edit(
        &mut self,
        element_id: u32,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let Some(element) = self.project.model.element(element_id) else {
            return;
        };
        let initial = element.name.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        self.editing = Some((element_id, input.clone()));
        if let Some(state) = self.grids.get(&Page::DataElements).cloned() {
            grid::begin_edit(&state, element_id, input.clone(), cx);
            self.watch_edit(input, element_id, &state, cx);
        }
        self.selected = Some(Key::new(Kind::DataElement, element_id));
        self.sync_inspector(window, cx);
        cx.notify();
    }

    pub(crate) fn watch_edit(
        &mut self,
        input: Entity<InputState>,
        element_id: u32,
        state: &Entity<TableState<GridDelegate>>,
        cx: &mut Context<Workbench>,
    ) {
        let table = state.clone();
        let sub = cx.subscribe(&input, move |this: &mut Workbench, input, event, cx| {
            let done = matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur);
            if !done {
                return;
            }
            let value = input.read(cx).value().to_string();
            let taken = this
                .project
                .model
                .elements
                .iter()
                .any(|element| element.id != element_id && element.name == value);
            if !value.trim().is_empty() && !taken {
                if let Some(element) = this.project.model.element_mut(element_id)
                    && element.name != value
                {
                    element.name = value;
                    if element.status == GenStatus::Generated {
                        element.status = GenStatus::Modified;
                    }
                    this.project.dirty = true;
                    this.project.touch();
                }
                this.field_error = None;
            } else if taken {
                this.field_error =
                    Some(format!("{value} is already used by another data element."));
            }
            this.editing = None;
            grid::end_edit(&table, cx);
            grid::refresh(&table, &this.project, this.selected, cx);
            cx.notify();
        });
        self._subs.push(sub);
    }

    // ------------------------------------------------------------------
    // Generate / validate / import / export
    // ------------------------------------------------------------------

    /// Regenerating must not silently discard what the engineer changed.
    pub(crate) fn regenerate(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        self.begin_edit("generate interfaces");
        self.regenerate_now(window, cx);
    }

    /// Rebuild the model from the current rules without recording a step, so a
    /// command that recorded its own label stays one undo step.
    pub(crate) fn regenerate_now(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        if self.project.is_empty() {
            let text = "Nothing to generate from: import a matrix or load the sample model first.";
            self.project.log(Phase::Generation, text.to_string());
            window.push_notification(Notification::warning(text).title("Generate interfaces"), cx);
            self.bottom_tab = 2;
            self.show_problems = true;
            self.refresh_all(window, cx);
            return;
        }
        let report = model::apply_generation(&mut self.project);
        // The same count the Warnings and Errors chips add up to: a row only waits
        // on the operator if it is not an info row.
        let decisions = report
            .lines
            .iter()
            .filter(|line| line.issue() != model::Issue::Ok)
            .count();
        let note = if report.blocked() {
            Notification::error(format!(
                "{} Fix the rule inputs, then generate again.",
                report.headline()
            ))
        } else if decisions > 0 {
            Notification::warning(format!(
                "{} {decisions} line(s) need a decision — open the Generation Log.",
                report.headline()
            ))
        } else {
            Notification::success(format!("{} Nothing needs a decision.", report.headline()))
        };
        window.push_notification(note.title("Generate interfaces"), cx);
        self.selected = None;
        // A fresh report is a fresh queue: `F3` starts again at the top of it.
        self.review_index = None;
        self.bottom_tab = 2;
        self.show_problems = true;
        self.show_page(
            if report.blocked() {
                Page::MappingRules
            } else {
                Page::Interfaces
            },
            window,
            cx,
        );
        // Land the operator on the first thing the report asks them to decide.
        if let Some(key) = report.first_question().and_then(|line| line.object) {
            self.select(Some(key), window, cx);
        }
        self.refresh_all(window, cx);
    }

    /// Bring the last generation report on screen.
    pub(crate) fn show_report(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let text = self
            .project
            .generation
            .as_ref()
            .map(|report| report.headline())
            .unwrap_or_else(|| "Nothing has been generated or previewed yet.".into());
        self.bottom_tab = 2;
        self.show_problems = true;
        window.push_notification(Notification::info(text).title("Generation report"), cx);
        self.refresh_all(window, cx);
    }

    pub(crate) fn validate(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        if self.project.model.elements.is_empty() {
            let text = "Nothing to validate yet: generate interfaces first.";
            self.project.log(Phase::Validation, text.to_string());
            window.push_notification(Notification::warning(text).title("Validate model"), cx);
            self.bottom_tab = 2;
            self.show_problems = true;
            self.refresh_all(window, cx);
            return;
        }
        model::validate(&mut self.project);
        let (errors, warnings) = self.project.problem_counts();
        self.project.log(
            Phase::Validation,
            format!("Validation finished: {errors} error(s), {warnings} warning(s)."),
        );
        self.bottom_tab = 0;
        self.show_problems = true;
        let note = if errors > 0 {
            Notification::error(format!(
                "{errors} error(s) and {warnings} warning(s) found."
            ))
        } else if warnings > 0 {
            Notification::warning(format!("{warnings} warning(s) need a decision."))
        } else {
            Notification::success("No errors in the interface model.")
        };
        window.push_notification(note.title("Validate model"), cx);
        self.project.stage = Stage::Validated;
        self.refresh_all(window, cx);
    }
}
