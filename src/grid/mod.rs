//! The grids. One delegate drives every model page, one drives Problems.
//!
//! Rows are `Key`s and cells carry their own display intent (text, state pill,
//! reference, editable), so a table never needs the whole project and sorting,
//! jumping and inline editing stay consistent with what is on screen.
//!
//! `build` turns a page's model objects into rows and columns, `paint` draws a
//! cell and serves the model grid's `TableDelegate`, and `problems` and `report`
//! hold the two report grids.

use gpui_kit::assets::IconName;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableState};
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Pixels, StatefulInteractiveElement, Styled as _, Window, div, px,
};

use crate::app::Page;
use crate::model::{self, GenStatus, Issue, Key, Kind, MapStatus, Project, Severity};
use crate::style::{self, Tone};

use crate::app::{
    ApplyFix, DeleteObject, EditMatrixObject, OpenObject, RenameObject, ResetElement,
    ToggleTypeConfirmation, Workbench,
};

mod build;
mod paint;
mod problems;
mod report;

use build::{build_rows, columns_for, sort_rows, state_column, tally};
use paint::{Painter, prose_tooltip};
pub use problems::{
    ProblemDelegate, problem_index_at, problems_state, refresh_problems, set_problem_row,
};
pub use report::{
    ReportDelegate, refresh_report, report_key, report_state, table_text,
};

/// A popup item is not in the window's focus path, so an action dispatched from one is
/// dropped before it reaches the workbench. The page list runs its commands through the
/// view handle for the same reason; menu items do it here.
fn on_workbench(
    view: Entity<Workbench>,
    run: impl Fn(&mut Workbench, &mut Window, &mut Context<Workbench>) + 'static,
) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static {
    move |_event, window, cx| {
        view.update(cx, |this, cx| run(this, window, cx));
    }
}

/// Rows are model keys; cells carry their own display intent.
#[derive(Clone)]
pub enum Cell {
    Text(String),
    Muted(String),
    Right(String),
    Mono(String),
    Bool(bool),
    Pill(String, Tone),
    Ref(String, Key),
    Severity(String, Tone),
    /// A count with the object it belongs to; the table shows the count as a
    /// button and the inspector shows the names behind it.
    UsedBy { count: usize, key: Key },
    /// The button on a report row whose fix the tool can carry out itself.
    Apply(model::Fix),
    Empty,
}

impl Cell {
    pub fn text(&self) -> String {
        match self {
            Self::Text(text)
            | Self::Muted(text)
            | Self::Right(text)
            | Self::Mono(text)
            | Self::Pill(text, _)
            | Self::Ref(text, _)
            | Self::Severity(text, _) => text.clone(),
            Self::UsedBy { count, .. } => count.to_string(),
            Self::Apply(fix) => fix.label().into(),
            Self::Bool(value) => value.to_string(),
            Self::Empty => String::new(),
        }
    }

    /// Hex identifiers and unit suffixes should sort by their number, not their
    /// spelling.
    fn sortable(&self) -> String {
        let text = self.text();
        if let Some(hex) = text.strip_prefix("0x")
            && let Ok(value) = u32::from_str_radix(hex, 16)
        {
            return format!("{value:010}");
        }
        match text.split_once(' ') {
            Some((head, _)) if head.parse::<f64>().is_ok() => head.to_string(),
            _ => text,
        }
    }
}

// ---------------------------------------------------------------------------
// Model grids
// ---------------------------------------------------------------------------

pub struct GridDelegate {
    pub page: Page,
    /// The workbench this grid belongs to. Popup menu items run their command through
    /// it: a dispatched action from a popup is dropped before it reaches the view.
    pub view: Entity<Workbench>,
    pub rows: Vec<Key>,
    pub cells: Vec<Vec<Cell>>,
    pub columns: Vec<Column>,
    pub sort: Option<(usize, ColumnSort)>,
    pub editing: Option<(u32, Entity<InputState>)>,
    /// Model revision and the state chip these rows were built for. Rebuilding
    /// allocates a `String` per cell, so it runs only when one of them moved.
    pub built: Option<(u64, Option<String>)>,
    /// Selection the table currently shows. Kept beside `built` so a repaint
    /// with nothing moved can leave this grid alone.
    pub selected: Option<Key>,
    /// Data type rows that carry a review decision: `true` still needs one,
    /// `false` was confirmed by hand. Only the Data types grid fills this.
    pub type_review: std::collections::HashMap<u32, bool>,
    /// Rows the operator ticked, in tick order. The table row selection stays
    /// single, so a batch action reads this instead.
    pub checked: Vec<Key>,
    /// Data elements carrying a hand edit, so their row can offer to undo it in
    /// favour of what the rules write.
    pub hand_edited: std::collections::HashSet<u32>,
    /// The state chip currently narrowing this page, e.g. `Unmapped`.
    pub filter: Option<String>,
    /// Widths the operator dragged, by column key, so a rebuild does not snap the
    /// table back to its default widths.
    pub widths: Vec<(String, f32)>,
    /// Every state this page holds and how many rows carry it, taken before the
    /// chip narrows the rows so the counts do not collapse.
    pub status_choices: Vec<(String, usize)>,
    /// How often this grid actually rebuilt its cells; a test keeps this at one
    /// across repaints so scrolling cannot regress into a full rebuild.
    pub rebuilds: u64,
}

impl GridDelegate {
    fn toggle_check(&mut self, key: Key, checked: bool) {
        if checked {
            if !self.checked.contains(&key) {
                self.checked.push(key);
            }
        } else if let Some(at) = self.checked.iter().position(|at| *at == key) {
            self.checked.remove(at);
        }
    }
}

pub fn grid_for(
    page: Page,
    window: &mut Window,
    cx: &mut App,
    view: Entity<Workbench>,
) -> Entity<TableState<GridDelegate>> {
    let delegate = GridDelegate {
        page,
        view,
        rows: vec![],
        cells: vec![],
        columns: columns_for(page),
        sort: None,
        editing: None,
        built: None,
        selected: None,
        type_review: std::collections::HashMap::new(),
        checked: vec![],
        hand_edited: std::collections::HashSet::new(),
        filter: None,
        widths: vec![],
        status_choices: vec![],
        rebuilds: 0,
    };
    cx.new(|cx| {
        TableState::new(delegate, window, cx)
            .row_selectable(true)
            .sortable(true)
    })
}

/// Rebuild rows and cells from the model, then put the selection back.
///
/// Scrolling takes the early exit: neither the model revision nor the selection
/// has moved, so no cell is rebuilt and no listener is notified.
pub fn refresh(
    state: &Entity<TableState<GridDelegate>>,
    project: &Project,
    selected: Option<Key>,
    cx: &mut App,
) {
    let filter = state.read(cx).delegate().filter.clone();
    let key = Some((project.revision, filter.clone()));
    if state.read(cx).delegate().built == key && state.read(cx).delegate().selected == selected {
        return;
    }
    if state.read(cx).delegate().built != key {
        let built = build_rows(state.read(cx).delegate(), project);
        let review: std::collections::HashMap<u32, bool> = project
            .model
            .types
            .iter()
            .filter(|data_type| {
                data_type.needs_review
                    || project
                        .confirmed_types
                        .iter()
                        .any(|name| *name == data_type.name)
            })
            .map(|data_type| (data_type.id, data_type.needs_review))
            .collect();
        let hand: std::collections::HashSet<u32> = project
            .model
            .elements
            .iter()
            .filter(|element| {
                element.status == GenStatus::Modified && element.source_signal.is_some()
            })
            .map(|element| element.id)
            .collect();
        let (sort, page) = {
            let delegate = state.read(cx).delegate();
            (delegate.sort, delegate.page)
        };

        let mut rows: Vec<Key> = built.iter().map(|(key, _)| *key).collect();
        let mut cells: Vec<Vec<Cell>> = built.into_iter().map(|(_, cells)| cells).collect();
        // The chips list what the whole page holds, so narrowing one column never
        // hides the way back to the other values.
        let choices = state_column(page).map_or(vec![], |column| tally(&cells, column));
        if let (Some(column), Some(want)) = (state_column(page), filter.as_deref()) {
            let keep: Vec<bool> = cells
                .iter()
                .map(|row| row.get(column).map(Cell::text).unwrap_or_default() == want)
                .collect();
            let picked: Vec<Key> = rows
                .iter()
                .zip(&keep)
                .filter(|(_, keep)| **keep)
                .map(|(key, _)| *key)
                .collect();
            let shown: Vec<Vec<Cell>> = cells
                .into_iter()
                .zip(&keep)
                .filter(|(_, keep)| **keep)
                .map(|(row, _)| row)
                .collect();
            rows = picked;
            cells = shown;
        }
        if let Some((column, direction)) = sort {
            sort_rows(&mut rows, &mut cells, column, direction);
        }

        state.update(cx, |state, cx| {
            let delegate = state.delegate_mut();
            delegate.rows = rows;
            delegate.cells = cells;
            delegate.columns = columns_for(page);
            let saved = delegate.widths.clone();
            for column in delegate.columns.iter_mut() {
                if let Some((_, width)) =
                    saved.iter().find(|(key, _)| *key == column.key.to_string())
                {
                    column.width = px(*width);
                }
            }
            delegate.built = key;
            delegate.status_choices = choices;
            delegate.type_review = review;
            delegate.hand_edited = hand;
            delegate.rebuilds += 1;
            let visible: std::collections::HashSet<Key> = delegate.rows.iter().copied().collect();
            delegate.checked.retain(|key| visible.contains(key));
            state.refresh(cx);
        });
    }
    write_selection(state, selected, cx);
}

/// Select the row holding `selected` and remember it, but only when one of the
/// two actually differs: setting a selection notifies the table, and notifying
/// during a repaint is what made scrolling stutter.
fn write_selection(state: &Entity<TableState<GridDelegate>>, selected: Option<Key>, cx: &mut App) {
    let (wanted, stale) = {
        let grid = state.read(cx);
        let delegate = grid.delegate();
        let wanted = delegate
            .rows
            .iter()
            .position(|candidate| Some(*candidate) == selected);
        let stale = delegate.selected != selected
            || wanted.map_or(false, |row| Some(row) != grid.selected_row());
        (wanted, stale)
    };
    if !stale {
        return;
    }
    state.update(cx, |state, cx| {
        state.delegate_mut().selected = selected;
        if let Some(row) = wanted {
            state.set_selected_row(row, cx);
        }
    });
}

pub fn row_of(state: &TableState<GridDelegate>, key: Key) -> Option<usize> {
    state
        .delegate()
        .rows
        .iter()
        .position(|candidate| *candidate == key)
}

pub fn key_at(state: &TableState<GridDelegate>, row: usize) -> Option<Key> {
    state.delegate().rows.get(row).copied()
}

pub fn set_selection(state: &Entity<TableState<GridDelegate>>, key: Option<Key>, cx: &mut App) {
    let row = key.and_then(|key| row_of(state.read(cx), key));
    state.update(cx, |state, cx| match row {
        Some(row) => state.set_selected_row(row, cx),
        None => state.clear_selection(cx),
    });
}

pub fn scroll_to_key(state: &Entity<TableState<GridDelegate>>, key: Key, cx: &mut App) {
    if let Some(row) = row_of(state.read(cx), key) {
        state.update(cx, |state, cx| {
            state.set_selected_row(row, cx);
            state.scroll_to_row(row, cx);
        });
    }
}

pub fn checked_keys(state: &TableState<GridDelegate>) -> Vec<Key> {
    state.delegate().checked.clone()
}

/// Tick or untick one row. The tick box's own click handler calls this, and so
/// does a test that cannot reach a virtualised cell by id.
pub fn set_checked(
    state: &Entity<TableState<GridDelegate>>,
    key: Key,
    checked: bool,
    cx: &mut App,
) {
    state.update(cx, |state, cx| {
        state.delegate_mut().toggle_check(key, checked);
        cx.notify();
    });
}

pub fn clear_checked(state: &Entity<TableState<GridDelegate>>, cx: &mut App) {
    if state.read(cx).delegate().checked.is_empty() {
        return;
    }
    state.update(cx, |state, cx| {
        state.delegate_mut().checked.clear();
        cx.notify();
    });
}

/// The ticked rows as tab-separated text, in tick order.
pub fn checked_text(state: &TableState<GridDelegate>, keys: &[Key]) -> String {
    let delegate = state.delegate();
    let cells: Vec<Vec<Cell>> = keys
        .iter()
        .filter_map(|key| row_of(state, *key).and_then(|row| delegate.cells.get(row).cloned()))
        .collect();
    table_text(&delegate.columns, &cells)
}

pub fn begin_edit(
    state: &Entity<TableState<GridDelegate>>,
    element_id: u32,
    input: Entity<InputState>,
    cx: &mut App,
) {
    state.update(cx, |state, _| {
        state.delegate_mut().editing = Some((element_id, input));
    });
}

pub fn end_edit(state: &Entity<TableState<GridDelegate>>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.delegate_mut().editing = None;
        // The editor is painted from `editing`, so clearing it needs a repaint.
        cx.notify();
    });
}

/// The column that accepts inline editing on a page.
fn editable_column(page: Page) -> Option<usize> {
    match page {
        Page::DataElements => Some(0),
        _ => None,
    }
}

impl GridDelegate {
    /// Row currently hosting the inline editor. The editor follows this, never
    /// the last painted position.
    pub fn edited_row(&self) -> Option<usize> {
        let element_id = self.editing.as_ref().map(|(id, _)| *id)?;
        self.rows
            .iter()
            .position(|key| key.kind == Kind::DataElement && key.id == element_id)
    }
}

pub fn status_choices(state: &TableState<GridDelegate>) -> Vec<(String, usize)> {
    state.delegate().status_choices.clone()
}

pub fn current_filter(state: &TableState<GridDelegate>) -> Option<String> {
    state.delegate().filter.clone()
}

/// Narrow a page to the rows carrying one state; `None` shows all of them again.
pub fn set_filter(state: &Entity<TableState<GridDelegate>>, value: Option<String>, cx: &mut App) {
    if state.read(cx).delegate().filter == value {
        return;
    }
    state.update(cx, |state, cx| {
        state.delegate_mut().filter = value;
        cx.notify();
    });
}

/// Remember the widths the operator dragged. The table has already applied them,
/// so this only stores them by column key for the next rebuild and the project
/// file — a rebuild that reset them would undo a drag with the next model change.
pub fn note_widths(state: &Entity<TableState<GridDelegate>>, widths: &[Pixels], cx: &mut App) {
    state.update(cx, |state, _cx| {
        let delegate = state.delegate_mut();
        if widths.is_empty() || widths.len() != delegate.columns.len() {
            return;
        }
        delegate.widths = delegate
            .columns
            .iter()
            .zip(widths)
            .map(|(column, width)| (column.key.to_string(), width.as_f32()))
            .collect();
    });
}

/// What to write into the project file for this grid.
pub fn layout_of(state: &TableState<GridDelegate>, page: &str) -> model::PageLayout {
    let delegate = state.delegate();
    let sort = delegate.sort.and_then(|(index, direction)| {
        delegate
            .columns
            .get(index)
            .map(|column| (column.key.to_string(), direction == ColumnSort::Descending))
    });
    model::PageLayout {
        page: page.to_string(),
        sort,
        filter: delegate.filter.clone(),
        widths: delegate.widths.clone(),
    }
}

/// Put a saved layout back. The sort and the chip take effect on the rebuild this
/// forces, which is also where the widths are re-applied.
pub fn apply_layout(
    state: &Entity<TableState<GridDelegate>>,
    layout: &model::PageLayout,
    cx: &mut App,
) {
    state.update(cx, |state, _cx| {
        let delegate = state.delegate_mut();
        let columns = columns_for(delegate.page);
        delegate.sort = layout.sort.as_ref().and_then(|(key, descending)| {
            columns
                .iter()
                .position(|column| column.key.to_string() == *key)
                .map(|index| {
                    (
                        index,
                        if *descending {
                            ColumnSort::Descending
                        } else {
                            ColumnSort::Ascending
                        },
                    )
                })
        });
        delegate.filter = layout.filter.clone();
        delegate.widths = layout.widths.clone();
        delegate.built = None;
    });
}
