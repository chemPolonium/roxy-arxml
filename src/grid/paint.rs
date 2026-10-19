//! Cell rendering and the model grid's table delegate.

use super::*;
use gpui_kit::component::button::{Button, ButtonVariants as _};

// ---------------------------------------------------------------------------
// Cell rendering, shared by both delegates
// ---------------------------------------------------------------------------

pub(super) struct Painter {
    pub(super) input: Option<Entity<InputState>>,
    pub(super) tag: String,
}

impl Painter {
    pub(super) fn draw(&self, cell: Cell, row_ix: usize, col_ix: usize, cx: &App) -> AnyElement {
        // The edited cell replaces its own content, so the editor can only ever
        // appear on the row the delegate says is being edited.
        if let Some(input) = &self.input {
            return Input::new(input)
                .small()
                .w_full()
                .id(format!("{}-edit-{row_ix}", self.tag))
                .into_any_element();
        }
        match cell {
            Cell::Empty => div().into_any_element(),
            Cell::Bool(value) => h_flex()
                .w_full()
                .items_center()
                .gap_2()
                .child(Icon::new(if value {
                    IconName::CircleCheck
                } else {
                    IconName::Minus
                }))
                .into_any_element(),
            Cell::Text(text) => h_flex()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(text)
                .into_any_element(),
            // `Label` is the library's secondary text, so muted and mono columns
            // need no colour of their own.
            Cell::Muted(text) | Cell::Mono(text) => div()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(Label::new(text))
                .into_any_element(),
            Cell::Right(text) => h_flex()
                .w_full()
                .justify_end()
                .whitespace_nowrap()
                .child(text)
                .into_any_element(),
            Cell::Pill(text, tone) => style::pill(text, tone),
            Cell::Severity(text, tone) => h_flex()
                .w_full()
                .items_center()
                .gap_2()
                .child(style::marker(tone, cx))
                .child(text)
                .into_any_element(),
            Cell::Ref(label, key) => {
                let page = crate::app::page_for(key.kind);
                h_flex()
                    .w_full()
                    .min_w_0()
                    .child(style::reference(
                        format!("{}-ref-{row_ix}-{col_ix}", self.tag),
                        page.icon(),
                        label,
                        page.title(),
                        move |_event, window, cx| {
                            window.dispatch_action(Box::new(OpenObject { key }), cx);
                        },
                    ))
                    .into_any_element()
            }
            Cell::Apply(fix) => h_flex()
                .min_w_0()
                .child(style::apply_fix(
                    format!("{}-fix-{row_ix}-{col_ix}", self.tag),
                    fix,
                    move |_event, window, cx| {
                        window.dispatch_action(Box::new(ApplyFix { fix }), cx);
                    },
                ))
                .into_any_element(),
            Cell::UsedBy { count, key } => {
                let noun = if count == 1 {
                    "data element uses"
                } else {
                    "data elements use"
                };
                h_flex()
                    .w_full()
                    .min_w_0()
                    .child(
                        Button::new(format!("{}-used-{row_ix}-{col_ix}", self.tag))
                            .ghost()
                            .xsmall()
                            .icon(IconName::FileCode)
                            .label(count.to_string())
                            .tooltip(format!("{count} {noun} this type; select it to list their names"))
                            .on_click(move |_event, window, cx| {
                                window.dispatch_action(Box::new(OpenObject { key }), cx);
                            }),
                    )
                    .into_any_element()
            }
        }
    }
}

/// A truncated cell must still be readable in full, so the prose cells carry
/// their whole text as a tooltip.
pub(super) fn prose_tooltip(prose: Option<String>, id: String, painted: AnyElement) -> AnyElement {
    match prose {
        Some(text) => div()
            .id(id)
            .child(painted)
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx)
            })
            .into_any_element(),
        None => painted,
    }
}

// ---------------------------------------------------------------------------
// Delegate
// ---------------------------------------------------------------------------

#[allow(refining_impl_trait)]
impl TableDelegate for GridDelegate {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        self.columns
            .get(col_ix)
            .cloned()
            .unwrap_or_else(|| Column::new("unknown", ""))
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> AnyElement {
        let Some(cell) = self
            .cells
            .get(row_ix)
            .and_then(|row| row.get(col_ix))
            .cloned()
        else {
            return div().into_any_element();
        };
        // Which cell holds the editor is decided here, at paint time, from the
        // row being edited. Baking it into the cached cells left the editor on
        // the previously double-clicked row.
        let input =
            if Some(row_ix) == self.edited_row() && Some(col_ix) == editable_column(self.page) {
                self.editing.as_ref().map(|(_, input)| input.clone())
            } else {
                None
            };
        let painter = Painter {
            input,
            tag: self.page.title().to_string(),
        };
        let prose = match &cell {
            // The cell under the editor is being read at the caret, not hovered.
            Cell::Text(text) | Cell::Muted(text)
                if !text.is_empty() && Some(row_ix) != self.edited_row() =>
            {
                Some(text.clone())
            }
            _ => None,
        };
        // `Context<TableState<T>>` derefs to `App`, which is what the theme needs.
        let painted = painter.draw(cell, row_ix, col_ix, cx);
        // One tick box per row, in front of the first column, so no column index
        // shifts and sorting stays untouched.
        let painted = match self.rows.get(row_ix).copied() {
            Some(key) if col_ix == 0 => {
                let table = cx.entity();
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .child(
                        Checkbox::new(format!("{}-tick-{row_ix}", self.page.title()))
                            .checked(self.checked.contains(&key))
                            .on_click(move |checked: &bool, _window, cx| {
                                set_checked(&table, key, *checked, cx);
                            }),
                    )
                    .child(painted)
                    .into_any_element()
            }
            _ => painted,
        };
        prose_tooltip(
            prose,
            format!("{}-tip-{row_ix}-{col_ix}", self.page.title()),
            painted,
        )
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) {
        self.sort = Some((col_ix, sort));
        let (mut rows, mut cells) = (self.rows.clone(), self.cells.clone());
        sort_rows(&mut rows, &mut cells, col_ix, sort);
        self.rows = rows;
        self.cells = cells;
    }

    fn render_empty(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> AnyElement {
        style::empty_state(
            "No objects on this page",
            "Import a communication matrix and generate the model to fill it.",
            None,
        )
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, _: &App) -> String {
        self.cells
            .get(row_ix)
            .and_then(|row| row.get(col_ix))
            .map(Cell::text)
            .unwrap_or_default()
    }

    fn context_menu(
        &mut self,
        row_ix: usize,
        menu: PopupMenu,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        let Some(key) = self.rows.get(row_ix) else {
            return menu;
        };
        let label = self
            .cells
            .get(row_ix)
            .and_then(|row| row.first())
            .map(Cell::text)
            .unwrap_or_default();
        let key = *key;
        let view = self.view.clone();
        let menu = menu
            .label(label)
            .item(PopupMenuItem::new("Show in Properties").on_click(on_workbench(
                view.clone(),
                move |this, window, cx| {
                    this.action_open_object(&OpenObject { key }, window, cx);
                },
            )));
        // A matrix row can be corrected where it is read. The commands are the same
        // ones the menu and the keyboard reach, so there is one implementation of
        // each check.
        let menu = match self.page.kind() {
            Some(kind) if kind.is_matrix() => menu
                .item(PopupMenuItem::new("Edit…").on_click(on_workbench(
                    view.clone(),
                    move |this, window, cx| {
                        this.action_edit_matrix_object(&EditMatrixObject { key }, window, cx);
                    },
                )))
                .item(PopupMenuItem::new("Rename…").on_click(on_workbench(
                    view.clone(),
                    move |this, window, cx| {
                        this.action_rename_object(&RenameObject { key }, window, cx);
                    },
                )))
                .item(PopupMenuItem::new("Delete…").on_click(on_workbench(
                    view.clone(),
                    move |this, window, cx| {
                        this.action_delete_object(&DeleteObject { key }, window, cx);
                    },
                ))),
            _ => menu,
        };
        // The review decision on a derived data type is the operator's, so the
        // row that carries one offers it.
        match self.page.kind() {
            Some(Kind::DataType) => match self.type_review.get(&key.id).copied() {
                Some(true) => menu.item(PopupMenuItem::new("Confirm this data type").on_click(
                    on_workbench(view.clone(), move |this, window, cx| {
                        this.action_toggle_type_confirmation(
                            &ToggleTypeConfirmation { id: key.id },
                            window,
                            cx,
                        );
                    }),
                )),
                Some(false) => menu.item(
                    PopupMenuItem::new("Flag this data type for review").on_click(on_workbench(
                        view.clone(),
                        move |this, window, cx| {
                            this.action_toggle_type_confirmation(
                                &ToggleTypeConfirmation { id: key.id },
                                window,
                                cx,
                            );
                        },
                    )),
                ),
                None => menu,
            },
            // A hand edit wins over the rules on every run, so the row that carries
            // one offers the way back.
            Some(Kind::DataElement) if self.hand_edited.contains(&key.id) => menu.item(
                PopupMenuItem::new("Reset to the rules").on_click(on_workbench(
                    view.clone(),
                    move |this, window, cx| {
                        this.action_reset_element(&ResetElement { id: key.id }, window, cx);
                    },
                )),
            ),
            _ => menu,
        }
    }
}



