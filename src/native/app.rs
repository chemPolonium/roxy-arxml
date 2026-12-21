//! Native canvat workbench window.
//!
//! This is the first migration slice from the browser UI: the three-pane
//! workbench shell, all object tables, inspector properties, report tabs,
//! menus, palette, native file dialogs, drag/drop, close confirmation and
//! background generate/validate tasks.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use canvat::{
    Align, App, ButtonState, ClosedLayer, Color, CommandItem, CommandPaletteState, Context,
    ControlStyle, CursorShape, Event, Key, LayerId, LayerStack, Line, ListState, MenuBarOutcome,
    MenuBarState, MenuItem, MenuOutcome, MenuState, MouseButton, MouseEvent, MouseKind,
    OverlayKind, OverlayPolicy, OverlayRoute, OverlaySpec, PaletteOutcome, PointerShape,
    PopupPlacement, PopupStyle, ProgressOptions, ProgressState, Rect, RepaintHandle, Style,
    TableColumn, TableEvent, TableState, TableStyle, TabsState, TextInputOptions, TextInputState,
    View, text_width,
};
#[cfg(windows)]
use canvat::{FileDialogFilter, OpenFileDialog, SaveFileDialog};

use crate::model::{Key as ObjectKey, Kind, Project, SchemaVersion, Stage};
use crate::native::pages::{ALL_PAGES, Page};
use crate::native::session::Session;
use crate::native::tables::{self, TableData, TableRow, Tone};

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

const BG_TOP: Color = Color::hex(0x0A0F18);
const BG_BOTTOM: Color = Color::hex(0x121B2B);
const HEADER_BG: Color = Color::hex(0x15324E);
const HEADER_MUTED: Color = Color::hex(0xB9D6F2);
const PANEL: Color = Color::hex(0x0D1624);
const PANEL_ALT: Color = Color::hex(0x121E30);
const TABLE_BG: Color = Color::hex(0x0B1524);
const DIALOG_BG: Color = Color::hex(0x101C2E);
const INPUT_BG: Color = Color::hex(0x09111D);
const SELECT_BG: Color = Color::hex(0x1A3554);
const ROW_SEL: Color = Color::hex(0x1D4468);
const BTN_BG: Color = Color::hex(0x173A5C);
const BTN_HOVER: Color = Color::hex(0x23557F);
const FOOTER_BG: Color = Color::hex(0x070C14);
const STATUS_BG: Color = Color::hex(0x05090F);
const BORDER: Color = Color::hex(0x2C4664);
const TEXT: Color = Color::hex(0xE8EEF7);
const BRIGHT: Color = Color::hex(0xFFFFFF);
const MUTED: Color = Color::hex(0x97ADC7);
const DIM: Color = Color::hex(0x63778F);
const AMBER: Color = Color::hex(0xFFC857);
const CYAN: Color = Color::hex(0x5AD2FF);
const GREEN: Color = Color::hex(0x4EDD96);
const RED: Color = Color::hex(0xFF6B6B);
const MASK_ALPHA: f32 = 0.55;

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
    ConfirmSave,
    ConfirmDiscard,
    ConfirmCancel,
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
    ExportCsv,
    Undo,
    Redo,
    Help,
    Quit,
    Page(Page),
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
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct BaseLayout {
    menu: Rect,
    toolbar: Rect,
    filter: Rect,
    progress: Rect,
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

fn base_layout(w: u16, h: u16) -> BaseLayout {
    let top = 2u16;
    let status_y = h.saturating_sub(1);
    let footer_y = h.saturating_sub(2);
    let content_h = h.saturating_sub(4);
    let left_w = 25u16.min(w / 4).max(18);
    let right_w = 42u16.min(w / 3).max(28);
    let report_h = 9u16.min(content_h / 3).max(4);
    let main_h = content_h.saturating_sub(report_h);
    let table_w = w.saturating_sub(left_w + right_w).max(20);
    let filter_w = 44u16.min(w.saturating_sub(40)).max(16);
    let left = Rect::new(0, top, left_w, content_h);
    let report = Rect::new(left_w, top + main_h, w.saturating_sub(left_w), report_h);
    BaseLayout {
        menu: Rect::new(0, 0, w, 1),
        toolbar: Rect::new(0, 1, w, 1),
        filter: Rect::new(7, 1, filter_w, 1),
        progress: Rect::new(w.saturating_sub(26), 1, 18, 1),
        left,
        pages: Rect::new(
            left.x + 1,
            left.y + 2,
            left.w.saturating_sub(2),
            left.h.saturating_sub(3),
        ),
        table: Rect::new(left_w, top, table_w, main_h),
        inspector: Rect::new(w.saturating_sub(right_w), top, right_w, main_h),
        report,
        report_tabs: Rect::new(report.x + 2, report.y, report.w.saturating_sub(4), 1),
        report_body: Rect::new(
            report.x + 2,
            report.y + 2,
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

fn confirm_layout(rect: Rect) -> (Rect, Rect, Rect) {
    let button_w = 13u16;
    let gap = 2u16;
    let total = button_w * 3 + gap * 2;
    let x = rect.x + rect.w.saturating_sub(total) / 2;
    let y = rect.bottom().saturating_sub(3);
    (
        Rect::new(x, y, button_w, 1),
        Rect::new(x + button_w + gap, y, button_w, 1),
        Rect::new(x + (button_w + gap) * 2, y, button_w, 1),
    )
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
    context_menu: MenuState,
    context_layer: Option<LayerId>,
    palette: CommandPaletteState,
    palette_commands: Vec<Command>,
    palette_layer: Option<LayerId>,
    confirm_layer: Option<LayerId>,
    confirm_save: ButtonState,
    confirm_discard: ButtonState,
    confirm_cancel: ButtonState,
    ticks: u64,
    wake: Option<RepaintHandle>,
    task_rx: Option<Receiver<TaskMessage>>,
    task_running: bool,
    task_progress: ProgressState,
    last_action: String,
    last_title: String,
    project_path: Option<PathBuf>,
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

        let (palette, palette_commands) = build_palette();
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
            menu_bar: MenuBarState::new(["工程", "导入", "导出", "帮助"]),
            menu_open: None,
            context_menu,
            context_layer: None,
            palette,
            palette_commands,
            palette_layer: None,
            confirm_layer: None,
            confirm_save: ButtonState::new(),
            confirm_discard: ButtonState::new(),
            confirm_cancel: ButtonState::new(),
            ticks: 0,
            wake: None,
            task_rx: None,
            task_running: false,
            task_progress: ProgressState::new(100.0),
            last_action: "就绪：加载示例、打开工程或导入矩阵".into(),
            last_title: String::new(),
            project_path: None,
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
        self.confirm_save
            .set_focused(self.focus == Focus::ConfirmSave);
        self.confirm_discard
            .set_focused(self.focus == Focus::ConfirmDiscard);
        self.confirm_cancel
            .set_focused(self.focus == Focus::ConfirmCancel);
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
        let data = tables::build(self.session.project(), self.page);
        self.table.set_columns(table_columns(&data));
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
        let mut display: Vec<usize> = self
            .data
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| tables::row_matches(row, &query))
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
                MenuItem::action("导入 ARXML / DBC…"),
                MenuItem::action("追加 ARXML…"),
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
                MenuItem::action("导出当前表 CSV…"),
                MenuItem::separator(),
                MenuItem::action("导出 DBC…"),
                MenuItem::action("导出 FIBEX…"),
                MenuItem::separator(),
                MenuItem::action("导出选中 ECU ARXML…"),
            ],
            _ => vec![
                MenuItem::action("快捷键与帮助"),
                MenuItem::action("关于 Roxy ARXML"),
            ],
        };
        let mut menu = MenuState::new(items);
        menu.open();
        menu
    }

    fn open_top_menu(&mut self, idx: usize, bounds: Rect, restore: Focus) {
        if let Some((old_id, _, _)) = self.menu_open.take() {
            let _ = self.layers.close(old_id);
        }
        let _ = self.menu_bar.open(idx);
        let menu_rect = Rect::new(0, 0, bounds.w, 1);
        let Some(anchor) = self.menu_bar.item_rect(menu_rect, idx) else {
            return;
        };
        let mut menu = self.build_menu(idx);
        let rect = menu.layout(anchor, bounds, 42, 14, PopupPlacement::Below, 0);
        let layer = self.layers.open(
            bounds,
            OverlaySpec::popup(anchor, (rect.w, rect.h), PopupPlacement::Below),
            Some(restore),
        );
        self.menu_open = Some((layer, idx, menu));
        self.focus = Focus::MenuBar;
        self.apply_focus();
    }

    fn open_context_menu(&mut self, anchor: Rect, bounds: Rect) {
        if let Some(old) = self.context_layer.take() {
            let _ = self.layers.close(old);
        }
        self.context_menu.open();
        let rect = self
            .context_menu
            .layout(anchor, bounds, 32, 10, PopupPlacement::Below, 0);
        let layer = self.layers.open(
            bounds,
            OverlaySpec::popup(anchor, (rect.w, rect.h), PopupPlacement::Below),
            Some(self.focus),
        );
        self.context_layer = Some(layer);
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
            OverlaySpec::modal((w, h)).policy(OverlayPolicy::modal().close_on_outside(true)),
            Some(restore),
        );
        self.palette_layer = Some(layer);
        self.set_focus(Focus::Palette);
        self.palette.input_mut().set_text("");
        self.palette.set_query("");
    }

    fn open_confirm(&mut self, ctx: &mut Context) {
        if self.confirm_layer.is_some() {
            return;
        }
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        self.confirm_save = ButtonState::new();
        self.confirm_discard = ButtonState::new();
        self.confirm_cancel = ButtonState::new();
        let w = ctx.width.clamp(48, 60);
        let h = 8.min(ctx.height);
        let restore = if self.focus == Focus::MenuBar {
            Focus::Table
        } else {
            self.focus
        };
        let layer = self
            .layers
            .open(bounds, OverlaySpec::modal((w, h)), Some(restore));
        self.confirm_layer = Some(layer);
        self.set_focus(Focus::ConfirmSave);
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
            self.menu_bar.close();
        } else if self.context_layer == Some(id) {
            self.context_layer = None;
            self.context_menu.close();
        } else if self.palette_layer == Some(id) {
            self.palette_layer = None;
        } else if self.confirm_layer == Some(id) {
            self.confirm_layer = None;
        }
        if let Some(token) = closed.restore_focus {
            self.set_focus(token);
        } else if self.focus == Focus::MenuBar {
            self.set_focus(Focus::Table);
        }
    }

    fn cycle_confirm_focus(&mut self, reverse: bool) {
        let order = [
            Focus::ConfirmSave,
            Focus::ConfirmDiscard,
            Focus::ConfirmCancel,
        ];
        let idx = order
            .iter()
            .position(|&focus| focus == self.focus)
            .unwrap_or(0) as i32;
        let n = order.len() as i32;
        let next = (idx + if reverse { -1 } else { 1 }).rem_euclid(n) as usize;
        self.set_focus(order[next]);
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
                ("XML (*.xml)", "*.xml"),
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
                ("Roxy Project (*.roxyproj)", "*.roxyproj"),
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
                "roxyproj",
                "Roxy Project (*.roxyproj)",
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
            "fibex",
            "FIBEX (*.fibex)",
            &file.content,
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
        if let Some(TaskMessage::Project {
            before,
            after,
            message,
        }) = result
        {
            self.task_rx = None;
            self.task_running = false;
            self.task_progress.set_value(100.0);
            self.session.apply_project_task(before, after);
            self.last_action = message;
            self.reload_table();
            if self.task_kind_is_validate() {
                self.report_tabs.select(1);
            }
        } else if disconnected {
            self.task_rx = None;
            self.task_running = false;
            self.task_progress.set_value(100.0);
            self.last_action = "后台任务意外结束".into();
        }
    }

    fn task_kind_is_validate(&self) -> bool {
        // The status message is enough to tell which task just completed; this
        // keeps the task channel simple.
        self.last_action.starts_with("校验完成")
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
            (1, 3) => self.start_project_task(ctx, TaskKind::Generate),
            (1, 4) => self.start_project_task(ctx, TaskKind::Validate),
            (1, 6) => self.action_schema(SchemaVersion::R21_11, ctx),
            (1, 7) => self.action_schema(SchemaVersion::R23_11, ctx),
            (1, 8) => self.action_schema(SchemaVersion::R4_3_1, ctx),
            (2, 0) => self.action_export_interface(ctx),
            (2, 1) => self.action_export_matrix(ctx),
            (2, 2) => self.action_export_csv(ctx),
            (2, 4) => self.action_export_dbc(ctx),
            (2, 5) => self.action_export_fibex(ctx),
            (2, 7) => self.action_export_selected_ecu_arxml(ctx),
            (3, 0) => self.action_page(Page::Help, ctx),
            (3, 1) => {
                self.last_action =
                    "Roxy ARXML — AUTOSAR 通信矩阵与接口生成工作台 · canvat 原生窗口".into();
            }
            _ => {
                let _ = bounds;
            }
        }
    }

    fn run_context_action(&mut self, item_idx: usize, ctx: &mut Context) {
        match item_idx {
            0 => {
                if let Some(key) = self.selected_key() {
                    self.last_action = format!("已选择 {} #{}", kind_label(key.kind), key.id);
                }
            }
            1 => {
                if let Some(row) = self.selected_row()
                    && let Some(cell) = row.cells.first()
                {
                    ctx.set_clipboard(cell.text.clone());
                    self.last_action = format!("已复制名称：{}", cell.text);
                }
            }
            3 => self.action_export_csv(ctx),
            4 => self.start_project_task(ctx, TaskKind::Generate),
            5 => self.start_project_task(ctx, TaskKind::Validate),
            _ => {}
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
            Command::ExportCsv => self.action_export_csv(ctx),
            Command::Undo => self.action_undo(ctx),
            Command::Redo => self.action_redo(ctx),
            Command::Help => self.action_page(Page::Help, ctx),
            Command::Quit => self.request_quit(ctx),
            Command::Page(page) => self.action_page(page, ctx),
        }
    }

    // -----------------------------------------------------------------------
    // Layer routing
    // -----------------------------------------------------------------------

    fn handle_layer_key(&mut self, id: LayerId, ev: canvat::KeyEvent, ctx: &mut Context) {
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        if let Some((mid, idx, menu)) = self.menu_open.as_mut()
            && *mid == id
        {
            let menu_idx = *idx;
            let outcome = menu.handle_key(ev.key);
            match outcome {
                MenuOutcome::Close => self.close_layer(id),
                MenuOutcome::Activate(item) => {
                    self.close_layer(id);
                    self.run_menu_action(menu_idx, item, ctx);
                }
                _ => {}
            }
            return;
        }
        if self.context_layer == Some(id) {
            let outcome = self.context_menu.handle_key(ev.key);
            match outcome {
                MenuOutcome::Close => self.close_layer(id),
                MenuOutcome::Activate(item) => {
                    self.close_layer(id);
                    self.run_context_action(item, ctx);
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
            match ev.key {
                Key::Tab => self.cycle_confirm_focus(ev.shift),
                Key::BackTab => self.cycle_confirm_focus(true),
                Key::Left => self.cycle_confirm_focus(true),
                Key::Right => self.cycle_confirm_focus(false),
                Key::Enter | Key::Char(' ') => match self.focus {
                    Focus::ConfirmSave => {
                        if self.action_save_project(ctx, false) {
                            ctx.quit();
                        }
                    }
                    Focus::ConfirmDiscard => ctx.quit(),
                    Focus::ConfirmCancel => self.close_layer(id),
                    _ => {}
                },
                Key::Esc => self.close_layer(id),
                _ => {}
            }
            let _ = bounds;
        }
    }

    fn handle_layer_mouse(&mut self, id: LayerId, m: MouseEvent, ctx: &mut Context) {
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        let Some(rect) = self.layers.get(id).map(|layer| layer.rect) else {
            return;
        };
        if let Some((mid, idx, menu)) = self.menu_open.as_mut()
            && *mid == id
        {
            let menu_idx = *idx;
            let outcome = menu.handle_mouse(rect, m);
            match outcome {
                MenuOutcome::Close => self.close_layer(id),
                MenuOutcome::Activate(item) => {
                    self.close_layer(id);
                    self.run_menu_action(menu_idx, item, ctx);
                }
                _ => {}
            }
            return;
        }
        if self.context_layer == Some(id) {
            let outcome = self.context_menu.handle_mouse(rect, m);
            match outcome {
                MenuOutcome::Close => self.close_layer(id),
                MenuOutcome::Activate(item) => {
                    self.close_layer(id);
                    self.run_context_action(item, ctx);
                }
                _ => {}
            }
            return;
        }
        if self.palette_layer == Some(id) {
            let (_, list_rect) = palette_layout(rect);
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
            let (save, discard, cancel) = confirm_layout(rect);
            let inside = |r: Rect| r.contains(m.x, m.y);
            let down = matches!(m.kind, MouseKind::Down(MouseButton::Left));
            if down && inside(save) {
                self.set_focus(Focus::ConfirmSave);
            } else if down && inside(discard) {
                self.set_focus(Focus::ConfirmDiscard);
            } else if down && inside(cancel) {
                self.set_focus(Focus::ConfirmCancel);
            }
            let clicked_save = self.confirm_save.handle_mouse(save, m);
            let clicked_discard = self.confirm_discard.handle_mouse(discard, m);
            let clicked_cancel = self.confirm_cancel.handle_mouse(cancel, m);
            if clicked_save {
                if self.action_save_project(ctx, false) {
                    ctx.quit();
                }
            } else if clicked_discard {
                ctx.quit();
            } else if clicked_cancel {
                self.close_layer(id);
            }
        }
        let _ = bounds;
    }

    // -----------------------------------------------------------------------
    // Base events
    // -----------------------------------------------------------------------

    fn handle_base_key(&mut self, ev: canvat::KeyEvent, ctx: &mut Context) {
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        if ev.ctrl && !ev.alt {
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
                    if let Some(row) = self.selected_row()
                        && let Some(cell) = row.cells.first()
                    {
                        self.last_action = format!("已激活：{}", cell.text);
                    }
                }
                Some(TableEvent::Cancel) => self.set_focus(Focus::Pages),
                Some(TableEvent::SortChanged { col, ascending }) => {
                    self.rebuild_display();
                    self.last_action = format!(
                        "按第 {} 列排序（{}）",
                        col + 1,
                        if ascending { "升序" } else { "降序" }
                    );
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

    fn handle_base_mouse(&mut self, m: MouseEvent, ctx: &mut Context) {
        let layout = base_layout(ctx.width, ctx.height);
        if layout.menu.is_empty() {
            return;
        }
        let bounds = Rect::new(0, 0, ctx.width, ctx.height);
        let down = matches!(m.kind, MouseKind::Down(MouseButton::Left));

        if layout.filter.contains(m.x, m.y) {
            ctx.set_cursor(PointerShape::IBeam);
        } else if layout.menu.contains(m.x, m.y)
            || layout.pages.contains(m.x, m.y)
            || layout.table.contains(m.x, m.y)
            || layout.report_tabs.contains(m.x, m.y)
        {
            ctx.set_cursor(PointerShape::Hand);
        } else {
            ctx.set_cursor(PointerShape::Arrow);
        }

        match self.menu_bar.handle_mouse(layout.menu, m) {
            MenuBarOutcome::Open(idx) => {
                let restore = if self.focus == Focus::MenuBar {
                    Focus::Table
                } else {
                    self.focus
                };
                self.open_top_menu(idx, bounds, restore);
                return;
            }
            MenuBarOutcome::Switch(idx) => {
                let restore = self
                    .menu_open
                    .as_ref()
                    .and_then(|_| Some(Focus::Table))
                    .unwrap_or(Focus::Table);
                self.open_top_menu(idx, bounds, restore);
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

        if down && layout.pages.contains(m.x, m.y) {
            self.set_focus(Focus::Pages);
            if let Some(idx) = self.pages.hit(layout.pages, m.x, m.y) {
                self.pages.select(idx);
                self.switch_page_index(idx, ctx);
                return;
            }
        }

        if down && layout.filter.contains(m.x, m.y) {
            self.set_focus(Focus::Filter);
            self.filter_input.touch(ctx.ticks);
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
            if let Some(event) = self.table.handle_mouse(layout.table, m) {
                match event {
                    TableEvent::SelectCell { .. } => {
                        self.set_focus(Focus::Table);
                    }
                    TableEvent::ActivateCell { .. } => {
                        self.set_focus(Focus::Table);
                        if let Some(row) = self.selected_row()
                            && let Some(cell) = row.cells.first()
                        {
                            self.last_action = format!("已激活：{}", cell.text);
                        }
                    }
                    TableEvent::ContextMenu { .. } => {
                        self.set_focus(Focus::Table);
                        self.open_context_menu(Rect::new(m.x, m.y, 1, 1), bounds);
                    }
                    TableEvent::SortChanged { col, ascending } => {
                        self.rebuild_display();
                        self.last_action = format!(
                            "按第 {} 列排序（{}）",
                            col + 1,
                            if ascending { "升序" } else { "降序" }
                        );
                    }
                    TableEvent::ColumnResized { col, width } => {
                        self.last_action = format!("列 {} 宽度：{width}", col + 1);
                    }
                    TableEvent::Scrolled | TableEvent::HeaderClick { .. } | TableEvent::Cancel => {}
                }
            }
        }
    }
}

impl App for NativeApp {
    fn update(&mut self, ctx: &mut Context, event: Event) {
        if self.wake.is_none() {
            self.wake = Some(ctx.repaint_handle());
        }
        self.sync_title(ctx);
        match event {
            Event::Key(ev) => {
                if !self.layers.is_empty() {
                    match self.layers.route_key(ev.key) {
                        OverlayRoute::Consumed => return,
                        OverlayRoute::Closed(closed) => {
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
                if !self.layers.is_empty() {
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
                        OverlayRoute::Base => {}
                    }
                }
                if ctx.width >= MIN_W && ctx.height >= MIN_H {
                    self.handle_base_mouse(m, ctx);
                }
            }
            Event::Paste(text) => {
                if self.palette_layer.is_some() {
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
                if self.palette_layer.is_some() {
                    self.palette
                        .input_mut()
                        .set_composition(text.unwrap_or_default());
                } else if self.focus == Focus::Filter {
                    self.filter_input.set_composition(text.unwrap_or_default());
                    self.filter_input.touch(ctx.ticks);
                }
            }
            Event::FilesDropped(paths) => {
                if let Some(path) = paths.first() {
                    if path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("roxyproj"))
                    {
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
            }
        }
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

// ---------------------------------------------------------------------------
// Palette/command helpers
// ---------------------------------------------------------------------------

fn build_palette() -> (CommandPaletteState, Vec<Command>) {
    let mut commands = vec![
        Command::LoadSample,
        Command::OpenProject,
        Command::SaveProject,
        Command::Import,
        Command::Append,
        Command::Generate,
        Command::Validate,
        Command::ExportInterface,
        Command::ExportMatrix,
        Command::ExportCsv,
        Command::Undo,
        Command::Redo,
        Command::Help,
        Command::Quit,
    ];
    let mut items = vec![
        CommandItem::new("加载示例 / Load sample").group("工程"),
        CommandItem::new("打开工程… / Open project").group("工程"),
        CommandItem::new("保存工程 / Save").group("工程"),
        CommandItem::new("导入矩阵… / Import matrix").group("导入"),
        CommandItem::new("追加 ARXML… / Append ARXML").group("导入"),
        CommandItem::new("生成接口 / Generate").group("生成"),
        CommandItem::new("校验模型 / Validate").group("生成"),
        CommandItem::new("导出接口 ARXML… / Export interface").group("导出"),
        CommandItem::new("导出矩阵 ARXML… / Export matrix").group("导出"),
        CommandItem::new("导出当前表 CSV… / Export CSV").group("导出"),
        CommandItem::new("撤销 / Undo").group("编辑"),
        CommandItem::new("重做 / Redo").group("编辑"),
        CommandItem::new("快捷键与帮助 / Help").group("帮助"),
        CommandItem::new("退出 / Quit").group("应用"),
    ];
    for page in ALL_PAGES {
        commands.push(Command::Page(page));
        items.push(CommandItem::new(format!("页面：{}", page.title())).group("页面"));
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

fn kind_label(kind: Kind) -> &'static str {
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
        Focus::ConfirmSave => "保存并退出",
        Focus::ConfirmDiscard => "放弃并退出",
        Focus::ConfirmCancel => "取消",
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

fn base_styles() -> (ControlStyle, ControlStyle, PopupStyle) {
    let button = ControlStyle::new(Style::new().fg(BRIGHT).bg(BTN_BG).bold())
        .hover(Style::new().fg(BRIGHT).bg(BTN_HOVER).bold())
        .active(Style::new().fg(HEADER_BG).bg(CYAN).bold())
        .focused(Style::new().fg(HEADER_BG).bg(CYAN).bold().underline())
        .disabled(Style::new().fg(DIM).bg(PANEL).dim());
    let field = ControlStyle::new(Style::new().fg(TEXT).bg(INPUT_BG).bold())
        .hover(Style::new().fg(BRIGHT).bg(SELECT_BG).bold())
        .active(Style::new().fg(HEADER_BG).bg(AMBER).bold())
        .focused(Style::new().fg(BRIGHT).bg(SELECT_BG).bold().underline())
        .disabled(Style::new().fg(DIM).bg(PANEL).dim());
    let popup = PopupStyle {
        background: Style::new().bg(DIALOG_BG).fg(TEXT),
        border: Line::medium(CYAN),
        text: Style::new().fg(TEXT),
        hover: Style::new().fg(BRIGHT).bg(BTN_HOVER).bold(),
        selected: Style::new().fg(HEADER_BG).bg(CYAN).bold(),
        disabled: Style::new().fg(DIM).dim(),
        muted: Style::new().fg(MUTED).dim(),
        danger: Style::new().fg(RED).bold(),
    };
    (button, field, popup)
}

fn menu_bar_style() -> ControlStyle {
    ControlStyle::new(Style::new().fg(BRIGHT).bg(HEADER_BG).bold())
        .hover(Style::new().fg(BRIGHT).bg(BTN_HOVER).bold())
        .active(Style::new().fg(HEADER_BG).bg(AMBER).bold())
        .focused(Style::new().fg(BRIGHT).bg(BTN_HOVER).bold().underline())
}

fn table_style() -> TableStyle {
    TableStyle {
        header_style: Style::new().fg(BRIGHT).bg(HEADER_BG).bold(),
        header_sort_style: Style::new().fg(HEADER_BG).bg(AMBER).bold(),
        selected_row_style: Style::new().fg(BRIGHT).bg(ROW_SEL),
        selected_cell_style: Style::new().fg(AMBER).bg(ROW_SEL).bold().underline(),
        scrollbar_track_style: Style::new().fg(DIM).bg(TABLE_BG),
        scrollbar_thumb_style: Style::new().fg(CYAN).bg(TABLE_BG).bold(),
    }
}

fn tone_color(tone: Tone) -> Color {
    match tone {
        Tone::Default => TEXT,
        Tone::Muted => MUTED,
        Tone::Accent => CYAN,
        Tone::Success => GREEN,
        Tone::Warning => AMBER,
        Tone::Danger => RED,
    }
}

fn section_title(view: &mut View<'_>, x: u16, y: u16, zh: &str, en: &str) {
    view.print_spans(
        x,
        y,
        &[
            ("▌ ", st(CYAN).bold()),
            (zh, st(AMBER).bold()),
            (" / ", st(DIM)),
            (en, st(DIM)),
        ],
    );
}

fn draw_ui(app: &mut NativeApp, view: &mut View<'_>) {
    let w = view.width();
    let h = view.height();
    view.fill_gradient_v(view.rect(), BG_TOP, BG_BOTTOM);
    if w < MIN_W || h < MIN_H {
        view.fill_bg(view.rect(), BG_TOP);
        if w >= 24 && h >= 3 {
            view.print_aligned(
                0,
                h / 2 - 1,
                w,
                "窗口过小 / Window too small",
                Align::Center,
                st(AMBER).bold(),
            );
            if w >= 48 {
                view.print_aligned(
                    0,
                    h / 2,
                    w,
                    &format!("至少 {MIN_W}×{MIN_H} 格 / Need at least {MIN_W}×{MIN_H} cells"),
                    Align::Center,
                    st(MUTED),
                );
            }
        }
        return;
    }

    let layout = base_layout(w, h);
    let (button_style, field_style, popup_style) = base_styles();
    let table_style = table_style();

    // Menu bar and brand.
    view.fill_char(layout.menu, ' ', Style::new().bg(HEADER_BG));
    let menu_style = menu_bar_style();
    app.menu_bar.render(view, layout.menu, &menu_style);
    let brand = " Roxy ARXML · 通信矩阵工作台";
    let bw = text_width(brand);
    if w > bw + 46 {
        view.print(w - bw - 1, 0, brand, st(HEADER_MUTED).bold());
    }

    // Toolbar.
    view.fill_char(layout.toolbar, ' ', Style::new().bg(PANEL_ALT));
    view.print(1, 1, "筛选", st(MUTED));
    let cursor_style = if app.focus == Focus::Filter {
        Style::new().fg(INPUT_BG).bg(CYAN).bold()
    } else {
        Style::new().fg(BG_TOP).bg(MUTED).bold()
    };
    let filter_opts = TextInputOptions::default()
        .styles(
            st(TEXT).bold(),
            Style::new().fg(BRIGHT).bg(SELECT_BG).bold(),
            st(DIM),
            cursor_style,
        )
        .placeholder("按名称 / 类型 / 属性过滤…")
        .cursor_shape(CursorShape::Block)
        .blink_half_period(5)
        .background(Style::new().bg(INPUT_BG));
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
            st(DIM),
        );
    }
    if app.task_running {
        let opts = ProgressOptions::default()
            .styles(
                Style::new().fg(CYAN).bg(INPUT_BG).bold(),
                Style::new().fg(BORDER).bg(INPUT_BG),
                Style::new().fg(BRIGHT).bg(INPUT_BG).bold(),
            )
            .chars('█', '░');
        app.task_progress.render(view, layout.progress, &opts);
    }

    // Panels.
    for panel in [layout.left, layout.table, layout.inspector, layout.report] {
        view.fill_bg(panel, PANEL);
        view.outline(panel, Line::thin(BORDER));
    }

    // Left page list.
    section_title(view, layout.left.x + 2, layout.left.y + 1, "页面", "PAGES");
    let snapshot = app.session.snapshot();
    let badges: Vec<Option<usize>> = ALL_PAGES.iter().map(|page| page.badge(snapshot)).collect();
    let mut pages = app.pages.clone();
    pages.set_viewport(layout.pages.h);
    {
        let mut pv = view.region(layout.pages);
        for idx in pages.visible_range() {
            let row = (idx - pages.offset()) as u16;
            let selected = idx == pages.selected();
            let style = if selected {
                Style::new().fg(HEADER_BG).bg(CYAN).bold()
            } else {
                st(MUTED)
            };
            let label = ALL_PAGES[idx].title();
            let badge = badges[idx]
                .map(|count| format!(" {count}"))
                .unwrap_or_default();
            let text = format!("{} {label}{badge}", if selected { "▸" } else { " " });
            pv.print_clipped(0, row, layout.pages.w, &text, style);
        }
    }
    // Table.
    draw_table(app, view, layout.table, &table_style);

    // Inspector.
    draw_inspector(app, view, layout.inspector);

    // Report panel.
    app.report_tabs
        .render(view, layout.report_tabs, &field_style);
    draw_report(app, view, layout.report_body);

    // Footer help and status line.
    view.fill_char(layout.footer, ' ', Style::new().bg(FOOTER_BG));
    let action = format!(" {} ", app.last_action);
    view.print_spans(
        1,
        layout.footer.y,
        &[
            (action.as_str(), st(AMBER).bold()),
            (
                "  Tab 切换焦点  Enter 激活  Ctrl+K 命令面板  右键 菜单  Ctrl+G 生成  Ctrl+R 校验  Esc 关闭/退出",
                st(MUTED),
            ),
        ],
    );
    view.fill_char(layout.status, ' ', Style::new().bg(STATUS_BG));
    let busy = if app.task_running {
        "● 运行中"
    } else {
        "● 就绪"
    };
    view.print_spans(
        1,
        layout.status.y,
        &[
            ("● ", st(if app.task_running { AMBER } else { GREEN })),
            (busy, st(TEXT).bold()),
            ("  焦点 ", st(DIM)),
            (focus_name(app.focus), st(CYAN).bold()),
            ("  ", st(DIM)),
            (
                if app.session.snapshot().dirty {
                    "已修改 DIRTY"
                } else {
                    "已保存 SAVED"
                },
                if app.session.snapshot().dirty {
                    st(AMBER).bold()
                } else {
                    st(GREEN)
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
        view.print(w - rw - 1, layout.status.y, &right, st(DIM));
    }

    // Overlay layers on top of everything.
    let bounds = Rect::new(0, 0, w, h);
    let layers: Vec<_> = app.layers.layers().to_vec();
    for layer in &layers {
        if layer.kind == OverlayKind::Modal {
            view.darken(bounds, 1.0 - MASK_ALPHA);
        }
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

fn draw_table(app: &mut NativeApp, view: &mut View<'_>, rect: Rect, style: &TableStyle) {
    view.fill_bg(rect, TABLE_BG);
    let layout = app.table.layout(rect);
    for row in app.table.visible_rows() {
        if let Some(rr) = app.table.row_rect(&layout, row) {
            let bg = if app.table.is_row_selected(row) {
                ROW_SEL
            } else if row % 2 == 1 {
                PANEL
            } else {
                TABLE_BG
            };
            view.fill_bg(rr, bg);
        }
    }
    let columns = app.table.columns().to_vec();
    let visible_cols = app.table.visible_columns(&layout);
    for row in app.table.visible_rows() {
        let Some(&master) = app.display.get(row) else {
            continue;
        };
        let Some(data_row) = app.data.rows.get(master) else {
            continue;
        };
        for &col in &visible_cols {
            let Some(cr) = app.table.cell_rect(&layout, row, col) else {
                continue;
            };
            let Some(cell) = data_row.cells.get(col) else {
                continue;
            };
            let text = format!(" {} ", cell.text);
            let text = TableState::clip_text(&text, cr.w);
            let base = Style::new().fg(tone_color(cell.tone));
            let cell_style = app.table.cell_style(row, col, base, style);
            let align = columns
                .get(col)
                .map(|column| column.align)
                .unwrap_or(Align::Left);
            view.print_aligned(cr.x, cr.y, cr.w, &text, align, cell_style);
        }
    }
    app.table.render_header(view, &layout, style);
    app.table.render_scrollbars(view, &layout, style);
    view.outline(rect, Line::thin(BORDER));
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

fn draw_inspector(app: &NativeApp, view: &mut View<'_>, rect: Rect) {
    view.fill_bg(rect, PANEL);
    section_title(view, rect.x + 2, rect.y + 1, "属性", "INSPECTOR");
    let Some(key) = app.selected_key() else {
        view.print_clipped(
            rect.x + 2,
            rect.y + 3,
            rect.w.saturating_sub(4),
            "未选择对象 / No selection",
            st(MUTED),
        );
        return;
    };
    let project = app.session.project();
    let mut y = rect.y + 3;
    let bottom = rect.bottom().saturating_sub(1);
    let name = project.describe(key).unwrap_or_default();
    view.print_clipped(
        rect.x + 2,
        y,
        rect.w.saturating_sub(4),
        &format!("{} · {name}", kind_label(key.kind)),
        st(BRIGHT).bold(),
    );
    y += 1;
    let groups = crate::model::properties(project, key);
    for group in groups {
        if y + 1 > bottom {
            break;
        }
        view.print_clipped(
            rect.x + 2,
            y,
            rect.w.saturating_sub(4),
            &format!("— {} —", group.title),
            st(AMBER).bold(),
        );
        y += 1;
        for row in group.rows {
            if y > bottom {
                break;
            }
            let value = value_text(&row.value);
            let text = format!("{}: {value}", row.label);
            view.print_clipped(rect.x + 3, y, rect.w.saturating_sub(5), &text, st(TEXT));
            y += 1;
        }
    }
    view.outline(rect, Line::thin(BORDER));
}

fn draw_report(app: &NativeApp, view: &mut View<'_>, body: Rect) {
    if body.is_empty() {
        return;
    }
    let project = app.session.project();
    let mut y = body.y;
    let bottom = body.bottom();
    let line = |view: &mut View<'_>, y: &mut u16, text: &str, style: Style| {
        if *y < bottom {
            view.print_clipped(body.x, *y, body.w, text, style);
            *y += 1;
        }
    };
    match app.report_tabs.selected() {
        0 => {
            if let Some(generation) = &project.generation {
                line(view, &mut y, &generation.headline(), st(GREEN).bold());
                for report_line in &generation.lines {
                    if y >= bottom {
                        break;
                    }
                    let style = match report_line.severity() {
                        crate::model::Severity::Error => st(RED),
                        crate::model::Severity::Warning => st(AMBER),
                        crate::model::Severity::Info => st(MUTED),
                    };
                    let text = format!(
                        "{} {} · {} — {}",
                        report_line.kind.label(),
                        report_line.code,
                        report_line.subject,
                        report_line.reason
                    );
                    line(view, &mut y, &text, style);
                }
            } else {
                line(
                    view,
                    &mut y,
                    "尚无生成报告；按 Ctrl+G 生成接口。",
                    st(MUTED),
                );
            }
            for log in project.logs.iter().rev().take(3) {
                if y >= bottom {
                    break;
                }
                line(view, &mut y, &log.text, st(DIM));
            }
        }
        1 => {
            let (errors, warnings) = project.problem_counts();
            let diagnostics = &app.session.snapshot().diagnostics;
            line(
                view,
                &mut y,
                &format!("校验：{errors} 个错误 · {warnings} 个警告 · 来自矩阵、生成与导出"),
                if errors > 0 {
                    st(RED).bold()
                } else if warnings > 0 {
                    st(AMBER).bold()
                } else {
                    st(GREEN).bold()
                },
            );
            for diagnostic in diagnostics {
                if y >= bottom {
                    break;
                }
                let style = match diagnostic.severity {
                    crate::model::Severity::Error => st(RED),
                    crate::model::Severity::Warning => st(AMBER),
                    crate::model::Severity::Info => st(MUTED),
                };
                let mut text = format!(
                    "{} {} · {}",
                    diagnostic.severity.label(),
                    diagnostic.code,
                    diagnostic.message
                );
                if let Some(action) = &diagnostic.suggested_action {
                    text.push_str(" → ");
                    text.push_str(action);
                }
                line(view, &mut y, &text, style);
            }
        }
        _ => {
            if let Some(report) = &project.export_report {
                line(view, &mut y, &report.headline(), st(TEXT).bold());
                for report_line in report.lines.iter().take(3) {
                    let text = format!(
                        "{} {} · {} — {}",
                        report_line.kind.label(),
                        report_line.code,
                        report_line.subject,
                        report_line.reason
                    );
                    line(view, &mut y, &text, st(MUTED));
                }
            } else {
                line(view, &mut y, "尚未导出接口 ARXML。", st(MUTED));
            }
            if let Some(report) = &project.matrix_report {
                line(view, &mut y, &report.headline(), st(TEXT).bold());
            } else {
                line(view, &mut y, "尚未导出矩阵 ARXML。", st(DIM));
            }
            if y < bottom {
                line(
                    view,
                    &mut y,
                    "顶部 导出 菜单使用 Windows 原生保存对话框；取消不会留下状态。",
                    st(DIM),
                );
            }
        }
    }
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
        view.fill_char(rect, ' ', Style::new().bg(DIALOG_BG));
        view.outline(rect, Line::medium(CYAN));
        view.print(
            rect.x + 2,
            rect.y + 1,
            "命令面板 / Command Palette",
            st(CYAN).bold(),
        );
        let options = TextInputOptions::default()
            .styles(
                st(TEXT).bold(),
                Style::new().fg(BRIGHT).bg(SELECT_BG).bold(),
                st(DIM),
                Style::new().fg(INPUT_BG).bg(CYAN).bold(),
            )
            .placeholder("输入命令名称… / Type a command…")
            .cursor_shape(CursorShape::Block)
            .blink_half_period(5)
            .background(Style::new().bg(INPUT_BG));
        let _ = app
            .palette
            .input_mut()
            .render(view, input_rect, app.ticks, &options);
        app.palette.set_viewport(list_rect.h);
        app.palette.render(view, list_rect, popup_style);
        return;
    }
    if app.confirm_layer == Some(id) {
        view.fill_char(rect, ' ', Style::new().bg(DIALOG_BG));
        view.outline(rect, Line::medium(AMBER));
        view.print(
            rect.x + 2,
            rect.y + 1,
            "未保存的更改 / Unsaved changes",
            st(AMBER).bold(),
        );
        view.print_clipped(
            rect.x + 3,
            rect.y + 3,
            rect.w.saturating_sub(6),
            "工程有未保存的修改，退出前要保存吗？",
            st(TEXT),
        );
        view.print_clipped(
            rect.x + 3,
            rect.y + 4,
            rect.w.saturating_sub(6),
            "Save changes before quitting?",
            st(MUTED),
        );
        let (save, discard, cancel) = confirm_layout(rect);
        app.confirm_save
            .render(view, save, "保存 Save", button_style);
        app.confirm_discard
            .render(view, discard, "放弃 Discard", button_style);
        app.confirm_cancel
            .render(view, cancel, "取消 Cancel", button_style);
        let _ = (bounds, field_style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use canvat::{App, Buffer};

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
    fn filter_and_palette_commands_are_consistent() {
        let app = NativeApp::new();
        assert_eq!(app.palette_commands.len(), app.palette.items().len());
        assert_eq!(app.palette_commands.len(), 14 + ALL_PAGES.len());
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
}
