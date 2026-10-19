//! The diagnostics pane, the inspector and the small view adapters.

use super::*;

impl Workbench {
    /// A report table with its conclusion line, shared by the Generation Log and
    /// the Export Log tabs.
    pub(crate) fn report_pane(
        &self,
        state: &Entity<TableState<ReportDelegate>>,
        pill: &'static str,
        tone: style::Tone,
        headline: &str,
        digest: Option<String>,
    ) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                v_flex()
                    .w_full()
                    .flex_shrink_0()
                    .gap_1()
                    .px_3()
                    .py_1()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_2()
                            .child(style::pill(pill, tone))
                            .child(
                                div()
                                    .id("report-headline")
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(style::caption(headline.to_string()))
                                    .tooltip({
                                        let text = headline.to_string();
                                        move |window, cx| {
                                            gpui_kit::component::tooltip::Tooltip::new(text.clone())
                                                .build(window, cx)
                                        }
                                    }),
                            ),
                    )
                    .when_some(digest, |band, digest| {
                        band.child(
                            div()
                                .id("report-digest")
                                .w_full()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(style::hint(digest.clone()))
                                .tooltip(move |window, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(digest.clone())
                                        .build(window, cx)
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px_3()
                    .pb_2()
                    .child(DataTable::new(state)),
            )
            .into_any_element()
    }

    pub(crate) fn render_problems(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let titles = [
            "Problems",
            "Import Log",
            "Generation Log",
            "Export Log",
            "Matrix Log",
        ];
        let actions = self.problems_actions(cx);
        let bar = TabBar::new("panel-tabs")
            .underline()
            .children(titles.iter().map(|title| Tab::new().label(*title)))
            .selected_index(self.bottom_tab)
            .on_click({
                let workbench = cx.entity();
                move |index: &usize, window, cx| {
                    let index = *index;
                    workbench.update(cx, |this, cx| {
                        this.action_select_panel_tab(&SelectPanelTab { index }, window, cx);
                    });
                }
            })
            .suffix(actions)
            .into_any_element();

        grid::refresh_problems(&self.problems, &self.project, self.problem_filter, cx);
        grid::refresh_report(
            &self.report,
            &self.project,
            self.project
                .generation
                .as_ref()
                .map(|report| (report.stamp.as_str(), report.applied)),
            self.report_filter,
            self.project
                .generation
                .as_ref()
                .map(|report| report.lines.as_slice())
                .unwrap_or_default(),
            cx,
        );
        grid::refresh_report(
            &self.export_table,
            &self.project,
            self.project
                .export_report
                .as_ref()
                .map(|report| (report.stamp.as_str(), report.path.is_some())),
            self.report_filter,
            self.project
                .export_report
                .as_ref()
                .map(|report| report.lines.as_slice())
                .unwrap_or_default(),
            cx,
        );
        grid::refresh_report(
            &self.matrix_table,
            &self.project,
            self.project
                .matrix_report
                .as_ref()
                .map(|report| (report.stamp.as_str(), report.path.is_some())),
            self.report_filter,
            self.project
                .matrix_report
                .as_ref()
                .map(|report| report.lines.as_slice())
                .unwrap_or_default(),
            cx,
        );

        let body = match self.bottom_tab {
            0 => div()
                .flex_1()
                .min_h_0()
                .px_3()
                .pb_2()
                .child(DataTable::new(&self.problems))
                .into_any_element(),
            2 => match self.project.generation.as_ref() {
                Some(report) => {
                    let (pill, tone) = if report.blocked() {
                        ("NOTHING WRITTEN", style::Tone::Danger)
                    } else if report.applied {
                        ("APPLIED", style::Tone::Success)
                    } else {
                        ("PREVIEW", style::Tone::Accent)
                    };
                    self.report_pane(
                        &self.report,
                        pill,
                        tone,
                        &report.headline(),
                        Some(report.rules_digest()),
                    )
                }
                None => style::empty_state(
                    "No generation report yet",
                    "Run Generate interfaces, or Preview Changes on the Mapping Rules page.",
                    None,
                ),
            },
            3 => match self.project.export_report.as_ref() {
                Some(report) => {
                    let (pill, tone) = if report.blocked() {
                        ("NOT WRITTEN", style::Tone::Danger)
                    } else {
                        ("WRITTEN", style::Tone::Success)
                    };
                    let headline = match &report.path {
                        Some(path) => format!("{} to {path}.", report.headline()),
                        None => report.headline(),
                    };
                    self.report_pane(&self.export_table, pill, tone, &headline, None)
                }
                None => style::empty_state(
                    "No export yet",
                    "Export Preview lists what would be written; Export ARXML writes it and reports every object.",
                    None,
                ),
            },
            4 => match self.project.matrix_report.as_ref() {
                Some(report) => {
                    let (pill, tone) = if report.blocked() {
                        ("NOT WRITTEN", style::Tone::Danger)
                    } else {
                        ("WRITTEN", style::Tone::Success)
                    };
                    let headline = match &report.path {
                        Some(path) => format!("{} to {path}.", report.headline()),
                        None => report.headline(),
                    };
                    self.report_pane(&self.matrix_table, pill, tone, &headline, None)
                }
                None => style::empty_state(
                    "No matrix file yet",
                    "Save Matrix writes the edited communication matrix as a new ARXML and reports what it could not carry over.",
                    None,
                ),
            },
            index => {
                let phase = match index {
                    1 => Phase::Import,
                    _ => Phase::Export,
                };
                let lines: Vec<String> = self
                    .project
                    .logs
                    .iter()
                    .filter(|line| line.phase == phase)
                    .map(|line| line.text.clone())
                    .collect();
                if lines.is_empty() {
                    style::empty_state("No log yet", "Nothing has run in this phase.", None)
                } else {
                    div()
                        .flex_1()
                        .min_h_0()
                        .px_3()
                        .pt_2()
                        .pb_2()
                        .overflow_y_scrollbar()
                        .child(
                            v_flex()
                                .w_full()
                                .children(lines.into_iter().map(|text| style::log_line(text))),
                        )
                        .into_any_element()
                }
            }
        };

        v_flex()
            .size_full()
            .min_h_0()
            .child(h_flex().w_full().flex_shrink_0().px_3().pt_1().child(bar))
            .child(Separator::horizontal())
            .child(body)
            .into_any_element()
    }

    pub(crate) fn problems_actions(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity();
        let filter =
            |label: &'static str, severity: Option<Severity>, id: &'static str, on: bool| {
                Button::new(id)
                    .label(label)
                    .ghost()
                    .xsmall()
                    .selected(on)
                    .tooltip(format!("Show only {label} items"))
                    .on_click(tap(
                        view.clone(),
                        FilterProblems { severity },
                        Workbench::action_filter_problems,
                    ))
            };
        let copy = Button::new("problems-copy")
            .icon(IconName::Copy)
            .ghost()
            .xsmall()
            .tooltip("Copy the list on this tab")
            .on_click(tap(
                view.clone(),
                CopyProblems,
                Workbench::action_copy_problems,
            ));

        if (2..=4).contains(&self.bottom_tab) {
            let flagged = model::reviewable_types(&self.project);
            // The counts are of the whole report on this tab, not of the rows the
            // current level left visible.
            let lines: &[model::ReportLine] = match self.bottom_tab {
                2 => self
                    .project
                    .generation
                    .as_ref()
                    .map(|report| report.lines.as_slice())
                    .unwrap_or_default(),
                3 => self
                    .project
                    .export_report
                    .as_ref()
                    .map(|report| report.lines.as_slice())
                    .unwrap_or_default(),
                _ => self
                    .project
                    .matrix_report
                    .as_ref()
                    .map(|report| report.lines.as_slice())
                    .unwrap_or_default(),
            };
            let count = |severity: Severity| {
                lines
                    .iter()
                    .filter(|line| line.severity() == severity)
                    .count()
            };
            let chip = |name: &'static str,
                        severity: Option<Severity>,
                        count: Option<usize>,
                        id: &'static str,
                        on: bool| {
                Button::new(id)
                    .label(match count {
                        Some(count) => format!("{name} {count}"),
                        None => name.into(),
                    })
                    .ghost()
                    .xsmall()
                    .selected(on)
                    .tooltip(format!("Show only the {} rows", name.to_lowercase()))
                    .on_click(tap(
                        view.clone(),
                        FilterReport { severity },
                        Workbench::action_filter_report,
                    ))
            };
            return h_flex()
                .items_center()
                .gap_1()
                .child(chip(
                    "All",
                    None,
                    None,
                    "report-all",
                    self.report_filter.is_none(),
                ))
                .child(chip(
                    "Errors",
                    Some(Severity::Error),
                    Some(count(Severity::Error)),
                    "report-errors",
                    self.report_filter == Some(Severity::Error),
                ))
                .child(chip(
                    "Warnings",
                    Some(Severity::Warning),
                    Some(count(Severity::Warning)),
                    "report-warnings",
                    self.report_filter == Some(Severity::Warning),
                ))
                .child(chip(
                    "Info",
                    Some(Severity::Info),
                    Some(count(Severity::Info)),
                    "report-info",
                    self.report_filter == Some(Severity::Info),
                ))
                .when(self.bottom_tab != 4 && !flagged.is_empty(), |row| {
                    row.child(
                        Button::new("report-confirm-types")
                            .label(format!("Confirm {}", plural(flagged.len(), "data type")))
                            .ghost()
                            .xsmall()
                            .tooltip(
                                "Accept every data type the rules only guessed from bit length",
                            )
                            .on_click(tap(
                                view.clone(),
                                ConfirmTypes,
                                Workbench::action_confirm_types,
                            )),
                    )
                })
                .child(copy)
                .into_any_element();
        }

        h_flex()
            .items_center()
            .gap_1()
            .child(filter(
                "All",
                None,
                "filter-clear",
                self.problem_filter.is_none(),
            ))
            .child(filter(
                "Errors",
                Some(Severity::Error),
                "filter-error",
                self.problem_filter == Some(Severity::Error),
            ))
            .child(filter(
                "Warnings",
                Some(Severity::Warning),
                "filter-warning",
                self.problem_filter == Some(Severity::Warning),
            ))
            .child(filter(
                "Info",
                Some(Severity::Info),
                "filter-info",
                self.problem_filter == Some(Severity::Info),
            ))
            .child(copy)
            .into_any_element()
    }

    /// The list on whichever bottom tab is showing, as text. Copying the screen
    /// is what lets an engineer hand the report to someone else; copying the
    /// diagnostics while looking at the generation report only misleads.
    pub(crate) fn visible_list_text(&self, cx: &App) -> String {
        match self.bottom_tab {
            0 => {
                let state = self.problems.read(cx);
                grid::table_text(&state.delegate().columns, &state.delegate().cells)
            }
            2 => {
                let mut text = self
                    .project
                    .generation
                    .as_ref()
                    .map(|report| format!("{}\n{}\n\n", report.headline(), report.rules_digest()))
                    .unwrap_or_default();
                let state = self.report.read(cx);
                text.push_str(&grid::table_text(
                    &state.delegate().columns,
                    &state.delegate().cells,
                ));
                text
            }
            3 => {
                let mut text = self
                    .project
                    .export_report
                    .as_ref()
                    .map(|report| format!("{}\n\n", report.headline()))
                    .unwrap_or_default();
                let state = self.export_table.read(cx);
                text.push_str(&grid::table_text(
                    &state.delegate().columns,
                    &state.delegate().cells,
                ));
                text
            }
            4 => {
                let mut text = self
                    .project
                    .matrix_report
                    .as_ref()
                    .map(|report| format!("{}\n\n", report.headline()))
                    .unwrap_or_default();
                let state = self.matrix_table.read(cx);
                text.push_str(&grid::table_text(
                    &state.delegate().columns,
                    &state.delegate().cells,
                ));
                text
            }
            _ => {
                let phase = if self.bottom_tab == 1 {
                    Phase::Import
                } else {
                    Phase::Export
                };
                self.project
                    .logs
                    .iter()
                    .filter(|line| line.phase == phase)
                    .map(|line| line.text.clone())
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
    }

    pub(crate) fn render_inspector(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(key) = self.selected else {
            return div()
                .size_full()
                .p_4()
                .child(
                    Empty::new().header(
                        EmptyHeader::new()
                            .title(EmptyTitle::new().child("Properties"))
                            .description(
                                EmptyDescription::new()
                                    .child("Select an object to inspect its properties."),
                            ),
                    ),
                )
                .into_any_element();
        };

        let revision = self.project.revision;
        let groups = match &self.inspector_rows {
            Some((at, key_at, rows)) if *at == revision && *key_at == key => rows.clone(),
            _ => {
                self.inspector_builds += 1;
                let rows = properties(&self.project, key);
                self.inspector_rows = Some((revision, key, rows.clone()));
                rows
            }
        };
        let name = self.project.describe(key).unwrap_or_default();

        // One line: what it is, its name, whether the project is unsaved, and the id.
        // The id used to sit on a line of its own, which cost the first group a row.
        let head = h_flex()
            .w_full()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .child(Tag::secondary().outline().child(kind_name(key.kind)))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(name),
            )
            .when(self.project.dirty, |this| {
                this.child(Tag::warning().outline().child("Unsaved"))
            })
            .child(style::hint(format!("#{}", key.id)));

        let view = cx.entity();
        let body = div().flex_1().min_h_0().overflow_y_scrollbar().child(
            v_flex()
                .gap_1()
                .px_3()
                .pb_2()
                .children(groups.into_iter().enumerate().map(|(group, group_body)| {
                    let items = group_body
                        .rows
                        .into_iter()
                        .enumerate()
                        .map(|(index, row)| self.property_item(row, group, index, &view))
                        .collect::<Vec<_>>();
                    GroupBox::new()
                        .id(format!("prop-group-{group}"))
                        .gap_1()
                        .title(Label::new(group_body.title).text_sm())
                        .child(
                            // Label and value share a line: the vertical list put the
                            // label above every value and doubled the pane's height.
                            // No cell borders: next to the table, the rules crossed
                            // nothing and read as stray lines.
                            DescriptionList::horizontal()
                                .xsmall()
                                .columns(1)
                                .label_width(px(104.))
                                .bordered(false)
                                .children(items),
                        )
                })),
        );

        v_flex()
            .size_full()
            .min_h_0()
            .child(head)
            // No rule under the header: it never lines up with the table's top edge
            // in the centre, and an unaligned pair of lines reads as a defect.
            .child(body)
            .into_any_element()
    }

    /// One property line: the label comes from the model, the value is built by
    /// the matching component (input, select, switch, link or plain text).
    pub(crate) fn property_item(
        &mut self,
        row: model::Row,
        group: usize,
        index: usize,
        view: &Entity<Workbench>,
    ) -> DescriptionItem {
        let tag = format!("prop-{group}-{index}");
        let value = match row.editable {
            model::Field::ElementName(_) => {
                let input = Input::new(&self.name_input).small().into_any_element();
                // §4.6: an invalid value is explained at the field that produced
                // it, not in a banner at the bottom of the pane.
                match &self.field_error {
                    Some(error) => v_flex()
                        .w_full()
                        .min_w_0()
                        .gap_1()
                        .child(input)
                        .child(field_error_line(error))
                        .into_any_element(),
                    None => input,
                }
            }
            model::Field::ElementComment(_) => {
                Input::new(&self.note_input).small().into_any_element()
            }
            model::Field::ElementType(_) => {
                Select::new(&self.type_select).small().into_any_element()
            }
            model::Field::None => match row.value {
                model::Value::Empty => Label::new("—").into_any_element(),
                model::Value::Bool(value) => Switch::new(tag)
                    .checked(value)
                    .disabled(true)
                    .xsmall()
                    .into_any_element(),
                model::Value::Ref { label, target } => {
                    let page = page_for(target.kind);
                    // A button stretches to the cell and centres its content; inside a
                    // row it keeps its own width, so the icon starts on the same edge
                    // as every plain value and the text keeps its leading icon.
                    h_flex()
                        .w_full()
                        .child(style::reference(
                            tag,
                            page.icon(),
                            label,
                            page.title(),
                            tap(
                                view.clone(),
                                OpenObject { key: target },
                                Workbench::action_open_object,
                            ),
                        ))
                        .into_any_element()
                }
                model::Value::Refs(items) => v_flex()
                    .w_full()
                    .min_w_0()
                    .gap_1()
                    .children(items.into_iter().enumerate().map(|(index, (label, target))| {
                        let page = page_for(target.kind);
                        h_flex().w_full().min_w_0().child(style::reference(
                            format!("{tag}-ref-{index}"),
                            page.icon(),
                            label,
                            page.title(),
                            tap(
                                view.clone(),
                                OpenObject { key: target },
                                Workbench::action_open_object,
                            ),
                        ))
                    }))
                    .into_any_element(),
                model::Value::Text(text) => {
                    let label = Label::new(text).text_sm();
                    match row.tooltip {
                        Some(tooltip) => div()
                            .id(tag)
                            .child(label)
                            .tooltip(move |window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(tooltip.clone())
                                    .build(window, cx)
                            })
                            .into_any_element(),
                        None => label.into_any_element(),
                    }
                }
            },
        };
        DescriptionItem::new(row.label).value(value)
    }
}

// Small adapters that need an `App` only.
pub(super) fn grid_key(state: &Entity<TableState<GridDelegate>>, row: usize, cx: &App) -> Option<Key> {
    state.read_with(cx, |state, _| grid::key_at(state, row))
}

pub(super) fn problem_row_index(
    state: &Entity<TableState<ProblemDelegate>>,
    row: usize,
    cx: &App,
) -> Option<usize> {
    state.read_with(cx, |state, _| grid::problem_index_at(state, row))
}

pub(super) fn row_of_diagnostic(project: &Project, key: Key) -> Option<usize> {
    project
        .diagnostics
        .iter()
        .position(|diagnostic| diagnostic.object == Some(key))
}

