//! Window, file and application actions.

use super::*;

impl Workbench {
    pub(crate) fn action_import(&mut self, _: &ImportArxml, window: &mut Window, cx: &mut Context<Self>) {
        self.import(window, cx);
    }

    pub(crate) fn action_import_dbc(&mut self, _: &ImportDbc, window: &mut Window, cx: &mut Context<Self>) {
        self.import_dbc(window, cx);
    }

    pub(crate) fn action_load_sample(
        &mut self,
        _: &LoadSampleModel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.load_sample(None, window, cx);
    }

    pub(crate) fn action_generate(
        &mut self,
        _: &GenerateInterfaces,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.project.is_empty() {
            return;
        }
        let modified = self
            .project
            .model
            .elements
            .iter()
            .filter(|element| element.status == GenStatus::Modified)
            .count();
        if modified == 0 {
            self.regenerate(window, cx);
            return;
        }
        // Replacing the model is a large change, so it needs an explicit ok.
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            dialog
                .title("Regenerate interfaces?")
                .child(
                    v_flex()
                        .gap_2()
                        .child(format!(
                            "{} were edited by hand. They are kept and stay marked Modified.",
                            plural(modified, "data element")
                        ))
                        .child(style::hint(
                            "Everything generated earlier is replaced by the current rules.",
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new()
                                .child(Button::new("cancel-generate").label("Cancel")),
                        )
                        .child(
                            DialogAction::new().child(
                                Button::new("do-generate")
                                    .label("Regenerate")
                                    .primary()
                                    .on_click(move |_event, window, cx| {
                                        window.close_dialog(cx);
                                        workbench.clone().update(cx, |this, cx| {
                                            this.regenerate(window, cx);
                                        });
                                    }),
                            ),
                        ),
                )
        });
    }

    pub(crate) fn action_validate(&mut self, _: &ValidateModel, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.is_empty() {
            return;
        }
        self.validate(window, cx);
    }

    pub(crate) fn action_export(&mut self, _: &ExportArxml, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.is_empty() {
            return;
        }
        self.export(window, cx);
    }

    pub(crate) fn action_save_matrix(
        &mut self,
        _: &SaveMatrixArxml,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.project.comm.signals.is_empty() {
            return;
        }
        self.save_matrix(window, cx);
    }

    /// Write the in-memory communication matrix as a new System Description. The
    /// dialog always runs in the background, like the interface export, and the
    /// imported files are never a legal target.
    pub(crate) fn save_matrix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (text, report) = crate::matrix_write::arxml(&self.project);
        self.bottom_tab = 4;
        self.show_problems = true;
        if text.is_empty() {
            self.project.matrix_report = Some(report.clone());
            self.project.log(Phase::Export, report.headline());
            window.push_notification(
                Notification::error(format!(
                    "{} The reasons are listed in the Matrix Log.",
                    report.headline()
                ))
                .title("Save Matrix"),
                cx,
            );
            self.refresh_all(window, cx);
            return;
        }
        let name = crate::matrix_write::default_name(&self.project.name);
        let dialog = cx.background_spawn(async move {
            rfd::FileDialog::new()
                .set_title("Choose the ARXML file for the edited matrix")
                .add_filter("AUTOSAR ARXML", &["arxml"])
                .set_file_name(name)
                .save_file()
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = dialog.await;
            let _ = this.update_in(cx, |this, window, cx| match picked {
                Some(path) => this.finish_matrix_save(path, text, report, window, cx),
                None => {
                    this.status = "Matrix save cancelled".into();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Write the file the dialog returned and keep its report for the Matrix Log.
    pub(crate) fn finish_matrix_save(
        &mut self,
        path: PathBuf,
        text: String,
        mut report: crate::matrix_write::MatrixReport,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bottom_tab = 4;
        self.show_problems = true;
        if self.project.source_paths.iter().any(|source| same_file(source, &path)) {
            report.lines.insert(
                0,
                model::ReportLine::new(
                    model::ReportKind::Blocked,
                    "RXA-3310",
                    None,
                    "Written matrix",
                    format!(
                        "{} is one of the imported matrix files; this tool never overwrites a source file.",
                        path.display()
                    ),
                )
                .action("Choose a new file name and save again."),
            );
            report.path = None;
            self.project.matrix_report = Some(report.clone());
            self.project.log(
                Phase::Export,
                format!("Refused to overwrite the source matrix {}.", path.display()),
            );
            window.push_notification(
                Notification::error(
                    "That is an imported matrix file. Choose a new file name; the source is never overwritten.",
                )
                .title("Save Matrix"),
                cx,
            );
            self.refresh_all(window, cx);
            return;
        }
        match std::fs::write(&path, &text) {
            Ok(()) => {
                report.path = Some(path.display().to_string());
                self.project.matrix_report = Some(report.clone());
                self.project.log(
                    Phase::Export,
                    format!("{} to {}.", report.headline(), path.display()),
                );
                window.push_notification(
                    Notification::info(format!(
                        "{} Written to {}. The imported matrix files were not modified.",
                        report.headline(),
                        path.display()
                    ))
                    .title("Save Matrix"),
                    cx,
                );
            }
            Err(error) => {
                self.project.log(
                    Phase::Export,
                    format!("Could not write {}: {error}", path.display()),
                );
                window.push_notification(
                    Notification::error(format!("Could not write {}: {error}", path.display()))
                        .title("Save Matrix failed"),
                    cx,
                );
            }
        }
        self.refresh_all(window, cx);
    }

    pub(crate) fn action_refresh(&mut self, _: &RefreshModel, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.is_empty() {
            return;
        }
        self.project.log(
            Phase::Import,
            "Re-read the loaded model and re-applied the rules.",
        );
        self.regenerate(window, cx);
    }

    pub(crate) fn action_new_project(&mut self, _: &NewProject, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.dirty {
            self.confirm_discard(window, cx);
            return;
        }
        self.reset_project(window, cx);
    }

    /// Empty the workbench without the unsaved-changes prompt. The prompt's own
    /// Discard button calls this, so going through `NewProject` again would ask
    /// a second time.
    pub(crate) fn reset_project(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        self.history.reset();
        self.project = Project::default();
        self.project.touch();
        self.selected = None;
        self.page = Page::Overview;
        self.status = "New project".into();
        self.refresh_all(window, cx);
    }

    pub(crate) fn action_open_project(
        &mut self,
        _: &OpenProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Roxy project", &[project_file::PROJECT_EXTENSION])
            .set_title("Open project")
            .pick_file()
        else {
            return;
        };
        match project_file::load(&path) {
            Ok(loaded) => {
                self.history.reset();
                self.project = loaded;
                self.project.touch();
                self.apply_layouts(cx);
                self.selected = None;
                self.status = format!("Opened {}", path.display()).into();
                self.refresh_all(window, cx);
                window.push_notification(
                    Notification::success(path.display().to_string()).title("Project opened"),
                    cx,
                );
            }
            Err(error) => {
                self.status = "Open failed".into();
                self.project
                    .log(Phase::Import, format!("Open failed: {error}"));
                window.push_notification(
                    Notification::error(error).title("Could not open the project"),
                    cx,
                );
                self.refresh_all(window, cx);
            }
        }
    }

    pub(crate) fn action_save_project(
        &mut self,
        _: &SaveProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_project(window, cx);
    }

    /// Write the project file, asking where to put it when it has no path yet.
    /// Write how the grids are currently left into the project, so `Save Project`
    /// keeps the sort, the state chip and the dragged widths. Only pages that differ
    /// from the default are recorded.
    pub(crate) fn sync_layout(&mut self, cx: &mut Context<Workbench>) {
        let pages: Vec<Page> = self.grids.keys().copied().collect();
        let mut saved = vec![];
        for page in pages {
            let Some(state) = self.grids.get(&page) else {
                continue;
            };
            let layout = grid::layout_of(state.read(cx), page.title());
            if layout.sort.is_some() || layout.filter.is_some() || !layout.widths.is_empty() {
                saved.push(layout);
            }
        }
        self.project.layout = saved;
    }

    /// Put a saved layout back onto its grid. A page name that no longer has a grid
    /// is left alone rather than guessed at.
    pub(crate) fn apply_layouts(&mut self, cx: &mut Context<Workbench>) {
        let saved = self.project.layout.clone();
        for layout in saved.iter() {
            let found = self
                .grids
                .iter()
                .find(|(page, _)| *page.title() == layout.page)
                .map(|(_, state)| state.clone());
            if let Some(state) = found {
                grid::apply_layout(&state, layout, cx);
            }
        }
    }

    /// What the operator arranged on one table, in words they can act on.
    pub(crate) fn describe_layout(layout: &model::PageLayout) -> String {
        let mut parts: Vec<String> = vec![];
        if let Some((column, descending)) = &layout.sort {
            parts.push(format!(
                "sorted by {column}{}",
                if *descending { " (descending)" } else { "" }
            ));
        }
        if let Some(filter) = &layout.filter {
            parts.push(format!("showing {filter} only"));
        }
        if !layout.widths.is_empty() {
            parts.push(format!("{} dragged column width(s)", layout.widths.len()));
        }
        if parts.is_empty() {
            "default layout".into()
        } else {
            parts.join(" · ")
        }
    }

    /// The one place that shows what the project remembers about the tables, and
    /// the way back to the defaults without editing every table by hand.
    pub(crate) fn action_preferences(&mut self, _: &Preferences, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_layout(cx);
        let rows: Vec<(String, String)> = self
            .project
            .layout
            .iter()
            .map(|layout| (layout.page.clone(), Self::describe_layout(layout)))
            .collect();
        // Buttons inside a dialog are their own node tree, so they call back
        // through the view handle instead of dispatching an action.
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            dialog.title("Preferences").child(
                v_flex()
                    .gap_2()
                    .child(
                        "Table layout saved with this project: sort column, state filter and dragged widths.",
                    )
                    .when(rows.is_empty(), |this| {
                        this.child(style::hint(
                            "Every table is on its default layout.",
                        ))
                    })
                    .children(rows.iter().cloned().map(|(page, detail)| {
                        let view = workbench.clone();
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Label::new(format!("{page} — {detail}"))),
                            )
                            .child(
                                Button::new(format!("pref-clear-{page}"))
                                    .label("Clear")
                                    .ghost()
                                    .xsmall()
                                    .tooltip("Put this table back to its default layout")
                                    .on_click(move |_event, _window, cx| {
                                        let page = page.clone();
                                        view.clone().update(cx, |this, cx| {
                                            this.clear_page_layout(&page, cx);
                                        });
                                    }),
                            )
                            .into_any_element()
                    })),
            )
        });
    }

    pub(crate) fn clear_page_layout(&mut self, page: &str, cx: &mut Context<Workbench>) {
        let found = self
            .grids
            .iter()
            .find(|(at, _)| *at.title() == *page)
            .map(|(_, state)| state.clone());
        if let Some(state) = found {
            grid::apply_layout(
                &state,
                &model::PageLayout {
                    page: page.into(),
                    ..Default::default()
                },
                cx,
            );
        }
        self.sync_layout(cx);
        self.project.dirty = true;
        cx.notify();
    }

    pub(crate) fn save_project(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        self.sync_layout(cx);
        let path = self.project.path.clone().or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Roxy project", &[project_file::PROJECT_EXTENSION])
                .set_file_name(format!(
                    "{}.{}",
                    self.project.name,
                    project_file::PROJECT_EXTENSION
                ))
                .save_file()
        });
        let Some(path) = path else { return };
        match project_file::save(&path, &self.project) {
            Ok(()) => {
                self.project.path = Some(path.to_path_buf());
                self.project.dirty = false;
                self.project.log(
                    Phase::Import,
                    format!("Saved the project to {}.", path.display()),
                );
                self.status = format!("Saved {}", path.display()).into();
                window.push_notification(
                    Notification::success(path.display().to_string()).title("Project saved"),
                    cx,
                );
                self.refresh_all(window, cx);
            }
            Err(error) => {
                window.push_notification(Notification::error(error).title("Save failed"), cx);
            }
        }
    }

    pub(crate) fn action_save_project_as(
        &mut self,
        _: &SaveProjectAs,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.project.path = None;
        self.action_save_project(&SaveProject, window, cx);
    }

    pub(crate) fn action_toggle_explorer(
        &mut self,
        _: &ToggleExplorer,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_explorer = !self.show_explorer;
        self.refresh_menus(cx);
        cx.notify();
    }

    pub(crate) fn action_toggle_properties(
        &mut self,
        _: &ToggleProperties,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_properties = !self.show_properties;
        self.refresh_menus(cx);
        cx.notify();
    }

    pub(crate) fn action_toggle_problems(
        &mut self,
        _: &ToggleProblems,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_problems = !self.show_problems;
        self.refresh_menus(cx);
        cx.notify();
    }

    pub(crate) fn action_reset_layout(
        &mut self,
        _: &ResetLayout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_explorer = true;
        self.show_properties = true;
        self.show_problems = true;
        self.bottom_tab = 0;
        self.refresh_menus(cx);
        let _ = window;
        cx.notify();
    }

    pub(crate) fn action_open_rules(
        &mut self,
        _: &OpenMappingRules,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_page(Page::MappingRules, window, cx);
    }

    pub(crate) fn action_open_help(&mut self, _: &OpenHelp, window: &mut Window, cx: &mut Context<Self>) {
        self.show_page(Page::Help, window, cx);
    }

    pub(crate) fn action_browse_signals(
        &mut self,
        _: &BrowseSignals,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_page(Page::Signals, window, cx);
    }

    pub(crate) fn action_browse_pdus(&mut self, _: &BrowsePdus, window: &mut Window, cx: &mut Context<Self>) {
        self.show_page(Page::Pdus, window, cx);
    }

    pub(crate) fn action_review_changes(
        &mut self,
        _: &ReviewChanges,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_page(Page::DataElements, window, cx);
    }

    pub(crate) fn action_about(&mut self, _: &AboutRoxy, window: &mut Window, cx: &mut Context<Self>) {
        window.open_dialog(cx, |dialog, _window, _cx| {
            dialog.title("Roxy ARXML").child(
                v_flex()
                    .gap_2()
                    .child(
                        "Browse a communication matrix, generate the software interface model, \
                         validate it and export ARXML for System Composer.",
                    )
                    .child(
                        "Reads a FIBEX communication matrix, writes the interface model as ARXML.",
                    )
                    .child(style::hint("界面文本使用英文；中文由系统字体回退显示。")),
            )
        });
    }

    pub(crate) fn action_quit(&mut self, _: &Quit, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.dirty {
            self.confirm_discard(window, cx);
            return;
        }
        cx.quit();
    }
}

