//! Title bar, toolbar, page list, model pages and batch actions.

use super::*;

impl Workbench {
    pub(crate) fn render_title(&self) -> AnyElement {
        let dirty = if self.project.dirty { " •" } else { "" };
        h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_1()
                    .child(Icon::new(IconName::Waypoints).size_4())
                    .child("Roxy ARXML"),
            )
            .child(
                h_flex()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(Label::new(format!("— {}{}", self.project.title(), dirty))),
            )
            .when(self.project.mock, |this| this.child(style::mock_chip()))
            .into_any_element()
    }

    pub(crate) fn render_toolbar(&self, view: &Entity<Workbench>) -> AnyElement {
        let has_model = !self.project.is_empty();
        let has_elements = has_model && !self.project.model.elements.is_empty();

        Toolbar::new("main")
            .w_full()
            .child(
                Button::new("import")
                    .label("Import Matrix")
                    .icon(IconName::Download)
                    .primary()
                    .tooltip(IMPORT_HINT)
                    .on_click(tap(view.clone(), ImportArxml, Workbench::action_import)),
            )
            .child(
                Button::new("sample")
                    .label("Load Sample Model")
                    .icon(IconName::FlaskConical)
                    .outline()
                    .tooltip("Load the labelled sample matrix instead of a file")
                    .on_click(tap(
                        view.clone(),
                        LoadSampleModel,
                        Workbench::action_load_sample,
                    )),
            )
            .content(style::divider())
            .child(
                Button::new("generate")
                    .label("Generate Interfaces")
                    .icon(IconName::Sparkles)
                    .disabled(!has_model)
                    .tooltip("Build sender-receiver interfaces from the signals")
                    .on_click(tap(
                        view.clone(),
                        GenerateInterfaces,
                        Workbench::action_generate,
                    )),
            )
            .child(
                Button::new("validate")
                    .label("Validate")
                    .icon(IconName::CircleCheck)
                    .disabled(!has_elements)
                    .tooltip("Check the interface model for errors")
                    .on_click(tap(view.clone(), ValidateModel, Workbench::action_validate)),
            )
            .child(
                Button::new("rules")
                    .label("Rules")
                    .icon(IconName::SlidersHorizontal)
                    .ghost()
                    .disabled(!has_model)
                    .tooltip("Open the mapping rules")
                    .on_click(tap(
                        view.clone(),
                        OpenMappingRules,
                        Workbench::action_open_rules,
                    )),
            )
            .content(style::divider())
            .child(
                Button::new("save-matrix")
                    .label("Save Matrix")
                    .icon(IconName::FileCode)
                    .disabled(!has_model)
                    .tooltip("Write the edited communication matrix as a new ARXML")
                    .on_click(tap(
                        view.clone(),
                        SaveMatrixArxml,
                        Workbench::action_save_matrix,
                    )),
            )
            .child(
                Button::new("export")
                    .label("Export ARXML")
                    .icon(IconName::Upload)
                    .disabled(!has_elements)
                    .tooltip("Preview, then write the selected objects")
                    .on_click(tap(view.clone(), ExportArxml, Workbench::action_export)),
            )
            .content(div().flex_1())
            .content(
                div()
                    .w(px(200.))
                    .child(Input::new(&self.filter).small().prefix(IconName::Search)),
            )
            .content(style::divider())
            .content(panel_button(
                "show-explorer",
                IconName::PanelLeft,
                "Project Explorer",
                self.show_explorer,
                tap(
                    view.clone(),
                    ToggleExplorer,
                    Workbench::action_toggle_explorer,
                ),
            ))
            .content(panel_button(
                "show-properties",
                IconName::PanelRight,
                "Properties",
                self.show_properties,
                tap(
                    view.clone(),
                    ToggleProperties,
                    Workbench::action_toggle_properties,
                ),
            ))
            .content(panel_button(
                "show-problems",
                IconName::PanelBottom,
                "Validation / Log",
                self.show_problems,
                tap(
                    view.clone(),
                    ToggleProblems,
                    Workbench::action_toggle_problems,
                ),
            ))
            .into_any_element()
    }

    pub(crate) fn render_status_bar(&self, cx: &App) -> AnyElement {
        let counts = self.project.counts();
        let (errors, warnings) = self.project.problem_counts();
        let selected = if self.selected.is_some() {
            "1 selected"
        } else {
            "no selection"
        };
        // How much of the decision queue is left, so the operator knows whether
        // `F3` has anywhere further to go.
        let queue = model::review_queue(&self.project);
        let review = match queue.len() {
            0 => String::new(),
            total => match self.review_index {
                Some(at) if at < total => format!("review {}/{total}", at + 1),
                _ => format!("{total} to review"),
            },
        };

        StatusBar::new()
            .left(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(h_flex().items_center().gap_1().child(self.status.clone()))
                    .child(Label::new(self.project.stage.label())),
            )
            .right(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(selected)
                    .when(!review.is_empty(), |this| this.child(review.clone()))
                    .child(format!(
                        "{} signals · {} elements · {} interfaces",
                        counts.signals, counts.elements, counts.interfaces
                    ))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .when(errors > 0, |this| {
                                this.child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .child(style::marker(style::Tone::Danger, cx))
                                        .child(errors.to_string()),
                                )
                            })
                            .when(warnings > 0, |this| {
                                this.child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .child(style::marker(style::Tone::Warning, cx))
                                        .child(warnings.to_string()),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    /// The left panel is the whole navigation: one flat list of the destinations,
    /// each with how many objects it holds and a dot when some of them wait for
    /// the operator. Typing in the filter box swaps the list for the objects that
    /// match across every page, and clicking one opens its page and selects it.
    /// There is no tree to expand and no tab to close.
    pub(crate) fn render_nav(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.filter.read(cx).value().to_lowercase();
        let tones = object_tones(&self.project);
        let attention = page_attention(&tones);
        let selected = self.selected;
        let view = cx.entity();

        let rows: Vec<AnyElement> = if query.is_empty() {
            Page::ALL
                .iter()
                .enumerate()
                .map(|(index, page)| {
                    let page = *page;
                    let total = page_total(&self.project, page);
                    let (waiting, tone) = attention_note(attention.get(&page).copied());
                    let label = match (total, waiting.is_empty()) {
                        (Some(total), true) => total.to_string(),
                        (Some(total), false) => format!("{total} · {waiting}"),
                        (None, _) => waiting,
                    };
                    nav_row(
                        ("nav-page", index),
                        page.icon(),
                        page.title(),
                        label,
                        tone,
                        self.page == page,
                        {
                            let view = view.clone();
                            move |_event, window, cx| {
                                view.update(cx, |this, cx| {
                                    this.show_page(page, window, cx);
                                });
                            }
                        },
                        cx,
                    )
                })
                .collect()
        } else {
            search_hits(&self.project, &query)
                .into_iter()
                .enumerate()
                .map(|(index, (key, name))| {
                    let page = page_for(key.kind);
                    let mark = tones.get(&key).copied();
                    nav_row(
                        ("nav-object", index),
                        page.icon(),
                        name.clone(),
                        page.title().to_string(),
                        mark,
                        selected == Some(key),
                        {
                            let view = view.clone();
                            move |_event, window, cx| {
                                view.update(cx, |this, cx| {
                                    this.show_page(page, window, cx);
                                    this.select(Some(key), window, cx);
                                });
                            }
                        },
                        cx,
                    )
                })
                .collect()
        };

        let caption = if query.is_empty() {
            "PAGES".to_string()
        } else {
            format!("{} MATCHES", rows.len())
        };

        v_flex()
            .size_full()
            .child(
                h_flex()
                    .w_full()
                    .flex_shrink_0()
                    .items_center()
                    .px_2()
                    .pt_2()
                    .pb_1()
                    .child(style::caption(caption)),
            )
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .px_2()
                    .pb_1()
                    .child(Input::new(&self.filter).xsmall().appearance(false)),
            )
            .child(
                v_flex()
                    .id("nav-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows),
            )
            .into_any_element()
    }

    /// The centre is the current page and nothing else: the page list on the
    /// left is the navigation, and every page already carries its own header.
    pub(crate) fn render_center(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let page = self.page;
        let body = self.render_page(page, window, cx);

        div().size_full().min_w_0().child(body).into_any_element()
    }

    pub(crate) fn render_page(
        &mut self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.project.is_empty() && page != Page::Overview && page != Page::Help {
            return style::empty_state(
                "Import a communication matrix to begin",
                IMPORT_HINT,
                Some(
                    Button::new("page-import")
                        .label("Import Matrix")
                        .primary()
                        .on_click(tap(cx.entity(), ImportArxml, Workbench::action_import))
                        .into_any_element(),
                ),
            );
        }

        match page {
            Page::Overview => self.render_overview(cx),
            Page::MappingRules => self.render_rules(window, cx),
            Page::ExportPreview => self.render_export(window, cx),
            Page::Help => crate::help::page(),
            grid_page => self.render_grid(grid_page, cx),
        }
    }

    pub(crate) fn render_grid(&mut self, page: Page, cx: &mut Context<Self>) -> AnyElement {
        let Some(state) = self.grids.get(&page).cloned() else {
            return div().size_full().into_any_element();
        };
        grid::refresh(&state, &self.project, self.selected, cx);

        let note = match page {
            Page::DataElements => {
                Some("Double-click a name to edit it; the link to its source signal is kept.")
            }
            _ => None,
        };
        let ticked = grid::checked_keys(state.read(cx)).len();
        let mut actions = if ticked == 0 {
            vec![]
        } else {
            self.batch_actions(page, ticked, cx)
        };
        actions.extend(self.matrix_actions(page, cx));
        let chips = self.status_chips(page, &state, cx);
        v_flex()
            .size_full()
            .min_w_0()
            .child(style::page_header(page.title(), actions))
            .when_some(note, |this, note| {
                this.child(div().px_3().pb_1().child(style::hint(note)))
            })
            .when_some(chips, |this, chips| {
                this.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_1()
                        .px_3()
                        .pb_1()
                        .children(chips),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px_3()
                    .pb_3()
                    .child(DataTable::new(&state).bordered(true)),
            )
            .into_any_element()
    }

    /// One chip per state the page holds, each with how many rows carry it. This is
    /// the column filter: the operator narrows to `Unmapped` or `Needs Review`
    /// instead of scrolling to find them.
    pub(crate) fn status_chips(
        &mut self,
        page: Page,
        state: &Entity<TableState<GridDelegate>>,
        cx: &mut Context<Self>,
    ) -> Option<Vec<AnyElement>> {
        let choices = grid::status_choices(state.read(cx));
        if choices.is_empty() {
            return None;
        }
        let current = grid::current_filter(state.read(cx));
        let workbench = cx.entity();
        let mut chips = vec![];
        let all_state = state.clone();
        let all_view = workbench.clone();
        chips.push(
            Button::new(format!("chip-{}-all", page.title()))
                .label("All")
                .ghost()
                .xsmall()
                .selected(current.is_none())
                .tooltip("Show every row again")
                .on_click(move |_event, _window, cx| {
                    let state = all_state.clone();
                    all_view.clone().update(cx, |_, cx| {
                        grid::set_filter(&state, None, cx);
                        cx.notify();
                    });
                })
                .into_any_element(),
        );
        for (label, count) in choices {
            let value = Some(label.clone());
            let on = current.as_deref() == Some(label.as_str());
            let grid_state = state.clone();
            let view = workbench.clone();
            chips.push(
                Button::new(format!("chip-{}-{label}", page.title()))
                    .label(format!("{label} {count}"))
                    .ghost()
                    .xsmall()
                    .selected(on)
                    .tooltip(format!("Show only the {label} rows"))
                    .on_click(move |_event, _window, cx| {
                        let state = grid_state.clone();
                        let value = value.clone();
                        view.clone().update(cx, |_, cx| {
                            grid::set_filter(&state, value, cx);
                            cx.notify();
                        });
                    })
                    .into_any_element(),
            );
        }
        Some(chips)
    }

    /// Buttons for the rows the operator ticked. They read the ticks from the
    /// grid, so they only show up once something is ticked.
    pub(crate) fn batch_actions(
        &mut self,
        page: Page,
        ticked: usize,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let workbench = cx.entity();
        let copy_view = workbench.clone();
        let mut actions = vec![
            Button::new("batch-copy")
                .label(format!("Copy {} rows", ticked))
                .ghost()
                .on_click(move |_event, window, cx| {
                    copy_view.clone().update(cx, |this, cx| {
                        this.copy_checked(page, window, cx);
                    });
                })
                .into_any_element(),
        ];
        if page == Page::DataElements {
            let view = workbench.clone();
            actions.push(
                Button::new("batch-type")
                    .label(format!("Set data type for {}", ticked))
                    .primary()
                    .on_click(move |_event, window, cx| {
                        view.clone().update(cx, |this, cx| {
                            this.assign_type_dialog(page, window, cx);
                        });
                    })
                    .into_any_element(),
            );
        }
        actions
    }

    /// The commands that correct a matrix row, beside the table they act on. A
    /// right-click menu is not discoverable, and the same handlers are what the row
    /// menu and the Communication menu call.
    pub(crate) fn matrix_actions(&mut self, page: Page, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(kind) = page.kind().filter(|kind| kind.is_matrix()) else {
            return vec![];
        };
        let selected = self.selected.is_some_and(|key| Some(key.kind) == page.kind());
        let view = cx.entity();
        let new_view = view.clone();
        let edit_view = view.clone();
        vec![
            Button::new("matrix-new")
                .label("New…")
                .ghost()
                .on_click(move |_event, window, cx| {
                    new_view.clone().update(cx, |this, cx| {
                        this.matrix_form(kind, None, window, cx);
                    });
                })
                .into_any_element(),
            Button::new("matrix-edit")
                .label("Edit…")
                .ghost()
                .disabled(!selected)
                .on_click(move |_event, window, cx| {
                    edit_view.clone().update(cx, |this, cx| {
                        this.action_edit_selected_matrix(&EditSelectedMatrix, window, cx);
                    });
                })
                .into_any_element(),
            Button::new("matrix-delete")
                .label("Delete…")
                .ghost()
                .disabled(!selected)
                .on_click(move |_event, window, cx| {
                    view.clone().update(cx, |this, cx| {
                        this.action_delete_selected(&DeleteSelected, window, cx);
                    });
                })
                .into_any_element(),
        ]
    }

    pub(crate) fn copy_checked(&mut self, page: Page, window: &mut Window, cx: &mut Context<Workbench>) {
        let Some(state) = self.grids.get(&page).cloned() else {
            return;
        };
        let keys = grid::checked_keys(state.read(cx));
        if keys.is_empty() {
            return;
        }
        let text = grid::checked_text(state.read(cx), &keys);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        window.push_notification(
            Notification::info(format!(
                "{} are on the clipboard.",
                plural(keys.len(), "row")
            ))
            .title("Copy rows"),
            cx,
        );
    }

    /// How many of the given elements already carry a type the operator chose.
    pub(crate) fn hand_set_types(&self, elements: &[Key]) -> usize {
        elements
            .iter()
            .filter_map(|key| self.project.model.element(key.id))
            .filter(|element| element.status == GenStatus::Modified && element.data_type.is_some())
            .count()
    }

    /// The type list for the batch dialog, each labelled with how many of the
    /// ticked elements it would actually change. Choosing a type the elements
    /// already have must not read like a write.
    pub(crate) fn type_choices(&self, elements: &[Key]) -> Vec<(u32, String)> {
        self.project
            .model
            .types
            .iter()
            .map(|data_type| {
                let changes = elements
                    .iter()
                    .filter_map(|key| self.project.model.element(key.id))
                    .filter(|element| element.data_type != Some(data_type.id))
                    .count();
                let label = if changes == 0 {
                    format!("{} · already set on all of them", data_type.name)
                } else {
                    format!("{} · changes {}", data_type.name, changes)
                };
                (
                    data_type.id,
                    if data_type.needs_review {
                        format!("{label} (needs review)")
                    } else {
                        label
                    },
                )
            })
            .collect()
    }

    /// Offer every data type for the ticked data elements. Choosing one writes
    /// it to all of them, which is what the Inspector does one element at a time.
    pub(crate) fn assign_type_dialog(&mut self, page: Page, window: &mut Window, cx: &mut Context<Workbench>) {
        let Some(state) = self.grids.get(&page).cloned() else {
            return;
        };
        let elements: Vec<Key> = grid::checked_keys(state.read(cx))
            .into_iter()
            .filter(|key| key.kind == Kind::DataElement)
            .collect();
        if elements.is_empty() {
            window.push_notification(
                Notification::info("Tick the data elements whose type you want to set.")
                    .title("Set data type"),
                cx,
            );
            return;
        }
        let types = self.type_choices(&elements);
        // §11: never overwrite a hand choice without saying so. Count them here so
        // the dialog can name the number before the operator commits.
        let hand = self.hand_set_types(&elements);
        if types.is_empty() {
            window.push_notification(
                Notification::info("No data type exists yet. Generate interfaces first.")
                    .title("Set data type"),
                cx,
            );
            return;
        }
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            dialog
                .title("Set data type")
                .child(
                    v_flex()
                        .gap_2()
                        .child(format!(
                            "This writes one data type to the {} you ticked. Their names and source signals are kept, and a later regeneration does not overwrite a type you set here.",
                            plural(elements.len(), "data element")
                        ))
                        .when(hand > 0, |this| {
                            this.child(style::hint(format!(
                                "{} of them already have a type you picked by hand; that choice is replaced.",
                                plural(hand, "element")
                            )))
                        })
                        .child(
                            div()
                                .id("type-list")
                                .max_h(px(280.))
                                .overflow_y_scroll()
                                .child(v_flex().gap_1().children(types.iter().cloned().map(
                                    |(id, label)| {
                                        let view = workbench.clone();
                                        let elements = elements.clone();
                                        Button::new(format!("type-{id}"))
                                            .label(label)
                                            .ghost()
                                            .w_full()
                                            .justify_start()
                                            .on_click(move |_event, window, cx| {
                                                window.close_dialog(cx);
                                                view.clone().update(cx, |this, cx| {
                                                    this.apply_type_to(&elements, id, window, cx);
                                                });
                                            })
                                    },
                                ))),
                        )
                        .child(style::caption(
                            "A type marked (needs review) was derived from bit length alone.",
                        )),
                )
                .footer(DialogFooter::new().child(DialogClose::new().child(
                    Button::new("type-cancel").label("Cancel"),
                )))
        });
    }

    pub(crate) fn apply_type_to(
        &mut self,
        elements: &[Key],
        data_type: u32,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let Some(name) = self
            .project
            .model
            .data_type(data_type)
            .map(|data_type| data_type.name.clone())
        else {
            return;
        };
        self.begin_edit(&format!(
            "data type of {}",
            plural(elements.len(), "element")
        ));
        let mut changed = 0;
        for key in elements {
            if let Some(element) = self.project.model.element_mut(key.id)
                && element.data_type != Some(data_type)
            {
                element.data_type = Some(data_type);
                if element.status == GenStatus::Generated {
                    element.status = GenStatus::Modified;
                }
                changed += 1;
            }
        }
        if let Some(state) = self.grids.get(&Page::DataElements).cloned() {
            grid::clear_checked(&state, cx);
        }
        self.project.log(
            Phase::Generation,
            format!("{name} written to {} of {}.", changed, elements.len()),
        );
        self.touch_rules(cx);
        self.refresh_all(window, cx);
        window.push_notification(
            Notification::info(format!(
                "{name} written to {} of {}.",
                plural(changed, "data element"),
                plural(elements.len(), "data element")
            ))
            .title("Set data type"),
            cx,
        );
    }

    /// One hand edit back to what the rules write, so a `Kept` line can be settled
    /// instead of accepted on every run. The probe decides whether anything moves
    /// before a history step is recorded, so a row that already matches the rules
    /// does not add an empty undo step.
    pub(crate) fn action_reset_element(
        &mut self,
        action: &ResetElement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = self
            .project
            .describe(Key::new(Kind::DataElement, action.id))
            .unwrap_or_default();
        let mut probe = self.project.clone();
        let Some(what) = model::reset_to_rules(&mut probe, action.id) else {
            window.push_notification(
                Notification::info(format!("{name} already matches what the rules write."))
                    .title("Reset to the rules"),
                cx,
            );
            return;
        };
        self.begin_edit("reset to the rules");
        model::reset_to_rules(&mut self.project, action.id);
        self.project.log(
            Phase::Generation,
            format!("{name}: {what} written back from the rules."),
        );
        self.touch_rules(cx);
        self.refresh_all(window, cx);
        window.push_notification(
            Notification::info(format!("{name}: {what} back to the rules."))
                .title("Reset to the rules"),
            cx,
        );
    }
}
