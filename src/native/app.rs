//! Native canvat workbench window.
//!
//! The three-pane workbench shell: object tables, inspector properties, report
//! tabs, menus, palette, native file dialogs, drag/drop, close confirmation and
//! background generate/validate tasks.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

#[cfg(test)]
use canvat::OverlayKind;
use canvat::{
    Align, App, Backdrop, BarOrientation, BarStyle, ClosedLayer, Color, CommandItem,
    CommandPaletteState, ConfirmDialog, Context, ControlStyle, CursorShape, Event, Key, LayerId,
    LayerStack, Line, ListEvent, ListState, MarkdownDocument, MenuBarOutcome, MenuBarState,
    MenuItem, MenuOutcome, MenuState, MouseButton, MouseEvent, MouseKind, OverlayPolicy,
    OverlayRoute, OverlaySpec, PaletteOutcome, PointerShape, PopupPlacement, PopupStyle,
    ProgressState, Rect, RepaintHandle, ScrollAreaState, SelectPopupLayout, SplitEvent,
    SplitLayout, SplitState, Style, TableColumn, TableEvent, TableHit, TableState, TableStyle,
    TabsState, TextInputOptions, TextInputState, TooltipState, View, WHEEL_STEP, text_width,
};
#[cfg(windows)]
use canvat::{FileDialogFilter, OpenFileDialog, SaveFileDialog};

use crate::model::{Key as ObjectKey, Kind, PduKind, Project, SchemaVersion, Stage};
use crate::native::editors::{self, FormPurpose};
use crate::native::form::{FormAction, FormModal};
use crate::native::pages::{ALL_PAGES, Page};
use crate::native::session::{BridgeReport, Session};
use crate::native::tables::{self, RowTarget, TableData, TableRow, Tone};
use crate::native::theme::{
    self, UiTheme, dialog_style, menu_bar_style, palette, popup_style, scrollbar_style,
    split_style, table_style, tooltip_style,
};
use crate::supplier_diff::{SupplierDiff, SupplierDiffStatus};

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

const DEFAULT_W: u16 = 140;
const DEFAULT_H: u16 = 40;
const MIN_W: u16 = 96;
const MIN_H: u16 = 28;

fn st(fg: Color) -> Style {
    Style::new().fg(fg)
}

// ---------------------------------------------------------------------------
// Focus and commands
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    MenuBar,
    Pages,
    Filter,
    Table,
    ReportTabs,
    Palette,
    Modal,
}

const BASE_FOCUS: [Focus; 4] = [Focus::Pages, Focus::Filter, Focus::Table, Focus::ReportTabs];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    LoadSample,
    OpenProject,
    SaveProject,
    Import,
    Append,
    Generate,
    Validate,
    ExportInterface,
    ExportMatrix,
    ExportDomains,
    ExportSystem,
    ExportPreBuild,
    BridgeProbe,
    BridgeReadModel,
    BridgePreview,
    BridgeApply,
    ExportScoped,
    ExportCsv,
    ExportDbc,
    ExportFibex,
    ExportEcus,
    ExportEcuDbc,
    ExportTraceability,
    CompareSupplier,
    CompareProject,
    CompareInterface,
    CompareSwc,
    SetBaseline,
    NewObject,
    EditSelected,
    DeleteSelected,
    RenameSelected,
    Description,
    Undo,
    Redo,
    Help,
    Theme(UiTheme),
    Quit,
    Page(Page),
    Object(ObjectKey),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScopeDirection {
    Either,
    Sent,
    Received,
}

#[derive(Clone, Copy, Debug, Default)]
struct Scope {
    network: Option<u32>,
    ecu: Option<u32>,
    direction: ScopeDirection,
}

impl Default for ScopeDirection {
    fn default() -> Self {
        Self::Either
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ContextAction {
    Noop,
    Edit,
    Rename,
    Delete,
    CopyName,
    Description,
    ExportCsv,
    Generate,
    Validate,
    ShowObject(ObjectKey),
    FilterNetwork(u32, u8),
    FilterEcu(u32, ScopeDirection, u8),
    ShowFiltered(Page, String),
    Visualize(u32, bool),
    ClearScope,
    EditRules,
    RuleOption(String, String),
    NewObject(Kind),
    OpenForm(FormPurpose),
    EditSocket(Option<u32>),
    EditBundle(Option<u32>),
    EditSomeIp(Option<u32>),
    EditGateway(Option<u32>),
    RenameRoutingGroup(String),
    DeleteRoutingGroup(String),
    ExportNetworkDbc(u32),
    ExportNetworkFibex(u32),
    ExportEcuExtract(u32),
    ExportEcuDbc(u32),
    ExportEcus,
    ExportScoped,
    OpenDbcPick,
    OpenFibexPick,
    SetBaseline,
    ExportTraceability,
    CompareSupplier,
    CompareInterface,
    CompareSwc,
    ConfirmTypes,
    ClearTypeConfirmation(String),
    MergeUnit(u32),
}

struct ModalState {
    purpose: FormPurpose,
    form: FormModal,
}

struct ModalPopup {
    layer: LayerId,
    field: usize,
    layout: SelectPopupLayout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragCapture {
    Table,
    Inspector,
}

#[derive(Clone, Debug)]
enum PendingDelete {
    Key(ObjectKey),
    Target(RowTarget),
}

struct DiffState {
    report: SupplierDiff,
    paths: Vec<PathBuf>,
    selected: HashSet<String>,
    table: TableState,
}

fn diff_columns() -> Vec<TableColumn> {
    vec![
        TableColumn::new("选", 4)
            .align(Align::Center)
            .sortable(false)
            .resizable(false),
        TableColumn::new("状态", 8).sortable(false).resizable(false),
        TableColumn::new("种类", 12)
            .sortable(false)
            .resizable(false),
        TableColumn::new("名称", 24)
            .sortable(false)
            .resizable(false),
        TableColumn::new("变更", 60)
            .sortable(false)
            .resizable(false),
    ]
}

fn diff_key(kind: &str, name: &str) -> String {
    format!("{kind}\u{0}{name}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TaskKind {
    Generate,
    Validate,
}

enum TaskMessage {
    Project {
        before: Project,
        after: Project,
        message: String,
    },
    Bridge {
        report: BridgeReport,
        message: String,
    },
    BridgePreview {
        report: BridgeReport,
        message: String,
        summary: crate::bridge::sync::PreviewSummary,
        arxml: PathBuf,
        model: PathBuf,
    },
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Splits {
    left: SplitState,
    right: SplitState,
    bottom: SplitState,
}

impl Splits {
    fn new() -> Self {
        Self {
            left: SplitState::horizontal(25)
                .min_size(16)
                .max_size(40)
                .min_other(44)
                .overlay_divider(true)
                .resize_grip(true),
            right: SplitState::horizontal_end(42)
                .min_size(24)
                .max_size(64)
                .min_other(20)
                .overlay_divider(true)
                .resize_grip(true),
            bottom: SplitState::vertical_end(9)
                .min_size(4)
                .max_size(24)
                .min_other(8)
                .overlay_divider(true)
                .resize_grip(true),
        }
    }

    fn dragging(&self) -> bool {
        self.left.is_dragging() || self.right.is_dragging() || self.bottom.is_dragging()
    }
}

#[derive(Clone, Copy, Default)]
struct BaseLayout {
    menu: Rect,
    toolbar: Rect,
    filter: Rect,
    progress: Rect,
    body: Rect,
    left_split: SplitLayout,
    right_split: SplitLayout,
    bottom_split: SplitLayout,
    left: Rect,
    pages: Rect,
    table: Rect,
    inspector: Rect,
    report: Rect,
    report_tabs: Rect,
    report_body: Rect,
    footer: Rect,
    status: Rect,
}

fn base_layout(w: u16, h: u16, splits: &Splits) -> BaseLayout {
    let top = 2u16;
    let status_y = h.saturating_sub(1);
    let footer_y = h.saturating_sub(2);
    let content_h = h.saturating_sub(4);
    let filter_w = 44u16.min(w.saturating_sub(40)).max(16);
    let body = Rect::new(0, top, w, content_h);
    let left_split = splits.left.layout(body);
    let bottom_split = splits.bottom.layout(left_split.second);
    let right_split = splits.right.layout(bottom_split.first);
    let left = left_split.first;
    let report = bottom_split.second;
    BaseLayout {
        menu: Rect::new(0, 0, w, 1),
        toolbar: Rect::new(0, 1, w, 1),
        filter: Rect::new(7, 1, filter_w, 1),
        progress: Rect::new(w.saturating_sub(26), 1, 18, 1),
        body,
        left_split,
        right_split,
        bottom_split,
        left,
        pages: Rect::new(
            left.x.saturating_add(1),
            left.y.saturating_add(2),
            left.w.saturating_sub(2),
            left.h.saturating_sub(3),
        ),
        table: right_split.first,
        inspector: right_split.second,
        report,
        report_tabs: Rect::new(
            report.x.saturating_add(2),
            report.y,
            report.w.saturating_sub(4),
            1,
        ),
        report_body: Rect::new(
            report.x.saturating_add(2),
            report.y.saturating_add(2),
            report.w.saturating_sub(4),
            report.h.saturating_sub(3),
        ),
        footer: Rect::new(0, footer_y, w, 1),
        status: Rect::new(0, status_y, w, 1),
    }
}

fn palette_layout(rect: Rect) -> (Rect, Rect) {
    let input = Rect::new(rect.x + 2, rect.y + 2, rect.w.saturating_sub(4), 1);
    let list = Rect::new(
        rect.x + 1,
        rect.y + 4,
        rect.w.saturating_sub(2),
        rect.h.saturating_sub(5),
    );
    (input, list)
}

// ---------------------------------------------------------------------------
// Native application
// ---------------------------------------------------------------------------

pub struct NativeApp {
    session: Session,
    page: Page,
    pages: ListState,
    filter_input: TextInputState,
    table: TableState,
    data: TableData,
    display: Vec<usize>,
    report_tabs: TabsState,
    focus: Focus,
    layers: LayerStack<Focus>,
    menu_bar: MenuBarState,
    menu_open: Option<(LayerId, usize, MenuState)>,
    menu_trigger: Option<Rect>,
    menu_drag_in: bool,
    context_menu: MenuState,
    context_layer: Option<LayerId>,
    palette: CommandPaletteState,
    palette_commands: Vec<Command>,
    palette_layer: Option<LayerId>,
    confirm_layer: Option<LayerId>,
    confirm_dialog: Option<ConfirmDialog>,
    modal: Option<ModalState>,
    modal_layer: Option<LayerId>,
    modal_popup: Option<ModalPopup>,
    diff: Option<DiffState>,
    diff_layer: Option<LayerId>,
    context_actions: Vec<ContextAction>,
    splits: Splits,
    tooltip: TooltipState,
    inspector_links: Vec<(Rect, ObjectKey)>,
    inspector_hover: Option<ObjectKey>,
    inspector_scroll: ScrollAreaState,
    inspector_scroll_key: Option<ObjectKey>,
    dialog: Option<ConfirmDialog>,
    dialog_layer: Option<LayerId>,
    pending_delete: Option<PendingDelete>,
    scope: Scope,
    ticks: u64,
    wake: Option<RepaintHandle>,
    task_rx: Option<Receiver<TaskMessage>>,
    task_running: bool,
    task_progress: ProgressState,
    last_action: String,
    last_title: String,
    project_path: Option<PathBuf>,
    last_autosave: Instant,
    diff_reference: Option<Project>,
    diff_reference_name: String,
    bridge_preview: Option<(crate::bridge::sync::PreviewSummary, PathBuf, PathBuf)>,
}

impl NativeApp {
    pub fn new() -> Self {
        let session = Session::new();
        let mut pages = ListState::new(ALL_PAGES.len());
        pages.select(0);
        let data = tables::build(session.project(), Page::Overview);
        let mut table = TableState::new(table_columns(&data));
        table.set_row_count(data.rows.len());
        table.set_fixed_columns(1);
        let display = (0..data.rows.len()).collect::<Vec<_>>();

        let mut context_menu = MenuState::new(vec![
            MenuItem::action("查看对象属性").hint("Enter"),
            MenuItem::action("复制名称"),
            MenuItem::separator(),
            MenuItem::action("导出当前表为 CSV…"),
            MenuItem::action("生成接口"),
            MenuItem::action("校验模型"),
        ]);
        context_menu.close();

        let (palette, palette_commands) = build_palette(session.project());
        let mut app = Self {
            session,
            page: Page::Overview,
            pages,
            filter_input: TextInputState::new(),
            table,
            data,
            display,
            report_tabs: TabsState::new(["报告", "校验", "导出"]),
            focus: Focus::Table,
            layers: LayerStack::new(),
            menu_bar: MenuBarState::new(["工程", "导入", "导出", "视图", "帮助"]),
            menu_open: None,
            menu_trigger: None,
            menu_drag_in: false,
            context_menu,
            context_layer: None,
            palette,
            palette_commands,
            palette_layer: None,
            confirm_layer: None,
            confirm_dialog: None,
            modal: None,
            modal_layer: None,
            modal_popup: None,
            diff: None,
            diff_layer: None,
            context_actions: Vec::new(),
            splits: Splits::new(),
            tooltip: TooltipState::new()
                .delay_ticks(0)
                .max_width(56)
                .max_lines(4)
                .gap(1),
            inspector_links: Vec::new(),
            inspector_hover: None,
            inspector_scroll: ScrollAreaState::new(),
            inspector_scroll_key: None,
            dialog: None,
            dialog_layer: None,
            pending_delete: None,
            scope: Scope::default(),
            ticks: 0,
            wake: None,
            task_rx: None,
            task_running: false,
            task_progress: ProgressState::new(100.0),
            last_action: "就绪：加载示例、打开工程或导入矩阵".into(),
            last_title: String::new(),
            project_path: None,
            last_autosave: Instant::now(),
            diff_reference: None,
            diff_reference_name: String::new(),
            bridge_preview: None,
        };
        app.apply_focus();
        if !app.display.is_empty() {
            app.table.select_row(0);
        }
        app
    }

    fn apply_focus(&mut self) {
        self.report_tabs
            .set_focused(self.focus == Focus::ReportTabs);
        self.filter_input.set_focused(self.focus == Focus::Filter);
    }

    fn set_focus(&mut self, focus: Focus) {
        if self.focus != focus {
            self.focus = focus;
            self.apply_focus();
        }
    }

    fn sync_title(&mut self, ctx: &mut Context) {
        let snapshot = self.session.snapshot();
        let marker = if snapshot.dirty { " *" } else { "" };
        let title = format!("Roxy ARXML — {}{} — 通信矩阵工作台", snapshot.name, marker);
        if title != self.last_title {
            self.last_title = title.clone();
            ctx.set_title(title);
        }
    }

    // -----------------------------------------------------------------------
    // Table model and selection
    // -----------------------------------------------------------------------

    fn selected_row(&self) -> Option<&TableRow> {
        let row = self.table.selected_row()?;
        let master = *self.display.get(row)?;
        self.data.rows.get(master)
    }

    fn selected_key(&self) -> Option<ObjectKey> {
        self.selected_row().and_then(|row| row.key)
    }

    fn reload_table(&mut self) {
        let previous_key = self.selected_key();
        let data = if self.page == Page::Integration {
            tables::integration(self.session.project(), self.session.bridge_report())
        } else if self.page == Page::DiffView {
            if let Some(reference) = &self.diff_reference {
                tables::project_diff(reference, self.session.project(), &self.diff_reference_name).0
            } else {
                tables::build(self.session.project(), self.page)
            }
        } else {
            tables::build(self.session.project(), self.page)
        };
        let content_widths = tables::content_widths(&data);
        self.table.set_columns(table_columns(&data));
        self.table.set_column_content_widths(content_widths);
        self.table.auto_fit_columns();
        self.data = data;
        self.rebuild_display();
        if let Some(key) = previous_key
            && let Some(row) = self
                .display
                .iter()
                .position(|&index| self.data.rows.get(index).and_then(|row| row.key) == Some(key))
        {
            self.table.select_row(row);
            return;
        }
        if self.display.is_empty() {
            self.table.clear_selection();
        } else {
            self.table.select_row(0);
        }
    }

    fn rebuild_display(&mut self) {
        let query = self.filter_input.text().trim().to_lowercase();
        let scope = self.scope;
        let mut display: Vec<usize> = self
            .data
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                tables::row_matches(row, &query) && row_in_scope(self.session.project(), row, scope)
            })
            .map(|(index, _)| index)
            .collect();
        if let Some(sort) = self.table.sort() {
            let rows = &self.data.rows;
            display.sort_by(|&a, &b| {
                let left = rows.get(a).and_then(|row| row.cells.get(sort.col));
                let right = rows.get(b).and_then(|row| row.cells.get(sort.col));
                let left = left.map(|cell| cell.text.as_str()).unwrap_or("");
                let right = right.map(|cell| cell.text.as_str()).unwrap_or("");
                let order = match (left.parse::<f64>(), right.parse::<f64>()) {
                    (Ok(a), Ok(b)) => a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal),
                    _ => left.to_lowercase().cmp(&right.to_lowercase()),
                };
                if sort.ascending {
                    order
                } else {
                    order.reverse()
                }
            });
        }
        self.display = display;
        let len = self.display.len();
        self.table.set_row_count(len);
        match self.table.selected_row() {
            Some(row) if row >= len => {
                if len == 0 {
                    self.table.clear_selection();
                } else {
                    self.table.select_row(len - 1);
                }
            }
            None if len > 0 => {
                self.table.select_row(0);
            }
            _ => {}
        }
    }

    fn switch_page_index(&mut self, index: usize, ctx: &mut Context) {
        let Some(&page) = ALL_PAGES.get(index) else {
            return;
        };
        if self.page != page {
            self.page = page;
            self.pages.select(index);
            self.filter_input.set_text("");
            self.table.set_sort(None);
            self.table.clear_selection();
            self.reload_table();
            self.last_action = format!("页面：{}", page.title());
            self.sync_title(ctx);
        }
    }

    fn select_key(&mut self, key: ObjectKey) {
        if let Some(row) = self
            .display
            .iter()
            .position(|&index| self.data.rows.get(index).and_then(|row| row.key) == Some(key))
        {
            self.table.select_row(row);
        }
    }

    fn reload_and_select(&mut self, key: Option<ObjectKey>, ctx: &mut Context) {
        self.reload_table();
        if let Some(key) = key {
            self.select_key(key);
        }
        self.sync_title(ctx);
    }

    fn cycle_focus(&mut self, reverse: bool) {
        let idx = BASE_FOCUS
            .iter()
            .position(|&focus| focus == self.focus)
            .unwrap_or(0) as i32;
        let n = BASE_FOCUS.len() as i32;
        let next = (idx + if reverse { -1 } else { 1 }).rem_euclid(n) as usize;
        self.set_focus(BASE_FOCUS[next]);
    }

    // -----------------------------------------------------------------------
    // Menus, palette, context, confirm
    // -----------------------------------------------------------------------

    fn build_menu(&self, menu_idx: usize) -> MenuState {
        let snapshot = self.session.snapshot();
        let items = match menu_idx {
            0 => {
                let mut undo = MenuItem::action("撤销 Undo").hint("Ctrl+Z");
                if !snapshot.can_undo {
                    undo = undo.disabled();
                }
                let mut redo = MenuItem::action("重做 Redo").hint("Ctrl+Y");
                if !snapshot.can_redo {
                    redo = redo.disabled();
                }
                vec![
                    MenuItem::action("新建工程 New"),
                    MenuItem::action("打开工程… Open…").hint("Ctrl+O"),
                    MenuItem::action("保存工程 Save").hint("Ctrl+S"),
                    MenuItem::action("另存为… Save as…"),
                    MenuItem::separator(),
                    undo,
                    redo,
                    MenuItem::separator(),
                    MenuItem::action("加载示例 Load sample"),
                    MenuItem::action("命令面板… Command palette").hint("Ctrl+K"),
                    MenuItem::separator(),
                    MenuItem::action("退出 Exit").danger(),
                ]
            }
            1 => vec![
                MenuItem::action("导入 ARXML / DBC / FIBEX…"),
                MenuItem::action("追加 ARXML…"),
                MenuItem::action("对比供应商文件…"),
                MenuItem::separator(),
                MenuItem::action("生成接口 Generate").hint("Ctrl+G"),
                MenuItem::action("校验模型 Validate").hint("Ctrl+R"),
                MenuItem::separator(),
                MenuItem::action(format!(
                    "{}Schema: R21-11",
                    if snapshot.schema == SchemaVersion::R21_11 {
                        "● "
                    } else {
                        ""
                    }
                )),
                MenuItem::action(format!(
                    "{}Schema: R23-11",
                    if snapshot.schema == SchemaVersion::R23_11 {
                        "● "
                    } else {
                        ""
                    }
                )),
                MenuItem::action(format!(
                    "{}Schema: AUTOSAR 4.3.1",
                    if snapshot.schema == SchemaVersion::R4_3_1 {
                        "● "
                    } else {
                        ""
                    }
                )),
            ],
            2 => vec![
                MenuItem::action("导出接口 ARXML…").hint("Ctrl+E"),
                MenuItem::action("导出矩阵 ARXML…").hint("Ctrl+Shift+E"),
                MenuItem::action("按网络导出矩阵 ARXML…"),
                MenuItem::action("导出当前表 CSV…"),
                MenuItem::separator(),
                MenuItem::action("导出 DBC…"),
                MenuItem::action("导出 FIBEX…"),
                MenuItem::separator(),
                MenuItem::action("导出选中 ECU ARXML…"),
                MenuItem::action("按 ECU 导出 DBC…"),
                MenuItem::separator(),
                MenuItem::action("导出 ECU 范围…"),
                MenuItem::action("导出可追溯性 CSV…"),
                MenuItem::action("打开导出预览页"),
                MenuItem::action("导出数据字典 / SWC ARXML…"),
            ],
            3 => {
                let theme = theme::active_theme();
                vec![
                    MenuItem::action(format!(
                        "{}Roxy主题",
                        if theme == UiTheme::Roxy { "● " } else { "" }
                    )),
                    MenuItem::action(format!(
                        "{}Orange主题",
                        if theme == UiTheme::Orange { "● " } else { "" }
                    )),
                    MenuItem::action(format!(
                        "{}Dark主题",
                        if theme == UiTheme::Dark { "● " } else { "" }
                    )),
                    MenuItem::separator(),
                    MenuItem::action("切换主题 Toggle theme").hint("Ctrl+T"),
                ]
            }
            _ => vec![
                MenuItem::action("快捷键与帮助"),
                MenuItem::action("关于 Roxy ARXML"),
            ],
        };
        let mut menu = MenuState::new(items);
        menu.open();
        menu
    }

    fn open_top_menu(&mut self, idx: usize, bounds: Rect, restore: Focus, trigger: Option<Rect>) {
        if let Some((old_id, _, _)) = self.menu_open.take() {
            let _ = self.layers.close(old_id);
        }
        self.menu_trigger = None;
        self.menu_drag_in = false;
        let _ = self.menu_bar.open(idx);
        let menu_rect = Rect::new(0, 0, bounds.w, 1);
        let Some(anchor) = self.menu_bar.item_rect(menu_rect, idx) else {
            return;
        };
        let mut menu = self.build_menu(idx);
        // Opening a top menu should not pre-highlight its first row until the
        // pointer enters the dropdown or the keyboard moves the highlight.
        menu.clear_highlight();
        let rect = menu.layout(anchor, bounds, 42, 14, PopupPlacement::Below, 0);
        let layer = self.layers.open(
            bounds,
            OverlaySpec::popup(anchor, (rect.w, rect.h), PopupPlacement::Below),
            Some(restore),
        );
        self.menu_open = Some((layer, idx, menu));
        self.menu_trigger = trigger;
        self.focus = Focus::MenuBar;
        self.apply_focus();
    }

    fn open_context_menu(&mut self, anchor: Rect, bounds: Rect) {
        if let Some(old) = self.context_layer.take() {
            let _ = self.layers.close(old);
        }
        let (mut menu, actions) = self.build_context_menu();
        menu.open();
        menu.clear_highlight();
        let rect = menu.layout(anchor, bounds, 36, 18, PopupPlacement::Below, 0);
        let layer = self.layers.open(
            bounds,
            OverlaySpec::popup(anchor, (rect.w, rect.h), PopupPlacement::Below),
            Some(self.focus),
        );
        self.context_menu = menu;
        self.context_actions = actions;
        self.context_layer = Some(layer);
    }

    fn build_context_menu(&self) -> (MenuState, Vec<ContextAction>) {
        let project = self.session.project();
        let mut items: Vec<MenuItem> = Vec::new();
        let mut actions: Vec<ContextAction> = Vec::new();
        macro_rules! push {
            ($item:expr, $action:expr $(,)?) => {{
                items.push($item);
                actions.push($action);
            }};
        }
        let selected_key = self.selected_key();
        let selected_target = self.selected_row().and_then(|row| row.target.clone());
        let has_target = selected_target.is_some();
        if let Some(key) = selected_key {
            let editable = matches!(
                key.kind,
                Kind::Ecu
                    | Kind::Network
                    | Kind::Frame
                    | Kind::Pdu
                    | Kind::Signal
                    | Kind::SignalGroup
                    | Kind::Unit
                    | Kind::CompuMethod
                    | Kind::Interface
                    | Kind::DataElement
                    | Kind::DataType
                    | Kind::Rule
                    | Kind::DictionaryType
                    | Kind::DictionaryInterface
                    | Kind::DictionaryUnit
                    | Kind::SoftwareComponent
                    | Kind::SoftwarePort
            );
            if editable {
                push!(MenuItem::action("编辑").hint("Enter"), ContextAction::Edit);
            }
            if key.kind.is_matrix()
                || matches!(
                    key.kind,
                    Kind::DictionaryType
                        | Kind::DictionaryInterface
                        | Kind::DictionaryUnit
                        | Kind::SoftwareComponent
                        | Kind::SoftwarePort
                )
            {
                push!(MenuItem::action("重命名").hint("F2"), ContextAction::Rename,);
            }
            if key.kind != Kind::Rule {
                push!(
                    MenuItem::action("编辑说明 DESC").hint("Ctrl+D"),
                    ContextAction::Description,
                );
            }
            if let Some(name) = project.describe(key) {
                push!(MenuItem::action("复制名称"), ContextAction::CopyName,);
                let _ = name;
            }
            let mut nav: Vec<(MenuItem, ContextAction)> = vec![];
            match key.kind {
                Kind::Frame => {
                    if let Some(frame) = project.comm.frame(crate::model::FrameId(key.id)) {
                        if let Some(pdu) = project.comm.frame_pdu_id(frame.id)
                            && let Some(pdu) = project.comm.pdu(pdu)
                        {
                            nav.push((
                                MenuItem::action("打开 PDU").hint(pdu.name.clone()),
                                ContextAction::ShowObject(ObjectKey::new(Kind::Pdu, pdu.id.get())),
                            ));
                        }
                        nav.push((
                            MenuItem::action("在信号布局中打开").hint(frame.name.clone()),
                            ContextAction::Visualize(frame.id.get(), false),
                        ));
                        if frame.flexray.is_some() {
                            nav.push((
                                MenuItem::action("查看 FlexRay 槽位").hint(format!(
                                    "slot {}",
                                    frame.flexray.as_ref().map(|f| f.slot_id).unwrap_or(0)
                                )),
                                ContextAction::Visualize(frame.id.get(), true),
                            ));
                        }
                    }
                    if self.page != Page::Communication {
                        nav.push((
                            MenuItem::action("在通信矩阵中打开"),
                            ContextAction::ShowFiltered(
                                Page::Communication,
                                project.describe(key).unwrap_or_default(),
                            ),
                        ));
                    }
                }
                Kind::Pdu => {
                    if let Some(pdu) = project.comm.pdu(crate::model::PduId(key.id)) {
                        if let Some(frame) = project.comm.pdu_frame(pdu.id)
                            && let Some(frame) = project.comm.frame(frame)
                        {
                            nav.push((
                                MenuItem::action("打开帧").hint(frame.name.clone()),
                                ContextAction::ShowObject(ObjectKey::new(
                                    Kind::Frame,
                                    frame.id.get(),
                                )),
                            ));
                        }
                        if let Some(parent) = project.comm.pdu_container(pdu.id)
                            && let Some(parent) = project.comm.pdu(parent)
                        {
                            nav.push((
                                MenuItem::action("打开容器").hint(parent.name.clone()),
                                ContextAction::ShowObject(ObjectKey::new(
                                    Kind::Pdu,
                                    parent.id.get(),
                                )),
                            ));
                        }
                        if let Some(parent) = project.comm.multiplexed_parent(pdu.id)
                            && let Some(parent) = project.comm.pdu(parent)
                        {
                            nav.push((
                                MenuItem::action("打开多路复用 PDU").hint(parent.name.clone()),
                                ContextAction::ShowObject(ObjectKey::new(
                                    Kind::Pdu,
                                    parent.id.get(),
                                )),
                            ));
                        }
                        if let Some(parent) = project.comm.secured_parent(pdu.id)
                            && let Some(parent) = project.comm.pdu(parent)
                        {
                            nav.push((
                                MenuItem::action("打开安全 PDU").hint(parent.name.clone()),
                                ContextAction::ShowObject(ObjectKey::new(
                                    Kind::Pdu,
                                    parent.id.get(),
                                )),
                            ));
                        }
                        if let Some(payload) = project.comm.secured_payload(pdu.id)
                            && let Some(payload) = project.comm.pdu(payload)
                        {
                            nav.push((
                                MenuItem::action("打开载荷").hint(payload.name.clone()),
                                ContextAction::ShowObject(ObjectKey::new(
                                    Kind::Pdu,
                                    payload.id.get(),
                                )),
                            ));
                        }
                        let signal_pdu = if pdu.kind == PduKind::Signal {
                            Some(pdu)
                        } else if pdu.kind == PduKind::Secured
                            && !pdu
                                .secured
                                .as_ref()
                                .is_some_and(|s| s.use_as_cryptographic_ipdu)
                        {
                            project
                                .comm
                                .secured_payload(pdu.id)
                                .and_then(|id| project.comm.pdu(id))
                        } else {
                            None
                        };
                        if let Some(signal_pdu) = signal_pdu
                            && !project.comm.pdu_direct_signal_ids(signal_pdu.id).is_empty()
                        {
                            nav.push((
                                MenuItem::action("显示信号").hint(signal_pdu.name.clone()),
                                ContextAction::ShowFiltered(Page::Signals, signal_pdu.name.clone()),
                            ));
                        }
                    }
                }
                Kind::Signal => {
                    if let Some(pdu) = project.comm.signal_pdu_id(crate::model::IsignalId(key.id))
                        && let Some(pdu) = project.comm.pdu(pdu)
                    {
                        nav.push((
                            MenuItem::action("打开 PDU").hint(pdu.name.clone()),
                            ContextAction::ShowObject(ObjectKey::new(Kind::Pdu, pdu.id.get())),
                        ));
                    }
                    if let Some(element) =
                        project.model.elements.iter().find(|element| {
                            element.source_signal.map(|id| id.get()) == Some(key.id)
                        })
                    {
                        nav.push((
                            MenuItem::action("打开数据元素").hint(element.name.clone()),
                            ContextAction::ShowObject(ObjectKey::new(
                                Kind::DataElement,
                                element.id.get(),
                            )),
                        ));
                    }
                }
                Kind::Network => {
                    if let Some(network) = project.comm.network(crate::model::NetworkId(key.id)) {
                        nav.push((
                            MenuItem::action("显示此网络上的帧").hint(network.name.clone()),
                            ContextAction::FilterNetwork(network.id.get(), 0),
                        ));
                        nav.push((
                            MenuItem::action("显示此网络上的 PDU").hint(network.name.clone()),
                            ContextAction::FilterNetwork(network.id.get(), 1),
                        ));
                        nav.push((
                            MenuItem::action("显示此网络上的 ECU"),
                            ContextAction::ShowFiltered(Page::Ecus, network.name.clone()),
                        ));
                        if network.medium.eq_ignore_ascii_case("CAN") {
                            nav.push((
                                MenuItem::action("导出此网络 DBC…"),
                                ContextAction::ExportNetworkDbc(network.id.get()),
                            ));
                        }
                        if network.medium.eq_ignore_ascii_case("FlexRay") {
                            nav.push((
                                MenuItem::action("导出此网络 FIBEX…"),
                                ContextAction::ExportNetworkFibex(network.id.get()),
                            ));
                        }
                    }
                }
                Kind::Ecu => {
                    if let Some(ecu) = project.comm.ecu(crate::model::EcuId(key.id)) {
                        nav.push((
                            MenuItem::action("显示发送的帧").hint(ecu.name.clone()),
                            ContextAction::FilterEcu(ecu.id.get(), ScopeDirection::Sent, 0),
                        ));
                        nav.push((
                            MenuItem::action("显示接收的帧").hint(ecu.name.clone()),
                            ContextAction::FilterEcu(ecu.id.get(), ScopeDirection::Received, 0),
                        ));
                        nav.push((
                            MenuItem::action("显示发送的信号").hint(ecu.name.clone()),
                            ContextAction::FilterEcu(ecu.id.get(), ScopeDirection::Sent, 1),
                        ));
                        nav.push((
                            MenuItem::action("显示接收的信号").hint(ecu.name.clone()),
                            ContextAction::FilterEcu(ecu.id.get(), ScopeDirection::Received, 1),
                        ));
                        nav.push((
                            MenuItem::action("显示所属网络"),
                            ContextAction::ShowFiltered(Page::Networks, ecu.name.clone()),
                        ));
                        nav.push((
                            MenuItem::action("导出 ECU 抽取 ARXML…"),
                            ContextAction::ExportEcuExtract(ecu.id.get()),
                        ));
                        nav.push((
                            MenuItem::action("导出 ECU DBC…"),
                            ContextAction::ExportEcuDbc(ecu.id.get()),
                        ));
                    }
                }
                Kind::Interface => {
                    if let Some(iface) = project.model.interface(key.id) {
                        nav.push((
                            MenuItem::action("显示数据元素").hint(iface.name.clone()),
                            ContextAction::ShowFiltered(Page::Elements, iface.name.clone()),
                        ));
                    }
                }
                Kind::DataElement => {
                    if let Some(element) = project.model.element(key.id) {
                        if let Some(signal) = element.source_signal
                            && let Some(signal) = project.comm.signal(signal)
                        {
                            nav.push((
                                MenuItem::action("打开源信号").hint(signal.name.clone()),
                                ContextAction::ShowObject(ObjectKey::new(
                                    Kind::Signal,
                                    signal.id.get(),
                                )),
                            ));
                        }
                        if let Some(data_type) = element.data_type
                            && let Some(data_type) = project.model.data_type(data_type)
                        {
                            nav.push((
                                MenuItem::action("打开数据类型").hint(data_type.name.clone()),
                                ContextAction::ShowObject(ObjectKey::new(
                                    Kind::DataType,
                                    data_type.id.get(),
                                )),
                            ));
                        }
                        if let Some(iface) = project.model.interface(element.interface_id) {
                            nav.push((
                                MenuItem::action("打开接口").hint(iface.name.clone()),
                                ContextAction::ShowObject(ObjectKey::new(
                                    Kind::Interface,
                                    iface.id.get(),
                                )),
                            ));
                        }
                    }
                }
                Kind::DataType => {
                    if let Some(data_type) = project.model.data_type(key.id) {
                        nav.push((
                            MenuItem::action("显示使用它的数据元素").hint(data_type.name.clone()),
                            ContextAction::ShowFiltered(Page::Elements, data_type.name.clone()),
                        ));
                    }
                }
                Kind::Unit => {
                    if let Some(unit) = project
                        .comm
                        .units
                        .iter()
                        .find(|unit| unit.id.get() == key.id)
                    {
                        nav.push((
                            MenuItem::action("显示使用此单位的信号")
                                .hint(unit.display_name.clone()),
                            ContextAction::ShowFiltered(Page::Signals, unit.display_name.clone()),
                        ));
                    }
                }
                Kind::BaseType => {
                    if let Some(base) = project
                        .comm
                        .base_types
                        .iter()
                        .find(|base| base.id.get() == key.id)
                    {
                        nav.push((
                            MenuItem::action("显示使用此类型的信号").hint(base.name.clone()),
                            ContextAction::ShowFiltered(Page::Signals, base.name.clone()),
                        ));
                    }
                }
                _ => {}
            }
            if key.kind == Kind::Unit {
                nav.push((
                    MenuItem::action("合并到其他单位…"),
                    ContextAction::MergeUnit(key.id),
                ));
            }
            if key.kind == Kind::DataType {
                nav.push((
                    MenuItem::action("清除人工确认"),
                    ContextAction::ClearTypeConfirmation(project.describe(key).unwrap_or_default()),
                ));
            }
            for (index, (item, action)) in nav.into_iter().enumerate() {
                if index == 0 {
                    push!(MenuItem::separator(), ContextAction::Noop);
                }
                push!(item, action);
            }
            if matches!(
                key.kind,
                Kind::Ecu
                    | Kind::Network
                    | Kind::Frame
                    | Kind::Pdu
                    | Kind::Signal
                    | Kind::SignalGroup
                    | Kind::Unit
                    | Kind::CompuMethod
                    | Kind::DictionaryType
                    | Kind::DictionaryInterface
                    | Kind::DictionaryUnit
                    | Kind::SoftwareComponent
                    | Kind::SoftwarePort
            ) {
                push!(MenuItem::separator(), ContextAction::Noop);
                push!(MenuItem::action("删除").danger(), ContextAction::Delete);
            }
        } else if let Some(target) = selected_target {
            match target {
                RowTarget::Socket(id) => {
                    push!(
                        MenuItem::action("编辑套接字地址"),
                        ContextAction::EditSocket(Some(id))
                    );
                    push!(
                        MenuItem::action("删除套接字地址").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::Bundle(id) => {
                    push!(
                        MenuItem::action("编辑 SoAd 连接束"),
                        ContextAction::EditBundle(Some(id))
                    );
                    push!(
                        MenuItem::action("删除 SoAd 连接束").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::SomeIp(id) => {
                    push!(
                        MenuItem::action("编辑 SOME/IP 服务"),
                        ContextAction::EditSomeIp(Some(id))
                    );
                    push!(
                        MenuItem::action("删除 SOME/IP 服务").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::Gateway(id) => {
                    push!(
                        MenuItem::action("编辑网关路由"),
                        ContextAction::EditGateway(Some(id))
                    );
                    push!(
                        MenuItem::action("删除网关路由").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::RoutingGroup(name) => {
                    push!(
                        MenuItem::action("重命名路由组"),
                        ContextAction::RenameRoutingGroup(name.clone()),
                    );
                    push!(
                        MenuItem::action("删除路由组").danger(),
                        ContextAction::DeleteRoutingGroup(name),
                    );
                }
                RowTarget::RuleOption { section, option } => {
                    push!(
                        MenuItem::action(format!("应用：{option}")),
                        ContextAction::RuleOption(section, option),
                    );
                }
                RowTarget::Composition(id) => {
                    push!(
                        MenuItem::action("编辑组合"),
                        ContextAction::OpenForm(FormPurpose::Composition { id: Some(id) })
                    );
                    push!(
                        MenuItem::action("新建原型…"),
                        ContextAction::OpenForm(FormPurpose::Prototype {
                            composition: id,
                            id: None,
                        })
                    );
                    push!(
                        MenuItem::action("新建连接器…"),
                        ContextAction::OpenForm(FormPurpose::Connector {
                            composition: id,
                            id: None,
                        })
                    );
                    push!(MenuItem::action("删除组合").danger(), ContextAction::Delete);
                }
                RowTarget::Prototype(composition, id) => {
                    push!(
                        MenuItem::action("编辑原型"),
                        ContextAction::OpenForm(FormPurpose::Prototype {
                            composition,
                            id: Some(id),
                        })
                    );
                    push!(MenuItem::action("删除原型").danger(), ContextAction::Delete);
                }
                RowTarget::Connector(composition, id) => {
                    push!(
                        MenuItem::action("编辑连接器"),
                        ContextAction::OpenForm(FormPurpose::Connector {
                            composition,
                            id: Some(id),
                        })
                    );
                    push!(
                        MenuItem::action("删除连接器").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::Deployment(id) => {
                    push!(
                        MenuItem::action("编辑部署"),
                        ContextAction::OpenForm(FormPurpose::Deployment { id: Some(id) })
                    );
                    push!(MenuItem::action("删除部署").danger(), ContextAction::Delete);
                }
                RowTarget::Mapping(id) => {
                    push!(
                        MenuItem::action("编辑系统映射"),
                        ContextAction::OpenForm(FormPurpose::SystemMapping { id: Some(id) })
                    );
                    push!(
                        MenuItem::action("删除系统映射").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::Runnable(id) => {
                    push!(
                        MenuItem::action("编辑 Runnable"),
                        ContextAction::OpenForm(FormPurpose::Runnable { id: Some(id) })
                    );
                    push!(
                        MenuItem::action("新增 Event…"),
                        ContextAction::OpenForm(FormPurpose::RunnableEvent {
                            runnable: id,
                            id: None,
                        })
                    );
                    push!(
                        MenuItem::action("新增 DataAccess…"),
                        ContextAction::OpenForm(FormPurpose::DataAccess {
                            runnable: id,
                            id: None,
                        })
                    );
                    push!(
                        MenuItem::action("新增 ServerCall…"),
                        ContextAction::OpenForm(FormPurpose::ServerCall {
                            runnable: id,
                            id: None,
                        })
                    );
                    push!(
                        MenuItem::action("新增 ParameterAccess…"),
                        ContextAction::OpenForm(FormPurpose::ParameterAccess {
                            runnable: id,
                            id: None,
                        })
                    );
                    push!(
                        MenuItem::action("删除 Runnable").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::RunnableEvent(runnable, id) => {
                    push!(
                        MenuItem::action("编辑 Event"),
                        ContextAction::OpenForm(FormPurpose::RunnableEvent {
                            runnable,
                            id: Some(id),
                        })
                    );
                    push!(
                        MenuItem::action("删除 Event").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::DataAccess(runnable, id) => {
                    push!(
                        MenuItem::action("编辑 DataAccess"),
                        ContextAction::OpenForm(FormPurpose::DataAccess {
                            runnable,
                            id: Some(id),
                        })
                    );
                    push!(
                        MenuItem::action("删除 DataAccess").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::ServerCall(runnable, id) => {
                    push!(
                        MenuItem::action("编辑 ServerCall"),
                        ContextAction::OpenForm(FormPurpose::ServerCall {
                            runnable,
                            id: Some(id),
                        })
                    );
                    push!(
                        MenuItem::action("删除 ServerCall").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::ParameterAccess(runnable, id) => {
                    push!(
                        MenuItem::action("编辑 ParameterAccess"),
                        ContextAction::OpenForm(FormPurpose::ParameterAccess {
                            runnable,
                            id: Some(id),
                        })
                    );
                    push!(
                        MenuItem::action("删除 ParameterAccess").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::PerInstanceMemory(id) => {
                    push!(
                        MenuItem::action("编辑 PerInstanceMemory"),
                        ContextAction::OpenForm(FormPurpose::PerInstanceMemory { id: Some(id) })
                    );
                    push!(
                        MenuItem::action("删除 PerInstanceMemory").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::InterRunnableVariable(id) => {
                    push!(
                        MenuItem::action("编辑 InterRunnableVariable"),
                        ContextAction::OpenForm(FormPurpose::InterRunnableVariable {
                            id: Some(id)
                        })
                    );
                    push!(
                        MenuItem::action("删除 InterRunnableVariable").danger(),
                        ContextAction::Delete
                    );
                }
                RowTarget::BswServiceNeed(id) => {
                    push!(
                        MenuItem::action("编辑 BSW Service Need"),
                        ContextAction::OpenForm(FormPurpose::BswServiceNeed { id: Some(id) })
                    );
                    push!(
                        MenuItem::action("删除 BSW Service Need").danger(),
                        ContextAction::Delete
                    );
                }
            }
        }
        if self.page == Page::Compositions {
            push!(
                MenuItem::action("新建组合…"),
                ContextAction::OpenForm(FormPurpose::Composition { id: None })
            );
        }
        if self.page == Page::SystemMappings {
            push!(
                MenuItem::action("新建系统映射…"),
                ContextAction::OpenForm(FormPurpose::SystemMapping { id: None })
            );
            push!(
                MenuItem::action("新建部署…"),
                ContextAction::OpenForm(FormPurpose::Deployment { id: None })
            );
        }
        if self.page == Page::InternalBehavior {
            push!(
                MenuItem::action("新建 Runnable…"),
                ContextAction::OpenForm(FormPurpose::Runnable { id: None })
            );
            push!(
                MenuItem::action("新建 PerInstanceMemory…"),
                ContextAction::OpenForm(FormPurpose::PerInstanceMemory { id: None })
            );
            push!(
                MenuItem::action("新建 InterRunnableVariable…"),
                ContextAction::OpenForm(FormPurpose::InterRunnableVariable { id: None })
            );
            push!(
                MenuItem::action("新建 BSW Service Need…"),
                ContextAction::OpenForm(FormPurpose::BswServiceNeed { id: None })
            );
        }
        if self.page == Page::Rules {
            push!(MenuItem::action("编辑规则…"), ContextAction::EditRules);
        }
        if self.page == Page::Types {
            let review = project
                .model
                .types
                .iter()
                .filter(|data_type| data_type.needs_review)
                .count();
            if review > 0 {
                push!(
                    MenuItem::action(format!("确认 {review} 个数据类型")),
                    ContextAction::ConfirmTypes,
                );
            }
        }
        if selected_key.is_none() && !has_target {
            match self.page {
                Page::Overview | Page::Export => {
                    push!(
                        MenuItem::action("按网络导出矩阵 ARXML…"),
                        ContextAction::ExportScoped,
                    );
                    push!(MenuItem::action("导出 DBC…"), ContextAction::OpenDbcPick);
                    push!(
                        MenuItem::action("导出 FIBEX…"),
                        ContextAction::OpenFibexPick
                    );
                    push!(
                        MenuItem::action("导出 ECU 范围…"),
                        ContextAction::ExportEcus
                    );
                    push!(
                        MenuItem::action("导出可追溯性 CSV…"),
                        ContextAction::ExportTraceability,
                    );
                    push!(
                        MenuItem::action("对比供应商文件…"),
                        ContextAction::CompareSupplier,
                    );
                    if self.page == Page::Export {
                        push!(MenuItem::action("设为基线"), ContextAction::SetBaseline,);
                        push!(
                            MenuItem::action("比较接口 ARXML…"),
                            ContextAction::CompareInterface,
                        );
                        push!(
                            MenuItem::action("检查 SWC 端口 ARXML…"),
                            ContextAction::CompareSwc,
                        );
                    }
                    if self.scope.network.is_some() || self.scope.ecu.is_some() {
                        push!(MenuItem::separator(), ContextAction::Noop);
                        push!(MenuItem::action("清除范围筛选"), ContextAction::ClearScope);
                    }
                    push!(MenuItem::separator(), ContextAction::Noop);
                }
                Page::Ethernet => {
                    push!(
                        MenuItem::action("新建套接字地址…"),
                        ContextAction::EditSocket(None),
                    );
                    push!(
                        MenuItem::action("新建 SoAd 连接束…"),
                        ContextAction::EditBundle(None),
                    );
                }
                Page::SomeIp => {
                    push!(
                        MenuItem::action("新建 SOME/IP 服务…"),
                        ContextAction::EditSomeIp(None),
                    );
                }
                Page::Gateways => {
                    push!(
                        MenuItem::action("新建网关路由…"),
                        ContextAction::EditGateway(None),
                    );
                }
                Page::Rules => {}
                page => {
                    if let Some(kind) = page.kind()
                        && matches!(
                            kind,
                            Kind::Ecu
                                | Kind::Network
                                | Kind::Frame
                                | Kind::Pdu
                                | Kind::Signal
                                | Kind::SignalGroup
                                | Kind::Unit
                                | Kind::CompuMethod
                                | Kind::DictionaryType
                                | Kind::DictionaryInterface
                                | Kind::DictionaryUnit
                                | Kind::SoftwareComponent
                                | Kind::SoftwarePort
                        )
                    {
                        push!(
                            MenuItem::action(format!("新建{}", kind_label(kind))),
                            ContextAction::NewObject(kind),
                        );
                    }
                }
            }
        }
        if !actions.is_empty() {
            push!(MenuItem::separator(), ContextAction::Noop);
        }
        push!(
            MenuItem::action("导出当前表 CSV…"),
            ContextAction::ExportCsv,
        );
        push!(MenuItem::action("生成接口"), ContextAction::Generate);
        push!(MenuItem::action("校验模型"), ContextAction::Validate);
        if self.scope.network.is_some() || self.scope.ecu.is_some() {
            push!(MenuItem::separator(), ContextAction::Noop);
            push!(MenuItem::action("清除范围筛选"), ContextAction::ClearScope);
        }
        let mut menu = MenuState::new(items);
        menu.close();
        (menu, actions)
    }

    fn open_palette(&mut self, ctx: &mut Context) {
        if self.palette_layer.is_some() {
            return;
        }
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        let w = ctx.width.clamp(50, 78);
        let h = ctx.height.clamp(11, 18);
        let restore = if self.focus == Focus::MenuBar {
            Focus::Table
        } else {
            self.focus
        };
        let layer = self.layers.open(
            bounds,
            OverlaySpec::modal((w, h)).policy(modal_policy().close_on_outside(true)),
            Some(restore),
        );
        self.palette_layer = Some(layer);
        self.set_focus(Focus::Palette);
        let (palette, commands) = build_palette(self.session.project());
        self.palette = palette;
        self.palette_commands = commands;
        self.palette.input_mut().set_text("");
        self.palette.input_mut().set_focused(true);
        self.palette.set_query("");
    }

    fn reveal_key(&mut self, key: ObjectKey, ctx: &mut Context) {
        let kind = key.kind;
        if let Some(target) = ALL_PAGES.iter().position(|page| page.kind() == Some(kind)) {
            self.filter_input.set_text("");
            self.scope = Scope::default();
            self.switch_page_index(target, ctx);
            self.select_key(key);
        }
    }

    fn open_confirm(&mut self, ctx: &mut Context) {
        if self.confirm_layer.is_some() {
            return;
        }
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        let dialog = ConfirmDialog::new(
            "未保存的更改 / Unsaved changes",
            "工程有未保存的修改，退出前要保存吗？\nSave changes before quitting?",
        )
        .buttons(["保存 Save", "放弃 Discard", "取消 Cancel"])
        .danger(1)
        .max_width(60);
        let (w, h) = dialog.size(bounds);
        let restore = if self.focus == Focus::MenuBar {
            Focus::Table
        } else {
            self.focus
        };
        let layer = self.layers.open(
            bounds,
            OverlaySpec::modal((w, h)).policy(modal_policy()),
            Some(restore),
        );
        self.confirm_dialog = Some(dialog);
        self.confirm_layer = Some(layer);
        self.set_focus(Focus::Modal);
    }

    fn update_table_tooltip(&mut self, layout: &BaseLayout, m: MouseEvent, ctx: &Context) {
        let table_layout = self.table.layout(layout.table);
        if let Some(TableHit::Cell { row, col }) = self.table.hit(&table_layout, m.x, m.y)
            && let Some(&master) = self.display.get(row)
            && let Some(data_row) = self.data.rows.get(master)
            && let Some(cell) = data_row.cells.get(col)
            && let Some(anchor) = self.table.cell_rect(&table_layout, row, col)
        {
            if let Some(text) = tables::cell_tooltip(cell, anchor.w) {
                let target = ((row as u64) << 24) ^ ((col as u64) << 8) ^ 0x5441_424c_45;
                self.tooltip.hover(target, anchor, text, ctx.ticks);
                return;
            }
        }
        self.tooltip.clear();
    }

    // -----------------------------------------------------------------------
    // Modal forms and editors
    // -----------------------------------------------------------------------

    fn open_form(&mut self, ctx: &mut Context, purpose: FormPurpose) {
        if self.modal.is_some() {
            return;
        }
        let Some(form) = editors::build(&purpose, self.session.project()) else {
            self.last_action = "该对象已不在模型中".into();
            return;
        };
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        let w = if ctx.width > 120 {
            116
        } else {
            ctx.width.saturating_sub(4).max(20)
        };
        let h = if ctx.height > 42 {
            38
        } else {
            ctx.height.saturating_sub(2).max(10)
        };
        let restore = if matches!(self.focus, Focus::MenuBar | Focus::Palette) {
            Focus::Table
        } else {
            self.focus
        };
        let layer = self.layers.open(
            bounds,
            OverlaySpec::modal((w, h)).policy(modal_policy()),
            Some(restore),
        );
        self.modal = Some(ModalState { purpose, form });
        self.modal_layer = Some(layer);
        self.modal_popup = None;
        self.set_focus(Focus::Modal);
    }

    fn close_modal(&mut self) {
        if let Some(popup) = self.modal_popup.as_ref().map(|popup| popup.layer)
            && let Some(closed) = self.layers.close(popup)
        {
            self.handle_closed(closed);
        }
        if let Some(layer) = self.modal_layer
            && let Some(closed) = self.layers.close(layer)
        {
            self.handle_closed(closed);
        }
    }

    fn open_modal_popup(&mut self, ctx: &Context, field_index: usize) {
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        let Some(modal_rect) = self
            .modal_layer
            .and_then(|id| self.layers.get(id))
            .map(|layer| layer.rect)
        else {
            return;
        };
        let Some(modal) = self.modal.as_mut() else {
            return;
        };
        let Some(anchor) = modal.form.field_input_rect(modal_rect, field_index) else {
            return;
        };
        let Some(layout) = modal.form.popup_layout(
            modal_rect,
            field_index,
            bounds,
            10,
            PopupPlacement::Below,
            0,
        ) else {
            return;
        };
        if let Some(old) = self.modal_popup.take()
            && let Some(closed) = self.layers.close(old.layer)
        {
            // Keep the field state; only the popup layer closes.
            self.modal_popup = None;
            self.handle_closed(closed);
            if let Some(modal) = self.modal.as_mut() {
                modal.form.close_popup();
            }
        }
        let layer = self.layers.open(
            bounds,
            OverlaySpec::popup(
                anchor,
                (layout.rect.w, layout.rect.h),
                PopupPlacement::Below,
            ),
            None,
        );
        self.modal_popup = Some(ModalPopup {
            layer,
            field: field_index,
            layout,
        });
    }

    fn submit_modal(&mut self, ctx: &mut Context) {
        let Some(modal) = self.modal.as_ref() else {
            return;
        };
        let purpose = modal.purpose.clone();
        match &purpose {
            FormPurpose::ExportScope => {
                let networks = modal.form.checked_ids("networks").unwrap_or_default();
                if networks.is_empty() {
                    if let Some(modal) = self.modal.as_mut() {
                        modal.form.set_error(Some("请至少选择一个网络。".into()));
                    }
                    return;
                }
                self.close_modal();
                self.action_export_scope(ctx, &networks);
                return;
            }
            FormPurpose::PickDbcNetwork | FormPurpose::PickFibexNetwork => {
                let Some(network) = modal.form.selected_id("network").flatten() else {
                    if let Some(modal) = self.modal.as_mut() {
                        modal.form.set_error(Some("请选择一个网络。".into()));
                    }
                    return;
                };
                self.close_modal();
                if purpose == FormPurpose::PickDbcNetwork {
                    self.action_export_dbc_network(ctx, Some(crate::model::NetworkId(network)));
                } else {
                    self.action_export_fibex_network(ctx, Some(crate::model::NetworkId(network)));
                }
                return;
            }
            FormPurpose::PickEcuDbc { .. } => {
                let Some(ecu) = modal.form.selected_id("ecu").flatten() else {
                    if let Some(modal) = self.modal.as_mut() {
                        modal.form.set_error(Some("请选择一个 ECU。".into()));
                    }
                    return;
                };
                let network = modal.form.selected_id("network").flatten();
                self.close_modal();
                self.action_export_ecu_dbc(ctx, ecu, network);
                return;
            }
            FormPurpose::BridgeApply { .. } => {
                let checked = modal.form.checked_ids("selected").unwrap_or_default();
                self.close_modal();
                self.apply_bridge_selection(ctx, checked);
                return;
            }
            FormPurpose::Info { .. } => {
                self.close_modal();
                return;
            }
            _ => {}
        }
        let result = editors::apply(&purpose, &modal.form, &mut self.session);
        match result {
            Ok(saved) => {
                self.close_modal();
                self.last_action = saved.message;
                self.reload_and_select(saved.select, ctx);
            }
            Err(error) => {
                if let Some(modal) = self.modal.as_mut() {
                    modal.form.set_error(Some(error.clone()));
                }
                self.last_action = format!("保存失败：{error}");
            }
        }
    }

    fn open_editor_for_key(&mut self, ctx: &mut Context, key: ObjectKey) {
        match key.kind {
            Kind::Ecu
            | Kind::Network
            | Kind::Frame
            | Kind::Pdu
            | Kind::Signal
            | Kind::SignalGroup => {
                self.open_form(
                    ctx,
                    FormPurpose::Matrix {
                        kind: key.kind,
                        id: Some(key.id),
                    },
                );
            }
            Kind::Unit => self.open_form(ctx, FormPurpose::Unit { id: Some(key.id) }),
            Kind::CompuMethod => self.open_form(ctx, FormPurpose::CompuMethod { id: Some(key.id) }),
            Kind::Interface => self.open_form(ctx, FormPurpose::Interface { id: key.id }),
            Kind::DataElement => self.open_form(ctx, FormPurpose::Element { id: key.id }),
            Kind::DataType => self.open_form(ctx, FormPurpose::DataType { id: key.id }),
            Kind::DictionaryType => self.open_form(
                ctx,
                FormPurpose::DictionaryType {
                    id: Some(crate::model::DictionaryTypeId(key.id)),
                },
            ),
            Kind::DictionaryInterface => self.open_form(
                ctx,
                FormPurpose::DictionaryInterface {
                    id: Some(crate::model::DictionaryInterfaceId(key.id)),
                },
            ),
            Kind::DictionaryUnit => self.open_form(
                ctx,
                FormPurpose::DictionaryUnit {
                    id: Some(crate::model::DictionaryUnitId(key.id)),
                },
            ),
            Kind::SoftwareComponent => self.open_form(
                ctx,
                FormPurpose::SoftwareComponent {
                    id: Some(crate::model::SwcComponentId(key.id)),
                },
            ),
            Kind::SoftwarePort => self.open_form(
                ctx,
                FormPurpose::SoftwarePort {
                    id: Some(crate::model::SwcPortId(key.id)),
                },
            ),
            Kind::Rule => self.open_form(ctx, FormPurpose::Rules),
            _ => {
                self.last_action = format!("{} 没有原生编辑器", kind_label(key.kind));
            }
        }
    }

    fn new_object_for_current_page(&mut self, ctx: &mut Context) {
        match self.page {
            Page::Ethernet => self.open_form(ctx, FormPurpose::Socket { id: None }),
            Page::SomeIp => self.open_form(ctx, FormPurpose::SomeIp { id: None }),
            Page::Gateways => self.open_form(ctx, FormPurpose::Gateway { id: None }),
            Page::Compositions => self.open_form(ctx, FormPurpose::Composition { id: None }),
            Page::SystemMappings => self.open_form(ctx, FormPurpose::SystemMapping { id: None }),
            Page::InternalBehavior => self.open_form(ctx, FormPurpose::Runnable { id: None }),
            Page::Rules => self.open_form(ctx, FormPurpose::Rules),
            page => match page.kind() {
                Some(Kind::Unit) => self.open_form(ctx, FormPurpose::Unit { id: None }),
                Some(Kind::CompuMethod) => {
                    self.open_form(ctx, FormPurpose::CompuMethod { id: None })
                }
                Some(Kind::DictionaryType) => {
                    self.open_form(ctx, FormPurpose::DictionaryType { id: None })
                }
                Some(Kind::DictionaryInterface) => {
                    self.open_form(ctx, FormPurpose::DictionaryInterface { id: None })
                }
                Some(Kind::DictionaryUnit) => {
                    self.open_form(ctx, FormPurpose::DictionaryUnit { id: None })
                }
                Some(Kind::SoftwareComponent) => {
                    self.open_form(ctx, FormPurpose::SoftwareComponent { id: None })
                }
                Some(Kind::SoftwarePort) => {
                    self.open_form(ctx, FormPurpose::SoftwarePort { id: None })
                }
                Some(
                    kind @ (Kind::Ecu
                    | Kind::Network
                    | Kind::Frame
                    | Kind::Pdu
                    | Kind::Signal
                    | Kind::SignalGroup),
                ) => {
                    self.open_form(ctx, FormPurpose::Matrix { kind, id: None });
                }
                Some(Kind::BaseType) => {
                    self.last_action = "基础类型由矩阵/系统目录提供，没有新建编辑器".into();
                }
                Some(kind) => {
                    self.last_action = format!("{} 由生成器创建，不能手动新建", kind_label(kind));
                }
                None => self.last_action = "当前页面不能新建对象".into(),
            },
        }
    }

    fn delete_selected(&mut self, ctx: &mut Context) {
        if self.dialog_layer.is_some() {
            return;
        }
        let target = self.selected_row().and_then(|row| row.target.clone());
        let pending = if let Some(target) = target {
            let project = self.session.project();
            let (label, name) = match &target {
                RowTarget::Socket(id) => (
                    "套接字地址",
                    project
                        .comm
                        .socket_address(*id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{id}")),
                ),
                RowTarget::Bundle(id) => (
                    "SoAd 连接束",
                    project
                        .comm
                        .soad_bundle(*id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{id}")),
                ),
                RowTarget::SomeIp(id) => (
                    "SOME/IP 服务",
                    project
                        .comm
                        .someip_services
                        .iter()
                        .find(|item| item.id.get() == *id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{id}")),
                ),
                RowTarget::Gateway(id) => (
                    "网关路由",
                    project
                        .comm
                        .gateway_routes
                        .iter()
                        .find(|item| item.id.get() == *id)
                        .map(|route| {
                            format!(
                                "{} → {}",
                                project
                                    .comm
                                    .pdu(route.source_pdu)
                                    .map(|pdu| pdu.name.clone())
                                    .unwrap_or_else(|| format!("#{}", route.source_pdu.get())),
                                project
                                    .comm
                                    .pdu(route.target_pdu)
                                    .map(|pdu| pdu.name.clone())
                                    .unwrap_or_else(|| format!("#{}", route.target_pdu.get()))
                            )
                        })
                        .unwrap_or_else(|| format!("#{id}")),
                ),
                RowTarget::RoutingGroup(name) => ("路由组", name.clone()),
                RowTarget::RuleOption { .. } => {
                    self.last_action = "规则选项不能删除".into();
                    return;
                }
                RowTarget::Composition(id) => (
                    "SWC 组合",
                    project
                        .domains
                        .software
                        .composition(*id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::Prototype(_, id) => (
                    "组合原型",
                    project
                        .domains
                        .software
                        .prototype(*id)
                        .map(|(_, item)| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::Connector(composition, id) => (
                    "组合连接器",
                    project
                        .domains
                        .software
                        .composition(*composition)
                        .and_then(|item| item.connector(*id))
                        .map(|item| item.name().to_string())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::Deployment(id) => (
                    "SWC 部署",
                    project
                        .domains
                        .software
                        .deployment(*id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::Mapping(id) => (
                    "系统映射",
                    project
                        .domains
                        .mapping
                        .mapping(*id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::Runnable(id) => (
                    "Runnable",
                    project
                        .domains
                        .behavior
                        .runnable(*id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::RunnableEvent(runnable, id) => (
                    "Runnable Event",
                    project
                        .domains
                        .behavior
                        .runnable(*runnable)
                        .and_then(|item| item.events.iter().find(|event| event.id == *id))
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::DataAccess(runnable, id) => (
                    "DataAccess",
                    project
                        .domains
                        .behavior
                        .runnable(*runnable)
                        .and_then(|item| item.data_accesses.iter().find(|access| access.id == *id))
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::ServerCall(runnable, id) => (
                    "ServerCall",
                    project
                        .domains
                        .behavior
                        .runnable(*runnable)
                        .and_then(|item| item.server_call_points.iter().find(|call| call.id == *id))
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::ParameterAccess(runnable, id) => (
                    "ParameterAccess",
                    project
                        .domains
                        .behavior
                        .runnable(*runnable)
                        .and_then(|item| {
                            item.parameter_accesses
                                .iter()
                                .find(|access| access.id == *id)
                        })
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::PerInstanceMemory(id) => (
                    "PerInstanceMemory",
                    project
                        .domains
                        .behavior
                        .per_instance_memory(*id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::InterRunnableVariable(id) => (
                    "InterRunnableVariable",
                    project
                        .domains
                        .behavior
                        .inter_runnable_variable(*id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
                RowTarget::BswServiceNeed(id) => (
                    "BSW Service Need",
                    project
                        .domains
                        .behavior
                        .bsw_service_need(*id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                ),
            };
            Some((
                format!(
                    "删除{label} {name}？其依赖对象也会一并删除，可用 Ctrl+Z 撤销。\nDelete {label} {name}? Dependencies are removed too and the change is undoable."
                ),
                PendingDelete::Target(target),
            ))
        } else if let Some(key) = self.selected_key() {
            if !matches!(
                key.kind,
                Kind::Unit
                    | Kind::CompuMethod
                    | Kind::Ecu
                    | Kind::Network
                    | Kind::Frame
                    | Kind::Pdu
                    | Kind::Signal
                    | Kind::SignalGroup
                    | Kind::DictionaryType
                    | Kind::DictionaryInterface
                    | Kind::DictionaryUnit
                    | Kind::SoftwareComponent
                    | Kind::SoftwarePort
            ) {
                self.last_action = "该对象不能删除".into();
                return;
            }
            let label = kind_label(key.kind);
            let name = self
                .session
                .project()
                .describe(key)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("#{}", key.id));
            Some((
                format!(
                    "删除{label} {name}？其依赖对象也会一并删除，可用 Ctrl+Z 撤销。\nDelete {label} {name}? Dependencies are removed too and the change is undoable."
                ),
                PendingDelete::Key(key),
            ))
        } else {
            None
        };
        let Some((message, pending)) = pending else {
            self.last_action = "先在表格中选中一个可删除的对象".into();
            return;
        };
        self.open_delete_confirm(ctx, message, pending);
    }

    fn open_delete_confirm(&mut self, ctx: &mut Context, message: String, pending: PendingDelete) {
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        let dialog = ConfirmDialog::new("确认删除 / Delete", message)
            .buttons(["取消 Cancel", "删除 Delete"])
            .danger(1)
            .max_width(58);
        let (w, h) = dialog.size(bounds);
        let restore = if matches!(self.focus, Focus::MenuBar | Focus::Palette) {
            Focus::Table
        } else {
            self.focus
        };
        let layer = self.layers.open(
            bounds,
            OverlaySpec::modal((w, h)).policy(modal_policy().close_on_outside(true)),
            Some(restore),
        );
        self.dialog = Some(dialog);
        self.dialog_layer = Some(layer);
        self.pending_delete = Some(pending);
        self.tooltip.clear();
        self.set_focus(Focus::Modal);
    }

    fn handle_dialog_outcome(
        &mut self,
        id: LayerId,
        outcome: canvat::DialogOutcome,
        ctx: &mut Context,
    ) {
        match outcome {
            canvat::DialogOutcome::Changed | canvat::DialogOutcome::Ignored => {}
            canvat::DialogOutcome::Dismissed => self.close_layer(id),
            canvat::DialogOutcome::Selected(index) => {
                self.close_layer(id);
                if index == 1
                    && let Some(pending) = self.pending_delete.take()
                {
                    self.delete_confirmed(ctx, pending);
                }
            }
        }
    }

    fn delete_confirmed(&mut self, ctx: &mut Context, pending: PendingDelete) {
        match pending {
            PendingDelete::Target(target) => match target {
                RowTarget::Socket(id) => {
                    self.session.delete_socket(id);
                    self.last_action = format!("已删除套接字地址 #{id}（可撤销）");
                }
                RowTarget::Bundle(id) => {
                    self.session.delete_bundle(id);
                    self.last_action = format!("已删除 SoAd 连接束 #{id}（可撤销）");
                }
                RowTarget::SomeIp(id) => {
                    self.session.delete_service(id);
                    self.last_action = format!("已删除 SOME/IP 服务 #{id}（可撤销）");
                }
                RowTarget::Gateway(id) => {
                    self.session.delete_gateway(id);
                    self.last_action = format!("已删除网关路由 #{id}（可撤销）");
                }
                RowTarget::RoutingGroup(name) => match self.session.delete_routing_group(&name) {
                    Ok(count) => {
                        self.last_action = format!("已删除路由组 {name}（{count} 条路由可撤销）")
                    }
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                RowTarget::RuleOption { .. } => self.last_action = "规则选项不能删除".into(),
                RowTarget::Composition(id) => match self.session.delete_composition(id) {
                    Ok(()) => self.last_action = "已删除 SWC 组合（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                RowTarget::Prototype(composition, id) => {
                    match self.session.delete_prototype(composition, id) {
                        Ok(removed) => {
                            self.last_action = format!("已删除原型及 {removed} 个连接器（可撤销）")
                        }
                        Err(error) => self.last_action = format!("删除失败：{error}"),
                    }
                }
                RowTarget::Connector(composition, id) => {
                    match self.session.delete_connector(composition, id) {
                        Ok(()) => self.last_action = "已删除连接器（可撤销）".into(),
                        Err(error) => self.last_action = format!("删除失败：{error}"),
                    }
                }
                RowTarget::Deployment(id) => match self.session.delete_deployment(id) {
                    Ok(()) => self.last_action = "已删除 SWC 部署（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                RowTarget::Mapping(id) => match self.session.delete_mapping(id) {
                    Ok(()) => self.last_action = "已删除系统映射（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                RowTarget::Runnable(id) => match self.session.delete_runnable(id) {
                    Ok(()) => self.last_action = "已删除 Runnable（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                RowTarget::RunnableEvent(runnable, id) => {
                    match self.session.delete_runnable_event(runnable, id) {
                        Ok(()) => self.last_action = "已删除 Event（可撤销）".into(),
                        Err(error) => self.last_action = format!("删除失败：{error}"),
                    }
                }
                RowTarget::DataAccess(runnable, id) => {
                    match self.session.delete_data_access(runnable, id) {
                        Ok(()) => self.last_action = "已删除 DataAccess（可撤销）".into(),
                        Err(error) => self.last_action = format!("删除失败：{error}"),
                    }
                }
                RowTarget::ServerCall(runnable, id) => {
                    match self.session.delete_server_call(runnable, id) {
                        Ok(()) => self.last_action = "已删除 ServerCall（可撤销）".into(),
                        Err(error) => self.last_action = format!("删除失败：{error}"),
                    }
                }
                RowTarget::ParameterAccess(runnable, id) => {
                    match self.session.delete_parameter_access(runnable, id) {
                        Ok(()) => self.last_action = "已删除 ParameterAccess（可撤销）".into(),
                        Err(error) => self.last_action = format!("删除失败：{error}"),
                    }
                }
                RowTarget::PerInstanceMemory(id) => {
                    match self.session.delete_per_instance_memory(id) {
                        Ok(()) => self.last_action = "已删除 PerInstanceMemory（可撤销）".into(),
                        Err(error) => self.last_action = format!("删除失败：{error}"),
                    }
                }
                RowTarget::InterRunnableVariable(id) => match self
                    .session
                    .delete_inter_runnable_variable(id)
                {
                    Ok(()) => self.last_action = "已删除 InterRunnableVariable（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                RowTarget::BswServiceNeed(id) => match self.session.delete_bsw_service_need(id) {
                    Ok(()) => self.last_action = "已删除 BSW Service Need（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
            },
            PendingDelete::Key(key) => match key.kind {
                Kind::Unit => match self.session.delete_unit(key.id) {
                    Ok(()) => self.last_action = "已删除单位（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                Kind::CompuMethod => match self.session.delete_compu_method(key.id) {
                    Ok(()) => self.last_action = "已删除计算方法（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                Kind::Ecu
                | Kind::Network
                | Kind::Frame
                | Kind::Pdu
                | Kind::Signal
                | Kind::SignalGroup => {
                    self.last_action = self.session.delete_object(key);
                }
                Kind::DictionaryType => match self
                    .session
                    .delete_dictionary_type(crate::model::DictionaryTypeId(key.id))
                {
                    Ok(()) => self.last_action = "已删除字典类型（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                Kind::DictionaryInterface => match self
                    .session
                    .delete_dictionary_interface(crate::model::DictionaryInterfaceId(key.id))
                {
                    Ok(()) => self.last_action = "已删除字典接口（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                Kind::DictionaryUnit => match self
                    .session
                    .delete_dictionary_unit(crate::model::DictionaryUnitId(key.id))
                {
                    Ok(()) => self.last_action = "已删除字典单位（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                Kind::SoftwareComponent => match self
                    .session
                    .delete_software_component(crate::model::SwcComponentId(key.id))
                {
                    Ok(ports) => {
                        self.last_action = format!("已删除 SWC 组件及 {ports} 个端口（可撤销）")
                    }
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                Kind::SoftwarePort => match self
                    .session
                    .delete_software_port(crate::model::SwcPortId(key.id))
                {
                    Ok(()) => self.last_action = "已删除 SWC 端口（可撤销）".into(),
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                },
                _ => self.last_action = "该对象不能删除".into(),
            },
        }
        self.reload_and_select(None, ctx);
    }

    fn activate_selected(&mut self, ctx: &mut Context) {
        if self.page == Page::Types {
            let review = self
                .session
                .project()
                .model
                .types
                .iter()
                .filter(|data_type| data_type.needs_review)
                .count();
            if review > 0 {
                let message = self.session.confirm_types(&[]);
                self.last_action = message;
                self.reload_table();
                self.sync_title(ctx);
                return;
            }
        }
        if self.page == Page::Rules {
            if let Some(RowTarget::RuleOption { section, option }) =
                self.selected_row().and_then(|row| row.target.clone())
            {
                match self.session.apply_rule_choice(&section, &option) {
                    Ok(()) => {
                        self.last_action = format!("规则已应用：{section} → {option}");
                        self.reload_table();
                        self.sync_title(ctx);
                    }
                    Err(error) => self.last_action = format!("规则应用失败：{error}"),
                }
            } else {
                self.open_form(ctx, FormPurpose::Rules);
            }
            return;
        }
        if let Some(target) = self.selected_row().and_then(|row| row.target.clone()) {
            match target {
                RowTarget::Socket(id) => {
                    self.open_form(ctx, FormPurpose::Socket { id: Some(id) });
                }
                RowTarget::Bundle(id) => {
                    self.open_form(ctx, FormPurpose::Bundle { id: Some(id) });
                }
                RowTarget::SomeIp(id) => {
                    self.open_form(ctx, FormPurpose::SomeIp { id: Some(id) });
                }
                RowTarget::Gateway(id) => {
                    self.open_form(ctx, FormPurpose::Gateway { id: Some(id) });
                }
                RowTarget::RoutingGroup(name) => {
                    self.open_form(ctx, FormPurpose::RoutingGroup { name });
                }
                RowTarget::RuleOption { .. } => {}
                RowTarget::Composition(id) => {
                    self.open_form(ctx, FormPurpose::Composition { id: Some(id) });
                }
                RowTarget::Prototype(composition, id) => {
                    self.open_form(
                        ctx,
                        FormPurpose::Prototype {
                            composition,
                            id: Some(id),
                        },
                    );
                }
                RowTarget::Connector(composition, id) => {
                    self.open_form(
                        ctx,
                        FormPurpose::Connector {
                            composition,
                            id: Some(id),
                        },
                    );
                }
                RowTarget::Deployment(id) => {
                    self.open_form(ctx, FormPurpose::Deployment { id: Some(id) });
                }
                RowTarget::Mapping(id) => {
                    self.open_form(ctx, FormPurpose::SystemMapping { id: Some(id) });
                }
                RowTarget::Runnable(id) => {
                    self.open_form(ctx, FormPurpose::Runnable { id: Some(id) });
                }
                RowTarget::RunnableEvent(runnable, id) => {
                    self.open_form(
                        ctx,
                        FormPurpose::RunnableEvent {
                            runnable,
                            id: Some(id),
                        },
                    );
                }
                RowTarget::DataAccess(runnable, id) => {
                    self.open_form(
                        ctx,
                        FormPurpose::DataAccess {
                            runnable,
                            id: Some(id),
                        },
                    );
                }
                RowTarget::ServerCall(runnable, id) => {
                    self.open_form(
                        ctx,
                        FormPurpose::ServerCall {
                            runnable,
                            id: Some(id),
                        },
                    );
                }
                RowTarget::ParameterAccess(runnable, id) => {
                    self.open_form(
                        ctx,
                        FormPurpose::ParameterAccess {
                            runnable,
                            id: Some(id),
                        },
                    );
                }
                RowTarget::PerInstanceMemory(id) => {
                    self.open_form(ctx, FormPurpose::PerInstanceMemory { id: Some(id) });
                }
                RowTarget::InterRunnableVariable(id) => {
                    self.open_form(ctx, FormPurpose::InterRunnableVariable { id: Some(id) });
                }
                RowTarget::BswServiceNeed(id) => {
                    self.open_form(ctx, FormPurpose::BswServiceNeed { id: Some(id) });
                }
            }
            return;
        }
        let Some(key) = self.selected_key() else {
            return;
        };
        if key.kind == Kind::Rule {
            self.open_form(ctx, FormPurpose::Rules);
            return;
        }
        if key.kind == Kind::Frame {
            let name = self
                .selected_row()
                .and_then(|row| row.cells.first())
                .map(|cell| cell.text.clone())
                .unwrap_or_default();
            if let Some(index) = ALL_PAGES
                .iter()
                .position(|page| *page == Page::Visualization)
            {
                self.switch_page_index(index, ctx);
                self.filter_input.set_text(name.clone());
                self.rebuild_display();
                self.select_key(key);
                self.last_action = format!("信号布局：{name}");
            }
            return;
        }
        self.open_editor_for_key(ctx, key);
    }

    fn close_layer(&mut self, id: LayerId) {
        if let Some(closed) = self.layers.close(id) {
            self.handle_closed(closed);
        }
    }

    fn handle_closed(&mut self, closed: ClosedLayer<Focus>) {
        let id = closed.layer;
        if let Some((mid, _, _)) = self.menu_open
            && mid == id
        {
            self.menu_open = None;
            self.menu_trigger = None;
            self.menu_drag_in = false;
            self.menu_bar.close();
        } else if self.context_layer == Some(id) {
            self.context_layer = None;
            self.context_menu.close();
        } else if self.palette_layer == Some(id) {
            self.palette_layer = None;
            self.palette.input_mut().set_focused(false);
        } else if self.confirm_layer == Some(id) {
            self.confirm_layer = None;
            self.confirm_dialog = None;
        } else if self
            .modal_popup
            .as_ref()
            .is_some_and(|popup| popup.layer == id)
        {
            self.modal_popup = None;
            if let Some(modal) = self.modal.as_mut() {
                modal.form.close_popup();
            }
        } else if self.modal_layer == Some(id) {
            self.modal = None;
            self.modal_layer = None;
            if let Some(popup) = self.modal_popup.take()
                && let Some(closed) = self.layers.close(popup.layer)
            {
                self.handle_closed(closed);
            }
        } else if self.diff_layer == Some(id) {
            self.diff_layer = None;
            self.diff = None;
        } else if self.dialog_layer == Some(id) {
            self.dialog_layer = None;
            self.dialog = None;
            self.pending_delete = None;
        }
        if let Some(token) = closed.restore_focus {
            self.set_focus(token);
        } else if self.focus == Focus::MenuBar {
            self.set_focus(Focus::Table);
        }
    }

    fn request_quit(&mut self, ctx: &mut Context) {
        if self.session.snapshot().dirty {
            if self.confirm_layer.is_none() {
                self.open_confirm(ctx);
            }
            ctx.cancel_close();
        } else {
            ctx.quit();
        }
    }

    // -----------------------------------------------------------------------
    // File dialogs and actions
    // -----------------------------------------------------------------------

    fn open_files(
        &mut self,
        ctx: &Context,
        title: &str,
        filters: Vec<(&str, &str)>,
        multiple: bool,
    ) -> Option<Vec<PathBuf>> {
        match pick_open_files(ctx.raw_window_handle(), title, filters, multiple) {
            Ok(paths) => paths,
            Err(error) => {
                self.last_action = error;
                None
            }
        }
    }

    fn pick_save(
        &mut self,
        ctx: &Context,
        title: &str,
        suggested: &str,
        ext: &str,
        filter_name: &str,
    ) -> Option<PathBuf> {
        match pick_save_file(ctx.raw_window_handle(), title, suggested, ext, filter_name) {
            Ok(path) => path,
            Err(error) => {
                self.last_action = error;
                None
            }
        }
    }

    fn write_file(
        &mut self,
        ctx: &Context,
        title: &str,
        filename: &str,
        ext: &str,
        filter_name: &str,
        content: &str,
    ) -> bool {
        if content.is_empty() {
            self.last_action = "没有可写出的内容".into();
            return false;
        }
        let Some(path) = self.pick_save(ctx, title, filename, ext, filter_name) else {
            self.last_action = "已取消导出".into();
            return false;
        };
        match std::fs::write(&path, content) {
            Ok(()) => {
                self.last_action = format!("已写出 {}", path.display());
                true
            }
            Err(error) => {
                self.last_action = format!("写入失败：{error}");
                false
            }
        }
    }

    fn action_load_sample(&mut self, ctx: &mut Context) {
        self.last_action = self.session.load_sample();
        self.project_path = None;
        self.reload_table();
        self.report_tabs.select(0);
        self.sync_title(ctx);
    }

    fn action_import(&mut self, ctx: &mut Context, append: bool) {
        let title = if append {
            "追加 ARXML / Append ARXML"
        } else {
            "导入矩阵 / Import Matrix"
        };
        let Some(paths) = self.open_files(
            ctx,
            title,
            vec![
                ("ARXML (*.arxml)", "*.arxml"),
                ("DBC (*.dbc)", "*.dbc"),
                ("FIBEX / XML (*.xml)", "*.xml"),
                ("所有文件 All files", "*.*"),
            ],
            true,
        ) else {
            return;
        };
        if paths.is_empty() {
            return;
        }
        let result = if append {
            self.session.append_paths(&paths)
        } else {
            self.session.import_paths(&paths)
        };
        match result {
            Ok(message) => {
                if !append {
                    self.project_path = None;
                }
                self.last_action = message;
                self.reload_table();
                self.report_tabs.select(0);
                self.sync_title(ctx);
            }
            Err(error) => self.last_action = format!("导入失败：{error}"),
        }
    }

    fn action_open_project(&mut self, ctx: &mut Context) {
        let Some(paths) = self.open_files(
            ctx,
            "打开工程 / Open Project",
            vec![
                ("Roxy Project (*.raproj)", "*.raproj"),
                ("所有文件 All files", "*.*"),
            ],
            false,
        ) else {
            return;
        };
        let Some(path) = paths.first() else {
            return;
        };
        match self.session.open_project_path(path) {
            Ok(message) => {
                self.project_path = Some(path.clone());
                self.last_action = message;
                self.reload_table();
                self.report_tabs.select(0);
                self.sync_title(ctx);
            }
            Err(error) => self.last_action = format!("打开失败：{error}"),
        }
    }

    fn action_save_project(&mut self, ctx: &mut Context, force_dialog: bool) -> bool {
        if self.session.project().is_empty() {
            self.last_action = "还没有可保存的工程，请先导入矩阵".into();
            return false;
        }
        let path = if force_dialog {
            None
        } else {
            self.project_path.clone()
        }
        .or_else(|| {
            self.pick_save(
                ctx,
                "保存工程 / Save Project",
                &crate::project::default_name(&self.session.project().name),
                "raproj",
                "Roxy Project (*.raproj)",
            )
        });
        let Some(path) = path else {
            self.last_action = "已取消保存".into();
            return false;
        };
        match self.session.save_project_path(&path) {
            Ok(message) => {
                self.project_path = Some(path);
                self.last_action = message;
                self.reload_table();
                self.sync_title(ctx);
                true
            }
            Err(error) => {
                self.last_action = format!("保存失败：{error}");
                false
            }
        }
    }

    fn action_schema(&mut self, schema: SchemaVersion, ctx: &mut Context) {
        self.last_action = self.session.set_schema(schema);
        self.reload_table();
        self.sync_title(ctx);
    }

    fn action_export_interface(&mut self, ctx: &mut Context) {
        match self.session.export_interface() {
            Ok(file) => {
                let headline = file.report.headline();
                self.reload_table();
                self.report_tabs.select(2);
                self.sync_title(ctx);
                if file.content.is_empty() {
                    self.last_action = format!("导出接口停止：{headline}");
                    return;
                }
                if self.write_file(
                    ctx,
                    "导出接口 ARXML / Export Interface",
                    &file.filename,
                    "arxml",
                    "ARXML (*.arxml)",
                    &file.content,
                ) {
                    self.last_action = format!("{} · {headline}", self.last_action);
                }
            }
            Err(error) => self.last_action = format!("导出接口失败：{error}"),
        }
    }

    fn action_export_matrix(&mut self, ctx: &mut Context) {
        match self.session.export_matrix() {
            Ok(file) => {
                let headline = file.report.headline();
                self.reload_table();
                self.report_tabs.select(2);
                self.sync_title(ctx);
                if file.content.is_empty() {
                    self.last_action = format!("导出矩阵停止：{headline}");
                    return;
                }
                if self.write_file(
                    ctx,
                    "导出矩阵 ARXML / Export Matrix",
                    &file.filename,
                    "arxml",
                    "ARXML (*.arxml)",
                    &file.content,
                ) {
                    self.last_action = format!("{} · {headline}", self.last_action);
                }
            }
            Err(error) => self.last_action = format!("导出矩阵失败：{error}"),
        }
    }

    fn action_export_domains(&mut self, ctx: &mut Context) {
        let file = self.session.export_domains();
        let headline = file.report.headline();
        self.reload_table();
        self.report_tabs.select(2);
        self.sync_title(ctx);
        if file.content.is_empty() {
            self.last_action = format!("导出数据字典停止：{headline}");
            return;
        }
        if self.write_file(
            ctx,
            "导出数据字典 / SWC ARXML / Export Domains",
            &file.filename,
            "arxml",
            "ARXML (*.arxml)",
            &file.content,
        ) {
            self.last_action = format!("{} · {headline}", self.last_action);
        }
    }

    fn maybe_autosave(&mut self) {
        if self.last_autosave.elapsed() < Duration::from_secs(30) {
            return;
        }
        self.last_autosave = Instant::now();
        let Some(path) = self.project_path.clone() else {
            return;
        };
        if !self.session.project().dirty {
            return;
        }
        if let Ok(saved) = crate::autosave::write_autosave(&path, self.session.project()) {
            self.last_action = format!("已自动保存草稿 {}", saved.display());
        }
    }

    fn action_export_prebuild(&mut self, ctx: &mut Context) {
        let report = crate::model::pre_build::pre_build_validation(self.session.project());
        let content = serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into());
        let filename = format!(
            "{}_PreBuild.json",
            crate::export::identifier(&self.session.project().name)
        );
        let headline = report.headline();
        if self.write_file(
            ctx,
            "导出 Pre-Build Validation / Export Pre-Build Report",
            &filename,
            "json",
            "JSON (*.json)",
            &content,
        ) {
            self.last_action = format!("{} · {headline}", self.last_action);
        }
    }

    fn action_export_system(&mut self, ctx: &mut Context) {
        let file = self.session.export_system();
        let headline = file.report.headline();
        self.reload_table();
        self.report_tabs.select(2);
        self.sync_title(ctx);
        if file.content.is_empty() {
            self.last_action = format!("完整 System Description 停止：{headline}");
            return;
        }
        if self.write_file(
            ctx,
            "导出完整 System Description / Export System",
            &file.filename,
            "arxml",
            "ARXML (*.arxml)",
            &file.content,
        ) {
            self.last_action = format!("{} · {headline}", self.last_action);
        }
    }

    fn action_bridge_probe(&mut self, ctx: &mut Context) {
        self.action_page(Page::Integration, ctx);
        if self.task_running {
            self.last_action = "后台任务正在进行…".into();
            return;
        }
        self.start_bridge_task(ctx, "正在探测 MATLAB 环境…", || {
            let runner = crate::bridge::runner::BridgeRunner::new();
            let workspace = native_bridge_workspace();
            let run = runner.probe_environment(&workspace);
            bridge_probe_report(&run)
        });
    }

    fn action_bridge_read_model(&mut self, ctx: &mut Context) {
        let Some(paths) = self.open_files(
            ctx,
            "选择 Simulink 模型 / Select Simulink Model",
            vec![
                ("Simulink 模型 (*.slx, *.mdl)", "*.slx;*.mdl"),
                ("所有文件 All files", "*.*"),
            ],
            false,
        ) else {
            return;
        };
        let Some(path) = paths.first().cloned() else {
            return;
        };
        self.action_page(Page::Integration, ctx);
        if self.task_running {
            self.last_action = "后台任务正在进行…".into();
            return;
        }
        self.start_bridge_task(ctx, "正在读取 Simulink 模型…", move || {
            let runner = crate::bridge::runner::BridgeRunner::new();
            let workspace = native_bridge_workspace();
            let run = runner.read_model(&workspace, &path);
            bridge_read_report(&run)
        });
    }

    fn action_bridge_preview(&mut self, ctx: &mut Context) {
        let Some(arxml_paths) = self.open_files(
            ctx,
            "选择设计 ARXML / Select Design ARXML",
            vec![
                ("ARXML (*.arxml, *.xml)", "*.arxml;*.xml"),
                ("所有文件 All files", "*.*"),
            ],
            false,
        ) else {
            return;
        };
        let Some(arxml) = arxml_paths.first().cloned() else {
            return;
        };
        let Some(model_paths) = self.open_files(
            ctx,
            "选择 Simulink 模型 / Select Simulink Model",
            vec![
                ("Simulink 模型 (*.slx, *.mdl)", "*.slx;*.mdl"),
                ("所有文件 All files", "*.*"),
            ],
            false,
        ) else {
            return;
        };
        let Some(model) = model_paths.first().cloned() else {
            return;
        };
        self.action_page(Page::Integration, ctx);
        if self.task_running {
            self.last_action = "后台任务正在进行…".into();
            return;
        }
        let wake = self.wake.clone().unwrap_or_else(|| ctx.repaint_handle());
        let (tx, rx) = mpsc::channel();
        self.task_rx = Some(rx);
        self.task_running = true;
        self.task_progress.set_value(0.0);
        self.last_action = "正在生成 MATLAB 更新预览…".into();
        std::thread::spawn(move || {
            let workspace = native_bridge_workspace();
            let runner = crate::bridge::runner::BridgeRunner::new();
            let run = runner.preview_update(&workspace, &arxml, &model, None);
            match crate::bridge::sync::preview_from_response(&arxml, &run.response) {
                Ok(summary) => {
                    let (report, message) = bridge_preview_report(&summary, &run);
                    let _ = tx.send(TaskMessage::BridgePreview {
                        report,
                        message,
                        summary,
                        arxml,
                        model,
                    });
                }
                Err(error) => {
                    let _ = tx.send(TaskMessage::Bridge {
                        report: BridgeReport {
                            headline: format!("MATLAB 预览失败：{error}"),
                            rows: bridge_diagnostic_rows(&run),
                        },
                        message: format!("MATLAB 预览失败：{error}"),
                    });
                }
            }
            wake.request_repaint();
        });
    }

    fn action_bridge_apply(&mut self, ctx: &mut Context) {
        let Some((summary, _, _)) = self.bridge_preview.clone() else {
            self.last_action = "先运行「MATLAB Bridge：预览更新…」生成带令牌的差异预览".into();
            return;
        };
        let options: Vec<(u32, String)> = summary
            .changes
            .iter()
            .enumerate()
            .map(|(index, change)| {
                (
                    index as u32,
                    format!(
                        "{}[{}] {} {} — {} · {}",
                        if change.conflict { "冲突 " } else { "" },
                        change.id,
                        change.kind,
                        change.area,
                        change.path,
                        change.detail
                    ),
                )
            })
            .collect();
        let checked: Vec<u32> = summary
            .changes
            .iter()
            .enumerate()
            .filter(|(_, change)| !change.conflict)
            .map(|(index, _)| index as u32)
            .collect();
        let note = format!(
            "组件 {} · {} 条变更 · {} 条冲突。默认只勾选非冲突变更；未勾选项保持模型当前值，勾选冲突表示应用设计并移除模型对象。",
            summary.component_path,
            summary.changes.len(),
            summary.conflicts
        );
        self.open_form(
            ctx,
            FormPurpose::BridgeApply {
                note,
                options,
                checked,
            },
        );
    }

    fn apply_bridge_selection(&mut self, ctx: &mut Context, checked: Vec<u32>) {
        let Some((summary, arxml, model)) = self.bridge_preview.clone() else {
            self.last_action = "MATLAB 预览已失效，请重新预览".into();
            return;
        };
        if self.task_running {
            self.last_action = "后台任务正在进行…".into();
            return;
        }
        let selected_ids: std::collections::BTreeSet<String> = checked
            .into_iter()
            .filter_map(|index| summary.changes.get(index as usize))
            .map(|change| change.id.clone())
            .collect();
        let selected_count = selected_ids.len();
        let skipped = summary.changes.len().saturating_sub(selected_count);
        let conflicts_kept = summary
            .changes
            .iter()
            .filter(|change| change.conflict && !selected_ids.contains(&change.id))
            .count();
        self.bridge_preview = None;
        let wake = self.wake.clone().unwrap_or_else(|| ctx.repaint_handle());
        let (tx, rx) = mpsc::channel();
        self.task_rx = Some(rx);
        self.task_running = true;
        self.task_progress.set_value(0.0);
        self.action_page(Page::Integration, ctx);
        self.last_action = "正在应用选择性 MATLAB 更新…".into();
        std::thread::spawn(move || {
            let workspace = native_bridge_workspace();
            let runner = crate::bridge::runner::BridgeRunner::new();
            let merged = match crate::bridge::sync::selective_arxml(
                &arxml,
                &summary.model_state,
                &selected_ids,
            ) {
                Ok(text) => text,
                Err(error) => {
                    let _ = tx.send(TaskMessage::Bridge {
                        report: BridgeReport {
                            headline: format!("选择性 ARXML 生成失败：{error}"),
                            rows: vec![("结果".into(), error.clone())],
                        },
                        message: format!("选择性应用失败：{error}"),
                    });
                    wake.request_repaint();
                    return;
                }
            };
            let effective = workspace.join("selective-effective.arxml");
            if let Err(error) = std::fs::write(&effective, merged) {
                let _ = tx.send(TaskMessage::Bridge {
                    report: BridgeReport {
                        headline: format!("无法写入临时 ARXML：{error}"),
                        rows: vec![("路径".into(), effective.display().to_string())],
                    },
                    message: format!("选择性应用失败：{error}"),
                });
                wake.request_repaint();
                return;
            }
            let backup = crate::bridge::runner::default_backup_path(&model);
            let run = runner.apply_update_with_effective(
                &workspace,
                &arxml,
                Some(&effective),
                &model,
                &summary.preview_token,
                &backup,
                None,
            );
            let (report, message) =
                bridge_apply_report(&run, selected_count, skipped, conflicts_kept);
            let _ = tx.send(TaskMessage::Bridge { report, message });
            wake.request_repaint();
        });
    }

    fn start_bridge_task(
        &mut self,
        ctx: &mut Context,
        busy: &str,
        work: impl FnOnce() -> (BridgeReport, String) + Send + 'static,
    ) {
        let wake = self.wake.clone().unwrap_or_else(|| ctx.repaint_handle());
        let (tx, rx) = mpsc::channel();
        self.task_rx = Some(rx);
        self.task_running = true;
        self.task_progress.set_value(0.0);
        self.last_action = busy.to_string();
        std::thread::spawn(move || {
            let (report, message) = work();
            let _ = tx.send(TaskMessage::Bridge { report, message });
            wake.request_repaint();
        });
    }

    fn action_export_dbc(&mut self, ctx: &mut Context) {
        let comm = &self.session.project().comm;
        let selected = match self.selected_key() {
            Some(key) if key.kind == Kind::Network => comm.network(key.id),
            _ => None,
        };
        let network = selected
            .filter(|network| network.medium.eq_ignore_ascii_case("CAN"))
            .or_else(|| {
                comm.networks
                    .iter()
                    .find(|network| network.medium.eq_ignore_ascii_case("CAN"))
            });
        let Some(network) = network else {
            self.last_action = "没有可导出的 CAN / CAN FD 网络".into();
            return;
        };
        let file = self.session.export_dbc(Some(network.id));
        if file.content.is_empty() {
            self.last_action = format!("DBC 未写出：{}", file.report.headline());
            return;
        }
        self.write_file(
            ctx,
            "导出 DBC / Export DBC",
            &file.filename,
            "dbc",
            "DBC (*.dbc)",
            &file.content,
        );
    }

    fn action_export_fibex(&mut self, ctx: &mut Context) {
        let comm = &self.session.project().comm;
        let network = comm
            .networks
            .iter()
            .find(|network| network.medium.eq_ignore_ascii_case("FlexRay"));
        let Some(network) = network else {
            self.last_action = "没有可导出的 FlexRay 网络".into();
            return;
        };
        let file = self.session.export_fibex(Some(network.id));
        if file.content.is_empty() {
            self.last_action = format!("FIBEX 未写出：{}", file.report.headline());
            return;
        }
        self.write_file(
            ctx,
            "导出 FIBEX / Export FIBEX",
            &file.filename,
            "xml",
            "FIBEX XML (*.xml)",
            &file.content,
        );
    }

    fn action_export_dbc_network(
        &mut self,
        ctx: &mut Context,
        network: Option<crate::model::NetworkId>,
    ) {
        let comm = &self.session.project().comm;
        let selected = match network {
            Some(id) => comm.network(id),
            None => match self.selected_key() {
                Some(key) if key.kind == Kind::Network => comm.network(key.id),
                _ => None,
            },
        };
        let network = selected
            .filter(|network| network.medium.eq_ignore_ascii_case("CAN"))
            .or_else(|| {
                comm.networks
                    .iter()
                    .find(|network| network.medium.eq_ignore_ascii_case("CAN"))
            });
        let Some(network) = network else {
            self.last_action = "没有可导出的 CAN / CAN FD 网络".into();
            return;
        };
        let file = self.session.export_dbc(Some(network.id));
        if file.content.is_empty() {
            self.last_action = format!("DBC 未写出：{}", file.report.headline());
            return;
        }
        if self.write_file(
            ctx,
            "导出 DBC / Export DBC",
            &file.filename,
            "dbc",
            "DBC (*.dbc)",
            &file.content,
        ) {
            self.last_action = format!("{} · {}", self.last_action, file.report.headline());
        }
    }

    fn action_export_fibex_network(
        &mut self,
        ctx: &mut Context,
        network: Option<crate::model::NetworkId>,
    ) {
        let comm = &self.session.project().comm;
        let selected = match network {
            Some(id) => comm.network(id),
            None => match self.selected_key() {
                Some(key) if key.kind == Kind::Network => comm.network(key.id),
                _ => None,
            },
        };
        let network = selected
            .filter(|network| network.medium.eq_ignore_ascii_case("FlexRay"))
            .or_else(|| {
                comm.networks
                    .iter()
                    .find(|network| network.medium.eq_ignore_ascii_case("FlexRay"))
            });
        let Some(network) = network else {
            self.last_action = "没有可导出的 FlexRay 网络".into();
            return;
        };
        let file = self.session.export_fibex(Some(network.id));
        if file.content.is_empty() {
            self.last_action = format!("FIBEX 未写出：{}", file.report.headline());
            return;
        }
        if self.write_file(
            ctx,
            "导出 FIBEX / Export FIBEX",
            &file.filename,
            "xml",
            "FIBEX XML (*.xml)",
            &file.content,
        ) {
            self.last_action = format!("{} · {}", self.last_action, file.report.headline());
        }
    }

    fn action_export_scope(&mut self, ctx: &mut Context, networks: &[u32]) {
        match self.session.export_matrix_scope(networks) {
            Ok(file) => {
                let headline = file.report.headline();
                self.reload_table();
                self.report_tabs.select(2);
                self.sync_title(ctx);
                if file.content.is_empty() {
                    self.last_action = format!("按范围导出矩阵停止：{headline}");
                    return;
                }
                if self.write_file(
                    ctx,
                    "按网络导出矩阵 ARXML / Export Scoped Matrix",
                    &file.filename,
                    "arxml",
                    "ARXML (*.arxml)",
                    &file.content,
                ) {
                    self.last_action = format!("{} · {headline}", self.last_action);
                }
            }
            Err(error) => self.last_action = format!("按范围导出矩阵失败：{error}"),
        }
    }

    fn action_export_ecu_dbc(&mut self, ctx: &mut Context, ecu: u32, network: Option<u32>) {
        match self.session.export_ecu_dbc(
            crate::model::EcuId(ecu),
            network.map(crate::model::NetworkId),
        ) {
            Ok(file) => {
                if file.content.is_empty() {
                    self.last_action = format!("ECU DBC 未写出：{}", file.report.headline());
                    return;
                }
                if self.write_file(
                    ctx,
                    "导出 ECU DBC / Export ECU DBC",
                    &file.filename,
                    "dbc",
                    "DBC (*.dbc)",
                    &file.content,
                ) {
                    self.last_action = format!("{} · {}", self.last_action, file.report.headline());
                }
            }
            Err(error) => self.last_action = format!("ECU DBC 导出失败：{error}"),
        }
    }

    fn action_export_traceability(&mut self, ctx: &mut Context) {
        let rows = self.session.traceability_rows();
        let mut text = String::from(
            "Signal,PDU,Frame,Network,Senders,Receivers,Interface,DataElement,DataType,Status,Exported\r\n",
        );
        for row in rows {
            let fields = [
                row.signal_name,
                row.pdu.unwrap_or_default(),
                row.frame.unwrap_or_default(),
                row.network.unwrap_or_default(),
                row.senders.join("; "),
                row.receivers.join("; "),
                row.interface_name.unwrap_or_default(),
                row.element_name.unwrap_or_default(),
                row.data_type_name.unwrap_or_default(),
                row.status,
                if row.exported {
                    "yes".into()
                } else {
                    "no".into()
                },
            ];
            let line = fields
                .iter()
                .map(|field| csv_escape(field))
                .collect::<Vec<_>>()
                .join(",");
            text.push_str(&line);
            text.push_str("\r\n");
        }
        self.write_file(
            ctx,
            "导出可追溯性 CSV / Traceability CSV",
            "traceability.csv",
            "csv",
            "CSV (*.csv)",
            &text,
        );
    }

    fn action_set_baseline(&mut self, ctx: &mut Context) {
        let diff = self.session.set_baseline();
        self.last_action = format!(
            "基线已更新：{} 个接口未更改 · {} 已更改 · {} 新增 · {} 移除 · 基线 {}",
            diff.unchanged, diff.changed, diff.added, diff.removed, diff.stamp
        );
        self.reload_table();
        self.sync_title(ctx);
    }

    fn action_compare_supplier(&mut self, ctx: &mut Context) {
        if self.session.project().is_empty() {
            self.last_action = "请先导入主矩阵，再对比供应商文件".into();
            return;
        }
        let Some(paths) = self.open_files(
            ctx,
            "对比供应商文件 / Compare Supplier Files",
            vec![
                (
                    "ARXML / DBC / FIBEX (*.arxml, *.xml, *.dbc)",
                    "*.arxml;*.xml;*.dbc",
                ),
                ("所有文件 All files", "*.*"),
            ],
            true,
        ) else {
            return;
        };
        if paths.is_empty() {
            return;
        }
        match self.session.compare_supplier_paths(&paths) {
            Ok((report, _)) => {
                let mut table = TableState::new(diff_columns());
                table.set_row_count(report.rows.len());
                if !report.rows.is_empty() {
                    table.select_row(0);
                }
                let bounds = Rect::new(0, 0, ctx.width, ctx.height);
                let w = if ctx.width > 120 {
                    116
                } else {
                    ctx.width.saturating_sub(4).max(20)
                };
                let h = if ctx.height > 42 {
                    36
                } else {
                    ctx.height.saturating_sub(2).max(10)
                };
                let restore = self.focus;
                let layer = self.layers.open(
                    bounds,
                    OverlaySpec::modal((w, h)).policy(modal_policy()),
                    Some(restore),
                );
                self.diff = Some(DiffState {
                    report,
                    paths,
                    selected: HashSet::new(),
                    table,
                });
                self.diff_layer = Some(layer);
                self.set_focus(Focus::Modal);
            }
            Err(error) => self.last_action = format!("对比失败：{error}"),
        }
    }

    fn action_compare_project(&mut self, ctx: &mut Context) {
        let Some(paths) = self.open_files(
            ctx,
            "选择对比工程 / Compare Project",
            vec![
                (
                    "工程 / ARMXL / DBC / FIBEX (*.raproj, *.arxml, *.xml, *.dbc)",
                    "*.raproj;*.arxml;*.xml;*.dbc",
                ),
                ("所有文件 All files", "*.*"),
            ],
            false,
        ) else {
            return;
        };
        let Some(path) = paths.first() else {
            return;
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let reference = if crate::project::is_project_path(path) {
            crate::project::load(path)
        } else {
            (|| -> Result<Project, String> {
                let bytes = std::fs::read(path)
                    .map_err(|error| format!("Could not read {name}: {error}"))?;
                let text = if crate::import::is_dbc_path(path) {
                    crate::dbc_import::decode(&bytes, &name)?.0.into_owned()
                } else {
                    String::from_utf8(bytes)
                        .map_err(|_| format!("{name} is not UTF-8 XML/ARXML."))?
                };
                crate::import::parse_entries(&[(name.clone(), text)]).map(|imported| {
                    let mut project = Project::default();
                    project.name = path
                        .file_stem()
                        .map(|stem| stem.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "Reference".into());
                    project.comm = imported.comm;
                    project.domains = imported.domains;
                    project
                })
            })()
        };
        match reference {
            Ok(project) => {
                self.diff_reference = Some(project);
                self.diff_reference_name = name;
                self.action_page(Page::DiffView, ctx);
                let count = self.session.project();
                let reference = self.diff_reference.as_ref().expect("reference");
                let diff = crate::model::diff::diff_projects(reference, count);
                self.reload_table();
                self.last_action = format!(
                    "工程差异：{}（对比 {}）",
                    diff.headline(),
                    self.diff_reference_name
                );
            }
            Err(error) => self.last_action = format!("读取对比工程失败：{error}"),
        }
    }

    fn read_single_text(
        &mut self,
        ctx: &Context,
        title: &str,
        filters: Vec<(&str, &str)>,
    ) -> Option<(String, String)> {
        let paths = self.open_files(ctx, title, filters, false)?;
        let path = paths.first()?;
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        match std::fs::read_to_string(path) {
            Ok(text) => Some((name, text)),
            Err(error) => {
                self.last_action = format!("读取失败：{error}");
                None
            }
        }
    }

    fn action_compare_interface(&mut self, ctx: &mut Context) {
        let Some((name, text)) = self.read_single_text(
            ctx,
            "比较接口 ARXML / Compare Interface",
            vec![
                ("ARXML (*.arxml, *.xml)", "*.arxml;*.xml"),
                ("所有文件 All files", "*.*"),
            ],
        ) else {
            return;
        };
        match crate::arxml::interface_diff::compare(&text, self.session.project(), &name) {
            Ok(diff) => {
                let mut lines = vec![format!(
                    "文件 {}：{} 个一致 · {} 个已更改 · {} 个文件中缺失 · {} 个仅存在于文件",
                    diff.file_name, diff.matching, diff.changed, diff.missing, diff.extra
                )];
                for entry in diff.entries.iter().filter(|entry| {
                    !matches!(
                        entry.status,
                        crate::arxml::interface_diff::DiffStatus::Match
                    )
                }) {
                    let mut line = format!(
                        "{} [{}] 模型 {} / 文件 {}：{}",
                        entry.name,
                        match entry.kind {
                            crate::arxml::interface_diff::InterfaceKind::SenderReceiver =>
                                "发送方-接收方",
                            crate::arxml::interface_diff::InterfaceKind::ClientServer =>
                                "客户端-服务器",
                        },
                        entry.model_elements,
                        entry.file_elements,
                        format!("{:?}", entry.status)
                    );
                    let changed: Vec<String> = entry
                        .elements
                        .iter()
                        .filter(|element| {
                            !matches!(
                                element.status,
                                crate::arxml::interface_diff::ElementStatus::Match
                            )
                        })
                        .take(4)
                        .map(|element| format!("{} ({:?})", element.name, element.status))
                        .collect();
                    if !changed.is_empty() {
                        line.push_str(" — ");
                        line.push_str(&changed.join(", "));
                    }
                    lines.push(line);
                }
                if lines.len() == 1 {
                    lines.push("差异检查通过。".into());
                }
                self.open_form(
                    ctx,
                    FormPurpose::Info {
                        title: "接口差异检查 / Interface Drift".into(),
                        lines,
                    },
                );
            }
            Err(error) => self.last_action = format!("接口比较失败：{error}"),
        }
    }

    fn action_compare_swc(&mut self, ctx: &mut Context) {
        let Some((name, text)) = self.read_single_text(
            ctx,
            "检查 SWC 端口 ARXML / Check SWC Ports",
            vec![
                ("ARXML (*.arxml, *.xml)", "*.arxml;*.xml"),
                ("所有文件 All files", "*.*"),
            ],
        ) else {
            return;
        };
        match crate::arxml::swc_diff::compare(&text, self.session.project(), &name) {
            Ok(diff) => {
                let mut lines = vec![format!(
                    "文件 {}：{} 个一致 · {} 个已更改 · {} 个文件中缺失 · {} 个仅存在于文件 · {} 个未解析",
                    diff.file_name,
                    diff.matching,
                    diff.changed,
                    diff.missing,
                    diff.extra,
                    diff.unresolved
                )];
                for entry in diff.entries.iter().filter(|entry| {
                    !matches!(entry.status, crate::arxml::swc_diff::PortStatus::Match)
                }) {
                    let mut line = format!(
                        "{} {} {}：{:?}",
                        entry.ecu, entry.direction, entry.interface, entry.status
                    );
                    if let Some(detail) = &entry.detail {
                        line.push_str(" — ");
                        line.push_str(detail);
                    }
                    lines.push(line);
                }
                if lines.len() == 1 {
                    lines.push("SWC 端口检查通过。".into());
                }
                self.open_form(
                    ctx,
                    FormPurpose::Info {
                        title: "SWC 端口检查 / SWC Port Check".into(),
                        lines,
                    },
                );
            }
            Err(error) => self.last_action = format!("SWC 检查失败：{error}"),
        }
    }

    fn close_diff(&mut self) {
        if let Some(layer) = self.diff_layer
            && let Some(closed) = self.layers.close(layer)
        {
            self.handle_closed(closed);
        }
    }

    fn apply_diff(&mut self, ctx: &mut Context, add_all: bool) {
        let Some(diff) = self.diff.as_ref() else {
            return;
        };
        let paths = diff.paths.clone();
        let mut targets = vec![];
        if !add_all {
            for row in &diff.report.rows {
                let key = diff_key(&row.kind, &row.name);
                if !diff.selected.contains(&key) {
                    continue;
                }
                match row.status {
                    SupplierDiffStatus::Added => {
                        targets.push(crate::supplier_merge::MergeTarget {
                            kind: row.kind.clone(),
                            name: row.name.clone(),
                            fields: None,
                        });
                    }
                    SupplierDiffStatus::Changed => {
                        let fields: Vec<String> = row
                            .fields
                            .iter()
                            .filter(|field| field.mergeable)
                            .map(|field| field.label.clone())
                            .collect();
                        if fields.is_empty() {
                            self.last_action = format!(
                                "{} {}：没有可单独合并的字段，请整对象处理或取消选择",
                                row.kind, row.name
                            );
                            return;
                        }
                        targets.push(crate::supplier_merge::MergeTarget {
                            kind: row.kind.clone(),
                            name: row.name.clone(),
                            fields: Some(fields),
                        });
                    }
                    _ => {}
                }
            }
            if targets.is_empty() {
                self.last_action = "请先用 Space 选择至少一个新增或已更改的对象".into();
                return;
            }
        }
        match self.session.merge_supplier_paths(&paths, targets, add_all) {
            Ok(message) => {
                self.close_diff();
                self.last_action = message;
                self.reload_table();
                self.report_tabs.select(1);
                self.sync_title(ctx);
            }
            Err(error) => self.last_action = format!("合并失败：{error}"),
        }
    }

    fn diff_csv(&mut self, ctx: &mut Context) {
        let Some(diff) = self.diff.as_ref() else {
            return;
        };
        let mut text = String::from("Kind,Name,Status,Changes\r\n");
        for row in &diff.report.rows {
            let line = [
                row.kind.clone(),
                row.name.clone(),
                format!("{:?}", row.status),
                row.changes.join("; "),
            ]
            .iter()
            .map(|field| csv_escape(field))
            .collect::<Vec<_>>()
            .join(",");
            text.push_str(&line);
            text.push_str("\r\n");
        }
        self.write_file(
            ctx,
            "导出供应商差异 CSV / Supplier Diff CSV",
            "supplier-diff.csv",
            "csv",
            "CSV (*.csv)",
            &text,
        );
    }

    fn action_export_selected_ecu_arxml(&mut self, ctx: &mut Context) {
        let Some(key) = self.selected_key() else {
            self.last_action = "先在 ECU 页面选中一个 ECU".into();
            return;
        };
        if key.kind != Kind::Ecu {
            self.last_action = "请先选中 ECU 行".into();
            return;
        }
        let ecu = crate::model::EcuId(key.id);
        match self.session.export_matrix_ecu(ecu) {
            Ok(file) => {
                let headline = file.report.headline();
                self.reload_table();
                self.report_tabs.select(2);
                if file.content.is_empty() {
                    self.last_action = format!("ECU 抽取未写出：{headline}");
                    return;
                }
                if self.write_file(
                    ctx,
                    "导出 ECU 抽取 ARXML / Export ECU Extract",
                    &file.filename,
                    "arxml",
                    "ARXML (*.arxml)",
                    &file.content,
                ) {
                    self.last_action = format!("{} · {headline}", self.last_action);
                }
            }
            Err(error) => self.last_action = format!("ECU 抽取失败：{error}"),
        }
    }

    fn action_export_csv(&mut self, ctx: &mut Context) {
        let mut text = String::new();
        text.push_str(
            &self
                .data
                .columns
                .iter()
                .map(|column| csv_escape(&column.label))
                .collect::<Vec<_>>()
                .join(","),
        );
        text.push_str("\r\n");
        for &master in &self.display {
            if let Some(row) = self.data.rows.get(master) {
                let line = row
                    .cells
                    .iter()
                    .map(|cell| csv_escape(&cell.text))
                    .collect::<Vec<_>>()
                    .join(",");
                text.push_str(&line);
                text.push_str("\r\n");
            }
        }
        let filename = format!(
            "{}_{}.csv",
            crate::export::identifier(&self.session.project().name),
            self.page.title().replace(' ', "_")
        );
        self.write_file(
            ctx,
            "导出当前表 CSV / Export CSV",
            &filename,
            "csv",
            "CSV (*.csv)",
            &text,
        );
    }

    fn action_undo(&mut self, ctx: &mut Context) {
        if self.session.undo() {
            self.last_action = "已撤销".into();
            self.reload_table();
            self.sync_title(ctx);
        } else {
            self.last_action = "没有可撤销的操作".into();
        }
    }

    fn action_redo(&mut self, ctx: &mut Context) {
        if self.session.redo() {
            self.last_action = "已重做".into();
            self.reload_table();
            self.sync_title(ctx);
        } else {
            self.last_action = "没有可重做的操作".into();
        }
    }

    fn action_page(&mut self, page: Page, ctx: &mut Context) {
        if let Some(index) = ALL_PAGES.iter().position(|item| *item == page) {
            self.switch_page_index(index, ctx);
        }
    }

    fn start_project_task(&mut self, ctx: &mut Context, kind: TaskKind) {
        if self.task_running {
            self.last_action = "后台任务正在进行…".into();
            return;
        }
        let before = self.session.project().clone();
        let mut after = before.clone();
        let wake = self.wake.clone().unwrap_or_else(|| ctx.repaint_handle());
        let (tx, rx) = mpsc::channel();
        self.task_rx = Some(rx);
        self.task_running = true;
        self.task_progress.set_value(0.0);
        self.last_action = match kind {
            TaskKind::Generate => "后台生成接口中…".into(),
            TaskKind::Validate => "后台校验中…".into(),
        };
        std::thread::spawn(move || {
            let message = match kind {
                TaskKind::Generate => {
                    crate::model::apply_generation(&mut after);
                    crate::model::sync_encoding_catalog(&mut after);
                    let counts = after.counts();
                    format!(
                        "已生成接口：{} 个接口 · {} 个数据元素 · {} 个类型",
                        counts.interfaces, counts.elements, counts.types
                    )
                }
                TaskKind::Validate => {
                    crate::model::validate(&mut after);
                    if after.counts().elements > 0 {
                        after.stage = Stage::Validated;
                    }
                    let (errors, warnings) = after.problem_counts();
                    format!("校验完成：{errors} 个错误 · {warnings} 个警告")
                }
            };
            let _ = tx.send(TaskMessage::Project {
                before,
                after,
                message,
            });
            wake.request_repaint();
        });
    }

    fn drain_task(&mut self) {
        let mut result = None;
        let mut disconnected = false;
        if let Some(rx) = &self.task_rx {
            loop {
                match rx.try_recv() {
                    Ok(message) => {
                        result = Some(message);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        match result {
            Some(TaskMessage::Project {
                before,
                after,
                message,
            }) => {
                self.task_rx = None;
                self.task_running = false;
                self.task_progress.set_value(100.0);
                self.session.apply_project_task(before, after);
                self.last_action = message;
                self.reload_table();
                if self.task_kind_is_validate() {
                    self.report_tabs.select(1);
                }
            }
            Some(TaskMessage::Bridge { report, message }) => {
                self.task_rx = None;
                self.task_running = false;
                self.task_progress.set_value(100.0);
                self.session.set_bridge_report(report);
                self.last_action = message;
                self.reload_table();
            }
            Some(TaskMessage::BridgePreview {
                report,
                message,
                summary,
                arxml,
                model,
            }) => {
                self.task_rx = None;
                self.task_running = false;
                self.task_progress.set_value(100.0);
                self.session.set_bridge_report(report);
                self.bridge_preview = Some((summary, arxml, model));
                self.last_action = message;
                self.reload_table();
            }
            None if disconnected => {
                self.task_rx = None;
                self.task_running = false;
                self.task_progress.set_value(100.0);
                self.last_action = "后台任务意外结束".into();
            }
            _ => {}
        }
    }

    fn task_kind_is_validate(&self) -> bool {
        // The status message is enough to tell which task just completed; this
        // keeps the task channel simple.
        self.last_action.starts_with("校验完成")
    }

    fn apply_theme(&mut self, theme: UiTheme, ctx: &mut Context) {
        theme::set_theme(theme);
        ctx.set_background_color(palette().background);
        theme::persist_theme(ctx);
        self.last_action = format!("主题：{}", theme.label());
    }

    fn toggle_theme(&mut self, ctx: &mut Context) {
        let theme = theme::toggle_theme();
        ctx.set_background_color(palette().background);
        theme::persist_theme(ctx);
        self.last_action = format!("主题：{}", theme.label());
    }

    fn run_menu_action(&mut self, menu_idx: usize, item_idx: usize, ctx: &mut Context) {
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        match (menu_idx, item_idx) {
            (0, 0) => {
                self.project_path = None;
                self.last_action = self.session.reset_project();
                self.reload_table();
                self.sync_title(ctx);
            }
            (0, 1) => self.action_open_project(ctx),
            (0, 2) => {
                let _ = self.action_save_project(ctx, false);
            }
            (0, 3) => {
                let _ = self.action_save_project(ctx, true);
            }
            (0, 5) => self.action_undo(ctx),
            (0, 6) => self.action_redo(ctx),
            (0, 8) => self.action_load_sample(ctx),
            (0, 9) => self.open_palette(ctx),
            (0, 11) => self.request_quit(ctx),
            (1, 0) => self.action_import(ctx, false),
            (1, 1) => self.action_import(ctx, true),
            (1, 2) => self.action_compare_supplier(ctx),
            (1, 4) => self.start_project_task(ctx, TaskKind::Generate),
            (1, 5) => self.start_project_task(ctx, TaskKind::Validate),
            (1, 7) => self.action_schema(SchemaVersion::R21_11, ctx),
            (1, 8) => self.action_schema(SchemaVersion::R23_11, ctx),
            (1, 9) => self.action_schema(SchemaVersion::R4_3_1, ctx),
            (2, 0) => self.action_export_interface(ctx),
            (2, 1) => self.action_export_matrix(ctx),
            (2, 2) => self.open_form(ctx, FormPurpose::ExportScope),
            (2, 3) => self.action_export_csv(ctx),
            (2, 5) => self.open_form(ctx, FormPurpose::PickDbcNetwork),
            (2, 6) => self.open_form(ctx, FormPurpose::PickFibexNetwork),
            (2, 8) => self.action_export_selected_ecu_arxml(ctx),
            (2, 9) => self.open_form(ctx, FormPurpose::PickEcuDbc { ecu: None }),
            (2, 11) => self.open_form(ctx, FormPurpose::ExportEcus),
            (2, 12) => self.action_export_traceability(ctx),
            (2, 13) => self.action_page(Page::Export, ctx),
            (2, 14) => self.action_export_domains(ctx),
            (3, 0) => self.apply_theme(UiTheme::Roxy, ctx),
            (3, 1) => self.apply_theme(UiTheme::Orange, ctx),
            (3, 2) => self.apply_theme(UiTheme::Dark, ctx),
            (3, 4) => self.toggle_theme(ctx),
            (4, 0) => self.action_page(Page::Help, ctx),
            (4, 1) => {
                self.last_action =
                    "Roxy ARXML — AUTOSAR 通信矩阵与接口生成工作台 · canvat 原生窗口".into();
            }
            _ => {
                let _ = bounds;
            }
        }
    }

    fn run_context_action(&mut self, item_idx: usize, ctx: &mut Context) {
        let Some(action) = self.context_actions.get(item_idx).cloned() else {
            return;
        };
        match action {
            ContextAction::Noop => {}
            ContextAction::Edit => {
                if let Some(key) = self.selected_key() {
                    self.open_editor_for_key(ctx, key);
                } else {
                    self.activate_selected(ctx);
                }
            }
            ContextAction::Rename => {
                if let Some(key) = self.selected_key() {
                    self.open_form(ctx, FormPurpose::Rename { key });
                }
            }
            ContextAction::Delete => self.delete_selected(ctx),
            ContextAction::CopyName => {
                if let Some(row) = self.selected_row() {
                    let text = row
                        .cells
                        .first()
                        .map(|cell| cell.text.clone())
                        .unwrap_or_default();
                    if !text.is_empty() {
                        ctx.set_clipboard(text.clone());
                        self.last_action = format!("已复制名称：{text}");
                    }
                }
            }
            ContextAction::Description => {
                if let Some(key) = self.selected_key() {
                    self.open_form(ctx, FormPurpose::Description { key });
                }
            }
            ContextAction::ExportCsv => self.action_export_csv(ctx),
            ContextAction::Generate => self.start_project_task(ctx, TaskKind::Generate),
            ContextAction::Validate => self.start_project_task(ctx, TaskKind::Validate),
            ContextAction::ShowObject(key) => self.reveal_key(key, ctx),
            ContextAction::FilterNetwork(id, which) => {
                self.scope = Scope {
                    network: Some(id),
                    ecu: None,
                    direction: ScopeDirection::Either,
                };
                let page = if which == 0 { Page::Frames } else { Page::Pdus };
                self.action_page(page, ctx);
                self.reload_table();
            }
            ContextAction::FilterEcu(id, direction, which) => {
                self.scope = Scope {
                    network: None,
                    ecu: Some(id),
                    direction,
                };
                let page = if which == 0 {
                    Page::Frames
                } else {
                    Page::Signals
                };
                self.action_page(page, ctx);
                self.reload_table();
            }
            ContextAction::ShowFiltered(page, text) => {
                self.scope = Scope::default();
                self.action_page(page, ctx);
                self.filter_input.set_text(text.clone());
                self.rebuild_display();
                self.last_action = format!("筛选：{text}");
            }
            ContextAction::Visualize(frame_id, schedule) => {
                self.filter_input.set_text(format!("{}", frame_id));
                if let Some(index) = ALL_PAGES
                    .iter()
                    .position(|page| *page == Page::Visualization)
                {
                    self.filter_input.set_text("");
                    self.switch_page_index(index, ctx);
                    if let Some(frame) = self
                        .session
                        .project()
                        .comm
                        .frame(crate::model::FrameId(frame_id))
                    {
                        self.filter_input.set_text(frame.name.clone());
                        self.rebuild_display();
                        self.select_key(ObjectKey::new(Kind::Frame, frame_id));
                    }
                    self.last_action = if schedule {
                        "FlexRay 槽位调度".into()
                    } else {
                        "信号位布局".into()
                    };
                }
            }
            ContextAction::ClearScope => {
                self.scope = Scope::default();
                self.reload_table();
                self.last_action = "已清除范围筛选".into();
            }
            ContextAction::EditRules => {
                self.open_form(ctx, FormPurpose::Rules);
            }
            ContextAction::RuleOption(section, option) => {
                match self.session.apply_rule_choice(&section, &option) {
                    Ok(()) => {
                        self.last_action = format!("规则已应用：{section} → {option}");
                        self.reload_table();
                        self.sync_title(ctx);
                    }
                    Err(error) => self.last_action = format!("规则应用失败：{error}"),
                }
            }
            ContextAction::NewObject(kind) => match kind {
                Kind::DictionaryType => {
                    self.open_form(ctx, FormPurpose::DictionaryType { id: None })
                }
                Kind::DictionaryInterface => {
                    self.open_form(ctx, FormPurpose::DictionaryInterface { id: None })
                }
                Kind::DictionaryUnit => {
                    self.open_form(ctx, FormPurpose::DictionaryUnit { id: None })
                }
                Kind::SoftwareComponent => {
                    self.open_form(ctx, FormPurpose::SoftwareComponent { id: None })
                }
                Kind::SoftwarePort => self.open_form(ctx, FormPurpose::SoftwarePort { id: None }),
                _ => self.open_form(ctx, FormPurpose::Matrix { kind, id: None }),
            },
            ContextAction::OpenForm(purpose) => self.open_form(ctx, purpose),
            ContextAction::EditSocket(id) => {
                self.open_form(ctx, FormPurpose::Socket { id });
            }
            ContextAction::EditBundle(id) => {
                self.open_form(ctx, FormPurpose::Bundle { id });
            }
            ContextAction::EditSomeIp(id) => {
                self.open_form(ctx, FormPurpose::SomeIp { id });
            }
            ContextAction::EditGateway(id) => {
                self.open_form(ctx, FormPurpose::Gateway { id });
            }
            ContextAction::RenameRoutingGroup(name) => {
                self.open_form(ctx, FormPurpose::RoutingGroup { name });
            }
            ContextAction::DeleteRoutingGroup(name) => {
                match self.session.delete_routing_group(&name) {
                    Ok(count) => {
                        self.last_action = format!("已删除路由组 {name}（{count} 条路由可撤销）");
                        self.reload_table();
                        self.sync_title(ctx);
                    }
                    Err(error) => self.last_action = format!("删除失败：{error}"),
                }
            }
            ContextAction::ExportNetworkDbc(id) => {
                self.action_export_dbc_network(ctx, Some(crate::model::NetworkId(id)));
            }
            ContextAction::ExportNetworkFibex(id) => {
                self.action_export_fibex_network(ctx, Some(crate::model::NetworkId(id)));
            }
            ContextAction::ExportEcuExtract(id) => {
                match self.session.export_matrix_ecu(crate::model::EcuId(id)) {
                    Ok(file) => {
                        self.reload_table();
                        self.report_tabs.select(2);
                        self.sync_title(ctx);
                        if file.content.is_empty() {
                            self.last_action =
                                format!("ECU 抽取未写出：{}", file.report.headline());
                        } else if self.write_file(
                            ctx,
                            "导出 ECU 抽取 ARXML / Export ECU Extract",
                            &file.filename,
                            "arxml",
                            "ARXML (*.arxml)",
                            &file.content,
                        ) {
                            self.last_action =
                                format!("{} · {}", self.last_action, file.report.headline());
                        }
                    }
                    Err(error) => self.last_action = format!("ECU 抽取失败：{error}"),
                }
            }
            ContextAction::ExportEcuDbc(id) => {
                self.open_form(ctx, FormPurpose::PickEcuDbc { ecu: Some(id) });
            }
            ContextAction::ExportEcus => {
                self.open_form(ctx, FormPurpose::ExportEcus);
            }
            ContextAction::ExportScoped => {
                self.open_form(ctx, FormPurpose::ExportScope);
            }
            ContextAction::OpenDbcPick => {
                self.open_form(ctx, FormPurpose::PickDbcNetwork);
            }
            ContextAction::OpenFibexPick => {
                self.open_form(ctx, FormPurpose::PickFibexNetwork);
            }
            ContextAction::SetBaseline => self.action_set_baseline(ctx),
            ContextAction::ExportTraceability => self.action_export_traceability(ctx),
            ContextAction::CompareSupplier => self.action_compare_supplier(ctx),
            ContextAction::CompareInterface => self.action_compare_interface(ctx),
            ContextAction::CompareSwc => self.action_compare_swc(ctx),
            ContextAction::ConfirmTypes => {
                let message = self.session.confirm_types(&[]);
                self.last_action = message;
                self.reload_table();
                self.sync_title(ctx);
            }
            ContextAction::ClearTypeConfirmation(name) => {
                match self.session.clear_type_confirmation(&name) {
                    Ok(()) => {
                        self.last_action = format!("已清除 {name} 的人工确认");
                        self.reload_table();
                        self.sync_title(ctx);
                    }
                    Err(error) => self.last_action = format!("清除失败：{error}"),
                }
            }
            ContextAction::MergeUnit(source) => {
                self.open_form(ctx, FormPurpose::UnitMerge { source });
            }
        }
    }

    fn run_palette_action(&mut self, item_idx: usize, ctx: &mut Context) {
        let Some(command) = self.palette_commands.get(item_idx).copied() else {
            return;
        };
        match command {
            Command::LoadSample => self.action_load_sample(ctx),
            Command::OpenProject => self.action_open_project(ctx),
            Command::SaveProject => {
                let _ = self.action_save_project(ctx, false);
            }
            Command::Import => self.action_import(ctx, false),
            Command::Append => self.action_import(ctx, true),
            Command::Generate => self.start_project_task(ctx, TaskKind::Generate),
            Command::Validate => self.start_project_task(ctx, TaskKind::Validate),
            Command::ExportInterface => self.action_export_interface(ctx),
            Command::ExportMatrix => self.action_export_matrix(ctx),
            Command::ExportDomains => self.action_export_domains(ctx),
            Command::ExportSystem => self.action_export_system(ctx),
            Command::ExportPreBuild => self.action_export_prebuild(ctx),
            Command::BridgeProbe => self.action_bridge_probe(ctx),
            Command::BridgeReadModel => self.action_bridge_read_model(ctx),
            Command::BridgePreview => self.action_bridge_preview(ctx),
            Command::BridgeApply => self.action_bridge_apply(ctx),
            Command::ExportScoped => self.open_form(ctx, FormPurpose::ExportScope),
            Command::ExportCsv => self.action_export_csv(ctx),
            Command::ExportDbc => self.open_form(ctx, FormPurpose::PickDbcNetwork),
            Command::ExportFibex => self.open_form(ctx, FormPurpose::PickFibexNetwork),
            Command::ExportEcus => self.open_form(ctx, FormPurpose::ExportEcus),
            Command::ExportEcuDbc => self.open_form(ctx, FormPurpose::PickEcuDbc { ecu: None }),
            Command::ExportTraceability => self.action_export_traceability(ctx),
            Command::CompareSupplier => self.action_compare_supplier(ctx),
            Command::CompareProject => self.action_compare_project(ctx),
            Command::CompareInterface => self.action_compare_interface(ctx),
            Command::CompareSwc => self.action_compare_swc(ctx),
            Command::SetBaseline => self.action_set_baseline(ctx),
            Command::NewObject => self.new_object_for_current_page(ctx),
            Command::EditSelected => self.activate_selected(ctx),
            Command::DeleteSelected => self.delete_selected(ctx),
            Command::RenameSelected => {
                if let Some(key) = self.selected_key() {
                    self.open_form(ctx, FormPurpose::Rename { key });
                } else {
                    self.last_action = "先在表格中选中一个对象".into();
                }
            }
            Command::Description => {
                if let Some(key) = self.selected_key() {
                    self.open_form(ctx, FormPurpose::Description { key });
                } else {
                    self.last_action = "先在表格中选中一个对象".into();
                }
            }
            Command::Undo => self.action_undo(ctx),
            Command::Redo => self.action_redo(ctx),
            Command::Help => self.action_page(Page::Help, ctx),
            Command::Theme(theme) => self.apply_theme(theme, ctx),
            Command::Quit => self.request_quit(ctx),
            Command::Page(page) => self.action_page(page, ctx),
            Command::Object(key) => self.reveal_key(key, ctx),
        }
    }

    // -----------------------------------------------------------------------
    // Layer routing
    // -----------------------------------------------------------------------

    fn handle_layer_key(&mut self, id: LayerId, ev: canvat::KeyEvent, ctx: &mut Context) {
        if self.dialog_layer == Some(id) {
            let outcome = self
                .dialog
                .as_mut()
                .map(|dialog| dialog.handle_key(ev))
                .unwrap_or(canvat::DialogOutcome::Ignored);
            self.handle_dialog_outcome(id, outcome, ctx);
            return;
        }
        if self
            .modal_popup
            .as_ref()
            .is_some_and(|popup| popup.layer == id)
        {
            let keep = self
                .modal
                .as_mut()
                .map(|modal| modal.form.handle_popup_key(ev.key))
                .unwrap_or(false);
            if !keep {
                self.close_layer(id);
            }
            return;
        }
        if self.modal_layer == Some(id) {
            let Some(modal) = self.modal.as_mut() else {
                return;
            };
            let result = modal.form.handle_key(ev, ctx.ticks);
            let open_popup = result.open_popup;
            let popup_field = modal.form.open_popup_field();
            match result.action {
                Some(FormAction::Save) => self.submit_modal(ctx),
                Some(FormAction::Cancel) => self.close_modal(),
                Some(FormAction::Delete) => {
                    self.close_modal();
                    self.delete_selected(ctx);
                }
                None => {
                    if open_popup && let Some(field) = popup_field {
                        self.open_modal_popup(ctx, field);
                    }
                }
            }
            return;
        }
        if self.diff_layer == Some(id) {
            match ev.key {
                Key::Esc => self.close_diff(),
                Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown => {
                    let rect = self
                        .diff_layer
                        .and_then(|layer| self.layers.get(layer))
                        .map(|layer| layer.rect);
                    if let (Some(diff), Some(rect)) = (self.diff.as_mut(), rect) {
                        let area = diff_table_rect(rect);
                        diff.table.layout(area);
                        diff.table.handle_key(ev.key);
                    }
                }
                Key::Char(' ') => {
                    let index = self
                        .diff
                        .as_ref()
                        .and_then(|diff| diff.table.selected_row());
                    if let (Some(diff), Some(index)) = (self.diff.as_mut(), index) {
                        if let Some(row) = diff.report.rows.get(index)
                            && matches!(
                                row.status,
                                SupplierDiffStatus::Added | SupplierDiffStatus::Changed
                            )
                        {
                            let key = diff_key(&row.kind, &row.name);
                            if !diff.selected.remove(&key) {
                                diff.selected.insert(key);
                            }
                        }
                    }
                }
                Key::Enter if ev.ctrl => self.apply_diff(ctx, false),
                Key::Enter => self.apply_diff(ctx, false),
                Key::Char('a') | Key::Char('A') if !ev.ctrl && !ev.alt => {
                    if let Some(diff) = self.diff.as_mut() {
                        let keys: Vec<String> = diff
                            .report
                            .rows
                            .iter()
                            .filter(|row| {
                                matches!(
                                    row.status,
                                    SupplierDiffStatus::Added | SupplierDiffStatus::Changed
                                )
                            })
                            .map(|row| diff_key(&row.kind, &row.name))
                            .collect();
                        diff.selected = keys.into_iter().collect();
                    }
                }
                Key::Char('n') | Key::Char('N') => {
                    let added = self
                        .diff
                        .as_ref()
                        .map(|diff| diff.report.added)
                        .unwrap_or(0);
                    if added > 0 {
                        self.apply_diff(ctx, true);
                    }
                }
                Key::Char('c') | Key::Char('C') if !ev.ctrl => self.diff_csv(ctx),
                _ => {}
            }
            return;
        }
        if let Some((mid, idx, menu)) = self.menu_open.as_mut()
            && *mid == id
        {
            let menu_idx = *idx;
            let outcome = menu.handle_key(ev.key);
            match outcome {
                MenuOutcome::Close => self.close_layer(id),
                MenuOutcome::Activate(path) => {
                    self.close_layer(id);
                    if let Some(item) = path.leaf_index() {
                        self.run_menu_action(menu_idx, item, ctx);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.context_layer == Some(id) {
            let outcome = self.context_menu.handle_key(ev.key);
            match outcome {
                MenuOutcome::Close => self.close_layer(id),
                MenuOutcome::Activate(path) => {
                    self.close_layer(id);
                    if let Some(item) = path.leaf_index() {
                        self.run_context_action(item, ctx);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.palette_layer == Some(id) {
            let outcome = self.palette.handle_key(ev, ctx.ticks);
            match outcome {
                PaletteOutcome::Close => self.close_layer(id),
                PaletteOutcome::Activate(item) => {
                    self.close_layer(id);
                    self.run_palette_action(item, ctx);
                }
                _ => {}
            }
            return;
        }
        if self.confirm_layer == Some(id) {
            let outcome = self
                .confirm_dialog
                .as_mut()
                .map(|dialog| dialog.handle_key(ev))
                .unwrap_or(canvat::DialogOutcome::Ignored);
            self.handle_confirm_outcome(id, outcome, ctx);
            return;
        }
    }

    fn handle_layer_mouse(&mut self, id: LayerId, m: MouseEvent, ctx: &mut Context) {
        let Some(rect) = self.layers.get(id).map(|layer| layer.rect) else {
            return;
        };
        if self.tooltip.layer() == Some(id) {
            if matches!(
                m.kind,
                MouseKind::Down(_) | MouseKind::ScrollUp | MouseKind::ScrollDown
            ) {
                self.tooltip.clear();
            }
            return;
        }
        if self.dialog_layer == Some(id) {
            let outcome = self
                .dialog
                .as_mut()
                .map(|dialog| dialog.handle_mouse(rect, m))
                .unwrap_or(canvat::DialogOutcome::Ignored);
            self.handle_dialog_outcome(id, outcome, ctx);
            return;
        }
        if let Some(popup) = self
            .modal_popup
            .as_ref()
            .filter(|popup| popup.layer == id)
            .map(|popup| (popup.field, popup.layout))
        {
            let (field, layout) = popup;
            let keep = self
                .modal
                .as_mut()
                .map(|modal| modal.form.handle_popup_mouse(field, &layout, m))
                .unwrap_or(false);
            if !keep {
                self.close_layer(id);
            }
            return;
        }
        if self.modal_layer == Some(id) {
            let outcome = self
                .modal
                .as_mut()
                .map(|modal| modal.form.handle_mouse(rect, m, ctx.ticks));
            let Some(outcome) = outcome else {
                return;
            };
            match outcome.action {
                Some(FormAction::Save) => self.submit_modal(ctx),
                Some(FormAction::Cancel) => self.close_modal(),
                Some(FormAction::Delete) => {
                    self.close_modal();
                    self.delete_selected(ctx);
                }
                None => {
                    if let Some(field) = outcome.open_popup {
                        self.open_modal_popup(ctx, field);
                    }
                }
            }
            return;
        }
        if self.diff_layer == Some(id) {
            let area = diff_table_rect(rect);
            let toggled = self.diff.as_mut().and_then(|diff| {
                diff.table.layout(area);
                match diff.table.handle_mouse(area, m)? {
                    TableEvent::SelectCell { row, .. } | TableEvent::ActivateCell { row, .. } => {
                        Some(row)
                    }
                    _ => None,
                }
            });
            if let (Some(index), Some(diff)) = (toggled, self.diff.as_mut())
                && let Some(entry) = diff.report.rows.get(index)
            {
                let status = entry.status;
                let key = diff_key(&entry.kind, &entry.name);
                let eligible = matches!(
                    status,
                    SupplierDiffStatus::Added | SupplierDiffStatus::Changed
                );
                if eligible && !diff.selected.remove(&key) {
                    diff.selected.insert(key);
                }
            }
            return;
        }
        if let Some((mid, idx, menu)) = self.menu_open.as_mut()
            && *mid == id
        {
            let menu_idx = *idx;
            let outcome = menu.handle_mouse(rect, m);
            match outcome {
                MenuOutcome::Close => self.close_layer(id),
                MenuOutcome::Activate(path) => {
                    self.close_layer(id);
                    if let Some(item) = path.leaf_index() {
                        self.run_menu_action(menu_idx, item, ctx);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.context_layer == Some(id) {
            let outcome = self.context_menu.handle_mouse(rect, m);
            match outcome {
                MenuOutcome::Close => self.close_layer(id),
                MenuOutcome::Activate(path) => {
                    self.close_layer(id);
                    if let Some(item) = path.leaf_index() {
                        self.run_context_action(item, ctx);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.palette_layer == Some(id) {
            let (input_rect, list_rect) = palette_layout(rect);
            let was_dragging = self.palette.input().is_mouse_dragging();
            let over_input = input_rect.contains(m.x, m.y);
            if over_input || was_dragging {
                ctx.set_cursor(PointerShape::IBeam);
            }
            if over_input || was_dragging {
                let handled = self
                    .palette
                    .input_mut()
                    .handle_mouse(input_rect, m, ctx.ticks);
                if handled || was_dragging || self.palette.input().is_mouse_dragging() {
                    return;
                }
            }
            let outcome = self.palette.handle_mouse(list_rect, m);
            match outcome {
                PaletteOutcome::Close => self.close_layer(id),
                PaletteOutcome::Activate(item) => {
                    self.close_layer(id);
                    self.run_palette_action(item, ctx);
                }
                _ => {}
            }
            return;
        }
        if self.confirm_layer == Some(id) {
            let outcome = self
                .confirm_dialog
                .as_mut()
                .map(|dialog| dialog.handle_mouse(rect, m))
                .unwrap_or(canvat::DialogOutcome::Ignored);
            self.handle_confirm_outcome(id, outcome, ctx);
            return;
        }
    }

    fn handle_confirm_outcome(
        &mut self,
        id: LayerId,
        outcome: canvat::DialogOutcome,
        ctx: &mut Context,
    ) {
        match outcome {
            canvat::DialogOutcome::Changed | canvat::DialogOutcome::Ignored => {}
            canvat::DialogOutcome::Dismissed => self.close_layer(id),
            canvat::DialogOutcome::Selected(0) => {
                if self.action_save_project(ctx, false) {
                    ctx.quit();
                }
            }
            canvat::DialogOutcome::Selected(1) => ctx.quit(),
            canvat::DialogOutcome::Selected(_) => self.close_layer(id),
        }
    }

    // -----------------------------------------------------------------------
    // Base events
    // -----------------------------------------------------------------------

    fn handle_base_key(&mut self, ev: canvat::KeyEvent, ctx: &mut Context) {
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        if ev.ctrl && !ev.alt {
            if ev.is_ctrl('0') {
                self.splits = Splits::new();
                self.last_action = "已重置分栏布局".into();
                return;
            }
            if ev.is_ctrl('1') {
                self.splits.left.toggle_collapsed();
                self.last_action = if self.splits.left.is_collapsed() {
                    "页面栏已折叠".into()
                } else {
                    "页面栏已展开".into()
                };
                return;
            }
            if ev.is_ctrl('2') {
                self.splits.right.toggle_collapsed();
                self.last_action = if self.splits.right.is_collapsed() {
                    "属性栏已折叠".into()
                } else {
                    "属性栏已展开".into()
                };
                return;
            }
            if ev.is_ctrl('3') {
                self.splits.bottom.toggle_collapsed();
                self.last_action = if self.splits.bottom.is_collapsed() {
                    "报告栏已折叠".into()
                } else {
                    "报告栏已展开".into()
                };
                return;
            }
            if ev.is_ctrl('k') {
                self.open_palette(ctx);
                return;
            }
            if ev.is_ctrl('o') {
                self.action_open_project(ctx);
                return;
            }
            if ev.is_ctrl('s') {
                let _ = self.action_save_project(ctx, false);
                return;
            }
            if ev.is_ctrl('g') {
                self.start_project_task(ctx, TaskKind::Generate);
                return;
            }
            if ev.is_ctrl('r') {
                self.start_project_task(ctx, TaskKind::Validate);
                return;
            }
            if ev.is_ctrl('z') {
                self.action_undo(ctx);
                return;
            }
            if ev.is_ctrl('y') {
                self.action_redo(ctx);
                return;
            }
            if ev.is_ctrl('e') {
                if ev.shift {
                    self.action_export_matrix(ctx);
                } else {
                    self.action_export_interface(ctx);
                }
                return;
            }
            if ev.is_ctrl('d') {
                if let Some(key) = self.selected_key() {
                    self.open_form(ctx, FormPurpose::Description { key });
                } else {
                    self.last_action = "先在表格中选中一个对象".into();
                }
                return;
            }
            if ev.is_ctrl('t') {
                self.toggle_theme(ctx);
                return;
            }
        }
        if !ev.ctrl && !ev.alt && matches!(ev.key, Key::Insert) {
            self.new_object_for_current_page(ctx);
            return;
        }
        if self.focus == Focus::Table && !ev.ctrl && !ev.alt && matches!(ev.key, Key::Delete) {
            self.delete_selected(ctx);
            return;
        }
        if self.focus == Focus::Table && matches!(ev.key, Key::F(2)) {
            if let Some(key) = self.selected_key()
                && matches!(
                    key.kind,
                    Kind::Ecu
                        | Kind::Network
                        | Kind::Frame
                        | Kind::Pdu
                        | Kind::Signal
                        | Kind::SignalGroup
                        | Kind::DictionaryType
                        | Kind::DictionaryInterface
                        | Kind::DictionaryUnit
                        | Kind::SoftwareComponent
                        | Kind::SoftwarePort
                )
            {
                self.open_form(ctx, FormPurpose::Rename { key });
            } else {
                self.last_action = "当前选中对象不能重命名".into();
            }
            return;
        }
        if !ev.ctrl && !ev.alt && matches!(ev.key, Key::Tab) {
            self.cycle_focus(ev.shift);
            return;
        }
        if matches!(ev.key, Key::BackTab) {
            self.cycle_focus(true);
            return;
        }
        if !ev.ctrl && !ev.alt && matches!(ev.key, Key::Esc) {
            if self.focus == Focus::Filter && !self.filter_input.text().is_empty() {
                self.filter_input.set_text("");
                self.rebuild_display();
                self.last_action = "已清除筛选".into();
            } else {
                self.request_quit(ctx);
            }
            return;
        }
        match self.focus {
            Focus::Pages => {
                if self.pages.handle_key(ev.key, false) {
                    self.switch_page_index(self.pages.selected(), ctx);
                }
            }
            Focus::Filter => {
                let before = self.filter_input.text().to_string();
                if self.filter_input.handle_key(ev, ctx.ticks) && self.filter_input.text() != before
                {
                    self.rebuild_display();
                    self.last_action = format!(
                        "筛选：{} · {} 行",
                        self.filter_input.text(),
                        self.display.len()
                    );
                }
            }
            Focus::Table => match self.table.handle_key(ev.key) {
                Some(TableEvent::ActivateCell { .. }) => {
                    self.activate_selected(ctx);
                }
                Some(TableEvent::Cancel) => self.set_focus(Focus::Pages),
                Some(TableEvent::SortChanged { col, ascending }) => {
                    self.apply_sort_event(col, ascending);
                }
                Some(TableEvent::SortCleared { col }) => {
                    self.apply_sort_cleared(col);
                }
                _ => {}
            },
            Focus::ReportTabs => {
                if self.report_tabs.handle_key(ev.key, true) {
                    self.last_action = "切换报告标签".into();
                }
            }
            _ => {}
        }
        let _ = bounds;
    }

    fn route_open_menu_mouse(&mut self, m: MouseEvent, ctx: &mut Context) -> bool {
        if let Some((id, idx, _)) = self.menu_open.as_ref().map(|(id, idx, _)| (*id, *idx, ())) {
            let Some(rect) = self.layers.get(id).map(|layer| layer.rect) else {
                return false;
            };
            let inside = rect.contains(m.x, m.y);
            match m.kind {
                MouseKind::Move => {
                    if !inside && let Some((_, _, menu)) = self.menu_open.as_mut() {
                        menu.handle_mouse(rect, m);
                    }
                    return false;
                }
                MouseKind::Drag(MouseButton::Left) => {
                    if inside {
                        self.menu_drag_in = true;
                    }
                    let outcome = self
                        .menu_open
                        .as_mut()
                        .map(|(_, _, menu)| menu.handle_mouse(rect, m))
                        .unwrap_or(MenuOutcome::Ignored);
                    match outcome {
                        MenuOutcome::Close => self.close_layer(id),
                        MenuOutcome::Activate(path) => {
                            self.close_layer(id);
                            if let Some(item) = path.leaf_index() {
                                self.run_menu_action(idx, item, ctx);
                            }
                        }
                        _ => {}
                    }
                    return true;
                }
                MouseKind::Up(MouseButton::Left) => {
                    let plain_trigger = self
                        .menu_trigger
                        .is_some_and(|trigger| trigger.contains(m.x, m.y))
                        && !self.menu_drag_in;
                    self.menu_trigger = None;
                    self.menu_drag_in = false;
                    if plain_trigger {
                        return true;
                    }
                    let outcome = self
                        .menu_open
                        .as_mut()
                        .map(|(_, _, menu)| menu.handle_mouse(rect, m))
                        .unwrap_or(MenuOutcome::Ignored);
                    match outcome {
                        MenuOutcome::Close => self.close_layer(id),
                        MenuOutcome::Activate(path) => {
                            self.close_layer(id);
                            if let Some(item) = path.leaf_index() {
                                self.run_menu_action(idx, item, ctx);
                            }
                        }
                        _ => {}
                    }
                    return true;
                }
                _ => {}
            }
            return false;
        }
        if let Some(id) = self.context_layer {
            let Some(rect) = self.layers.get(id).map(|layer| layer.rect) else {
                return false;
            };
            let inside = rect.contains(m.x, m.y);
            match m.kind {
                MouseKind::Move => {
                    if !inside {
                        let _ = self.context_menu.handle_mouse(rect, m);
                    }
                    return false;
                }
                MouseKind::Drag(MouseButton::Left) | MouseKind::Up(MouseButton::Left) => {
                    let outcome = self.context_menu.handle_mouse(rect, m);
                    match outcome {
                        MenuOutcome::Close => self.close_layer(id),
                        MenuOutcome::Activate(path) => {
                            self.close_layer(id);
                            if let Some(item) = path.leaf_index() {
                                self.run_context_action(item, ctx);
                            }
                        }
                        _ => {}
                    }
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn handle_base_mouse(&mut self, m: MouseEvent, ctx: &mut Context) {
        let layout = base_layout(ctx.width, ctx.height, &self.splits);
        if layout.menu.is_empty() {
            return;
        }
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        let down = matches!(m.kind, MouseKind::Down(MouseButton::Left));
        // Text selection drags in inputs keep receiving events after the
        // pointer leaves the input rectangle, just like canvat's own examples.
        if self.filter_input.is_mouse_dragging() {
            self.tooltip.clear();
            ctx.set_cursor(PointerShape::IBeam);
            self.filter_input.handle_mouse(layout.filter, m, ctx.ticks);
            return;
        }
        // An active pointer drag owns all mouse events until release. In
        // particular, dragging a table scrollbar across the bottom split
        // divider must keep scrolling and keep its cursor instead of letting
        // the divider turn it into a vertical resize or swallow Up/Drag.
        if let Some(capture) = self.drag_capture() {
            self.tooltip.clear();
            match capture {
                DragCapture::Table => self.handle_table_mouse(layout.table, m, ctx),
                DragCapture::Inspector => {
                    let scroll_lane = inspector_scroll_lane(layout.inspector);
                    self.inspector_scroll.handle_mouse(scroll_lane, m);
                }
            }
            return;
        }
        let inspector_link = if layout.inspector.contains(m.x, m.y) {
            self.inspector_links
                .iter()
                .find(|(link_rect, _)| link_rect.contains(m.x, m.y))
                .map(|(_, target)| *target)
        } else {
            None
        };
        if self.inspector_hover != inspector_link {
            self.inspector_hover = inspector_link;
        }

        // Overlay dividers share their boundary with adjacent content rows
        // and columns. Offer the event to clickable content first so the
        // divider's near-boundary hit band never steals clicks or hover from
        // tabs, table cells/headers/scrollbars, page rows or inspector links.
        let content_claimed = self.pointer_claims_content(&layout, m, inspector_link);
        let split_was_dragging = self.splits.dragging();
        let mut split_event = None;
        if let Some(event) =
            self.splits
                .left
                .handle_mouse_low_priority(layout.body, m, content_claimed)
        {
            split_event = Some(("页面栏", event));
        }
        if !self.splits.left.is_dragging()
            && let Some(event) = self.splits.right.handle_mouse_low_priority(
                layout.bottom_split.first,
                m,
                content_claimed,
            )
        {
            split_event = Some(("属性栏", event));
        }
        if !self.splits.left.is_dragging()
            && !self.splits.right.is_dragging()
            && let Some(event) = self.splits.bottom.handle_mouse_low_priority(
                layout.left_split.second,
                m,
                content_claimed,
            )
        {
            split_event = Some(("报告栏", event));
        }
        let split_dragging = self.splits.dragging();
        let on_left = self.splits.left.is_hovered();
        let on_right = self.splits.right.is_hovered();
        let on_bottom = self.splits.bottom.is_hovered();

        if layout.filter.contains(m.x, m.y) {
            ctx.set_cursor(PointerShape::IBeam);
        } else if layout.menu.contains(m.x, m.y)
            || layout.pages.contains(m.x, m.y)
            || layout.table.contains(m.x, m.y)
            || layout.report_tabs.contains(m.x, m.y)
            || inspector_link.is_some()
        {
            ctx.set_cursor(PointerShape::Hand);
        } else {
            ctx.set_cursor(PointerShape::Arrow);
        }

        let over_table_resize = if layout.table.is_empty() {
            false
        } else {
            let table_layout = self.table.layout(layout.table);
            self.table.pointer_shape_at_mouse(&table_layout, m) == PointerShape::ResizeHorizontal
        };
        if on_left
            || on_right
            || self.splits.left.is_dragging()
            || self.splits.right.is_dragging()
            || over_table_resize
        {
            ctx.set_cursor(PointerShape::ResizeHorizontal);
        } else if on_bottom || self.splits.bottom.is_dragging() {
            ctx.set_cursor(PointerShape::ResizeVertical);
        }
        if split_was_dragging
            || split_dragging
            || on_left
            || on_right
            || on_bottom
            || split_event.is_some()
        {
            self.tooltip.clear();
            if let Some((panel, event)) = split_event {
                match event {
                    SplitEvent::Reset => self.last_action = format!("{panel}分隔条已重置"),
                    SplitEvent::Resized => self.last_action = format!("已调整{panel}大小"),
                    SplitEvent::Collapsed(collapsed) => {
                        self.last_action = if collapsed {
                            format!("{panel}已折叠")
                        } else {
                            format!("{panel}已展开")
                        };
                    }
                    SplitEvent::GripMenuAction(_) => {}
                }
            }
            return;
        }

        if matches!(m.kind, MouseKind::Move) {
            self.update_table_tooltip(&layout, m, ctx);
        } else if matches!(
            m.kind,
            MouseKind::Down(_) | MouseKind::Drag(_) | MouseKind::ScrollUp | MouseKind::ScrollDown
        ) {
            self.tooltip.clear();
        }

        if down && let Some(target) = inspector_link {
            self.tooltip.clear();
            self.reveal_key(target, ctx);
            return;
        }

        let scroll_lane = inspector_scroll_lane(layout.inspector);
        if self.inspector_scroll.handle_mouse(scroll_lane, m) {
            self.tooltip.clear();
            return;
        }
        if layout.inspector.contains(m.x, m.y)
            && self.inspector_scroll.handle_wheel(m, WHEEL_STEP as u16)
        {
            self.tooltip.clear();
            return;
        }

        match self.menu_bar.handle_mouse(layout.menu, m) {
            MenuBarOutcome::Open(idx) => {
                let restore = if self.focus == Focus::MenuBar {
                    Focus::Table
                } else {
                    self.focus
                };
                let trigger = matches!(m.kind, MouseKind::Down(MouseButton::Left))
                    .then(|| self.menu_bar.item_rect(layout.menu, idx))
                    .flatten();
                self.open_top_menu(idx, bounds, restore, trigger);
                return;
            }
            MenuBarOutcome::Switch(idx) => {
                let restore = self
                    .menu_open
                    .as_ref()
                    .and_then(|_| Some(Focus::Table))
                    .unwrap_or(Focus::Table);
                self.open_top_menu(idx, bounds, restore, None);
                return;
            }
            MenuBarOutcome::Close => {
                if let Some((id, _, _)) = self.menu_open {
                    self.close_layer(id);
                }
                self.menu_bar.close();
            }
            _ => {}
        }

        if matches!(m.kind, MouseKind::ScrollUp | MouseKind::ScrollDown)
            && layout.left.contains(m.x, m.y)
        {
            self.pages.set_viewport(layout.pages.h);
            if self.pages.handle_wheel(m) {
                self.switch_page_index(self.pages.selected(), ctx);
            }
            return;
        }

        if down && layout.pages.contains(m.x, m.y) {
            self.set_focus(Focus::Pages);
            self.pages.set_viewport(layout.pages.h);
            if let Some(ListEvent::Selected(idx) | ListEvent::Activated(idx)) =
                self.pages.handle_mouse(layout.pages, m)
            {
                self.switch_page_index(idx, ctx);
                return;
            }
        }

        if layout.filter.contains(m.x, m.y) {
            if down {
                self.set_focus(Focus::Filter);
            }
            ctx.set_cursor(PointerShape::IBeam);
            self.filter_input.handle_mouse(layout.filter, m, ctx.ticks);
            return;
        }

        if down && layout.report_tabs.contains(m.x, m.y) {
            self.set_focus(Focus::ReportTabs);
        }
        self.report_tabs.handle_mouse(layout.report_tabs, m);

        let in_table = layout.table.contains(m.x, m.y);
        if in_table && down {
            self.set_focus(Focus::Table);
        }
        if in_table
            || matches!(
                m.kind,
                MouseKind::Drag(MouseButton::Left) | MouseKind::Up(MouseButton::Left)
            )
        {
            self.handle_table_mouse(layout.table, m, ctx);
        }
    }

    fn pointer_claims_content(
        &mut self,
        layout: &BaseLayout,
        m: MouseEvent,
        inspector_link: Option<ObjectKey>,
    ) -> bool {
        if layout.filter.contains(m.x, m.y)
            || self.pages.hit(layout.pages, m.x, m.y).is_some()
            || self.report_tabs.hit(layout.report_tabs, m.x, m.y).is_some()
            || inspector_link.is_some()
        {
            return true;
        }
        if layout.inspector.contains(m.x, m.y) {
            let lane = inspector_scroll_lane(layout.inspector);
            if lane.contains(m.x, m.y) && self.inspector_scroll.can_scroll_y() {
                return true;
            }
        }
        if !layout.table.is_empty() {
            let table_layout = self.table.layout(layout.table);
            return self.table.hit_mouse(&table_layout, m).is_some();
        }
        false
    }

    fn drag_capture(&self) -> Option<DragCapture> {
        if self.table.is_dragging() {
            Some(DragCapture::Table)
        } else if self.inspector_scroll.is_dragging() {
            Some(DragCapture::Inspector)
        } else {
            None
        }
    }

    fn handle_table_mouse(&mut self, area: Rect, m: MouseEvent, ctx: &mut Context) {
        if let Some(event) = self.table.handle_mouse(area, m) {
            match event {
                TableEvent::SelectCell { .. } => {
                    self.set_focus(Focus::Table);
                }
                TableEvent::ActivateCell { .. } => {
                    self.set_focus(Focus::Table);
                    self.activate_selected(ctx);
                }
                TableEvent::ContextMenu { .. } => {
                    self.set_focus(Focus::Table);
                    let bounds = Rect::new(0, 0, ctx.width, ctx.height);
                    self.open_context_menu(Rect::new(m.x, m.y, 1, 1), bounds);
                }
                TableEvent::SortChanged { col, ascending } => {
                    self.apply_sort_event(col, ascending);
                }
                TableEvent::SortCleared { col } => {
                    self.apply_sort_cleared(col);
                }
                TableEvent::ColumnResized { col, width } => {
                    self.last_action = format!("列 {} 宽度：{width}", col + 1);
                }
                TableEvent::Scrolled | TableEvent::HeaderClick { .. } | TableEvent::Cancel => {}
            }
        }
    }

    fn apply_sort_event(&mut self, col: usize, ascending: bool) {
        self.rebuild_display();
        self.last_action = format!(
            "按第 {} 列排序（{}）",
            col + 1,
            if ascending { "升序" } else { "降序" }
        );
    }

    fn apply_sort_cleared(&mut self, col: usize) {
        self.rebuild_display();
        self.last_action = format!("已取消第 {} 列排序（恢复原始顺序）", col + 1);
    }
}

impl NativeApp {
    fn dispatch_event(&mut self, ctx: &mut Context, event: Event) {
        if self.wake.is_none() {
            self.wake = Some(ctx.repaint_handle());
        }
        self.sync_title(ctx);
        match event {
            Event::Key(ev) => {
                if !self.layers.is_empty() {
                    match self.layers.route_key(ev.key) {
                        OverlayRoute::Consumed => return,
                        OverlayRoute::Closed(closed) | OverlayRoute::ClosedPassThrough(closed) => {
                            self.handle_closed(closed);
                            return;
                        }
                        OverlayRoute::Layer(id) => {
                            self.handle_layer_key(id, ev, ctx);
                            return;
                        }
                        OverlayRoute::Base => {}
                    }
                }
                self.handle_base_key(ev, ctx);
            }
            Event::Mouse(m) => {
                if self.route_open_menu_mouse(m, ctx) {
                    return;
                }
                loop {
                    if self.layers.is_empty() {
                        break;
                    }
                    match self.layers.route_mouse(m) {
                        OverlayRoute::Layer(id) => {
                            self.handle_layer_mouse(id, m, ctx);
                            return;
                        }
                        OverlayRoute::Consumed => return,
                        OverlayRoute::Closed(closed) => {
                            self.handle_closed(closed);
                            return;
                        }
                        OverlayRoute::ClosedPassThrough(closed) => {
                            self.handle_closed(closed);
                        }
                        OverlayRoute::Base => break,
                    }
                }
                if ctx.width >= MIN_W && ctx.height >= MIN_H {
                    self.handle_base_mouse(m, ctx);
                }
            }
            Event::Paste(text) => {
                if self.modal_popup.is_some() {
                    if let Some(modal) = self.modal.as_mut() {
                        for ch in text.chars() {
                            modal.form.handle_popup_key(Key::Char(ch));
                        }
                    }
                } else if self.modal_layer.is_some() {
                    if let Some(modal) = self.modal.as_mut() {
                        modal.form.handle_paste(&text, ctx.ticks);
                    }
                } else if self.palette_layer.is_some() {
                    self.palette.input_mut().paste(&text);
                    let query = self.palette.input().text().to_string();
                    self.palette.set_query(&query);
                } else if self.focus == Focus::Filter {
                    self.filter_input.paste(&text);
                    self.filter_input.touch(ctx.ticks);
                    self.rebuild_display();
                }
            }
            Event::Composition(text) => {
                if self.modal_popup.is_none() && self.modal_layer.is_some() {
                    if let Some(modal) = self.modal.as_mut() {
                        modal.form.handle_composition(text);
                    }
                } else if self.modal_popup.is_none() && self.palette_layer.is_some() {
                    self.palette
                        .input_mut()
                        .set_composition(text.unwrap_or_default());
                } else if self.modal_popup.is_none() && self.focus == Focus::Filter {
                    self.filter_input.set_composition(text.unwrap_or_default());
                    self.filter_input.touch(ctx.ticks);
                }
            }
            Event::FilesDropped(paths) => {
                if let Some(path) = paths.first() {
                    if crate::project::is_project_path(path) {
                        match self.session.open_project_path(path) {
                            Ok(message) => {
                                self.project_path = Some(path.clone());
                                self.last_action = message;
                                self.reload_table();
                                self.report_tabs.select(0);
                            }
                            Err(error) => self.last_action = format!("打开失败：{error}"),
                        }
                    } else {
                        let append = !self.session.project().is_empty();
                        let result = if append {
                            self.session.append_paths(&paths)
                        } else {
                            self.session.import_paths(&paths)
                        };
                        match result {
                            Ok(message) => {
                                self.last_action = message;
                                self.reload_table();
                                self.report_tabs.select(0);
                            }
                            Err(error) => self.last_action = format!("导入失败：{error}"),
                        }
                    }
                }
            }
            Event::Blur => {
                self.table.cancel_drag();
                ctx.reset_cursor();
                let closed = self.layers.on_blur();
                for layer in closed {
                    self.handle_closed(layer);
                }
            }
            Event::Resize(w, h) => {
                let bounds = Rect::new(0, 0, w, h);
                let closed = self.layers.on_resize(bounds);
                for layer in closed {
                    self.handle_closed(layer);
                }
            }
            Event::CloseRequested => {
                if self.session.snapshot().dirty {
                    if self.confirm_layer.is_none() {
                        self.open_confirm(ctx);
                    }
                    ctx.cancel_close();
                }
            }
            Event::Wake | Event::Tick => {
                self.ticks = ctx.ticks;
                self.drain_task();
                self.maybe_autosave();
            }
        }
    }
}

impl App for NativeApp {
    fn update(&mut self, ctx: &mut Context, event: Event) {
        if matches!(event, Event::Blur | Event::Key(_)) {
            self.tooltip.clear();
            let bounds = Rect::new(0, 0, ctx.width, ctx.height);
            self.tooltip.sync(ctx.ticks, bounds, &mut self.layers);
        }
        self.dispatch_event(ctx, event);
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        self.tooltip.sync(ctx.ticks, bounds, &mut self.layers);
    }

    fn draw(&mut self, view: &mut View<'_>) {
        draw_ui(self, view);
    }
}

// ---------------------------------------------------------------------------
// Dialogs
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn pick_open_files(
    handle: Option<usize>,
    title: &str,
    filters: Vec<(&str, &str)>,
    multiple: bool,
) -> Result<Option<Vec<PathBuf>>, String> {
    let dialog = OpenFileDialog::new()
        .title(title)
        .filters(
            filters
                .into_iter()
                .map(|(name, pattern)| FileDialogFilter::new(name, pattern))
                .collect(),
        )
        .multiple(multiple);
    dialog.show(handle).map_err(|error| error.to_string())
}

#[cfg(not(windows))]
fn pick_open_files(
    _handle: Option<usize>,
    _title: &str,
    _filters: Vec<(&str, &str)>,
    _multiple: bool,
) -> Result<Option<Vec<PathBuf>>, String> {
    Err("原生文件对话框需要 Windows 窗口后端".into())
}

#[cfg(windows)]
fn pick_save_file(
    handle: Option<usize>,
    title: &str,
    suggested: &str,
    ext: &str,
    filter_name: &str,
) -> Result<Option<PathBuf>, String> {
    let pattern = format!("*.{ext}");
    SaveFileDialog::new()
        .title(title)
        .filter(filter_name, pattern)
        .filter("所有文件 All files", "*.*")
        .initial_file(suggested.to_string())
        .default_extension(ext)
        .overwrite_prompt(true)
        .show(handle)
        .map_err(|error| error.to_string())
}

#[cfg(not(windows))]
fn pick_save_file(
    _handle: Option<usize>,
    _title: &str,
    _suggested: &str,
    _ext: &str,
    _filter_name: &str,
) -> Result<Option<PathBuf>, String> {
    Err("原生文件对话框需要 Windows 窗口后端".into())
}

fn native_bridge_workspace() -> PathBuf {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    std::env::temp_dir()
        .join("roxy-arxml-bridge")
        .join(format!("ui-{}-{millis}", std::process::id()))
}

fn bridge_status_text(status: crate::bridge::protocol::BridgeStatus) -> &'static str {
    match status {
        crate::bridge::protocol::BridgeStatus::Ok => "成功",
        crate::bridge::protocol::BridgeStatus::NeedsReview => "需复核",
        crate::bridge::protocol::BridgeStatus::Failed => "失败",
        crate::bridge::protocol::BridgeStatus::Unsupported => "不支持",
        crate::bridge::protocol::BridgeStatus::Cancelled => "已取消",
    }
}

fn bridge_diagnostic_rows(run: &crate::bridge::runner::BridgeRun) -> Vec<(String, String)> {
    run.response
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let mut value = diagnostic.message.clone();
            if let Some(suggestion) = &diagnostic.suggestion {
                value.push_str(" — ");
                value.push_str(suggestion);
            }
            (
                format!("诊断 {} [{:?}]", diagnostic.code, diagnostic.severity),
                value,
            )
        })
        .collect()
}

fn bridge_tail_row(run: &crate::bridge::runner::BridgeRun, rows: &mut Vec<(String, String)>) {
    let text = if !run.stderr.trim().is_empty() {
        run.stderr.trim()
    } else {
        run.stdout.trim()
    };
    if text.is_empty() {
        return;
    }
    let tail: String = {
        let count = text.chars().count();
        if count > 600 {
            text.chars().skip(count - 600).collect()
        } else {
            text.to_string()
        }
    };
    rows.push(("MATLAB 输出".into(), tail));
}

fn bridge_probe_report(run: &crate::bridge::runner::BridgeRun) -> (BridgeReport, String) {
    let mut rows = vec![];
    if let Some(environment) = &run.response.environment {
        rows.push((
            "MATLAB 版本".into(),
            format!(
                "{} ({}, {})",
                environment.matlab_version, environment.matlab_release, environment.platform
            ),
        ));
        rows.push((
            "Simulink / AUTOSAR Blockset".into(),
            format!(
                "Simulink {} · AUTOSAR Blockset {} · License {}",
                if environment.simulink {
                    "可用"
                } else {
                    "缺失"
                },
                if environment.autosar_blockset {
                    "可用"
                } else {
                    "缺失"
                },
                if environment.license_ok {
                    "有效"
                } else {
                    "不可用"
                }
            ),
        ));
        rows.push((
            "官方 API 能力".into(),
            if environment.capabilities.is_empty() {
                "—".into()
            } else {
                environment.capabilities.join(", ")
            },
        ));
    }
    rows.extend(bridge_diagnostic_rows(run));
    if !run.response.is_success()
        && !run
            .response
            .diagnostics
            .iter()
            .any(|d| d.severity == crate::bridge::protocol::BridgeSeverity::Error)
    {
        bridge_tail_row(run, &mut rows);
    }
    let headline = format!(
        "MATLAB Bridge {} — {}",
        bridge_status_text(run.response.status),
        if run.response.is_success() {
            "环境与官方 API 可用"
        } else {
            "请查看诊断行"
        }
    );
    (
        BridgeReport {
            headline: headline.clone(),
            rows,
        },
        format!("MATLAB 探测完成：{headline}"),
    )
}

fn bridge_preview_report(
    summary: &crate::bridge::sync::PreviewSummary,
    run: &crate::bridge::runner::BridgeRun,
) -> (BridgeReport, String) {
    let mut rows = vec![
        ("预览令牌".into(), summary.preview_token.clone()),
        ("AUTOSAR 组件".into(), summary.component_path.clone()),
        (
            "冲突 / 需复核".into(),
            format!(
                "{} conflict(s) · requires_review={}",
                summary.conflicts, summary.requires_review
            ),
        ),
    ];
    for change in &summary.changes {
        let label = format!(
            "{}变更 [{}] {} {}",
            if change.conflict { "冲突 " } else { "" },
            change.id,
            change.kind,
            change.area
        );
        let mut value = format!("{} — {}", change.path, change.detail);
        if let Some(reason) = &change.conflict_reason {
            value.push_str(" · ");
            value.push_str(reason);
        }
        rows.push((label, value));
    }
    rows.extend(bridge_diagnostic_rows(run));
    if !run.response.is_success() {
        bridge_tail_row(run, &mut rows);
    }
    let headline = format!(
        "MATLAB 更新预览{}：{} 变更 · {} 冲突",
        bridge_status_text(run.response.status),
        summary.changes.len(),
        summary.conflicts
    );
    (
        BridgeReport {
            headline: headline.clone(),
            rows,
        },
        format!("MATLAB 预览完成：{headline}"),
    )
}

fn bridge_apply_report(
    run: &crate::bridge::runner::BridgeRun,
    selected: usize,
    skipped: usize,
    conflicts_kept: usize,
) -> (BridgeReport, String) {
    let mut rows = vec![(
        "选择性应用".into(),
        format!(
            "应用 {} · 保持模型 {} · 保留冲突 {}",
            selected, skipped, conflicts_kept
        ),
    )];
    if let Some(payload) = &run.response.payload {
        if let Some(backup) = payload.get("backup_path").and_then(|value| value.as_str()) {
            rows.push(("备份".into(), backup.to_string()));
        }
        if let Some(updated) = payload.get("updated").and_then(|value| value.as_bool()) {
            rows.push((
                "模型已更新".into(),
                if updated { "是" } else { "否" }.into(),
            ));
        }
    }
    if let Some(environment) = &run.response.environment {
        rows.push((
            "MATLAB".into(),
            format!("{} ({})", environment.matlab_release, environment.platform),
        ));
    }
    rows.extend(bridge_diagnostic_rows(run));
    if !run.response.is_success() {
        bridge_tail_row(run, &mut rows);
    }
    let headline = format!(
        "MATLAB 选择性应用{}（应用 {} / 保持 {}）",
        bridge_status_text(run.response.status),
        selected,
        skipped
    );
    (
        BridgeReport {
            headline: headline.clone(),
            rows,
        },
        format!("MATLAB 选择性同步完成：{headline}"),
    )
}

fn bridge_read_report(run: &crate::bridge::runner::BridgeRun) -> (BridgeReport, String) {
    let mut rows = vec![];
    let snapshot = run.response.payload.as_ref().and_then(|payload| {
        serde_json::from_value::<crate::bridge::sync::ModelSnapshot>(payload.clone()).ok()
    });
    let headline = if let Some(snapshot) = &snapshot {
        rows.push(("模型".into(), snapshot.model.clone()));
        rows.push((
            "模型路径".into(),
            if snapshot.model_path.is_empty() {
                "—".into()
            } else {
                snapshot.model_path.clone()
            },
        ));
        rows.push((
            "AUTOSAR 组件".into(),
            if snapshot.component_path.is_empty() {
                "—".into()
            } else {
                snapshot.component_path.clone()
            },
        ));
        rows.push((
            "端口".into(),
            snapshot
                .ports
                .iter()
                .map(|port| {
                    format!(
                        "{} ({}, {})",
                        port.name,
                        port.direction,
                        if port.interface.is_empty() {
                            "—"
                        } else {
                            port.interface.as_str()
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("; "),
        ));
        rows.push((
            "Runnable".into(),
            snapshot
                .runnables
                .iter()
                .map(|runnable| runnable.name.clone())
                .collect::<Vec<_>>()
                .join(", "),
        ));
        rows.push((
            "Event".into(),
            snapshot
                .events
                .iter()
                .map(|event| format!("{} [{}]", event.name, event.kind))
                .collect::<Vec<_>>()
                .join("; "),
        ));
        rows.push((
            "Data Access".into(),
            snapshot
                .data_accesses
                .iter()
                .map(|access| format!("{} [{}]", access.name, access.kind))
                .collect::<Vec<_>>()
                .join("; "),
        ));
        rows.push((
            "Simulink 映射".into(),
            snapshot
                .mappings
                .iter()
                .map(|mapping| {
                    format!(
                        "{} → {}.{}",
                        mapping.simulink_port, mapping.ar_port, mapping.data_element
                    )
                })
                .collect::<Vec<_>>()
                .join("; "),
        ));
        rows.push((
            "AUTOSAR 校验".into(),
            if snapshot.validation.is_empty() {
                "无问题".into()
            } else {
                snapshot
                    .validation
                    .iter()
                    .map(|entry| format!("[{}] {}", entry.severity, entry.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            },
        ));
        format!(
            "模型读取{}：{} 端口 · {} Runnable · {} Event · {} 映射",
            bridge_status_text(run.response.status),
            snapshot.ports.len(),
            snapshot.runnables.len(),
            snapshot.events.len(),
            snapshot.mappings.len()
        )
    } else {
        format!(
            "模型读取{}：{}",
            bridge_status_text(run.response.status),
            run.response
                .diagnostics
                .first()
                .map(|diagnostic| diagnostic.message.clone())
                .unwrap_or_else(|| "响应中没有模型状态".into())
        )
    };
    rows.extend(bridge_diagnostic_rows(run));
    if snapshot.is_none() {
        bridge_tail_row(run, &mut rows);
    }
    (
        BridgeReport {
            headline: headline.clone(),
            rows,
        },
        format!("MATLAB 模型读取完成：{headline}"),
    )
}

// ---------------------------------------------------------------------------
// Palette/command helpers
// ---------------------------------------------------------------------------

fn build_palette(project: &Project) -> (CommandPaletteState, Vec<Command>) {
    let mut commands = vec![
        Command::LoadSample,
        Command::OpenProject,
        Command::SaveProject,
        Command::Import,
        Command::Append,
        Command::CompareSupplier,
        Command::Generate,
        Command::Validate,
        Command::ExportInterface,
        Command::ExportMatrix,
        Command::ExportDomains,
        Command::ExportSystem,
        Command::ExportPreBuild,
        Command::BridgeProbe,
        Command::BridgeReadModel,
        Command::BridgePreview,
        Command::BridgeApply,
        Command::ExportScoped,
        Command::ExportCsv,
        Command::ExportDbc,
        Command::ExportFibex,
        Command::ExportEcus,
        Command::ExportEcuDbc,
        Command::ExportTraceability,
        Command::CompareInterface,
        Command::CompareSwc,
        Command::CompareProject,
        Command::SetBaseline,
        Command::NewObject,
        Command::EditSelected,
        Command::RenameSelected,
        Command::DeleteSelected,
        Command::Description,
        Command::Undo,
        Command::Redo,
        Command::Help,
        Command::Theme(UiTheme::Roxy),
        Command::Theme(UiTheme::Orange),
        Command::Theme(UiTheme::Dark),
        Command::Quit,
    ];
    let mut items = vec![
        CommandItem::new("加载示例 / Load sample").group("工程"),
        CommandItem::new("打开工程… / Open project").group("工程"),
        CommandItem::new("保存工程 / Save").group("工程"),
        CommandItem::new("导入矩阵… / Import matrix").group("导入"),
        CommandItem::new("追加 ARXML… / Append ARXML").group("导入"),
        CommandItem::new("对比供应商文件… / Compare supplier").group("导入"),
        CommandItem::new("对比工程文件… / Compare project").group("检查"),
        CommandItem::new("生成接口 / Generate").group("生成"),
        CommandItem::new("校验模型 / Validate").group("生成"),
        CommandItem::new("导出接口 ARXML… / Export interface").group("导出"),
        CommandItem::new("导出矩阵 ARXML… / Export matrix").group("导出"),
        CommandItem::new("导出数据字典 / SWC ARXML… / Export domains").group("导出"),
        CommandItem::new("导出完整 System Description ARXML… / Export system").group("导出"),
        CommandItem::new("导出 Pre-Build JSON 报告… / Export pre-build").group("导出"),
        CommandItem::new("MATLAB Bridge：探测环境 / Probe MATLAB").group("集成"),
        CommandItem::new("MATLAB Bridge：读取模型… / Read model").group("集成"),
        CommandItem::new("MATLAB Bridge：预览更新… / Preview update").group("集成"),
        CommandItem::new("MATLAB Bridge：选择性应用… / Selective apply").group("集成"),
        CommandItem::new("按网络导出矩阵 ARXML… / Export scoped matrix").group("导出"),
        CommandItem::new("导出当前表 CSV… / Export CSV").group("导出"),
        CommandItem::new("导出 DBC… / Export DBC").group("导出"),
        CommandItem::new("导出 FIBEX… / Export FIBEX").group("导出"),
        CommandItem::new("导出 ECU 范围… / Export ECUs").group("导出"),
        CommandItem::new("按 ECU 导出 DBC… / Export ECU DBC").group("导出"),
        CommandItem::new("导出可追溯性 CSV… / Traceability CSV").group("导出"),
        CommandItem::new("比较接口 ARXML… / Compare interface").group("检查"),
        CommandItem::new("检查 SWC 端口 ARXML… / Check SWC ports").group("检查"),
        CommandItem::new("设置映射基线 / Set baseline").group("检查"),
        CommandItem::new("新建当前页对象 / New object").group("编辑"),
        CommandItem::new("编辑选中对象 / Edit selected").group("编辑"),
        CommandItem::new("重命名选中对象 / Rename selected").group("编辑"),
        CommandItem::new("删除选中对象 / Delete selected").group("编辑"),
        CommandItem::new("编辑选中对象说明 DESC / Description").group("编辑"),
        CommandItem::new("撤销 / Undo").group("编辑"),
        CommandItem::new("重做 / Redo").group("编辑"),
        CommandItem::new("快捷键与帮助 / Help").group("帮助"),
        CommandItem::new("Roxy主题 / Roxy theme").group("视图"),
        CommandItem::new("Orange主题 / Orange theme").group("视图"),
        CommandItem::new("Dark主题 / Dark theme").group("视图"),
        CommandItem::new("退出 / Quit").group("应用"),
    ];
    for page in ALL_PAGES {
        commands.push(Command::Page(page));
        items.push(CommandItem::new(format!("页面：{}", page.title())).group("页面"));
    }
    let comm = &project.comm;
    for ecu in &comm.ecus {
        commands.push(Command::Object(ObjectKey::new(Kind::Ecu, ecu.id.get())));
        items.push(
            CommandItem::new(format!("ECU · {}", ecu.name))
                .group("对象")
                .hint("ECU"),
        );
    }
    for network in &comm.networks {
        commands.push(Command::Object(ObjectKey::new(
            Kind::Network,
            network.id.get(),
        )));
        items.push(
            CommandItem::new(format!("网络 · {}", network.name))
                .group("对象")
                .hint(network.medium.clone()),
        );
    }
    for frame in &comm.frames {
        commands.push(Command::Object(ObjectKey::new(Kind::Frame, frame.id.get())));
        items.push(
            CommandItem::new(format!("帧 · {}", frame.name))
                .group("对象")
                .hint(frame.id.get().to_string()),
        );
    }
    for pdu in &comm.pdus {
        commands.push(Command::Object(ObjectKey::new(Kind::Pdu, pdu.id.get())));
        items.push(
            CommandItem::new(format!("PDU · {}", pdu.name))
                .group("对象")
                .hint(format!("{:?}", pdu.kind)),
        );
    }
    for group in &comm.groups {
        commands.push(Command::Object(ObjectKey::new(
            Kind::SignalGroup,
            group.id.get(),
        )));
        items.push(CommandItem::new(format!("信号组 · {}", group.name)).group("对象"));
    }
    for signal in &comm.signals {
        commands.push(Command::Object(ObjectKey::new(
            Kind::Signal,
            signal.id.get(),
        )));
        items.push(
            CommandItem::new(format!("信号 · {}", signal.name))
                .group("对象")
                .hint(format!("{} bit", signal.length)),
        );
    }
    for interface in &project.model.interfaces {
        commands.push(Command::Object(ObjectKey::new(
            Kind::Interface,
            interface.id.get(),
        )));
        items.push(CommandItem::new(format!("接口 · {}", interface.name)).group("对象"));
    }
    for element in &project.model.elements {
        commands.push(Command::Object(ObjectKey::new(
            Kind::DataElement,
            element.id.get(),
        )));
        items.push(CommandItem::new(format!("数据元素 · {}", element.name)).group("对象"));
    }
    for data_type in &project.model.types {
        commands.push(Command::Object(ObjectKey::new(
            Kind::DataType,
            data_type.id.get(),
        )));
        items.push(CommandItem::new(format!("数据类型 · {}", data_type.name)).group("对象"));
    }
    (CommandPaletteState::new(items), commands)
}

fn table_columns(data: &TableData) -> Vec<TableColumn> {
    data.columns
        .iter()
        .map(|spec| {
            let column = TableColumn::new(spec.label.clone(), spec.width.max(3));
            if spec.right { column.right() } else { column }
        })
        .collect()
}

fn csv_escape(text: &str) -> String {
    if text.contains(',') || text.contains('"') || text.contains('\n') || text.contains('\r') {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

fn root_pdu_id(comm: &crate::model::Comm, mut pdu_id: crate::model::PduId) -> crate::model::PduId {
    for _ in 0..comm.pdus.len() {
        let Some(pdu) = comm.pdu(pdu_id) else {
            break;
        };
        let parent = comm
            .pdu_container(pdu.id)
            .or_else(|| comm.multiplexed_parent(pdu.id))
            .or_else(|| comm.secured_parent(pdu.id));
        let Some(parent) = parent else {
            break;
        };
        if parent == pdu_id {
            break;
        }
        pdu_id = parent;
    }
    pdu_id
}

fn pdu_network(comm: &crate::model::Comm, pdu_id: crate::model::PduId) -> Option<u32> {
    let root = root_pdu_id(comm, pdu_id);
    comm.pdu_frame(root)
        .and_then(|frame| comm.frame(frame))
        .map(|frame| frame.network.get())
}

fn scope_ok(
    scope: Scope,
    networks: &[u32],
    senders: &[crate::model::EcuId],
    receivers: &[crate::model::EcuId],
) -> bool {
    if let Some(network) = scope.network
        && !networks.contains(&network)
    {
        return false;
    }
    if let Some(ecu) = scope.ecu {
        let sent = senders.iter().any(|id| id.get() == ecu);
        let received = receivers.iter().any(|id| id.get() == ecu);
        match scope.direction {
            ScopeDirection::Sent if !sent => return false,
            ScopeDirection::Received if !received => return false,
            ScopeDirection::Either if !sent && !received => return false,
            _ => {}
        }
    }
    true
}

fn row_in_scope(project: &Project, row: &TableRow, scope: Scope) -> bool {
    if scope.network.is_none() && scope.ecu.is_none() {
        return true;
    }
    let Some(key) = row.key else {
        return true;
    };
    let comm = &project.comm;
    match key.kind {
        Kind::Frame => {
            let Some(frame) = comm.frame(crate::model::FrameId(key.id)) else {
                return true;
            };
            let senders = comm.frame_senders(frame.id);
            let receivers = comm.frame_receivers(frame.id);
            scope_ok(scope, &[frame.network.get()], &senders, &receivers)
        }
        Kind::Pdu => {
            let pdu = crate::model::PduId(key.id);
            let network = pdu_network(comm, pdu);
            let senders = comm.pdu_senders(pdu);
            let receivers = comm.pdu_receivers(pdu);
            scope_ok(
                scope,
                &network.map(|id| vec![id]).unwrap_or_default(),
                &senders,
                &receivers,
            )
        }
        Kind::Signal => {
            let signal = crate::model::IsignalId(key.id);
            let network = comm
                .signal_pdu_id(signal)
                .and_then(|pdu| pdu_network(comm, pdu));
            let senders = comm.signal_senders(signal);
            let receivers = comm.signal_receivers(signal);
            scope_ok(
                scope,
                &network.map(|id| vec![id]).unwrap_or_default(),
                &senders,
                &receivers,
            )
        }
        Kind::SignalGroup => {
            let group = crate::model::SignalGroupId(key.id);
            let members = comm.group_members(group);
            let mut networks = vec![];
            let mut senders = vec![];
            let mut receivers = vec![];
            for member in members {
                if let Some(pdu) = comm.signal_pdu_id(member)
                    && let Some(network) = pdu_network(comm, pdu)
                    && !networks.contains(&network)
                {
                    networks.push(network);
                }
                for ecu in comm.signal_senders(member) {
                    if !senders.contains(&ecu) {
                        senders.push(ecu);
                    }
                }
                for ecu in comm.signal_receivers(member) {
                    if !receivers.contains(&ecu) {
                        receivers.push(ecu);
                    }
                }
            }
            scope_ok(scope, &networks, &senders, &receivers)
        }
        _ => true,
    }
}

pub fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Ecu => "ECU",
        Kind::Network => "网络",
        Kind::Frame => "帧",
        Kind::Pdu => "PDU",
        Kind::Signal => "信号",
        Kind::SignalGroup => "信号组",
        Kind::Interface => "接口",
        Kind::DataElement => "数据元素",
        Kind::DataType => "数据类型",
        Kind::BaseType => "基础类型",
        Kind::Unit => "单位",
        Kind::CompuMethod => "计算方法",
        Kind::Rule => "规则",
        Kind::DictionaryType => "字典类型",
        Kind::DictionaryInterface => "字典接口",
        Kind::DictionaryUnit => "字典单位",
        Kind::DictionaryCompuMethod => "字典计算方法",
        Kind::DictionaryConstraint => "数据约束",
        Kind::DictionaryConstant => "常量",
        Kind::DictionaryParameter => "参数",
        Kind::DictionaryMappingSet => "类型映射集",
        Kind::SoftwareComponent => "SWC 组件",
        Kind::SoftwarePort => "SWC 端口",
    }
}

fn focus_name(focus: Focus) -> &'static str {
    match focus {
        Focus::MenuBar => "菜单",
        Focus::Pages => "页面",
        Focus::Filter => "筛选",
        Focus::Table => "表格",
        Focus::ReportTabs => "报告标签",
        Focus::Palette => "命令面板",
        Focus::Modal => "编辑器",
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

fn tone_color(tone: Tone) -> Color {
    match tone {
        Tone::Default => palette().text,
        Tone::Muted => palette().muted,
        Tone::Accent => palette().accent,
        Tone::Success => palette().success,
        Tone::Warning => palette().warning,
        Tone::Danger => palette().error,
    }
}

fn modal_policy() -> OverlayPolicy {
    // Keep the surrounding interface unchanged; the modal window itself is
    // made opaque by covering its own rectangle before drawing it.
    OverlayPolicy::modal().backdrop(Backdrop::None)
}

fn section_title(view: &mut View<'_>, x: u16, y: u16, zh: &str, en: &str) {
    view.print_spans(
        x,
        y,
        &[
            ("▌ ", st(palette().accent).bold()),
            (zh, st(palette().warning).bold()),
            (" / ", st(palette().dim)),
            (en, st(palette().dim)),
        ],
    );
}

fn draw_ui(app: &mut NativeApp, view: &mut View<'_>) {
    let w = view.width();
    let h = view.height();
    view.fill_bg(view.rect(), palette().background);
    if w < MIN_W || h < MIN_H {
        view.fill_bg(view.rect(), palette().background);
        if w >= 24 && h >= 3 {
            view.print_aligned(
                0,
                h / 2 - 1,
                w,
                "窗口过小 / Window too small",
                Align::Center,
                st(palette().warning).bold(),
            );
            if w >= 48 {
                view.print_aligned(
                    0,
                    h / 2,
                    w,
                    &format!("至少 {MIN_W}×{MIN_H} 格 / Need at least {MIN_W}×{MIN_H} cells"),
                    Align::Center,
                    st(palette().muted),
                );
            }
        }
        return;
    }

    let layout = base_layout(w, h, &app.splits);
    let button_style = theme::control_style();
    let field_style = button_style;
    let popup_style = popup_style();
    let table_style = table_style();

    // Menu bar and brand.
    view.fill_char(layout.menu, ' ', Style::new().bg(palette().header));
    let menu_style = menu_bar_style();
    app.menu_bar.render(view, layout.menu, &menu_style);
    let brand = " Roxy ARXML · 通信矩阵工作台";
    let bw = text_width(brand);
    // Integrated borderless chrome reserves the rightmost part of row 0 for
    // the native minimize / maximize-restore / close buttons.
    let content_right = view.window_controls_rect().map_or(w, |rect| rect.x.min(w));
    if content_right > bw + 46 {
        view.print(
            content_right - bw - 1,
            0,
            brand,
            st(palette().strong).bold(),
        );
    }
    let menu_end = app
        .menu_bar
        .titles()
        .iter()
        .map(|title| (text_width(title) + 2) as u16)
        .sum::<u16>();
    let drag_x = menu_end.saturating_add(1).min(content_right);
    let drag_w = content_right.saturating_sub(drag_x);
    if drag_w > 0 {
        view.add_window_drag_rect(Rect::new(drag_x, 0, drag_w, 1));
    }

    // Toolbar.
    view.fill_char(
        layout.toolbar,
        ' ',
        theme::theme().palette.panel_alt_style(),
    );
    let field = theme::theme().field;
    view.print(1, 1, "筛选", field.label);
    let filter_opts = TextInputOptions::default()
        .styles(
            field.text.bold(),
            field.selection,
            field.placeholder,
            field.cursor,
        )
        .placeholder("按名称 / 类型 / 属性过滤…")
        .cursor_shape(CursorShape::Block)
        .blink_half_period(5)
        .background(field.field);
    app.filter_input
        .render(view, layout.filter, app.ticks, &filter_opts);
    let schema_text = format!("Schema {}", app.session.snapshot().schema.label());
    let schema_x = layout.filter.x + layout.filter.w + 2;
    if schema_x + 18 < layout.progress.x {
        view.print_clipped(
            schema_x,
            1,
            layout.progress.x - schema_x - 1,
            &schema_text,
            st(palette().dim),
        );
    }
    if app.task_running {
        let p = palette();
        let bar = BarStyle::from_styles(Style::new().fg(p.border_soft), Style::new().fg(p.accent));
        app.task_progress
            .render_vector(view, layout.progress, BarOrientation::Horizontal, &bar);
    }

    // Panels.
    for panel in [layout.left, layout.table, layout.inspector, layout.report] {
        if panel.is_empty() {
            continue;
        }
        view.fill_bg(panel, palette().panel);
        view.outline(panel, Line::thin(palette().border_soft));
    }
    let split_style = split_style();
    app.splits
        .left
        .render_divider(view, &layout.left_split, &split_style);
    app.splits
        .right
        .render_divider(view, &layout.right_split, &split_style);
    app.splits
        .bottom
        .render_divider(view, &layout.bottom_split, &split_style);

    // Left page list.
    let snapshot = app.session.snapshot();
    let badges: Vec<Option<usize>> = ALL_PAGES.iter().map(|page| page.badge(snapshot)).collect();
    if !layout.left.is_empty() {
        section_title(view, layout.left.x + 1, layout.left.y, "页面", "PAGES");
        app.pages.set_viewport(layout.pages.h);
        let mut pages = app.pages.clone();
        pages.set_viewport(layout.pages.h);
        {
            let mut pv = view.region(layout.pages);
            for idx in pages.visible_range() {
                let row = (idx - pages.offset()) as u16;
                let selected = idx == pages.selected();
                let style = if selected {
                    Style::new()
                        .fg(palette().background)
                        .bg(palette().accent)
                        .bold()
                } else {
                    st(palette().muted)
                };
                let label = ALL_PAGES[idx].title();
                let badge = badges[idx]
                    .map(|count| format!(" {count}"))
                    .unwrap_or_default();
                let text = format!("{} {label}{badge}", if selected { "▸" } else { " " });
                pv.print_clipped(0, row, layout.pages.w, &text, style);
            }
        }
    }
    // Table.
    if !layout.table.is_empty() {
        if app.page == Page::TraceGraph {
            draw_trace_graph(app, view, layout.table);
        } else {
            draw_table(app, view, layout.table, &table_style);
        }
    }

    // Inspector.
    if !layout.inspector.is_empty() {
        draw_inspector(app, view, layout.inspector);
    } else {
        app.inspector_links.clear();
    }

    // Report panel.
    if !layout.report.is_empty() {
        app.report_tabs
            .render(view, layout.report_tabs, &field_style);
        draw_report(app, view, layout.report_body);
    }

    // Footer help and status line.
    view.fill_char(layout.footer, ' ', Style::new().bg(palette().status_bar));
    let scope_text = match (app.scope.network, app.scope.ecu) {
        (Some(network), Some(ecu)) => format!(" [范围 网络#{network} · ECU#{ecu}]"),
        (Some(network), None) => format!(" [范围 网络#{network}]"),
        (None, Some(ecu)) => format!(" [范围 ECU#{ecu}]"),
        (None, None) => String::new(),
    };
    let action = format!(" {} ", app.last_action);
    view.print_spans(
        1,
        layout.footer.y,
        &[
            (action.as_str(), st(palette().warning).bold()),
            (
                "  Tab 焦点  Enter 打开  Insert 新建  Del 删除  F2 重命名  Ctrl+K 命令  Ctrl+G 生成  Ctrl+R 校验",
                st(palette().muted),
            ),
            (scope_text.as_str(), st(palette().accent)),
        ],
    );
    view.fill_char(layout.status, ' ', Style::new().bg(palette().status_bar));
    let busy = if app.task_running {
        "● 运行中"
    } else {
        "● 就绪"
    };
    view.print_spans(
        1,
        layout.status.y,
        &[
            (
                "● ",
                st(if app.task_running {
                    palette().warning
                } else {
                    palette().success
                }),
            ),
            (busy, st(palette().text).bold()),
            ("  焦点 ", st(palette().dim)),
            (focus_name(app.focus), st(palette().accent).bold()),
            ("  ", st(palette().dim)),
            (
                if app.session.snapshot().dirty {
                    "已修改 DIRTY"
                } else {
                    "已保存 SAVED"
                },
                if app.session.snapshot().dirty {
                    st(palette().warning).bold()
                } else {
                    st(palette().success)
                },
            ),
        ],
    );
    let right = format!(
        "{} 行 · {}",
        app.display.len(),
        tables::snapshot_summary(app.session.snapshot())
    );
    let rw = text_width(&right);
    if w > rw + 46 {
        view.print(w - rw - 1, layout.status.y, &right, st(palette().dim));
    }

    // Overlay layers on top of everything.
    let bounds = Rect::new(0, 0, w, h);
    let layers: Vec<_> = app.layers.layers().to_vec();
    let base = Backdrop::OpaqueLocal(Style::new().bg(palette().panel));
    for layer in &layers {
        layer
            .policy
            .backdrop
            .apply_for_layer(view, bounds, layer.rect);
        // Each overlay window face is opaque over its own rectangle only,
        // leaving the rest of the interface untouched.
        base.apply_for_layer(view, bounds, layer.rect);
        draw_layer(
            app,
            view,
            layer,
            bounds,
            &button_style,
            &field_style,
            &popup_style,
        );
    }
}

fn draw_trace_graph(app: &mut NativeApp, view: &mut View<'_>, rect: Rect) {
    view.fill_bg(rect, palette().table_row);
    view.outline(rect, Line::thin(palette().border_soft));
    let traces = crate::model::system_trace::cross_layer_trace(app.session.project());
    let selected = app.table.selected_row();
    let master = selected.and_then(|row| app.display.get(row).copied());
    let trace = master.and_then(|index| traces.get(index));
    let header = match (selected, traces.len()) {
        (Some(row), total) => format!(
            "图形追溯 · 选中 {}/{} · Up/Down 切换追溯行 · Enter 跳转信号 · 连线为显式 SystemMapping 关系",
            row + 1,
            total
        ),
        (None, _) => "图形追溯 · 没有可显示的追溯行".to_string(),
    };
    view.print_clipped(
        rect.x + 2,
        rect.y + 1,
        rect.w.saturating_sub(4),
        &header,
        st(palette().strong).bold(),
    );
    let Some(trace) = trace else {
        view.print_clipped(
            rect.x + 2,
            rect.y + 3,
            rect.w.saturating_sub(4),
            "先在通信矩阵或系统映射中建立 SystemSignal 映射。",
            st(palette().muted),
        );
        return;
    };
    let lines = crate::native::graph::trace_graph_lines(trace);
    let top = rect.y.saturating_add(3);
    let max_lines = rect.bottom().saturating_sub(top).saturating_sub(1) as usize;
    for (index, line) in lines.iter().take(max_lines).enumerate() {
        let y = top + index as u16;
        let style = if line.starts_with('┌') {
            st(palette().accent).bold()
        } else if line.starts_with('├') {
            st(palette().dim)
        } else if line.contains("! Unmapped") {
            st(palette().warning)
        } else {
            st(palette().text)
        };
        view.print_clipped(rect.x + 2, y, rect.w.saturating_sub(4), line, style);
    }
}

fn draw_table(app: &mut NativeApp, view: &mut View<'_>, rect: Rect, style: &TableStyle) {
    view.fill_bg(rect, palette().table_row);
    let layout = app.table.layout(rect);
    app.table.render_rows(view, &layout, style);
    let visible_cols = app.table.visible_columns(&layout);
    for row in app.table.visible_rows() {
        let Some(&master) = app.display.get(row) else {
            continue;
        };
        let Some(data_row) = app.data.rows.get(master) else {
            continue;
        };
        for &col in &visible_cols {
            let Some(cell) = data_row.cells.get(col) else {
                continue;
            };
            let text = format!(" {} ", cell.text);
            let base = Style::new().fg(tone_color(cell.tone));
            let cell_style = app.table.cell_style(row, col, base, style);
            let _ = app
                .table
                .render_cell_text(view, &layout, row, col, &text, cell_style);
        }
    }
    app.table.render_header(view, &layout, style);
    app.table.render_scrollbars(view, &layout, style);
    view.outline(rect, Line::thin(palette().border_soft));
}

fn value_text(value: &crate::model::Value) -> String {
    match value {
        crate::model::Value::Text(text) => text.clone(),
        crate::model::Value::Bool(flag) => {
            if *flag {
                "是".into()
            } else {
                "否".into()
            }
        }
        crate::model::Value::Empty => "—".into(),
        crate::model::Value::Ref { label, .. } => label.clone(),
        crate::model::Value::Refs(items) => {
            if items.is_empty() {
                "—".into()
            } else {
                items
                    .iter()
                    .map(|(label, _)| label.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InspStyle {
    Group,
    Prefix,
    Value,
    Link,
    Separator,
}

struct InspSpan {
    text: String,
    style: InspStyle,
    target: Option<ObjectKey>,
}

struct InspLine {
    spans: Vec<InspSpan>,
}

fn insp_span(text: impl Into<String>, style: InspStyle, target: Option<ObjectKey>) -> InspSpan {
    InspSpan {
        text: text.into(),
        style,
        target,
    }
}

fn build_inspector_lines(groups: Vec<crate::model::Group>, body_w: u16) -> Vec<InspLine> {
    let width = body_w.max(1);
    let mut lines = Vec::new();
    for group in groups {
        lines.push(InspLine {
            spans: vec![insp_span(
                format!("— {} —", group.title),
                InspStyle::Group,
                None,
            )],
        });
        for row in group.rows {
            let prefix = format!("{}: ", row.label);
            let prefix_w = text_width(&prefix);
            match &row.value {
                crate::model::Value::Ref { label, target } => {
                    let link_w = text_width(label);
                    if prefix_w.saturating_add(link_w) <= width {
                        lines.push(InspLine {
                            spans: vec![
                                insp_span(prefix, InspStyle::Prefix, None),
                                insp_span(label.clone(), InspStyle::Link, Some(*target)),
                            ],
                        });
                    } else {
                        lines.push(InspLine {
                            spans: vec![insp_span(prefix, InspStyle::Prefix, None)],
                        });
                        lines.push(InspLine {
                            spans: vec![insp_span(label.clone(), InspStyle::Link, Some(*target))],
                        });
                    }
                }
                crate::model::Value::Refs(items) if !items.is_empty() => {
                    let mut current = vec![insp_span(prefix, InspStyle::Prefix, None)];
                    let mut used = prefix_w;
                    let mut has_link = false;
                    for (label, target) in items {
                        let link_w = text_width(label);
                        let sep_w = if has_link { 2 } else { 0 };
                        if used > 0 && used.saturating_add(sep_w).saturating_add(link_w) > width {
                            lines.push(InspLine {
                                spans: std::mem::take(&mut current),
                            });
                            used = 0;
                            has_link = false;
                        }
                        if has_link {
                            current.push(insp_span(", ", InspStyle::Separator, None));
                            used = used.saturating_add(2);
                        }
                        current.push(insp_span(label.clone(), InspStyle::Link, Some(*target)));
                        used = used.saturating_add(link_w);
                        has_link = true;
                    }
                    if !current.is_empty() {
                        lines.push(InspLine { spans: current });
                    }
                }
                value => {
                    let rendered = value_text(value);
                    lines.push(InspLine {
                        spans: vec![
                            insp_span(prefix, InspStyle::Prefix, None),
                            insp_span(rendered, InspStyle::Value, None),
                        ],
                    });
                }
            }
        }
    }
    lines
}

fn inspector_scroll_lane(rect: Rect) -> Rect {
    if rect.is_empty() {
        return Rect::default();
    }
    let top = rect.y.saturating_add(4);
    let bottom = rect.bottom().saturating_sub(1);
    Rect::new(
        rect.right().saturating_sub(2),
        top,
        1,
        bottom.saturating_sub(top),
    )
}

fn draw_inspector(app: &mut NativeApp, view: &mut View<'_>, rect: Rect) {
    app.inspector_links.clear();
    view.fill_bg(rect, palette().panel);
    section_title(view, rect.x + 1, rect.y, "属性", "INSPECTOR");
    let Some(key) = app.selected_key() else {
        app.inspector_scroll.set_content(1, 0);
        app.inspector_scroll_key = None;
        view.print_clipped(
            rect.x + 2,
            rect.y + 3,
            rect.w.saturating_sub(4),
            "未选择对象 / No selection",
            st(palette().muted),
        );
        return;
    };
    let (name, groups) = {
        let project = app.session.project();
        (
            project.describe(key).unwrap_or_default(),
            crate::model::properties(project, key),
        )
    };
    view.print_clipped(
        rect.x + 2,
        rect.y + 3,
        rect.w.saturating_sub(4),
        &format!("{} · {name}", kind_label(key.kind)),
        st(palette().strong).bold(),
    );
    if app.inspector_scroll_key != Some(key) {
        app.inspector_scroll_key = Some(key);
        app.inspector_scroll.scroll_to(0, 0);
    }
    let content_top = rect.y.saturating_add(4);
    let content_bottom = rect.bottom().saturating_sub(1);
    let viewport_h = content_bottom.saturating_sub(content_top);
    let body_x = rect.x.saturating_add(3);
    let body_w = rect.w.saturating_sub(6).max(1);
    let body_right = body_x.saturating_add(body_w);
    let lines = build_inspector_lines(groups, body_w);
    let lane = inspector_scroll_lane(rect);
    app.inspector_scroll.set_content(1, lines.len() as u32);
    app.inspector_scroll.set_viewport(1, lane.h);
    let offset = app.inspector_scroll.offset_y() as usize;
    let hovered = app.inspector_hover;
    let mut links = Vec::new();
    for (visible_row, line) in lines
        .iter()
        .skip(offset)
        .take(viewport_h as usize)
        .enumerate()
    {
        let y = content_top.saturating_add(visible_row as u16);
        let mut x = body_x;
        for span in &line.spans {
            if x >= body_right {
                break;
            }
            let max_w = body_right.saturating_sub(x);
            let style = match span.style {
                InspStyle::Group => st(palette().warning).bold(),
                InspStyle::Prefix => st(palette().muted),
                InspStyle::Value => st(palette().text),
                InspStyle::Separator => st(palette().dim),
                InspStyle::Link => {
                    if hovered == span.target {
                        st(palette().strong).underline()
                    } else {
                        st(palette().accent).underline()
                    }
                }
            };
            view.print_clipped(x, y, max_w, &span.text, style);
            let full_w = text_width(&span.text);
            if let Some(target) = span.target {
                let clipped_w = full_w.min(max_w);
                if clipped_w > 0 {
                    links.push((Rect::new(x, y, clipped_w, 1), target));
                }
            }
            x = x.saturating_add(full_w);
        }
    }
    app.inspector_links = links;
    if app.inspector_scroll.can_scroll_y() {
        app.inspector_scroll
            .draw_v_scrollbar(view, lane, &scrollbar_style());
    }
    view.outline(rect, Line::thin(palette().border_soft));
}

fn md_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn report_markdown(app: &NativeApp) -> String {
    let project = app.session.project();
    let mut md = String::new();
    match app.report_tabs.selected() {
        0 => {
            if let Some(generation) = &project.generation {
                md.push_str("### ");
                md.push_str(&md_escape(&generation.headline()));
                md.push('\n');
                for report_line in &generation.lines {
                    let text = format!(
                        "{} {} · {} — {}",
                        report_line.kind.label(),
                        report_line.code,
                        report_line.subject,
                        report_line.reason
                    );
                    md.push_str("- ");
                    md.push_str(&md_escape(&text));
                    md.push('\n');
                }
            } else {
                md.push_str("尚无生成报告；按 Ctrl+G 生成接口。\n");
            }
            if !project.logs.is_empty() {
                md.push_str("\n**最近日志**\n");
                for log in project.logs.iter().rev().take(3) {
                    md.push_str("- ");
                    md.push_str(&md_escape(&log.text));
                    md.push('\n');
                }
            }
        }
        1 => {
            let (errors, warnings) = project.problem_counts();
            let diagnostics = &app.session.snapshot().diagnostics;
            md.push_str(&format!(
                "### 校验：{errors} 个错误 · {warnings} 个警告 · 来自矩阵、生成与导出\n"
            ));
            for diagnostic in diagnostics {
                let mut rest = format!(
                    "{} · {}",
                    md_escape(&diagnostic.code),
                    md_escape(&diagnostic.message)
                );
                if let Some(action) = &diagnostic.suggested_action {
                    rest.push_str(" → ");
                    rest.push_str(&md_escape(action));
                }
                md.push_str("- **");
                md.push_str(diagnostic.severity.label());
                md.push_str("** ");
                md.push_str(&rest);
                md.push('\n');
            }
        }
        _ => {
            if let Some(report) = &project.export_report {
                md.push_str("### ");
                md.push_str(&md_escape(&report.headline()));
                md.push('\n');
                for report_line in report.lines.iter().take(3) {
                    let text = format!(
                        "{} {} · {} — {}",
                        report_line.kind.label(),
                        report_line.code,
                        report_line.subject,
                        report_line.reason
                    );
                    md.push_str("- ");
                    md.push_str(&md_escape(&text));
                    md.push('\n');
                }
            } else {
                md.push_str("尚未导出接口 ARXML。\n");
            }
            if let Some(report) = &project.matrix_report {
                md.push_str("\n### ");
                md.push_str(&md_escape(&report.headline()));
                md.push('\n');
            } else {
                md.push_str("\n尚未导出矩阵 ARXML。\n");
            }
            md.push_str("\n> 顶部 导出 菜单使用 Windows 原生保存对话框；取消不会留下状态。\n");
        }
    }
    md
}

fn draw_report(app: &NativeApp, view: &mut View<'_>, body: Rect) {
    if body.is_empty() {
        return;
    }
    let source = report_markdown(app);
    let document = MarkdownDocument::parse(&source);
    document.render(view, body, &theme::theme().markdown);
}

fn diff_table_rect(rect: Rect) -> Rect {
    Rect::new(
        rect.x + 2,
        rect.y + 5,
        rect.w.saturating_sub(4),
        rect.h.saturating_sub(9),
    )
}

fn draw_diff_modal(
    app: &mut NativeApp,
    view: &mut View<'_>,
    rect: Rect,
    _button_style: &ControlStyle,
) {
    let t = theme::theme();
    let table_style = theme::table_style();
    view.fill_char(rect, ' ', t.dialog.background);
    view.outline(rect, t.dialog.border);
    let Some(diff) = app.diff.as_mut() else {
        return;
    };
    view.print_clipped(
        rect.x + 2,
        rect.y + 1,
        rect.w.saturating_sub(4),
        "供应商文件比较 / Supplier Diff",
        t.dialog.title,
    );
    let summary = format!(
        "{} 新增 · {} 已更改 · {} 冲突 · {} 缺失 · {} 未更改",
        diff.report.added,
        diff.report.changed,
        diff.report.conflicts,
        diff.report.missing,
        diff.report.unchanged
    );
    view.print_clipped(
        rect.x + 2,
        rect.y + 2,
        rect.w.saturating_sub(4),
        &format!("{} — {summary}", diff.report.file),
        st(palette().text),
    );
    view.print_clipped(
        rect.x + 2,
        rect.y + 3,
        rect.w.saturating_sub(4),
        "Space 选择/取消 · A 全选可应用项 · Enter 应用所选 · N 添加所有新对象 · C 导出 CSV · Esc 关闭",
        st(palette().muted),
    );
    let area = diff_table_rect(rect);
    let layout = diff.table.layout(area);
    diff.table.render_rows(view, &layout, &table_style);
    let visible_cols = diff.table.visible_columns(&layout);
    for index in diff.table.visible_rows() {
        let Some(row) = diff.report.rows.get(index) else {
            break;
        };
        let key = diff_key(&row.kind, &row.name);
        let checked = diff.selected.contains(&key);
        let eligible = matches!(
            row.status,
            SupplierDiffStatus::Added | SupplierDiffStatus::Changed
        );
        let status = match row.status {
            SupplierDiffStatus::Added => ("新增", palette().success),
            SupplierDiffStatus::Changed => ("已更改", palette().warning),
            SupplierDiffStatus::Conflict => ("冲突", palette().error),
            SupplierDiffStatus::Missing => ("缺失", palette().error),
        };
        let marker = if eligible {
            if checked { "[x]" } else { "[ ]" }
        } else {
            "   "
        };
        let changes = if row.changes.is_empty() {
            "—".to_string()
        } else {
            row.changes.join("; ")
        };
        let field_note = if row.fields.is_empty() {
            String::new()
        } else {
            format!(" [{} 字段]", row.fields.len())
        };
        for &col in &visible_cols {
            let (text, base) = match col {
                0 => (
                    marker.to_string(),
                    st(if checked {
                        palette().accent
                    } else {
                        palette().muted
                    })
                    .bold(),
                ),
                1 => (status.0.to_string(), st(status.1).bold()),
                2 => (row.kind.clone(), st(palette().text)),
                3 => (row.name.clone(), st(palette().strong)),
                _ => (
                    format!("{changes}{field_note}"),
                    st(if row.status == SupplierDiffStatus::Conflict {
                        palette().error
                    } else {
                        palette().muted
                    }),
                ),
            };
            let text = format!(" {text} ");
            let style = diff.table.cell_style(index, col, base, &table_style);
            let _ = diff
                .table
                .render_cell_text(view, &layout, index, col, &text, style);
        }
    }
    diff.table.render_header(view, &layout, &table_style);
    diff.table.render_scrollbars(view, &layout, &table_style);
    let selected_count = diff.selected.len();
    view.print_clipped(
        rect.x + 2,
        rect.bottom().saturating_sub(3),
        rect.w.saturating_sub(4),
        &format!(
            "已选 {selected_count} 个对象 · 仅新增/已更改可应用；已更改对象应用全部可合并字段"
        ),
        st(palette().dim),
    );
    view.print_clipped(
        rect.x + 2,
        rect.bottom().saturating_sub(2),
        rect.w.saturating_sub(4),
        "Enter 应用所选 · N 添加所有新对象 · C 导出差异 CSV · Esc 关闭",
        st(palette().muted),
    );
}

fn draw_layer(
    app: &mut NativeApp,
    view: &mut View<'_>,
    layer: &canvat::OverlayLayer<Focus>,
    bounds: Rect,
    button_style: &ControlStyle,
    field_style: &ControlStyle,
    popup_style: &PopupStyle,
) {
    let id = layer.id;
    let rect = layer.rect;
    if app.dialog_layer == Some(id) {
        if let Some(dialog) = app.dialog.as_mut() {
            dialog.render(view, rect, &dialog_style());
        }
        return;
    }
    if app.tooltip.layer() == Some(id) {
        app.tooltip.render(view, &tooltip_style());
        return;
    }
    if app
        .modal_popup
        .as_ref()
        .is_some_and(|popup| popup.layer == id)
    {
        let field = app
            .modal_popup
            .as_ref()
            .map(|popup| popup.field)
            .unwrap_or(0);
        if let Some(modal) = app.modal.as_mut() {
            modal.form.render_popup(view, field, rect, popup_style);
        }
        return;
    }
    if app.modal_layer == Some(id) {
        let ticks = app.ticks;
        if let Some(modal) = app.modal.as_mut() {
            modal
                .form
                .render(view, rect, ticks, field_style, button_style);
        }
        return;
    }
    if app.diff_layer == Some(id) {
        draw_diff_modal(app, view, rect, button_style);
        return;
    }
    if let Some((mid, _, menu)) = app.menu_open.as_mut()
        && *mid == id
    {
        menu.render(view, rect, popup_style);
        return;
    }
    if app.context_layer == Some(id) {
        app.context_menu.render(view, rect, popup_style);
        return;
    }
    if app.palette_layer == Some(id) {
        let (input_rect, list_rect) = palette_layout(rect);
        let t = theme::theme();
        let field = t.field;
        view.fill_char(rect, ' ', t.dialog.background);
        view.outline(rect, t.dialog.border);
        view.print(
            rect.x + 2,
            rect.y + 1,
            "命令面板 / Command Palette",
            t.dialog.title,
        );
        let options = TextInputOptions::default()
            .styles(
                field.text.bold(),
                field.selection,
                field.placeholder,
                field.cursor,
            )
            .placeholder("输入命令名称… / Type a command…")
            .cursor_shape(CursorShape::Block)
            .blink_half_period(5)
            .background(field.field);
        let _ = app
            .palette
            .input_mut()
            .render(view, input_rect, app.ticks, &options);
        app.palette.set_viewport(list_rect.h);
        app.palette.render(view, list_rect, popup_style);
        return;
    }
    if app.confirm_layer == Some(id) {
        if let Some(dialog) = app.confirm_dialog.as_mut() {
            dialog.render(view, rect, &dialog_style());
        }
        let _ = (bounds, button_style, field_style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use canvat::{App, Buffer};

    #[test]
    fn borderless_caption_drag_region_stays_clear_of_menu_titles() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        let bounds = Rect::new(0, 0, DEFAULT_W, DEFAULT_H);
        app.open_top_menu(0, bounds, Focus::Table, None);
        assert_eq!(
            app.menu_open
                .as_ref()
                .and_then(|(_, _, menu)| menu.highlighted()),
            None,
            "opening a top menu must not pre-highlight the first item"
        );
        let layout = base_layout(DEFAULT_W, DEFAULT_H, &app.splits);
        let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
        {
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        let drags = buffer.window_drag_rects();
        assert_eq!(drags.len(), 1, "{drags:?}");
        let drag = drags[0];
        assert_eq!((drag.y, drag.h), (0, 1));
        for index in 0..app.menu_bar.len() {
            if let Some(title) = app.menu_bar.item_rect(layout.menu, index) {
                assert!(
                    drag.x >= title.right(),
                    "drag region {drag:?} overlaps menu title {title:?}"
                );
            }
        }
    }

    #[test]
    fn third_header_sort_click_restores_original_order() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        app.page = Page::Signals;
        app.reload_table();
        let original = app.display.clone();

        // canvat 0.6.0 cycles header clicks: ascending -> descending -> none.
        let asc = app.table.toggle_sort(0).expect("first click ascends");
        assert!(asc.ascending);
        app.apply_sort_event(0, asc.ascending);
        let asc_first = app.display.first().copied();
        let desc = app.table.toggle_sort(0).expect("second click descends");
        assert!(!desc.ascending);
        app.apply_sort_event(0, desc.ascending);
        assert_eq!(app.table.sort(), Some(desc));
        assert_eq!(app.table.toggle_sort(0), None);
        app.apply_sort_cleared(0);

        assert_eq!(app.table.sort(), None);
        assert_eq!(app.display, original);
        assert_ne!(app.display.first().copied(), asc_first);
        assert!(app.last_action.contains("已取消"));
    }

    #[test]
    fn themes_switch_palette_and_draw_all_pages() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        assert_eq!(theme::active_theme(), UiTheme::Roxy);
        let roxy_bg = palette().background;
        theme::set_theme(UiTheme::Orange);
        assert_ne!(palette().background, roxy_bg);
        theme::set_theme(UiTheme::Dark);
        assert_ne!(palette().background, roxy_bg);
        theme::set_theme(UiTheme::Roxy);
        assert_eq!(palette().background, roxy_bg);
        for page in ALL_PAGES {
            app.page = page;
            app.filter_input.set_text("");
            app.table.set_sort(None);
            app.table.clear_selection();
            app.reload_table();
            let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
            {
                let mut view = buffer.view();
                app.draw(&mut view);
            }
        }
        let menu = app.build_menu(3);
        assert_eq!(menu.items().len(), 5);
        assert_eq!(theme::toggle_theme(), UiTheme::Orange);
        assert_eq!(theme::toggle_theme(), UiTheme::Dark);
        assert_eq!(theme::toggle_theme(), UiTheme::Roxy);
        assert_eq!(palette().background, roxy_bg);
    }

    #[test]
    fn every_native_page_draws_with_the_sample_project() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        for page in ALL_PAGES {
            app.page = page;
            app.filter_input.set_text("");
            app.table.set_sort(None);
            app.table.clear_selection();
            app.reload_table();
            assert!(!app.data.columns.is_empty(), "{} has columns", page.title());
            let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
            {
                let mut view = buffer.view();
                app.draw(&mut view);
            }
        }
    }

    #[test]
    fn native_modal_forms_and_select_popups_draw_over_the_workbench() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        let project = app.session.project().clone();
        let mut purposes = vec![
            FormPurpose::Rules,
            FormPurpose::ExportEcus,
            FormPurpose::ExportScope,
            FormPurpose::PickEcuDbc { ecu: None },
            FormPurpose::Info {
                title: "信息".into(),
                lines: vec!["第一行".into(), "!第二行".into()],
            },
        ];
        if let Some(frame) = project.comm.frames.first() {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Frame,
                id: Some(frame.id.get()),
            });
        }
        if let Some(pdu) = project.comm.pdus.first() {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Pdu,
                id: Some(pdu.id.get()),
            });
        }
        if let Some(signal) = project.comm.signals.first() {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Signal,
                id: Some(signal.id.get()),
            });
        }
        if let Some(socket) = project.comm.socket_addresses.first() {
            purposes.push(FormPurpose::Socket {
                id: Some(socket.id.get()),
            });
        }
        if let Some(route) = project.comm.gateway_routes.first() {
            purposes.push(FormPurpose::Gateway {
                id: Some(route.id.get()),
            });
        }
        let bounds = Rect::new(0, 0, DEFAULT_W, DEFAULT_H);
        let modal_rect = Rect::new(12, 2, 116, 36);
        for purpose in purposes {
            let form = editors::build(&purpose, &project).expect("modal form");
            let select_field = form.fields().iter().position(|field| {
                matches!(field.kind, crate::native::form::FieldKind::Select { .. })
            });
            let layer = app.layers.open(
                bounds,
                OverlaySpec::modal((modal_rect.w, modal_rect.h)).policy(modal_policy()),
                Some(Focus::Table),
            );
            let actual_rect = app
                .layers
                .get(layer)
                .map(|layer| layer.rect)
                .unwrap_or(modal_rect);
            app.modal = Some(ModalState { purpose, form });
            app.modal_layer = Some(layer);
            app.focus = Focus::Modal;
            let layout = app
                .modal
                .as_mut()
                .zip(select_field)
                .and_then(|(modal, field)| {
                    modal
                        .form
                        .popup_layout(actual_rect, field, bounds, 8, PopupPlacement::Below, 0)
                        .map(|layout| (field, layout))
                });
            if let Some((field, layout)) = layout {
                let popup_layer = app.layers.open(
                    bounds,
                    OverlaySpec::modal((layout.rect.w, layout.rect.h)).policy(modal_policy()),
                    None,
                );
                app.modal_popup = Some(ModalPopup {
                    layer: popup_layer,
                    field,
                    layout,
                });
            }
            let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
            {
                let mut view = buffer.view();
                app.draw(&mut view);
            }
            app.close_modal();
            assert!(app.modal.is_none());
        }
    }

    #[test]
    fn native_splits_tooltips_and_confirm_dialog_draw() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        let bounds = Rect::new(0, 0, DEFAULT_W, DEFAULT_H);

        // Drag the left split divider, reset it with a double click, and draw
        // both the expanded and collapsed layouts.
        let layout = base_layout(DEFAULT_W, DEFAULT_H, &app.splits);
        let grip = app
            .splits
            .left
            .grip_rect(&layout.left_split)
            .expect("left split grip");
        let mouse = |x, y, kind, clicks| MouseEvent {
            x,
            y,
            x_frac: 0,
            y_frac: 0,
            wheel_x: 0,
            wheel_y: 0,
            kind,
            clicks,
            ctrl: false,
            alt: false,
            shift: false,
        };
        assert_eq!(
            app.splits.left.handle_mouse(
                layout.body,
                mouse(grip.x, grip.y, MouseKind::Down(MouseButton::Left), 1)
            ),
            None
        );
        assert_eq!(
            app.splits.left.handle_mouse(
                layout.body,
                mouse(grip.x + 5, grip.y, MouseKind::Drag(MouseButton::Left), 0)
            ),
            Some(SplitEvent::Resized)
        );
        assert_eq!(app.splits.left.size(), 30);
        assert_eq!(
            app.splits.left.handle_mouse(
                layout.body,
                mouse(grip.x + 5, grip.y, MouseKind::Down(MouseButton::Left), 2)
            ),
            Some(SplitEvent::Reset)
        );
        assert_eq!(app.splits.left.size(), 25);
        app.splits.bottom.set_collapsed(true);
        app.splits.right.set_size(34);
        {
            let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        app.splits = Splits::new();

        // ConfirmDialog modal layer draws over the workbench.
        let dialog = ConfirmDialog::new(
            "确认删除 / Delete",
            "删除对象？其依赖对象也会一并删除。\nDelete this object?",
        )
        .buttons(["取消 Cancel", "删除 Delete"])
        .danger(1)
        .max_width(50);
        let (w, h) = dialog.size(bounds);
        let dialog_layer = app.layers.open(
            bounds,
            OverlaySpec::modal((w, h)).policy(modal_policy().close_on_outside(true)),
            Some(Focus::Table),
        );
        app.dialog = Some(dialog);
        app.dialog_layer = Some(dialog_layer);
        {
            let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        app.close_layer(dialog_layer);
        assert!(app.dialog.is_none());

        // Table-cell tooltip opens its own overlay layer and renders.
        app.tooltip
            .hover(7, Rect::new(12, 10, 12, 1), "完整名称与说明 Tooltip", 0);
        assert!(app.tooltip.sync(0, bounds, &mut app.layers));
        assert!(app.tooltip.is_visible());
        {
            let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        let click = MouseEvent {
            x: 3,
            y: 4,
            x_frac: 0,
            y_frac: 0,
            wheel_x: 0,
            wheel_y: 0,
            kind: MouseKind::Down(MouseButton::Left),
            clicks: 1,
            ctrl: false,
            alt: false,
            shift: false,
        };
        // canvat 0.3.1 dismisses a tooltip on an outside press and returns
        // ClosedPassThrough so the same click continues to the base widget.
        match app.layers.route_mouse(click) {
            OverlayRoute::ClosedPassThrough(closed) => {
                assert_eq!(closed.kind, OverlayKind::Tooltip);
            }
            other => panic!("expected ClosedPassThrough, got {other:?}"),
        }
        assert!(matches!(app.layers.route_mouse(click), OverlayRoute::Base));
        assert!(app.tooltip.sync(1, bounds, &mut app.layers));
        assert!(!app.tooltip.is_visible());
    }

    #[test]
    fn inspector_references_are_clickable_links() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        let index = ALL_PAGES
            .iter()
            .position(|page| *page == Page::Signals)
            .expect("signal page");
        app.page = Page::Signals;
        app.pages.select(index);
        app.reload_table();
        let selected = app.selected_key().expect("first signal selected");
        assert_eq!(selected.kind, Kind::Signal);
        let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
        {
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        assert!(
            !app.inspector_links.is_empty(),
            "signal inspector should expose clickable references"
        );
        let kinds: Vec<Kind> = app
            .inspector_links
            .iter()
            .map(|(_, target)| target.kind)
            .collect();
        assert!(kinds.contains(&Kind::Pdu), "kinds: {kinds:?}");
        assert!(
            app.inspector_links
                .iter()
                .all(|(rect, _)| rect.w > 0 && rect.h == 1),
            "link hitboxes must have non-zero width"
        );

        // The signal inspector overflows its viewport and scrolls vertically.
        assert!(app.inspector_scroll.can_scroll_y());
        let thumb = app.inspector_scroll.v_scrollbar_thumb_frac();
        assert!(thumb.is_some());
        let first_links = app.inspector_links.clone();
        assert!(app.inspector_scroll.scroll_by(0, 4));
        assert!(app.inspector_scroll.offset_y() > 0);
        {
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        assert_ne!(app.inspector_links, first_links);
        app.inspector_scroll.scroll_to(0, 0);

        // Hovering a link switches its drawing to the highlighted style.
        let (rect, target) = app.inspector_links[0];
        app.inspector_hover = Some(target);
        {
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        assert_eq!(app.inspector_hover, Some(target));
        assert!(rect.x < DEFAULT_W);
    }

    #[test]
    fn modal_window_is_opaque_without_changing_outside_ui() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        app.page = Page::Signals;
        app.reload_table();
        let layout = base_layout(DEFAULT_W, DEFAULT_H, &app.splits);
        let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
        {
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        assert!(
            !buffer.vectors().is_empty(),
            "signal table should draw vector scrollbars"
        );
        let outside_x = layout.left.x + 1;
        let outside_y = layout.left.y;
        let outside = buffer.cell(outside_x, outside_y);
        assert_eq!(outside.ch, '▌');

        let bounds = Rect::new(0, 0, DEFAULT_W, DEFAULT_H);
        let dialog = ConfirmDialog::new("确认 / Confirm", "Opaque modal window")
            .buttons(["取消 Cancel", "确定 OK"])
            .max_width(40);
        let (w, h) = dialog.size(bounds);
        let layer = app.layers.open(
            bounds,
            OverlaySpec::modal((w, h)).policy(modal_policy()),
            Some(Focus::Table),
        );
        let rect = app.layers.get(layer).expect("modal layer").rect;
        app.dialog = Some(dialog);
        app.dialog_layer = Some(layer);
        let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
        {
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        // The window rectangle is opaque over base cells/rules/vectors.
        let inside = buffer.cell(rect.x + 1, rect.y + 2);
        assert_eq!(inside.ch, ' ');
        assert_eq!(inside.style.bg, palette().panel);
        // Base vector scrollbars outside the window still exist; the rest of
        // the interface outside the window keeps its original colors.
        assert!(!buffer.vectors().is_empty());
        let after = buffer.cell(outside_x, outside_y);
        assert_eq!(after.ch, outside.ch);
        assert_eq!(after.style.bg, outside.style.bg);
        assert_eq!(after.style.fg, outside.style.fg);
    }

    #[test]
    fn filter_and_palette_commands_are_consistent() {
        let app = NativeApp::new();
        assert_eq!(app.palette_commands.len(), app.palette.items().len());
        assert_eq!(app.palette_commands.len(), 40 + ALL_PAGES.len());
    }

    #[test]
    fn sample_project_fills_the_native_tables_and_filter() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        assert_eq!(app.session.project().counts().signals, 55);
        assert_eq!(app.session.project().counts().frames, 13);
        for page in [
            Page::Communication,
            Page::Networks,
            Page::Ecus,
            Page::Frames,
            Page::Pdus,
            Page::Groups,
            Page::Signals,
            Page::Interfaces,
            Page::Elements,
            Page::Types,
            Page::BaseTypes,
            Page::Units,
            Page::CompuMethods,
            Page::Export,
            Page::Rules,
            Page::Help,
        ] {
            app.page = page;
            app.filter_input.set_text("");
            app.table.set_sort(None);
            app.table.clear_selection();
            app.reload_table();
            assert!(
                !app.data.rows.is_empty(),
                "{} should have rows for the sample",
                page.title()
            );
        }
        app.page = Page::Signals;
        app.reload_table();
        app.filter_input.set_text("EngineSpeed");
        app.rebuild_display();
        assert_eq!(app.display.len(), 2);
        assert_eq!(
            app.selected_row()
                .and_then(|row| row.cells.first())
                .map(|cell| cell.text.as_str()),
            Some("EngineSpeed")
        );
    }

    #[test]
    fn page_list_heading_is_aligned_with_the_top_left_interior() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        let layout = base_layout(DEFAULT_W, DEFAULT_H, &app.splits);
        let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
        {
            let mut view = buffer.view();
            app.draw(&mut view);
        }
        // The headings start at the top-left of their panels, with no extra
        // top or left padding.
        assert_eq!(
            buffer.cell(layout.left.x + 1, layout.left.y).ch,
            '▌',
            "left heading at ({}, {}): {:?}",
            layout.left.x + 1,
            layout.left.y,
            (
                buffer.cell(layout.left.x, layout.left.y).ch,
                buffer.cell(layout.left.x + 1, layout.left.y).ch,
                buffer.cell(layout.left.x + 2, layout.left.y).ch,
            )
        );
        assert_eq!(
            buffer.cell(layout.inspector.x + 1, layout.inspector.y).ch,
            '▌',
            "inspector heading at ({}, {}): {:?}",
            layout.inspector.x + 1,
            layout.inspector.y,
            (
                buffer.cell(layout.inspector.x, layout.inspector.y).ch,
                buffer.cell(layout.inspector.x + 1, layout.inspector.y).ch,
                buffer.cell(layout.inspector.x + 2, layout.inspector.y).ch,
            )
        );
        assert_ne!(buffer.cell(layout.left.x, layout.left.y).ch, '▌');
        assert_ne!(buffer.cell(layout.inspector.x, layout.inspector.y).ch, '▌');
    }

    #[test]
    fn report_tabs_and_overlay_split_grips_do_not_conflict() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        let layout = base_layout(DEFAULT_W, DEFAULT_H, &app.splits);
        let tabs = layout.report_tabs;
        let grip = app
            .splits
            .bottom
            .grip_rect(&layout.bottom_split)
            .expect("report split grip");
        assert_eq!(grip.y, tabs.y);
        assert!(
            app.report_tabs.hit(tabs, grip.x, grip.y).is_none(),
            "split grip sits outside the tab hit cells"
        );

        let tab_event = MouseEvent {
            x: tabs.x + 2,
            y: tabs.y,
            x_frac: 0,
            y_frac: 16,
            wheel_x: 0,
            wheel_y: 0,
            kind: MouseKind::Down(MouseButton::Left),
            clicks: 1,
            ctrl: false,
            alt: false,
            shift: false,
        };
        assert!(
            app.report_tabs
                .hit(tabs, tab_event.x, tab_event.y)
                .is_some()
        );
        let claimed = app.pointer_claims_content(&layout, tab_event, None);
        assert!(claimed);
        assert_eq!(
            app.splits.bottom.handle_mouse_low_priority(
                layout.left_split.second,
                tab_event,
                claimed
            ),
            None
        );
        assert!(!app.splits.bottom.is_dragging());
        assert!(!app.splits.bottom.is_hovered());

        let grip_event = MouseEvent {
            x: grip.x,
            y: grip.y,
            kind: MouseKind::Down(MouseButton::Left),
            clicks: 1,
            ..tab_event
        };
        assert!(app.splits.bottom.hit_grip(&layout.bottom_split, grip_event));
        assert_eq!(
            app.splits.bottom.handle_mouse_low_priority(
                layout.left_split.second,
                MouseEvent {
                    x: grip.x,
                    y: grip.y,
                    ..grip_event
                },
                true
            ),
            None
        );
        assert!(app.splits.bottom.is_dragging());
    }

    #[test]
    fn table_columns_auto_fit_and_double_click_fits_the_left_column() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        app.page = Page::Signals;
        app.reload_table();
        let widths = app
            .data
            .columns
            .iter()
            .map(|column| column.width)
            .collect::<Vec<_>>();
        let fitted = app
            .table
            .columns()
            .iter()
            .map(|column| column.width)
            .collect::<Vec<_>>();
        assert_ne!(
            fitted, widths,
            "reload must auto-fit the columns to content"
        );

        let layout = base_layout(DEFAULT_W, DEFAULT_H, &app.splits);
        let _ = app.table.layout(layout.table);
        app.table.set_column_width(0, 5);
        let table_layout = app.table.layout(layout.table);
        let header = app
            .table
            .header_cell_rect(&table_layout, 0)
            .expect("first header cell");
        let event = MouseEvent {
            x: header.x + header.w.saturating_sub(1),
            y: header.y,
            x_frac: 128,
            y_frac: 0,
            wheel_x: 0,
            wheel_y: 0,
            kind: MouseKind::Down(MouseButton::Left),
            clicks: 2,
            ctrl: false,
            alt: false,
            shift: false,
        };
        let outcome = app.table.handle_mouse(layout.table, event);
        assert!(
            matches!(outcome, Some(TableEvent::ColumnResized { col: 0, .. })),
            "double-click divider should auto-fit the left column, got {outcome:?}"
        );
        assert!(app.table.columns()[0].width > 5);
    }

    #[test]
    fn wide_scrolled_column_text_moves_and_keeps_fixed_column() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        app.page = Page::Signals;
        app.reload_table();
        let key = app.selected_key().expect("selected signal");
        let long = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".repeat(4);
        app.session
            .update_description(key, &long)
            .expect("set signal DESC");
        app.reload_table();
        let layout = base_layout(DEFAULT_W, DEFAULT_H, &app.splits);
        let _ = app.table.layout(layout.table);
        let max = app.table.h_scroll_max();
        assert!(max > 12, "wide description column should scroll");
        let mut sample_row = |offset: u16| -> (String, String) {
            app.table.scroll_h_to(offset);
            let mut buffer = Buffer::new(DEFAULT_W, DEFAULT_H);
            {
                let mut view = buffer.view();
                app.draw(&mut view);
            }
            let table_layout = app.table.layout(layout.table);
            let y = table_layout.body.y;
            let fixed = (table_layout.body.x..table_layout.body.x + table_layout.fixed_width)
                .map(|x| buffer.cell(x, y).ch)
                .collect::<String>();
            let scrollable = (table_layout.body.x + table_layout.fixed_width
                ..table_layout.body.right())
                .map(|x| buffer.cell(x, y).ch)
                .collect::<String>();
            (fixed, scrollable)
        };
        let (fixed_max, scrolled_max) = sample_row(max);
        let (fixed_earlier, scrolled_earlier) = sample_row(max - 10);
        assert_eq!(fixed_max, fixed_earlier);
        assert!(
            !fixed_max.trim().is_empty(),
            "fixed first column must stay drawn"
        );
        assert_ne!(
            scrolled_max, scrolled_earlier,
            "text in a wide clipped column must move with horizontal scroll"
        );
    }

    #[test]
    fn table_wheel_uses_canvat_three_row_step() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        app.page = Page::Signals;
        app.reload_table();
        let layout = base_layout(DEFAULT_W, DEFAULT_H, &app.splits);
        let _ = app.table.layout(layout.table);
        assert_eq!(app.table.row_offset(), 0);
        let wheel = |kind, shift| MouseEvent {
            x: layout.table.x + 2,
            y: layout.table.y + 2,
            x_frac: 0,
            y_frac: 0,
            wheel_x: 0,
            wheel_y: 0,
            kind,
            clicks: 0,
            ctrl: false,
            alt: false,
            shift,
        };
        // canvat 0.10.3 handles the 3-row vertical step and 3-column
        // horizontal step natively inside TableState.
        assert!(
            app.table
                .handle_mouse(layout.table, wheel(MouseKind::ScrollDown, false))
                .is_some()
        );
        assert_eq!(app.table.row_offset(), 3);
        assert!(
            app.table
                .handle_mouse(layout.table, wheel(MouseKind::ScrollUp, false))
                .is_some()
        );
        assert_eq!(app.table.row_offset(), 0);
        let before_h = app.table.h_scroll();
        let _ = app
            .table
            .handle_mouse(layout.table, wheel(MouseKind::ScrollDown, true));
        assert!(app.table.h_scroll() > before_h);
    }

    #[test]
    fn table_scrollbar_drag_keeps_capture_over_split_divider() {
        let mut app = NativeApp::new();
        app.session.load_sample();
        app.page = Page::Signals;
        app.reload_table();
        let layout = base_layout(DEFAULT_W, DEFAULT_H, &app.splits);
        let table_layout = app.table.layout(layout.table);
        assert!(
            table_layout.hbar.w > 0,
            "signal table should have a horizontal scrollbar"
        );
        let hbar = table_layout.hbar;
        let divider = layout.bottom_split.divider;
        assert!(
            divider.y > layout.table.y,
            "report split boundary should exist"
        );
        let mouse = |x, y, kind| MouseEvent {
            x,
            y,
            x_frac: 0,
            y_frac: 0,
            wheel_x: 0,
            wheel_y: 0,
            kind,
            clicks: 0,
            ctrl: false,
            alt: false,
            shift: false,
        };

        // Press on the horizontal scrollbar thumb and start dragging.
        app.table.handle_mouse(
            layout.table,
            mouse(
                hbar.x + hbar.w / 2,
                hbar.y,
                MouseKind::Down(MouseButton::Left),
            ),
        );
        assert!(app.table.is_dragging());
        assert_eq!(app.drag_capture(), Some(DragCapture::Table));
        let before = app.table.h_scroll();

        // While the pointer is over the bottom split divider, the active table
        // drag still owns the event: it must keep capturing pointer movement
        // and must not be switched to a vertical split resize.
        let drag = mouse(
            hbar.x + hbar.w.saturating_sub(1),
            divider.y,
            MouseKind::Drag(MouseButton::Left),
        );
        app.table.handle_mouse(layout.table, drag);
        assert!(app.table.is_dragging());
        assert_eq!(app.drag_capture(), Some(DragCapture::Table));
        assert!(
            app.table.h_scroll() > before,
            "horizontal scroll should continue while dragging over the divider"
        );

        app.table.handle_mouse(
            layout.table,
            mouse(hbar.x, divider.y, MouseKind::Up(MouseButton::Left)),
        );
        assert!(!app.table.is_dragging());
        assert_eq!(app.drag_capture(), None);
    }
}
