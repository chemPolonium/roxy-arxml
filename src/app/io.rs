//! Files: import, open/save, export and the confirmations around them.

use super::*;

impl Workbench {
    pub(crate) fn load_sample(
        &mut self,
        file: Option<String>,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        self.project = mock::sample(file.clone());
        self.project.stage = Stage::Imported;
        self.selected = None;
        self.editing = None;
        self.status = "Sample model loaded".into();
        self.refresh_all(window, cx);
        self.show_page(Page::Signals, window, cx);
        window.push_notification(
            Notification::info(
                "The built-in sample model is loaded, not a file. Import ARXML or Import DBC reads a real matrix.",
            )
            .title("Load sample model"),
            cx,
        );
    }

    pub(crate) fn import(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let picked = rfd::FileDialog::new()
            .add_filter("Communication matrix", &["arxml", "xml", "dbc"])
            .set_title("Import communication matrix")
            .pick_files();
        match picked {
            Some(paths) if !paths.is_empty() => {
                self.open_matrix(&paths, window, cx);
            }
            _ => {
                self.status = "Import cancelled".into();
                cx.notify();
            }
        }
    }

    pub(crate) fn import_dbc(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let picked = rfd::FileDialog::new()
            .add_filter("Vector DBC", &["dbc"])
            .set_title("Import communication matrix DBC")
            .pick_file();
        match picked {
            Some(path) => {
                self.open_matrix(&[path], window, cx);
            }
            None => {
                self.status = "Import cancelled".into();
                cx.notify();
            }
        }
    }

    /// Read one or more real communication matrices and make them the current
    /// project. The mapping rules the operator already chose are kept.
    pub(crate) fn open_matrix(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) -> bool {
        let first = match paths.first() {
            Some(path) => path,
            None => return false,
        };
        let file = name_of(first);
        let started = std::time::Instant::now();
        let source_title = if paths.iter().all(|path| crate::import::is_dbc_path(path)) {
            "Import DBC"
        } else if paths.iter().any(|path| crate::import::is_dbc_path(path)) {
            "Import matrix"
        } else {
            "Import ARXML"
        };
        let import = match crate::import::parse_files(paths) {
            Ok(import) => import,
            Err(error) => {
                self.project.log(Phase::Import, error.clone());
                window.push_notification(Notification::error(error).title(source_title), cx);
                self.bottom_tab = 1;
                self.show_problems = true;
                self.refresh_all(window, cx);
                return false;
            }
        };
        let format = import.format;
        let counts = import.comm.counts();
        let files = import.files.join(" + ");
        let mut project = Project::default();
        project.name = first
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Project".into());
        project.source_file = Some(files.clone());
        project.source_paths = paths.to_vec();
        project.source_stamps = import.stamps.clone();
        project.provenance = import.provenance;
        project.mock = false;
        project.comm = import.comm;
        project.diagnostics = import.diagnostics;
        project.stage = Stage::Imported;
        project.rules = std::mem::take(&mut self.project.rules);
        let source = match format {
            crate::arxml::SourceFormat::Dbc => format!(
                "Read {files}: {} signals, {} PDUs, {} frames, {} ECUs, {} networks from a DBC database.",
                counts.signals, counts.pdus, counts.frames, counts.ecus, counts.networks
            ),
            crate::arxml::SourceFormat::Arxml => format!(
                "Read {files}: {} signals, {} PDUs, {} frames, {} ECUs, {} networks from {} ARXML objects in {} packages ({}).",
                counts.signals,
                counts.pdus,
                counts.frames,
                counts.ecus,
                counts.networks,
                import.objects,
                import.packages,
                import.schema,
            ),
        };
        project.diagnostics.push(model::Diagnostic::new(
            Severity::Info,
            "RXA-1001",
            source,
            Phase::Import,
        ));
        let (errors, warnings) = project.problem_counts();
        project.log(
            Phase::Import,
            format!(
                "{files}: {} signals, {} PDUs, {} frames, {} ECUs, {} networks in {} ms; {errors} error(s), {warnings} warning(s).",
                counts.signals,
                counts.pdus,
                counts.frames,
                counts.ecus,
                counts.networks,
                started.elapsed().as_millis()
            ),
        );
        self.project = project;
        self.selected = None;
        self.editing = None;
        self.export_plan = None;
        self.bottom_tab = 1;
        self.show_problems = true;
        self.refresh_all(window, cx);
        self.show_page(Page::Signals, window, cx);
        let note = if errors > 0 {
            Notification::error(format!(
                "{errors} error(s) while reading {file}; the parts that resolved are loaded."
            ))
        } else {
            Notification::success(format!(
                "{} signals in {} PDUs and {} frames are loaded. Generate interfaces next.",
                counts.signals, counts.pdus, counts.frames
            ))
        };
        window.push_notification(note.title(source_title), cx);
        true
    }

    pub(crate) fn export(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let plan = model::plan_export(&self.project);
        self.show_page(Page::ExportPreview, window, cx);
        if plan.is_blocked() {
            let blockers = plan
                .blockers
                .iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .count();
            window.push_notification(
                Notification::error(format!(
                    "{blockers} blocking problem(s). Resolve them, or confirm the export explicitly in Export Preview."
                ))
                .title("Export blocked"),
                cx,
            );
            return;
        }
        window.push_notification(
            Notification::success(format!(
                "{} objects ready to write, {} excluded. Confirm in Export Preview.",
                plan.total(),
                plan.excluded.len()
            ))
            .title("Export preview"),
            cx,
        );
    }

    pub(crate) fn write_export(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let plan = model::plan_export(&self.project);
        let (text, report) = crate::export::arxml(&self.project, &plan);
        self.bottom_tab = 3;
        self.show_problems = true;
        if text.is_empty() {
            self.project.export_report = Some(report.clone());
            self.project.log(Phase::Export, report.headline());
            window.push_notification(
                Notification::error(format!(
                    "{} The reasons are listed in the Export Log.",
                    report.headline()
                ))
                .title("Export ARXML"),
                cx,
            );
            self.refresh_all(window, cx);
            return;
        }
        if let Some(path) = self.export_path.clone() {
            self.finish_export(path, text, report, window, cx);
            return;
        }
        // A native file dialog blocks the thread that opened it. Running it here
        // used to freeze the window, and coming back from Cancel left the layout
        // overlapping itself on the next frame. The dialog now runs on the
        // background executor and only the picked path comes back to the UI.
        let name = crate::export::default_name(&self.project.name);
        let dialog = cx.background_spawn(async move {
            rfd::FileDialog::new()
                .set_title("Choose the ARXML file to write")
                .add_filter("AUTOSAR ARXML", &["arxml"])
                .set_file_name(name)
                .save_file()
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = dialog.await;
            let _ = this.update_in(cx, |this, window, cx| match picked {
                Some(path) => {
                    this.export_path = Some(path.clone());
                    this.finish_export(path, text, report, window, cx);
                }
                None => {
                    this.status = "Export cancelled".into();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Write the file the dialog returned and report what was written.
    pub(crate) fn finish_export(
        &mut self,
        path: PathBuf,
        text: String,
        mut report: crate::export::ExportReport,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        match std::fs::write(&path, &text) {
            Ok(()) => {
                report.path = Some(path.display().to_string());
                self.project.export_report = Some(report.clone());
                self.project.last_export = Some(path.display().to_string());
                self.project.stage = Stage::Exported;
                self.project.log(
                    Phase::Export,
                    format!("{} to {}.", report.headline(), path.display()),
                );
                window.push_notification(
                    Notification::info(format!(
                        "{} Written to {}. The file is checked for open references; using it in System Composer has not been verified.",
                        report.headline(),
                        path.display()
                    ))
                    .title("Export ARXML"),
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
                        .title("Export failed"),
                    cx,
                );
            }
        }
        self.refresh_all(window, cx);
    }

    pub(crate) fn set_export_ecu(
        &mut self,
        id: u32,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let all: Vec<u32> = self.project.comm.ecus.iter().map(|ecu| ecu.id).collect();
        let mut selected: Vec<u32> = if self.project.export_ecus.is_empty() {
            all.clone()
        } else {
            self.project.export_ecus.clone()
        };
        if on {
            selected.retain(|existing| *existing != id);
            selected.push(id);
        } else {
            selected.retain(|existing| *existing != id);
        }
        // An empty selection means "every ECU", so unticking the last one would
        // quietly widen the export back to the whole matrix. Refuse it and say why.
        if selected.is_empty() {
            window.push_notification(
                Notification::warning(format!(
                    "Leave at least one ECU ticked. With none ticked the export covers all {} ECUs again.",
                    all.len()
                ))
                .title("ECUs to export"),
                cx,
            );
            return;
        }
        let next = if selected.len() == all.len() {
            vec![]
        } else {
            selected
        };
        if next != self.project.export_ecus {
            self.begin_edit("ECUs to export");
        }
        self.project.export_ecus = next;
        self.project.dirty = true;
        self.project.touch();
        cx.notify();
    }

    /// The unsaved-changes prompt. Its buttons call back through the view handle
    /// because an action dispatched from a dialog is routed to the dialog's own
    /// node tree and never reaches the workbench handlers.
    pub(crate) fn confirm_discard(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let discard_view = workbench.clone();
            let save_view = workbench.clone();
            dialog
                .title("Unsaved changes")
                .child(
                    v_flex()
                        .gap_2()
                        .child("The project has edits that are not in a project file.")
                        .child(style::hint(
                            "Saving writes the mapping rules, the interface model and its traceability."
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().child(
                            Button::new("keep-editing").label("Keep editing"),
                        ))
                        .child(DialogAction::new().child(
                            Button::new("discard")
                                .label("Discard")
                                .outline()
                                .on_click(move |_event, window, cx| {
                                    window.close_dialog(cx);
                                    discard_view.clone().update(cx, |this, cx| {
                                        this.reset_project(window, cx);
                                    });
                                }),
                        ))
                        .child(DialogAction::new().child(
                            Button::new("save-project")
                                .label("Save project")
                                .primary()
                                .on_click(move |_event, window, cx| {
                                    window.close_dialog(cx);
                                    save_view.clone().update(cx, |this, cx| {
                                        this.save_project(window, cx);
                                    });
                                }),
                        )),
                )
        });
    }
}
