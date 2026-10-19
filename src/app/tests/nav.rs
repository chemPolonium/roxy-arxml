//! Nav behaviour.

use super::*;

/// The filter box is the only search. Typing lists the matching objects across
/// every page, and clicking one lands on its page with that row selected -
/// what the tree used to do, without a tree.
#[gpui_kit::test]
fn the_filter_lists_objects_and_a_click_lands_on_its_page(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("load and generate the sample");

    let wanted = view.read_with(cx, |view, _| {
        search_hits(&view.project, "enginetemp")
            .first()
            .cloned()
            .expect("the sample holds a signal named EngineTemperature")
    });
    let filter = view.read_with(cx, |view, _| view.filter.clone());
    cx.update_window(handle.into(), |_, window, cx| {
        let handle = filter.read(cx).focus_handle(cx).clone();
        window.focus(&handle, cx);
        window.input("EngineTemp", cx);
        window.render_frame(cx);
    })
    .expect("type into the filter box");

    let listed = view.read_with(cx, |view, app| {
        let query = view.filter.read(app).value().to_lowercase();
        search_hits(&view.project, &query)
            .iter()
            .any(|(key, _)| *key == wanted.0)
    });
    assert!(listed, "the typed query must list the matching signal");

    cx.update_window(handle.into(), |_, window, cx| {
        window.click(("nav-object", 0usize), cx);
        window.render_frame(cx);
    })
    .expect("click the first search hit");
    view.read_with(cx, |view, _| {
        assert_eq!(view.page, page_for(wanted.0.kind), "the hit opens its page");
        assert_eq!(view.selected, Some(wanted.0), "and selects its row");
    });
}

/// The bottom panel tabs are the only way to read the logs, and they share
/// the tab-click path the workspace tabs use.
#[gpui_kit::test]
fn a_panel_tab_click_switches_lists_before_anything_is_focused(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("load the sample");
    view.update(cx, |view, _| view.bottom_tab = 0);

    cx.update_window(handle.into(), |_, window, cx| {
        window.blur(cx);
        window.render_frame(cx);
        window.within("panel-tabs").click(2usize, cx);
        window.render_frame(cx);
    })
    .expect("click the Generation Log tab with nothing focused");
    assert_eq!(
        view.read_with(cx, |view, _| view.bottom_tab),
        2,
        "a mouse click on a panel tab must open that list"
    );
}

/// The toolbar is the first thing an operator presses in a brand-new window,
/// when nothing inside the window has focus yet.
#[gpui_kit::test]
fn the_toolbar_answers_before_anything_is_focused(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("paint the empty workbench");
    assert!(
        view.read_with(cx, |view, _| view.project.is_empty()),
        "a fresh project holds no matrix"
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.blur(cx);
        window.render_frame(cx);
        window.click("sample", cx);
        window.render_frame(cx);
    })
    .expect("click Load Sample Model with nothing focused");
    assert!(
        !view.read_with(cx, |view, _| view.project.is_empty()),
        "the toolbar must load the sample even while nothing is focused"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("generate", cx);
        window.render_frame(cx);
    })
    .expect("click Generate Interfaces");
    assert!(
        !view.read_with(cx, |view, _| view.project.model.elements.is_empty()),
        "the toolbar must run the generation the operator asked for"
    );
}

/// A reference used to be a `Link` stretched across the whole cell: the blank
/// part of the cell opened the object, and the underline ran the full width
/// and merged with the `_` inside identifiers. Measuring two names of
/// different length in the same column tells the two apart - a stretched box
/// gives them the same width.
#[gpui_kit::test]
fn a_reference_only_covers_its_own_name(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
            this.show_page(Page::DataElements, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate and open Data Elements");

    // The rows and labels come from the delegate the table itself paints from.
    let labels = view.read_with(cx, |view, app| {
        let grid = view.grids[&Page::DataElements].read(app).delegate();
        let mut out: Vec<(usize, usize, usize)> = vec![];
        for col in 0..8usize {
            for (row, cells) in grid.cells.iter().enumerate() {
                if let Some(grid::Cell::Ref(label, _)) = cells.get(col) {
                    out.push((col, row, label.chars().count()));
                }
            }
        }
        out
    });

    let seen = cx
        .update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            labels
                .iter()
                .filter_map(|(col, row, len)| {
                    let id = gpui_kit::ElementId::Name(
                        format!("Data Elements-ref-{row}-{col}").into(),
                    );
                    let width = window.try_find(id)?.bounds().size.width.as_f32();
                    Some((*col, *row, *len, width))
                })
                .collect::<Vec<_>>()
        })
        .expect("measure the reference boxes");

    let ordered = seen.iter().any(|(col, row, len, width)| {
        seen.iter()
            .any(|(other_col, other_row, other_len, other_width)| {
                other_col == col && other_row != row && other_len > len && other_width > width
            })
    });
    assert!(
        ordered,
        "no reference column sizes to its own text; measured {seen:?}. A box stretched over \
         its cell gives every row the same width, which is what made the blank part of the \
         cell open the object"
    );
}

/// The Data Types page is where the operator checks that a scale or offset
/// survived generation, so its Scaling column has to say what the type will
/// export - not sit empty while the value hides in the inspector.
#[gpui_kit::test]
fn the_data_types_page_shows_the_scaling_that_will_be_exported(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
            this.show_page(Page::DataTypes, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate and open Data Types");

    let seen = view.read_with(cx, |view, app| {
        let grid = view.grids[&Page::DataTypes].read(app).delegate();
        let column = grid
            .columns
            .iter()
            .position(|column| column.name == *"Scaling")
            .expect("the grid has a Scaling column");
        let mut rows = vec![];
        for (index, key) in grid.rows.iter().enumerate() {
            let data_type = view
                .project
                .model
                .data_type(key.id)
                .expect("the row names a type");
            rows.push((
                data_type.name.clone(),
                model::scaling_of(data_type),
                grid.cells[index][column].text(),
            ));
        }
        rows
    });
    assert!(
        seen.iter()
            .any(|(_, scaling, _)| scaling.contains("factor") && scaling.contains("unit")),
        "the sample has scaled types to show: {seen:?}"
    );
    for (name, scaling, painted) in &seen {
        assert_eq!(
            painted, scaling,
            "the {name} row must paint the scaling the export will write"
        );
    }
}

/// The Data Types page keeps the table narrow: `Used by` is the count on a
/// button. The names behind it are in the inspector, where there is room.
#[gpui_kit::test]
fn the_data_types_page_shows_the_used_by_count(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
            this.show_page(Page::DataTypes, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate and open Data Types");

    let (expected, painted) = view.read_with(cx, |view, app| {
        let grid = view.grids[&Page::DataTypes].read(app).delegate();
        let used_column = grid
            .columns
            .iter()
            .position(|column| column.name == *"Used by")
            .expect("the grid has a Used by column");
        let row = grid
            .rows
            .iter()
            .enumerate()
            .find_map(|(index, key)| {
                let count = view
                    .project
                    .model
                    .elements
                    .iter()
                    .filter(|element| element.data_type == Some(key.id))
                    .count();
                (count > 1).then(|| (count, grid.cells[index][used_column].text()))
            })
            .expect("a type shared by more than one element");
        row
    });
    assert_eq!(
        painted,
        expected.to_string(),
        "the table's Used by cell must show the count, not the names"
    );
}

/// The count button opens the type; every name in the inspector list is a
/// button that opens that data element.
#[gpui_kit::test]
fn the_used_by_list_items_are_clickable(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |this, cx| {
            this.load_sample(None, window, cx);
            this.regenerate(window, cx);
            this.show_page(Page::DataTypes, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("generate and open Data Types");

    let key = view.read_with(cx, |view, app| {
        let grid = view.grids[&Page::DataTypes].read(app).delegate();
        *grid
            .rows
            .iter()
            .find(|key| {
                view.project
                    .model
                    .elements
                    .iter()
                    .filter(|element| element.data_type == Some(key.id))
                    .count()
                    > 1
            })
            .expect("a type shared by more than one element")
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.dispatch_action(Box::new(OpenObject { key }), cx);
        window.render_frame(cx);
    })
    .expect("open the type");

    let (target, group, row_index) = view.read_with(cx, |view, _| {
        let (_, selected, groups) = view
            .inspector_rows
            .as_ref()
            .expect("the inspector has the type");
        assert_eq!(*selected, key, "the type must be the selected object");
        let (group, groups) = groups
            .iter()
            .enumerate()
            .find(|(_, group)| group.title == "Validation")
            .expect("the Validation group");
        let (row_index, row) = groups
            .rows
            .iter()
            .enumerate()
            .find(|(_, row)| row.label == "Used by")
            .expect("the Used by row");
        let target = match &row.value {
            crate::model::Value::Refs(items) => items[0].1,
            other => panic!("Used by must be a list of buttons, got {other:?}"),
        };
        (target, group, row_index)
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.click(format!("prop-{group}-{row_index}-ref-0"), cx);
        window.render_frame(cx);
    })
    .expect("click the first Used by item");

    let selected = view.read_with(cx, |view, _| view.selected);
    assert_eq!(
        selected,
        Some(target),
        "a Used by list item must open its data element"
    );
}
