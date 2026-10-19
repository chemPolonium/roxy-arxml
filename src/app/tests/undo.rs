//! Undo behaviour.

use super::*;

/// The report head carries the batch decision: one click confirms every type
/// the rules only guessed, through a dialog that says what it changes.
#[gpui_kit::test]
fn the_report_head_confirms_every_flagged_type_in_one_go(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate the model");

    let flagged = view.read_with(cx, |view, _| model::reviewable_types(&view.project).len());
    assert!(flagged > 0, "the sample leaves types to confirm");

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("report-confirm-types", cx);
        window.render_frame(cx);
    })
    .expect("open the confirmation preview");

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("types-confirm", cx);
        window.render_frame(cx);
    })
    .expect("confirm every flagged type");

    view.read_with(cx, |view, _| {
        assert!(
            view.project.confirmed_types.len() >= flagged,
            "the dialog must confirm each type it listed: {} of {flagged}",
            view.project.confirmed_types.len()
        );
        let report = view.project.generation.as_ref().expect("a fresh report");
        assert!(
            report.lines.iter().all(|line| line.code != "RXA-2211"),
            "nothing may still ask for a decision that was just made"
        );
        assert!(
            report.lines.iter().any(|line| line.code == "RXA-2209"),
            "the report must say why those lines changed"
        );
        assert!(
            view.project.model.types.iter().all(|t| !t.needs_review),
            "the table on screen must match the report"
        );
    });
}

/// `Find in Model…` must land the caret in the object filter, not just open
/// a menu that changes nothing.
#[gpui_kit::test]
fn find_puts_the_caret_in_the_object_filter(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.load_sample(None, window, cx));
        window.render_frame(cx);
    })
    .expect("load the sample");

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(FindInModel), cx);
        window.render_frame(cx);
    })
    .expect("invoke Find");

    let focused = cx
        .update_window(handle.into(), |_, window, cx| {
            let filter = view.read(cx).filter.clone();
            filter.read(cx).focus_handle(cx).is_focused(window)
        })
        .expect("ask the window");
    assert!(focused, "Find must focus the filter box");

    // Typing goes to whatever has focus, so this also proves the focus is
    // really in the filter box and not merely claimed.
    cx.update_window(handle.into(), |_, window, cx| {
        window.input("EngineSpeed", cx);
        window.render_frame(cx);
    })
    .expect("type a query");
    let value = view.read_with(cx, |view, app| view.filter.read(app).value().to_string());
    assert_eq!(
        value, "EngineSpeed",
        "the keystrokes must reach the object filter"
    );
}

/// A rejected edit has to say why at the field and leave the model alone
/// (§4.6 and §5.4), rather than quietly keeping the old value.
#[gpui_kit::test]
fn a_rejected_rename_explains_itself_and_changes_nothing(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate the model");

    let (target, taken) = view.read_with(cx, |view, _| {
        let mut names = view
            .project
            .model
            .elements
            .iter()
            .map(|element| (element.id, element.name.clone()))
            .take(2);
        (
            names.next().expect("two elements"),
            names.next().expect("two elements"),
        )
    });

    let try_name = |cx: &mut TestAppContext, value: String| {
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.selected = Some(Key::new(Kind::DataElement, target.0));
                this.name_input
                    .update(cx, |state, cx| state.set_value(value, window, cx));
                let input = this.name_input.clone();
                this.commit_name(&input, cx);
            });
            window.render_frame(cx);
        })
        .expect("commit a name");
    };

    try_name(cx, taken.1.clone());
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.model.element(target.0).expect("element").name,
            target.1,
            "a rejected name must not be written into the model"
        );
        let error = view.field_error.clone().expect("the field must say why");
        assert!(
            error.contains(&taken.1) && error.contains("already used"),
            "the message must name the value and the clash: {error}"
        );
    });

    try_name(cx, "   ".into());
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.model.element(target.0).expect("element").name,
            target.1,
            "a blank name must not be written either"
        );
        assert!(
            view.field_error
                .as_deref()
                .is_some_and(|error| error.contains("needs a name")),
            "a blank name needs its own reason"
        );
    });

    // A valid name clears the complaint.
    try_name(cx, "RenamedByHand".into());
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.project.model.element(target.0).expect("element").name,
            "RenamedByHand"
        );
        assert!(view.field_error.is_none(), "a good value clears the error");
    });
}

/// `F3` is how the operator works through the report instead of scrolling it.
#[gpui_kit::test]
fn review_next_walks_the_decision_queue(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate the model");

    let queue = view.read_with(cx, |view, _| model::review_queue(&view.project));
    assert!(
        queue.len() >= 3,
        "the sample leaves several objects waiting: {}",
        queue.len()
    );

    let mut visited = vec![];
    for _ in 0..queue.len() {
        cx.update_window(handle.into(), |_, window, cx| {
            window.dispatch_action(Box::new(ReviewNext), cx);
            window.render_frame(cx);
        })
        .expect("step forward");
        view.read_with(cx, |view, _| {
            let selected = view.selected.expect("the step selected an object");
            assert!(
                queue.iter().any(|(key, _)| *key == selected),
                "the walk must only land on objects waiting for a decision"
            );
            visited.push(selected);
        });
    }
    let unique: std::collections::HashSet<Key> = visited.iter().copied().collect();
    assert_eq!(
        unique.len(),
        queue.len(),
        "one full pass must visit every waiting object exactly once"
    );
    assert_eq!(
        visited,
        queue.iter().map(|(key, _)| *key).collect::<Vec<_>>()
    );

    // The pass wraps rather than running off the end.
    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(ReviewNext), cx);
        window.render_frame(cx);
    })
    .expect("wrap around");
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.review_index,
            Some(0),
            "after the last object the walk starts again"
        );
        assert_eq!(view.selected, Some(queue[0].0));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(ReviewPrev), cx);
        window.render_frame(cx);
    })
    .expect("step back");
    view.read_with(cx, |view, _| {
        assert_eq!(view.review_index, Some(queue.len() - 1));
        assert_eq!(
            view.selected,
            Some(*queue.last().map(|(key, _)| key).unwrap())
        );
    });
}

/// The copy button follows the tab: the text handed over must be the list
/// the engineer is looking at, with the report's own conclusion in front.
#[gpui_kit::test]
fn the_copy_button_copies_the_list_on_screen(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
            this.validate(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate and validate");

    // `validate` leaves the Problems tab showing, so that is what a copy
    // must hand over first.
    let problems = view.read_with(cx, |view, app| view.visible_list_text(app));
    assert_eq!(
        view.read_with(cx, |view, _| view.bottom_tab),
        0,
        "validate shows the Problems tab"
    );
    assert!(
        problems.starts_with("Severity") && problems.contains("RXA-2211"),
        "the Problems list must be copied as columns: {problems}"
    );
    assert!(
        !problems.contains(".."),
        "a diagnostic must not gain a second full stop: {problems}"
    );

    view.update(cx, |view, _| view.bottom_tab = 2);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("show the generation report");

    let report = view.read_with(cx, |view, app| view.visible_list_text(app));
    assert!(
        report.starts_with("Generated "),
        "the copied report must lead with its conclusion, got {report:?}"
    );
    assert!(
        report.contains("Severity\tOutcome\tCode\tObject\tApply\tWhy\tSuggested action",),
        "the copied report must carry the column titles: {report}"
    );
    assert!(
        report.contains("RXA-2200") && report.contains("RXA-2203"),
        "the copied report must carry the rows on screen"
    );
    assert!(
        !report.contains("RXA-2104"),
        "the report must not hand over the validation rows"
    );
}

/// Selecting a report row has to reach the workbench on both tables, so the
/// line the operator is reading becomes the object in the Inspector. The
/// export table had no listener at all until this was wired.
#[gpui_kit::test]
fn selecting_a_report_row_shows_that_object(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate the model");

    for (tab, export) in [(2usize, false), (3usize, true)] {
        if export {
            view.update(cx, |view, _| {
                let plan = model::plan_export(&view.project);
                let (_text, report) = crate::export::arxml(&view.project, &plan);
                view.project.export_report = Some(report);
                view.project.touch();
            });
        }
        view.update(cx, |view, _| {
            view.selected = None;
            view.bottom_tab = tab;
        });
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
        })
        .expect("show the report");

        let (row, key, state) = view.read_with(cx, |view, app| {
            let state = if export {
                view.export_table.clone()
            } else {
                view.report.clone()
            };
            let rows = state.read(app).delegate().cells.len();
            let mut picked = None;
            for candidate in 0..rows {
                if let Some(key) = grid::report_key(state.read(app), candidate) {
                    picked = Some((candidate, key));
                    break;
                }
            }
            let (row, key) = picked.expect("the report names at least one object");
            (row, key, state)
        });

        view.update(cx, |_, app| {
            state.update(app, |state, cx| state.set_selected_row(row, cx))
        });
        view.read_with(cx, |view, _| {
            assert_eq!(
                view.selected,
                Some(key),
                "tab {tab} row {row} must reach the inspector"
            );
            assert_eq!(
                view.page,
                Page::Interfaces,
                "reading a report row must not yank the page the operator is on"
            );
        });
    }
}

/// A rule edit has to show up as rows in the table the operator reads, not
/// only in the model behind it.
#[gpui_kit::test]
fn a_regrouped_model_shows_changed_rows_in_the_report(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate once");

    view.update(cx, |view, _| {
        view.project.rules.grouping = model::Grouping::SingleInterface;
    });
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.regenerate(window, cx));
        window.render_frame(cx);
    })
    .expect("regenerate with one interface");

    let rows = view.read_with(cx, |view, app| {
        let state = view.report.read(app);
        let delegate = state.delegate();
        let outcome = delegate
            .columns
            .iter()
            .position(|column| column.name.as_ref() == "Outcome")
            .expect("the report table has an Outcome column");
        let why = delegate
            .columns
            .iter()
            .position(|column| column.name.as_ref() == "Why")
            .expect("the report table has a Why column");
        delegate
            .cells
            .iter()
            .filter(|cells| cells[outcome].text() == "Changed")
            .map(|cells| cells[why].text())
            .collect::<Vec<_>>()
    });
    assert!(
        !rows.is_empty(),
        "the report table must list the rows the rules rewrote"
    );
    assert!(
        rows.iter()
            .all(|why| why.contains("interface ") && why.contains(" → ")),
        "each changed row must name the old and new interface: {rows:?}"
    );
    let headline = view.read_with(cx, |view, _| {
        view.project
            .generation
            .clone()
            .expect("a report")
            .headline()
    });
    assert!(
        headline.contains("changed"),
        "the conclusion line must count the changes: {headline}"
    );
}

/// Undo has to put back the whole command, not half of it: confirming data
/// types also regenerates, and one step must cover both.
#[gpui_kit::test]
fn undo_steps_back_over_a_whole_command(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate the model");

    let flagged = view.read_with(cx, |view, _| {
        view.project
            .model
            .types
            .iter()
            .filter(|data_type| data_type.needs_review)
            .count()
    });
    assert!(flagged > 0, "the sample leaves types to confirm");

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.apply_type_confirmations(window, cx));
        window.render_frame(cx);
    })
    .expect("confirm every flagged type");
    view.read_with(cx, |view, _| {
        assert!(
            !view.project.confirmed_types.is_empty()
                && view
                    .project
                    .model
                    .types
                    .iter()
                    .all(|data_type| !data_type.needs_review),
            "the command must have confirmed and regenerated"
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(Undo), cx);
        window.render_frame(cx);
    })
    .expect("undo the confirmation");
    view.read_with(cx, |view, _| {
        assert!(
            view.project.confirmed_types.is_empty(),
            "the confirmation must be gone"
        );
        let back = view
            .project
            .model
            .types
            .iter()
            .filter(|data_type| data_type.needs_review)
            .count();
        assert_eq!(
            back, flagged,
            "the model must be back at the {flagged} flagged types it had before"
        );
        assert!(
            view.project
                .generation
                .as_ref()
                .expect("a report")
                .lines
                .iter()
                .all(|line| line.code != "RXA-2209"),
            "the report must not still claim a confirmation that was undone"
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(Redo), cx);
        window.render_frame(cx);
    })
    .expect("redo it");
    view.read_with(cx, |view, _| {
        assert!(
            !view.project.confirmed_types.is_empty(),
            "redo must bring the confirmation back"
        );
        assert!(
            view.project
                .model
                .types
                .iter()
                .all(|data_type| !data_type.needs_review),
            "redo must restore the regenerated model too"
        );
    });
}

/// `Undo` / `Redo` in the Edit menu are bound to exactly these two flags, so
/// a menu item must never offer a step that does not exist.
#[gpui_kit::test]
fn the_edit_menu_offers_undo_only_while_there_is_a_step(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    let steps = |view: &Entity<Workbench>, cx: &mut TestAppContext| {
        view.read_with(cx, |view, _| {
            // Building the menus proves the binding compiles against the
            // history the view actually holds, not a copy.
            let menus = menu_items(
                &view.project,
                LayoutFlags::default(),
                &view.history,
                &model::review_queue(&view.project),
                None,
            );
            assert!(
                menus.iter().any(|menu| menu.name == "Edit"),
                "the Edit menu must still be there"
            );
            (view.history.can_undo(), view.history.can_redo())
        })
    };
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("open");
    assert_eq!(
        steps(&view, cx),
        (false, false),
        "a fresh window has no history"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            load_sample_with_guessed_type(this, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate");
    assert_eq!(
        steps(&view, cx),
        (true, false),
        "generating is one step back"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(Undo), cx);
        window.render_frame(cx);
    })
    .expect("undo");
    assert_eq!(
        steps(&view, cx),
        (false, true),
        "after undo, redo is what exists"
    );
}

/// Undo has to reach the widgets as well as the model: the rule fields are
/// filled from the project, so a restored project must repopulate them.
#[gpui_kit::test]
fn undo_repopulates_the_rule_fields(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| this.load_sample(None, window, cx));
        window.render_frame(cx);
    })
    .expect("load the sample");
    let start = view.read_with(cx, |view, _| view.project.rules.package.clone());

    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.begin_edit("change the package path");
            this.project.rules.package = "/Deep/New".into();
            this.touch_rules(cx);
            // In the real app the field drives the model; the harness cannot
            // type into it, so move both together as the handler would.
            this.sync_rule_inputs(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("change the package");
    view.read_with(cx, |view, app| {
        assert_eq!(view.project.rules.package, "/Deep/New");
        assert_eq!(
            view.package_input.read(app).value(),
            "/Deep/New",
            "the field must follow the model"
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(Undo), cx);
        window.render_frame(cx);
    })
    .expect("undo");
    view.read_with(cx, |view, app| {
        assert_eq!(view.project.rules.package, start);
        assert_eq!(
            view.package_input.read(app).value(),
            start,
            "the field must show the restored value, not the undone one"
        );
    });
}

