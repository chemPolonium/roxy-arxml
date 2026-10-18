//! The grids. One delegate drives every model page, one drives Problems.
//!
//! Rows are `Key`s and cells carry their own display intent (text, state pill,
//! reference, editable), so a table never needs the whole project and sorting,
//! jumping and inline editing stay consistent with what is on screen.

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

fn sort_rows(rows: &mut Vec<Key>, cells: &mut Vec<Vec<Cell>>, column: usize, sort: ColumnSort) {
    let mut paired: Vec<(Key, Vec<Cell>)> = std::mem::take(rows)
        .into_iter()
        .zip(std::mem::take(cells))
        .collect();
    paired.sort_by(|left, right| {
        let a = left.1.get(column).map(Cell::sortable).unwrap_or_default();
        let b = right.1.get(column).map(Cell::sortable).unwrap_or_default();
        match sort {
            ColumnSort::Descending => b.cmp(&a),
            _ => a.cmp(&b),
        }
    });
    let (keys, body): (Vec<Key>, Vec<Vec<Cell>>) = paired.into_iter().unzip();
    *rows = keys;
    *cells = body;
}

// ---------------------------------------------------------------------------
// Columns and rows per page
// ---------------------------------------------------------------------------

fn column(key: &'static str, name: &'static str, width: f32) -> Column {
    Column::new(key, name)
        .width(px(width))
        .min_width(px(64.))
        .sortable()
        // The operator may drag any column to the width they need; the drag is
        // remembered with the project.
        .resizable(true)
}

fn right(key: &'static str, name: &'static str, width: f32) -> Column {
    column(key, name, width).text_right()
}

fn columns_for(page: Page) -> Vec<Column> {
    match page {
        Page::Ecus => vec![
            column("name", "Name", 200.),
            column("networks", "Networks", 200.),
            right("sent", "Sent PDUs", 96.),
            right("received", "Received PDUs", 120.),
            column("export", "In export", 96.),
        ],
        Page::Networks => vec![
            column("name", "Name", 200.),
            column("cluster", "Cluster", 120.),
            column("medium", "Medium", 100.),
            column("ecus", "ECUs", 260.),
        ],
        Page::Frames => vec![
            column("name", "Name", 190.),
            right("can_id", "CAN-ID", 96.),
            column("network", "Network", 150.),
            right("length", "Length", 84.),
            right("cycle", "Cycle", 92.),
            column("pdu", "PDU", 190.),
        ],
        Page::Pdus => vec![
            column("name", "Name", 190.),
            right("length", "Length", 84.),
            column("sender", "Sender", 170.),
            column("receivers", "Receivers", 220.),
            right("signals", "Signals", 92.),
            column("frame", "Frame", 190.),
        ],
        Page::Signals => vec![
            column("name", "Name", 200.),
            column("sender", "Sender ECU", 160.),
            column("pdu", "PDU", 180.),
            column("frame", "Frame", 170.),
            right("start", "Start bit", 78.),
            right("length", "Length", 76.),
            column("signed", "Signed", 72.),
            column("order", "Byte order", 100.),
            right("factor", "Factor", 80.),
            right("offset", "Offset", 80.),
            column("unit", "Unit", 76.),
            column("mapping", "Mapping", 110.),
            column("element", "Generated data element", 200.),
        ],
        Page::SignalGroups => vec![
            column("name", "Name", 220.),
            right("signals", "Signals", 96.),
            column("pdus", "PDUs", 220.),
        ],
        Page::Interfaces => vec![
            column("name", "Name", 220.),
            column("package", "Package", 220.),
            right("count", "Data elements", 120.),
            column("validation", "Validation", 130.),
            column("source", "Source / Rule", 260.),
        ],
        Page::DataElements => vec![
            column("name", "Name", 210.),
            column("interface", "Interface", 180.),
            column("type", "Data type", 130.),
            column("signal", "Source signal", 190.),
            column("status", "Status", 120.),
            column("validation", "Validation", 130.),
            column("access", "Access", 90.),
            column("note", "Note", 300.),
        ],
        Page::DataTypes => vec![
            column("name", "Name", 150.),
            column("category", "Category", 130.),
            column("base", "Implementation type", 160.),
            right("size", "Size", 80.),
            column("scaling", "Scaling", 160.),
            column("unit", "Unit", 80.),
            column("validation", "Validation", 130.),
            right("used", "Used by", 90.),
        ],
        Page::Overview | Page::MappingRules | Page::ExportPreview => vec![],
    }
}

/// Which column carries the row's state, so a page can be narrowed to the rows
/// that need looking at. The pages without such a column offer no chips.
fn state_column(page: Page) -> Option<usize> {
    match page {
        Page::Signals => columns_for(page)
            .iter()
            .position(|column| column.name == *"Mapping"),
        Page::Interfaces | Page::DataTypes => columns_for(page)
            .iter()
            .position(|column| column.name == *"Validation"),
        Page::DataElements => columns_for(page)
            .iter()
            .position(|column| column.name == *"Status"),
        _ => None,
    }
}

/// How many rows carry each state in one column.
fn tally(cells: &[Vec<Cell>], column: usize) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for row in cells {
        let label = row.get(column).map(Cell::text).unwrap_or_default();
        if label.is_empty() {
            continue;
        }
        match out.iter_mut().find(|(name, _)| *name == label) {
            Some((_, count)) => *count += 1,
            None => out.push((label, 1)),
        }
    }
    out.sort();
    out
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

fn build_rows(delegate: &GridDelegate, project: &Project) -> Vec<(Key, Vec<Cell>)> {
    let Some(kind) = delegate.page.kind() else {
        return vec![];
    };
    let mut out = vec![];
    match kind {
        Kind::Ecu => {
            for ecu in &project.comm.ecus {
                let sent = project
                    .comm
                    .pdus
                    .iter()
                    .filter(|p| p.sender == ecu.id)
                    .count();
                let received = project
                    .comm
                    .pdus
                    .iter()
                    .filter(|p| p.receivers.contains(&ecu.id))
                    .count();
                out.push((
                    Key::new(Kind::Ecu, ecu.id),
                    vec![
                        Cell::Text(ecu.name.clone()),
                        Cell::Muted(names(
                            &ecu.networks
                                .iter()
                                .filter_map(|id| project.comm.network(*id))
                                .map(|n| n.name.clone())
                                .collect::<Vec<_>>(),
                        )),
                        Cell::Right(sent.to_string()),
                        Cell::Right(received.to_string()),
                        Cell::Bool(project.export_ecus.contains(&ecu.id)),
                    ],
                ));
            }
        }
        Kind::Network => {
            for network in &project.comm.networks {
                out.push((
                    Key::new(Kind::Network, network.id),
                    vec![
                        Cell::Text(network.name.clone()),
                        Cell::Text(network.cluster.clone()),
                        Cell::Text(network.medium.clone()),
                        Cell::Muted(names(
                            &network
                                .ecus
                                .iter()
                                .filter_map(|id| project.comm.ecu(*id))
                                .map(|e| e.name.clone())
                                .collect::<Vec<_>>(),
                        )),
                    ],
                ));
            }
        }
        Kind::Frame => {
            for frame in &project.comm.frames {
                out.push((
                    Key::new(Kind::Frame, frame.id),
                    vec![
                        Cell::Text(frame.name.clone()),
                        Cell::Right(format!("0x{:X}", frame.can_id)),
                        ref_cell(
                            project
                                .comm
                                .network(frame.network)
                                .map(|n| (n.name.clone(), Key::new(Kind::Network, n.id))),
                        ),
                        Cell::Right(frame.length.to_string()),
                        Cell::Right(
                            frame
                                .cycle_ms
                                .map(|cycle| format!("{cycle} ms"))
                                .unwrap_or_else(|| "event".into()),
                        ),
                        ref_cell(
                            project
                                .comm
                                .pdu(frame.pdu)
                                .map(|p| (p.name.clone(), Key::new(Kind::Pdu, p.id))),
                        ),
                    ],
                ));
            }
        }
        Kind::Pdu => {
            for pdu in &project.comm.pdus {
                out.push((
                    Key::new(Kind::Pdu, pdu.id),
                    vec![
                        Cell::Text(pdu.name.clone()),
                        Cell::Right(pdu.length.to_string()),
                        ref_cell(
                            project
                                .comm
                                .ecu(pdu.sender)
                                .map(|e| (e.name.clone(), Key::new(Kind::Ecu, e.id))),
                        ),
                        Cell::Muted(names(
                            &pdu.receivers
                                .iter()
                                .filter_map(|id| project.comm.ecu(*id))
                                .map(|e| e.name.clone())
                                .collect::<Vec<_>>(),
                        )),
                        Cell::Right(pdu.signals.len().to_string()),
                        ref_cell(
                            pdu.frame
                                .and_then(|id| project.comm.frame(id))
                                .map(|f| (f.name.clone(), Key::new(Kind::Frame, f.id))),
                        ),
                    ],
                ));
            }
        }
        Kind::Signal => {
            for signal in &project.comm.signals {
                let pdu = project.comm.pdu(signal.pdu);
                let element = project
                    .model
                    .elements
                    .iter()
                    .find(|element| element.source_signal == Some(signal.id));
                out.push((
                    Key::new(Kind::Signal, signal.id),
                    vec![
                        if signal.duplicate_of.is_some() {
                            Cell::Muted(signal.name.clone())
                        } else {
                            Cell::Text(signal.name.clone())
                        },
                        ref_cell(
                            pdu.and_then(|p| project.comm.ecu(p.sender))
                                .map(|e| (e.name.clone(), Key::new(Kind::Ecu, e.id))),
                        ),
                        ref_cell(pdu.map(|p| (p.name.clone(), Key::new(Kind::Pdu, p.id)))),
                        ref_cell(
                            pdu.and_then(|p| p.frame)
                                .and_then(|id| project.comm.frame(id))
                                .map(|f| (f.name.clone(), Key::new(Kind::Frame, f.id))),
                        ),
                        Cell::Right(signal.start_bit.to_string()),
                        Cell::Right(signal.length.to_string()),
                        Cell::Bool(signal.signed),
                        Cell::Text(signal.byte_order.label().into()),
                        Cell::Right(fmt(signal.factor)),
                        Cell::Right(fmt(signal.offset)),
                        signal.unit.clone().map(Cell::Text).unwrap_or(Cell::Empty),
                        map_cell(model::signal_map_status(project, signal.id)),
                        element
                            .map(|e| Cell::Ref(e.name.clone(), Key::new(Kind::DataElement, e.id)))
                            .unwrap_or_else(|| Cell::Muted("—".into())),
                    ],
                ));
            }
        }
        Kind::SignalGroup => {
            for group in &project.comm.groups {
                let mut pdus: Vec<String> = group
                    .signals
                    .iter()
                    .filter_map(|id| project.comm.pdu_of(*id))
                    .filter_map(|id| project.comm.pdu(id))
                    .map(|pdu| pdu.name.clone())
                    .collect();
                pdus.sort();
                pdus.dedup();
                out.push((
                    Key::new(Kind::SignalGroup, group.id),
                    vec![
                        Cell::Text(group.name.clone()),
                        Cell::Right(group.signals.len().to_string()),
                        Cell::Muted(names(&pdus)),
                    ],
                ));
            }
        }
        Kind::Interface => {
            for interface in project.model.interfaces.iter() {
                let issue = model::interface_status(project, interface);
                out.push((
                    Key::new(Kind::Interface, interface.id),
                    vec![
                        Cell::Text(interface.name.clone()),
                        Cell::Mono(interface.package.clone()),
                        Cell::Right(interface.elements.len().to_string()),
                        Cell::Pill(issue.label().into(), Tone::of_issue(issue)),
                        Cell::Muted(interface.source.clone()),
                    ],
                ));
            }
        }
        Kind::DataElement => {
            for element in project.model.elements.iter() {
                let (status, issue) = model::element_status(project, element);
                out.push((
                    Key::new(Kind::DataElement, element.id),
                    vec![
                        Cell::Text(element.name.clone()),
                        ref_cell(
                            project
                                .model
                                .interface(element.interface_id)
                                .map(|i| (i.name.clone(), Key::new(Kind::Interface, i.id))),
                        ),
                        match element.data_type.and_then(|id| project.model.data_type(id)) {
                            Some(data_type) => Cell::Ref(
                                data_type.name.clone(),
                                Key::new(Kind::DataType, data_type.id),
                            ),
                            None => Cell::Pill("No type".into(), Tone::Danger),
                        },
                        match element.source_signal.and_then(|id| project.comm.signal(id)) {
                            Some(signal) => {
                                Cell::Ref(signal.name.clone(), Key::new(Kind::Signal, signal.id))
                            }
                            None => Cell::Pill("Manual".into(), Tone::Muted),
                        },
                        Cell::Pill(status.label().into(), tone_of_status(status)),
                        Cell::Pill(issue.label().into(), Tone::of_issue(issue)),
                        Cell::Text(element.access.clone()),
                        element.note.clone().map(Cell::Muted).unwrap_or(Cell::Empty),
                    ],
                ));
            }
        }
        Kind::DataType => {
            for data_type in project.model.types.iter() {
                let used = project
                    .model
                    .elements
                    .iter()
                    .filter(|element| element.data_type == Some(data_type.id))
                    .count();
                let issue = if data_type.needs_review {
                    Issue::Warning
                } else {
                    Issue::Ok
                };
                out.push((
                    Key::new(Kind::DataType, data_type.id),
                    vec![
                        Cell::Text(data_type.name.clone()),
                        Cell::Text(data_type.category.label().into()),
                        Cell::Mono(data_type.impl_type.clone()),
                        Cell::Right(data_type.size_bits.to_string()),
                        Cell::Text(model::scaling_of(data_type)),
                        data_type
                            .unit
                            .clone()
                            .map(Cell::Text)
                            .unwrap_or(Cell::Empty),
                        Cell::Pill(issue.label().into(), Tone::of_issue(issue)),
                        Cell::Right(used.to_string()),
                    ],
                ));
            }
        }
        Kind::Rule => return vec![],
    }
    out
}

fn names(items: &[String]) -> String {
    if items.is_empty() {
        "—".into()
    } else {
        items.join(", ")
    }
}

fn ref_cell(target: Option<(String, Key)>) -> Cell {
    target
        .map(|(label, key)| Cell::Ref(label, key))
        .unwrap_or(Cell::Empty)
}

fn map_cell(status: MapStatus) -> Cell {
    match status {
        MapStatus::Mapped => Cell::Pill("Mapped".into(), Tone::Success),
        MapStatus::Unmapped => Cell::Pill("Unmapped".into(), Tone::Muted),
        MapStatus::Conflict => Cell::Pill("Conflict".into(), Tone::Danger),
    }
}

fn tone_of_status(status: GenStatus) -> Tone {
    match status {
        GenStatus::Generated => Tone::Accent,
        GenStatus::Modified => Tone::Warning,
        GenStatus::Conflict | GenStatus::Orphaned => Tone::Danger,
    }
}

fn fmt(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

// ---------------------------------------------------------------------------
// Cell rendering, shared by both delegates
// ---------------------------------------------------------------------------

struct Painter {
    input: Option<Entity<InputState>>,
    tag: String,
}

impl Painter {
    fn draw(&self, cell: Cell, row_ix: usize, col_ix: usize, cx: &App) -> AnyElement {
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
        }
    }
}

/// A truncated cell must still be readable in full, so the prose cells carry
/// their whole text as a tooltip.
fn prose_tooltip(prose: Option<String>, id: String, painted: AnyElement) -> AnyElement {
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

// ---------------------------------------------------------------------------
// Problems
// ---------------------------------------------------------------------------

fn problem_columns() -> Vec<Column> {
    vec![
        Column::new("severity", "Severity")
            .width(px(112.))
            .min_width(px(96.))
            .resizable(false)
            .fixed_left(),
        Column::new("code", "Code")
            .width(px(104.))
            .min_width(px(90.))
            .resizable(false),
        Column::new("object", "Object")
            .width(px(190.))
            .min_width(px(120.)),
        // Before the prose, so a fix is reachable without scrolling the wide
        // message columns out of the way.
        Column::new("apply", "Apply")
            .width(px(104.))
            .min_width(px(88.))
            .resizable(false),
        Column::new("message", "Message")
            .width(px(560.))
            .min_width(px(200.)),
        Column::new("location", "Location")
            .width(px(260.))
            .min_width(px(120.)),
        Column::new("action", "Suggested action")
            .width(px(320.))
            .min_width(px(120.)),
    ]
}

pub struct ProblemDelegate {
    pub rows: Vec<usize>,
    pub cells: Vec<Vec<Cell>>,
    pub columns: Vec<Column>,
    pub filter: Option<Severity>,
    /// `(model revision, filter)` these rows were built for.
    pub built: Option<(u64, Option<Severity>)>,
}

pub fn problems_state(window: &mut Window, cx: &mut App) -> Entity<TableState<ProblemDelegate>> {
    let delegate = ProblemDelegate {
        rows: vec![],
        cells: vec![],
        columns: problem_columns(),
        filter: None,
        built: None,
    };
    cx.new(|cx| {
        TableState::new(delegate, window, cx)
            .row_selectable(true)
            .sortable(true)
    })
}

pub fn problem_index_at(state: &TableState<ProblemDelegate>, row: usize) -> Option<usize> {
    state.delegate().rows.get(row).copied()
}

pub fn set_problem_row(state: &Entity<TableState<ProblemDelegate>>, row: usize, cx: &mut App) {
    state.update(cx, |state, cx| state.set_selected_row(row, cx));
}

pub fn refresh_problems(
    state: &Entity<TableState<ProblemDelegate>>,
    project: &Project,
    filter: Option<Severity>,
    cx: &mut App,
) {
    let key = (project.revision, filter);
    if state.read(cx).delegate().built == Some(key) {
        return;
    }
    let rows: Vec<usize> = project
        .diagnostics
        .iter()
        .enumerate()
        .filter(|(_, diagnostic)| filter.is_none_or(|want| diagnostic.severity == want))
        .map(|(index, _)| index)
        .collect();
    let cells: Vec<Vec<Cell>> = rows
        .iter()
        .map(|index| {
            let diagnostic = &project.diagnostics[*index];
            let object = match diagnostic.object {
                Some(key) => Cell::Ref(project.describe(key).unwrap_or_default(), key),
                None => Cell::Muted("Project".into()),
            };
            let location = match (&diagnostic.source_file, &diagnostic.arxml_path) {
                (Some(file), Some(path)) => Cell::Muted(format!("{file} · {path}")),
                (Some(file), None) => Cell::Muted(file.clone()),
                _ => Cell::Empty,
            };
            vec![
                Cell::Severity(
                    diagnostic.severity.label().into(),
                    Tone::of_severity(diagnostic.severity),
                ),
                Cell::Mono(diagnostic.code.clone()),
                object,
                diagnostic.fix.map(Cell::Apply).unwrap_or(Cell::Empty),
                Cell::Text(diagnostic.message.clone()),
                location,
                diagnostic
                    .suggested_action
                    .clone()
                    .map(Cell::Muted)
                    .unwrap_or(Cell::Empty),
            ]
        })
        .collect();

    let changed = state.read(cx).delegate().rows != rows;
    state.update(cx, |state, cx| {
        state.delegate_mut().rows = rows;
        state.delegate_mut().cells = cells;
        state.delegate_mut().filter = filter;
        state.delegate_mut().built = Some(key);
        if changed {
            state.refresh(cx);
        }
    });
}

#[allow(refining_impl_trait)]
impl TableDelegate for ProblemDelegate {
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
        let painter = Painter {
            input: None,
            tag: "problems".to_string(),
        };
        painter.draw(cell, row_ix, col_ix, cx)
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, _: &App) -> String {
        self.cells
            .get(row_ix)
            .and_then(|row| row.get(col_ix))
            .map(Cell::text)
            .unwrap_or_default()
    }

    fn render_empty(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> AnyElement {
        if self.filter.is_some() {
            style::empty_state(
                "No problems of this severity",
                "Clear the filter to see every entry.",
                None,
            )
        } else {
            style::empty_state(
                "No problems reported",
                "Run Validate to check the interface model.",
                None,
            )
        }
    }
}

// ---------------------------------------------------------------------------
// Generation report
// ---------------------------------------------------------------------------

fn report_columns() -> Vec<Column> {
    vec![
        Column::new("severity", "Severity")
            .width(px(104.))
            .min_width(px(90.))
            .resizable(false)
            .fixed_left(),
        Column::new("outcome", "Outcome")
            .width(px(112.))
            .min_width(px(90.))
            .resizable(false),
        Column::new("code", "Code")
            .width(px(96.))
            .min_width(px(80.))
            .resizable(false),
        Column::new("object", "Object")
            .width(px(210.))
            .min_width(px(130.)),
        // The button sits before the prose, not after it: at the narrow end of the
        // supported window the prose columns scroll away, and a fix you cannot
        // reach is not one click.
        Column::new("apply", "Apply")
            .width(px(104.))
            .min_width(px(88.))
            .resizable(false),
        Column::new("why", "Why")
            .width(px(460.))
            .min_width(px(200.)),
        Column::new("action", "Suggested action")
            .width(px(300.))
            .min_width(px(130.)),
    ]
}

pub struct ReportDelegate {
    pub cells: Vec<Vec<Cell>>,
    pub columns: Vec<Column>,
    /// Jump target per row, empty when the line is about the rules themselves.
    pub keys: Vec<Option<Key>>,
    /// Identity of the report these rows show, so a repaint leaves it alone.
    /// The model revision is part of it because the stamp only resolves to
    /// whole seconds: two regenerations inside one second are different reports.
    pub built: Option<(String, bool, Option<Severity>, u64)>,
    /// Keeps the two report tables' element ids apart; both are on screen in
    /// turn, and a shared id cannot be clicked without a scope.
    pub tag: &'static str,
}

pub fn report_state(
    window: &mut Window,
    tag: &'static str,
    cx: &mut App,
) -> Entity<TableState<ReportDelegate>> {
    let delegate = ReportDelegate {
        cells: vec![],
        columns: report_columns(),
        keys: vec![],
        built: None,
        tag,
    };
    cx.new(|cx| TableState::new(delegate, window, cx).row_selectable(true))
}

pub fn report_key(state: &TableState<ReportDelegate>, row: usize) -> Option<Key> {
    state.delegate().keys.get(row).copied().flatten()
}

/// The table as tab-separated text with its column titles first, so a pasted
/// report line still says which column it came from.
pub fn table_text(columns: &[Column], cells: &[Vec<Cell>]) -> String {
    let mut lines: Vec<String> = vec![
        columns
            .iter()
            .map(|column| column.name.to_string())
            .collect::<Vec<_>>()
            .join("\t"),
    ];
    lines.extend(
        cells
            .iter()
            .map(|row| row.iter().map(Cell::text).collect::<Vec<_>>().join("\t")),
    );
    lines.join("\n")
}

pub fn refresh_report(
    state: &Entity<TableState<ReportDelegate>>,
    project: &Project,
    stamp: Option<(&str, bool)>,
    level: Option<Severity>,
    lines: &[model::ReportLine],
    cx: &mut App,
) {
    let built = stamp.map(|(stamp, applied)| (stamp.to_string(), applied, level, project.revision));
    if state.read(cx).delegate().built == built {
        return;
    }
    let shown: Vec<&model::ReportLine> = lines
        .iter()
        .filter(|line| level.is_none_or(|want| line.severity() == want))
        .collect();
    let keys: Vec<Option<Key>> = shown.iter().map(|line| line.object).collect();
    let cells: Vec<Vec<Cell>> = shown
        .iter()
        .map(|line| {
            let object = match line.object {
                Some(key) => Cell::Ref(project.describe(key).unwrap_or_default(), key),
                None => Cell::Muted(line.subject.clone()),
            };
            vec![
                Cell::Severity(
                    line.severity().label().into(),
                    Tone::of_severity(line.severity()),
                ),
                Cell::Pill(line.kind.label().into(), Tone::of_issue(line.issue())),
                Cell::Mono(line.code.clone()),
                object,
                line.fix.map(Cell::Apply).unwrap_or(Cell::Empty),
                // The object column already names the subject, so a line that has
                // one only needs its reason here.
                Cell::Text(if line.object.is_some() {
                    line.reason.clone()
                } else {
                    format!("{} — {}", line.subject, line.reason)
                }),
                line.action.clone().map(Cell::Muted).unwrap_or(Cell::Empty),
            ]
        })
        .collect();

    state.update(cx, |state, cx| {
        state.delegate_mut().cells = cells;
        state.delegate_mut().keys = keys;
        state.delegate_mut().built = built;
        state.refresh(cx);
    });
}

#[allow(refining_impl_trait)]
impl TableDelegate for ReportDelegate {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.cells.len()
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
        // The reason and the suggested action are read, not scanned, so the two
        // prose columns keep their full text available while the column is
        // narrower than the sentence.
        let prose = match &cell {
            Cell::Text(text) | Cell::Muted(text) if !text.is_empty() => Some(text.clone()),
            _ => None,
        };
        let painter = Painter {
            input: None,
            tag: self.tag.to_string(),
        };
        let painted = painter.draw(cell, row_ix, col_ix, cx);
        prose_tooltip(
            prose,
            format!("{}-tip-{row_ix}-{col_ix}", self.tag),
            painted,
        )
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, _: &App) -> String {
        self.cells
            .get(row_ix)
            .and_then(|row| row.get(col_ix))
            .map(Cell::text)
            .unwrap_or_default()
    }

    fn render_empty(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> AnyElement {
        style::empty_state(
            "No generation report yet",
            "Run Generate interfaces, or Preview Changes on the Mapping Rules page.",
            None,
        )
    }
}
