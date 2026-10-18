//! The workbench window: title bar, menu, toolbar, page list, single
//! workspace, inspector, problems panel and status bar.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::description_list::{DescriptionItem, DescriptionList};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::separator::Separator;
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::table::{DataTable, TableEvent, TableState};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::toolbar::Toolbar;
use gpui_kit::component::{
    Disableable as _, GlobalState, Icon, IndexPath, Selectable as _, Sizable as _, TitleBar,
    WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Action, AnyElement, App, AppContext, Bounds, ClickEvent, Context, Entity, FocusHandle,
    Focusable as _, InteractiveElement, IntoElement, KeyBinding, Menu, MenuItem, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled as _, Subscription, Window,
    WindowBounds, WindowOptions, actions, div, px, size,
};

use crate::grid::{self, GridDelegate, ProblemDelegate, ReportDelegate};
use crate::history;
use crate::model::{self, GenStatus, Key, Kind, Phase, Project, Severity, Stage, properties};
use crate::{matrix, mock, project as project_file, style};

fn name_of(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn plural(count: usize, word: &str) -> String {
    if count == 1 {
        format!("{count} {word}")
    } else {
        format!("{count} {word}s")
    }
}

/// Why one field rejected its value, shown under that field.
fn field_error_line(error: &str) -> AnyElement {
    v_flex()
        .w_full()
        .min_w_0()
        .child(
            Tag::danger()
                .outline()
                .child(Icon::new(IconName::CircleAlert).size_3())
                .child(error.to_string()),
        )
        .into_any_element()
}

actions!(
    roxy,
    [
        NewProject,
        OpenProject,
        SaveProject,
        SaveProjectAs,
        ImportArxml,
        LoadSampleModel,
        ExportArxml,
        GenerateInterfaces,
        ValidateModel,
        ReviewChanges,
        RefreshModel,
        BrowseSignals,
        BrowsePdus,
        OpenMappingRules,
        FindInModel,
        Preferences,
        ToggleExplorer,
        ToggleProperties,
        ToggleProblems,
        ResetLayout,
        AboutRoxy,
        Quit,
        Undo,
        Redo,
    ]
);

/// Commands that carry a target. The menu and the keyboard reach them as window
/// actions; a mouse click runs the matching handler through `tap` instead.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct OpenObject {
    pub key: Key,
}

/// Narrow a report table to one level. `None` keeps every line.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct FilterReport {
    pub severity: Option<Severity>,
}

/// Carry out the fix a report row offers, on that row's object.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct ApplyFix {
    pub fix: model::Fix,
}

/// Rename one matrix object. The name it had is kept, so the edit can be put back.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct RenameObject {
    pub key: Key,
}

/// Remove one matrix object after the dialog has said what goes with it.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct DeleteObject {
    pub key: Key,
}

/// Rename whatever matrix row is selected. The menu item is the keyboard route to
/// the same command the row offers.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct RenameSelected;

/// Remove whatever matrix row is selected, after the same confirmation dialog.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct DeleteSelected;

/// Open the matrix form on one row.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct EditMatrixObject {
    pub key: Key,
}

/// Open the matrix form to add an object of this kind.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct NewMatrixObject {
    pub kind: Kind,
}

/// Open the matrix form on whatever matrix row is selected.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct EditSelectedMatrix;

/// What the form has written that is not a text field: the message under the rows.
struct MatrixFormState {
    error: Option<String>,
}

/// Which way `step_back` moves through the history.
#[derive(Clone, Copy)]
enum Step {
    Back,
    Forward,
}

/// Walk the objects that still wait for a decision.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct ReviewNext;

/// Walk the same list backwards.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct ReviewPrev;

/// Ask for the batch confirmation of every data type the rules flagged.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct ConfirmTypes;

/// Write one hand-edited data element back to what the current rules produce.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct ResetElement {
    pub id: u32,
}

/// Confirm or un-confirm one data type, from its row in the Data types table.
#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct ToggleTypeConfirmation {
    pub id: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct SelectPanelTab {
    pub index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct FilterProblems {
    pub severity: Option<Severity>,
}

#[derive(Clone, Debug, PartialEq, Eq, Action, serde::Serialize, serde::Deserialize)]
#[action(namespace = roxy, no_json)]
pub struct CopyProblems;

/// What the operator is told about importing.
pub const IMPORT_HINT: &str =
    "Import reads an AUTOSAR communication matrix (ARXML) into the model.";

/// A workspace page. Everything except the three editors is a grid of model
/// objects, so a tab is a page and a page is a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Overview,
    Ecus,
    Networks,
    Frames,
    Pdus,
    Signals,
    SignalGroups,
    Interfaces,
    DataElements,
    DataTypes,
    MappingRules,
    ExportPreview,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Ecus => "ECUs",
            Self::Networks => "Networks",
            Self::Frames => "Frames",
            Self::Pdus => "PDUs",
            Self::Signals => "Signals",
            Self::SignalGroups => "Signal Groups",
            Self::Interfaces => "Interfaces",
            Self::DataElements => "Data Elements",
            Self::DataTypes => "Data Types",
            Self::MappingRules => "Mapping Rules",
            Self::ExportPreview => "Export Preview",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Overview => IconName::LayoutDashboard,
            Self::Ecus => IconName::Cpu,
            Self::Networks => IconName::Network,
            Self::Frames => IconName::Container,
            Self::Pdus => IconName::Boxes,
            Self::Signals => IconName::Radio,
            Self::SignalGroups => IconName::Group,
            Self::Interfaces => IconName::Plug,
            Self::DataElements => IconName::FileCode,
            Self::DataTypes => IconName::Braces,
            Self::MappingRules => IconName::SlidersHorizontal,
            Self::ExportPreview => IconName::Upload,
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Overview => "Project state and the next step.",
            Self::Ecus => "Electronic control units found in the matrix.",
            Self::Networks => "Channels and clusters the ECUs share.",
            Self::Frames => "Frames with their identifier and cycle.",
            Self::Pdus => "Protocol data units and the signals they carry.",
            Self::Signals => "Every signal with its encoding and mapping state.",
            Self::SignalGroups => "Signal groups declared by the matrix.",
            Self::Interfaces => "Sender-receiver interfaces in the model.",
            Self::DataElements => "Data elements generated from signals.",
            Self::DataTypes => "Application and implementation data types.",
            Self::MappingRules => "How signals become interfaces and types.",
            Self::ExportPreview => "What will be written, and what will not.",
        }
    }

    /// Every destination, in the order the page list shows them.
    pub const ALL: [Page; 12] = [
        Page::Overview,
        Page::Ecus,
        Page::Networks,
        Page::Frames,
        Page::Pdus,
        Page::Signals,
        Page::SignalGroups,
        Page::Interfaces,
        Page::DataElements,
        Page::DataTypes,
        Page::MappingRules,
        Page::ExportPreview,
    ];

    pub fn kind(self) -> Option<Kind> {
        match self {
            Self::Ecus => Some(Kind::Ecu),
            Self::Networks => Some(Kind::Network),
            Self::Frames => Some(Kind::Frame),
            Self::Pdus => Some(Kind::Pdu),
            Self::Signals => Some(Kind::Signal),
            Self::SignalGroups => Some(Kind::SignalGroup),
            Self::Interfaces => Some(Kind::Interface),
            Self::DataElements => Some(Kind::DataElement),
            Self::DataTypes => Some(Kind::DataType),
            Self::Overview | Self::MappingRules | Self::ExportPreview => None,
        }
    }
}

pub struct Workbench {
    pub(crate) project: Project,
    focus: FocusHandle,
    menu_bar: Entity<AppMenuBar>,

    // Layout
    pub(crate) show_explorer: bool,
    pub(crate) show_properties: bool,
    pub(crate) show_problems: bool,
    pub(crate) bottom_tab: usize,

    // Navigation
    pub(crate) page: Page,
    pub(crate) selected: Option<Key>,

    // Panes
    filter: Entity<InputState>,
    pub(crate) grids: HashMap<Page, Entity<TableState<GridDelegate>>>,
    problems: Entity<TableState<ProblemDelegate>>,
    report: Entity<TableState<ReportDelegate>>,
    export_table: Entity<TableState<ReportDelegate>>,

    /// Snapshots behind the operator's own edits.
    history: history::History,
    /// Rule consequences, recomputed only when the model moved.
    rule_impact: Option<(u64, Vec<(&'static str, Vec<(String, String, bool)>)>)>,
    /// Where `ReviewNext` last stopped in the queue of open decisions.
    review_index: Option<usize>,

    pub(crate) problem_filter: Option<Severity>,
    pub(crate) report_filter: Option<Severity>,

    // Inspector editors
    name_input: Entity<InputState>,
    note_input: Entity<InputState>,
    type_select: Entity<SelectState<Vec<String>>>,
    pub(crate) field_error: Option<String>,

    // Rule editors
    pub(crate) rules_section: usize,
    pub(crate) prefix_input: Entity<InputState>,
    pub(crate) package_input: Entity<InputState>,

    // Inline table editing
    editing: Option<(u32, Entity<InputState>)>,
    pub(crate) export_path: Option<PathBuf>,

    pub(crate) status: SharedString,
    /// Tree state marks, rebuilt with the tree instead of on every frame.
    /// Export plan for the current model revision; recomputed only when the
    /// model changes or the operator asks for it.
    export_plan: Option<(u64, model::ExportPlan)>,
    /// Inspector rows for `(revision, object)`. A repaint rebuilt every row — each
    /// with its own lookups and formatting — on every frame, including scroll-only
    /// ones.
    inspector_rows: Option<(u64, Key, Vec<model::Group>)>,
    /// How often the inspector rows were really rebuilt; a test keeps this flat
    /// across repaints.
    inspector_builds: u64,
    /// `--sample` cannot load during `open_window`: the component window state
    /// only exists once the root view is up, so the first render does it.
    pending_sample: bool,
    /// `--sample --generate` also runs the generator, so the report can be seen
    /// without a click.
    pending_generate: bool,
    /// `--rules` opens the Mapping Rules page on start.
    pending_rules: bool,
    /// `--open <file>` reads a real matrix at startup, the same path the Import
    /// button takes.
    pending_open: Vec<PathBuf>,
    _subs: Vec<Subscription>,
}

impl Workbench {
    pub fn new(window: &mut Window, cx: &mut Context<Workbench>) -> Self {
        let focus = cx.focus_handle();
        let menus = menu_items(
            &Project::default(),
            LayoutFlags::default(),
            &history::History::default(),
            &[],
            None,
        );
        GlobalState::global_mut(cx).set_app_menus(menus.into_iter().map(Menu::owned).collect());
        let menu_bar = AppMenuBar::new(cx);

        let filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Filter objects…")
                .clean_on_escape()
        });
        let name_input = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        let note_input = cx.new(|cx| InputState::new(window, cx).placeholder("Note"));
        let prefix_input = cx.new(|cx| InputState::new(window, cx).placeholder("If_"));
        let package_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("/ApplicationDataTypes"));
        let type_select =
            cx.new(|cx| SelectState::new(Vec::<String>::new(), None, window, cx).searchable(true));
        let problems = grid::problems_state(window, cx);
        let report = grid::report_state(window, "generation", cx);
        let export_table = grid::report_state(window, "export", cx);

        let mut this = Self {
            project: Project::default(),
            focus,
            menu_bar,
            show_explorer: true,
            show_properties: true,
            show_problems: true,
            bottom_tab: 0,
            page: Page::Overview,
            selected: None,
            filter,
            grids: HashMap::new(),
            problems,
            report,
            export_table,
            history: history::History::default(),
            rule_impact: None,
            review_index: None,
            problem_filter: None,
            report_filter: None,
            name_input,
            note_input,
            type_select,
            field_error: None,
            rules_section: 0,
            prefix_input,
            package_input,
            editing: None,
            export_path: None,
            status: "Ready".into(),
            export_plan: None,
            inspector_rows: None,
            inspector_builds: 0,
            pending_sample: std::env::args().any(|arg| arg == "--sample"),
            pending_generate: std::env::args().any(|arg| arg == "--generate"),
            pending_rules: std::env::args().any(|arg| arg == "--rules"),
            pending_open: std::env::args()
                .skip_while(|arg| arg != "--open")
                .skip(1)
                .take_while(|arg| !arg.starts_with("--"))
                .map(PathBuf::from)
                .collect(),
            _subs: vec![],
        };
        this.prime(window, cx);
        this
    }

    /// Builds every grid once and wires the child states to the model, so
    /// sorting, selection and edits survive a tab switch.
    fn prime(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        self._subs = vec![
            cx.subscribe(&self.filter, |_this, _input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    // The page list reads the filter box itself, so a repaint is
                    // all a keystroke needs.
                    cx.notify();
                }
            }),
            cx.subscribe(&self.name_input, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.commit_name(&input, cx);
                }
            }),
            cx.subscribe(&self.note_input, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.commit_note(&input, cx);
                }
            }),
            cx.subscribe(&self.prefix_input, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.begin_edit("change the interface prefix");
                    this.project.rules.interface_prefix = input.read(cx).value().to_string();
                    this.touch_rules(cx);
                }
            }),
            cx.subscribe(
                &self.package_input,
                |this, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.begin_edit("change the package path");
                        this.project.rules.package = input.read(cx).value().to_string();
                        this.touch_rules(cx);
                    }
                },
            ),
            cx.subscribe_in(
                &self.type_select,
                window,
                |this, _, event: &SelectEvent<Vec<String>>, window, cx| {
                    if let SelectEvent::Confirm(Some(name)) = event {
                        let name = name.clone();
                        this.assign_type(&name, window, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &self.problems,
                window,
                |this, _, event: &TableEvent, window, cx| match event {
                    TableEvent::SelectRow(row) => {
                        let Some(index) = problem_row_index(&this.problems, *row, cx) else {
                            return;
                        };
                        let Some(key) = this.project.diagnostics.get(index).and_then(|d| d.object)
                        else {
                            return;
                        };
                        if this.selected != Some(key) {
                            this.selected = Some(key);
                            this.sync_inspector(window, cx);
                            cx.notify();
                        }
                    }
                    TableEvent::DoubleClickedRow(row) => {
                        let Some(index) = problem_row_index(&this.problems, *row, cx) else {
                            return;
                        };
                        this.jump_to_diagnostic(index, window, cx);
                    }
                    _ => {}
                },
            ),
        ];

        for page in [
            Page::Ecus,
            Page::Networks,
            Page::Frames,
            Page::Pdus,
            Page::Signals,
            Page::SignalGroups,
            Page::Interfaces,
            Page::DataElements,
            Page::DataTypes,
        ] {
            let view = cx.entity();
            let state = grid::grid_for(page, window, cx, view);
            self.grids.insert(page, state.clone());
            let watched = state.clone();
            self._subs.push(cx.subscribe_in(
                &state,
                window,
                move |this, _, event: &TableEvent, window, cx| {
                    if let TableEvent::ColumnWidthsChanged(widths) = event {
                        grid::note_widths(&watched, widths, cx);
                        return;
                    }
                    let row = match event {
                        TableEvent::SelectRow(row) => Some(*row),
                        TableEvent::DoubleClickedRow(row) => {
                            let Some(key) = grid_key(&watched, *row, cx) else {
                                return;
                            };
                            if key.kind == Kind::DataElement {
                                this.start_cell_edit(key.id, window, cx);
                            } else if key.kind.is_matrix() {
                                this.matrix_form(key.kind, Some(key), window, cx);
                            } else {
                                this.jump_to(key, window, cx);
                            }
                            return;
                        }
                        _ => None,
                    };
                    let Some(row) = row else { return };
                    // A grid that is not on screen still restores its own selection
                    // while repainting; that must not steal the inspector.
                    if watched.read(cx).delegate().page != this.page {
                        return;
                    }
                    let Some(key) = grid_key(&watched, row, cx) else {
                        return;
                    };
                    if this.selected != Some(key) {
                        this.selected = Some(key);
                        this.sync_inspector(window, cx);
                        cx.notify();
                    }
                },
            ));
        }

        for (table, fallback) in [
            (self.report.clone(), Page::MappingRules),
            (self.export_table.clone(), Page::ExportPreview),
        ] {
            let watched = table.clone();
            self._subs.push(cx.subscribe_in(
                &table,
                window,
                move |this, _, event: &TableEvent, window, cx| match event {
                    TableEvent::SelectRow(row) => {
                        let Some(key) = grid::report_key(watched.read(cx), *row) else {
                            return;
                        };
                        if this.selected != Some(key) {
                            this.selected = Some(key);
                            this.sync_inspector(window, cx);
                            cx.notify();
                        }
                    }
                    TableEvent::DoubleClickedRow(row) => {
                        // A line about the rules or about the file itself points
                        // at the page it is about.
                        match grid::report_key(watched.read(cx), *row) {
                            Some(key) => this.jump_to(key, window, cx),
                            None => this.show_page(fallback, window, cx),
                        }
                    }
                    _ => {}
                },
            ));
        }

        self.sync_rule_inputs(window, cx);
        grid::refresh_problems(&self.problems, &self.project, None, cx);
        // Every button routes through the view handle, so a click no longer
        // depends on the focus path. What still does is the keyboard: a shortcut
        // travels from the focused node, so the window opens on this handle.
        window.focus(&self.focus, cx);
    }

    // ------------------------------------------------------------------
    // Model state
    // ------------------------------------------------------------------

    pub(crate) fn refresh_menus(&self, cx: &mut Context<Workbench>) {
        let layout = LayoutFlags {
            explorer: self.show_explorer,
            properties: self.show_properties,
            problems: self.show_problems,
        };
        let menus = menu_items(
            &self.project,
            layout,
            &self.history,
            &model::review_queue(&self.project),
            self.selected,
        );
        GlobalState::global_mut(cx).set_app_menus(menus.into_iter().map(Menu::owned).collect());
        self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
    }

    /// The export plan for the current model, recomputed only when the model or
    /// the ECU selection moved.
    pub(crate) fn plan(&mut self) -> model::ExportPlan {
        let revision = self.project.revision;
        if let Some((cached, plan)) = &self.export_plan
            && *cached == revision
        {
            return plan.clone();
        }
        let plan = model::plan_export(&self.project);
        self.export_plan = Some((revision, plan.clone()));
        plan
    }

    pub(crate) fn refresh_all(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let _ = window;
        let page = self.page;
        if let Some(state) = self.grids.get(&page).cloned() {
            grid::refresh(&state, &self.project, self.selected, cx);
        }
        grid::refresh_problems(&self.problems, &self.project, self.problem_filter, cx);
        self.sync_inspector(window, cx);
        self.sync_rule_inputs(window, cx);
        self.refresh_menus(cx);
        cx.notify();
    }

    // ------------------------------------------------------------------
    // Pages
    // ------------------------------------------------------------------

    /// Shows one page in the centre. There is no tab stack: the twelve
    /// destinations are fixed views over the same matrix, and the page list on
    /// the left is where the operator picks between them.
    pub(crate) fn show_page(
        &mut self,
        page: Page,
        _window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        self.page = page;
        self.refresh_grid(page, cx);
        cx.notify();
    }

    /// Grids are built once in `attach`; a page only needs its rows refreshed.
    fn refresh_grid(&mut self, page: Page, cx: &mut Context<Workbench>) {
        if let Some(state) = self.grids.get(&page).cloned() {
            grid::refresh(&state, &self.project, self.selected, cx);
        }
    }

    // ------------------------------------------------------------------
    // Selection and jumps
    // ------------------------------------------------------------------

    pub(crate) fn select(
        &mut self,
        key: Option<Key>,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        self.selected = key;
        if let Some(key) = key {
            let page = page_for(key.kind);
            if let Some(state) = self.grids.get(&page).cloned() {
                grid::set_selection(&state, Some(key), cx);
            }
        }
        let _ = window;
        self.sync_inspector(window, cx);
        cx.notify();
    }

    /// Used by every cross-reference link: show the object's page and select it.
    pub(crate) fn jump_to(&mut self, key: Key, window: &mut Window, cx: &mut Context<Workbench>) {
        let page = page_for(key.kind);
        self.show_page(page, window, cx);
        self.select(Some(key), window, cx);
        if let Some(state) = self.grids.get(&page).cloned() {
            grid::scroll_to_key(&state, key, cx);
        }
        if let Some(row) = row_of_diagnostic(&self.project, key) {
            self.bottom_tab = 0;
            grid::set_problem_row(&self.problems, row, cx);
        }
        cx.notify();
    }

    fn jump_to_diagnostic(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let Some(diagnostic) = self.project.diagnostics.get(index) else {
            return;
        };
        match diagnostic.object {
            Some(key) => self.jump_to(key, window, cx),
            None => {
                self.bottom_tab = 1;
                cx.notify();
            }
        }
    }

    // ------------------------------------------------------------------
    // Inspector and editing
    // ------------------------------------------------------------------

    fn sync_inspector(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let element = self
            .selected
            .filter(|key| key.kind == Kind::DataElement)
            .and_then(|key| self.project.model.element(key.id))
            .map(|element| {
                (
                    element.name.clone(),
                    element.note.clone().unwrap_or_default(),
                    element
                        .data_type
                        .and_then(|id| self.project.model.data_type(id))
                        .map(|data_type| data_type.name.clone()),
                )
            });
        self.field_error = None;

        let (name, note, current) = match element {
            Some(values) => values,
            None => (String::new(), String::new(), None),
        };
        self.name_input
            .update(cx, |state, cx| state.set_value(name, window, cx));
        self.note_input
            .update(cx, |state, cx| state.set_value(note, window, cx));

        let names: Vec<String> = self
            .project
            .model
            .types
            .iter()
            .map(|data_type| data_type.name.clone())
            .collect();
        let index = current
            .as_ref()
            .and_then(|wanted| names.iter().position(|name| name == wanted));
        self.type_select.update(cx, |state, cx| {
            state.set_items(names, window, cx);
            state.set_selected_index(index.map(IndexPath::new), window, cx);
        });
    }

    fn sync_rule_inputs(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let prefix = self.project.rules.interface_prefix.clone();
        let package = self.project.rules.package.clone();
        self.prefix_input
            .update(cx, |state, cx| state.set_value(prefix, window, cx));
        self.package_input
            .update(cx, |state, cx| state.set_value(package, window, cx));
    }

    fn commit_name(&mut self, input: &Entity<InputState>, cx: &mut Context<Workbench>) {
        let Some(key) = self.selected.filter(|key| key.kind == Kind::DataElement) else {
            return;
        };
        let value = input.read(cx).value().to_string();
        let taken = self
            .project
            .model
            .elements
            .iter()
            .any(|element| element.id != key.id && element.name == value);
        if value.trim().is_empty() {
            self.field_error = Some("A data element needs a name.".into());
        } else if taken {
            self.field_error = Some(format!("{value} is already used by another data element."));
        } else {
            self.field_error = None;
            let renamed = self
                .project
                .model
                .element(key.id)
                .is_some_and(|element| element.name != value);
            if renamed {
                self.begin_edit(&format!("name of data element {}", key.id));
            }
            if let Some(element) = self.project.model.element_mut(key.id)
                && element.name != value
            {
                element.name = value;
                if element.status == GenStatus::Generated {
                    element.status = GenStatus::Modified;
                }
                self.touch_rules(cx);
            }
        }
        if let Some(state) = self.grids.get(&Page::DataElements).cloned() {
            grid::refresh(&state, &self.project, self.selected, cx);
        }
        cx.notify();
    }

    fn commit_note(&mut self, input: &Entity<InputState>, cx: &mut Context<Workbench>) {
        let Some(key) = self.selected.filter(|key| key.kind == Kind::DataElement) else {
            return;
        };
        let value = input.read(cx).value().to_string();
        if self
            .project
            .model
            .element(key.id)
            .is_some_and(|element| element.note.clone().unwrap_or_default() != value)
        {
            self.begin_edit(&format!("note on data element {}", key.id));
        }
        if let Some(element) = self.project.model.element_mut(key.id) {
            element.note = if value.is_empty() { None } else { Some(value) };
            self.project.dirty = true;
            self.project.touch();
        }
        if let Some(state) = self.grids.get(&Page::DataElements).cloned() {
            grid::refresh(&state, &self.project, self.selected, cx);
        }
        cx.notify();
    }

    fn assign_type(&mut self, name: &str, window: &mut Window, cx: &mut Context<Workbench>) {
        let Some(key) = self.selected.filter(|key| key.kind == Kind::DataElement) else {
            return;
        };
        let Some(id) = self
            .project
            .model
            .types
            .iter()
            .find(|data_type| data_type.name == name)
            .map(|data_type| data_type.id)
        else {
            return;
        };
        if self
            .project
            .model
            .element(key.id)
            .is_some_and(|element| element.data_type != Some(id))
        {
            self.begin_edit(&format!("data type of element {}", key.id));
        }
        if let Some(element) = self.project.model.element_mut(key.id)
            && element.data_type != Some(id)
        {
            element.data_type = Some(id);
            if element.status == GenStatus::Generated {
                element.status = GenStatus::Modified;
            }
        }
        self.touch_rules(cx);
        self.refresh_all(window, cx);
    }

    /// Any rule or model edit makes the project unsaved and needs revalidation.
    pub(crate) fn touch_rules(&mut self, cx: &mut Context<Workbench>) {
        self.project.dirty = true;
        self.project.touch();
        if !self.project.model.elements.is_empty() {
            self.project.stage = Stage::Generated;
        }
        let _ = cx;
    }

    /// What each rule choice would produce on the matrix that is loaded. The
    /// numbers come from a trial generation, so they cannot disagree with what
    /// `Generate Interfaces` then reports. Nine of them are cheap, but they must
    /// not run on every repaint, so they are keyed on the model revision.
    pub(crate) fn rule_impact(&mut self) -> Vec<(&'static str, Vec<(String, String, bool)>)> {
        let revision = self.project.revision;
        if self
            .rule_impact
            .as_ref()
            .map_or(true, |(cached, _)| *cached != revision)
        {
            let lines = model::rule_options(&self.project)
                .into_iter()
                .map(|(title, options)| {
                    (
                        title,
                        options
                            .into_iter()
                            .map(|option| (option.name, option.result, option.current))
                            .collect(),
                    )
                })
                .collect();
            self.rule_impact = Some((revision, lines));
        }
        self.rule_impact
            .as_ref()
            .map(|(_, lines)| lines.clone())
            .unwrap_or_default()
    }

    /// Take the snapshot `Undo` returns to, before `label` changes the project.
    /// Call this at the top of an edit, while the project still shows what the
    /// operator is about to lose.
    pub(crate) fn begin_edit(&mut self, label: &str) {
        self.history.record(label, &self.project);
    }

    fn step_back(&mut self, direction: Step, window: &mut Window, cx: &mut Context<Workbench>) {
        let stepped = match direction {
            Step::Back => self.history.undo(&self.project),
            Step::Forward => self.history.redo(&self.project),
        };
        let Some((label, project)) = stepped else {
            let text = match direction {
                Step::Back => "Nothing to undo.",
                Step::Forward => "Nothing to redo.",
            };
            window.push_notification(Notification::info(text).title("History"), cx);
            return;
        };
        let title = match direction {
            Step::Back => "Undo",
            Step::Forward => "Redo",
        };
        let verb = match direction {
            Step::Back => "Undid",
            Step::Forward => "Redid",
        };
        let path = self.project.path.clone();
        self.project = project;
        self.project.path = path;
        self.project.dirty = true;
        self.project
            .log(Phase::Generation, format!("{verb} {label}."));
        self.project.touch();
        // A selection that no longer exists must not keep the Inspector blank.
        if self
            .selected
            .is_some_and(|key| self.project.describe(key).is_none())
        {
            self.selected = None;
        }
        self.sync_rule_inputs(window, cx);
        self.refresh_all(window, cx);
        window.push_notification(
            Notification::info(format!("{verb} {label}.")).title(title),
            cx,
        );
    }

    /// Switch one PDU in or out of generation.
    pub(crate) fn set_pdu_inclusion(&mut self, id: u32, on: bool, cx: &mut Context<Workbench>) {
        self.begin_edit(&format!(
            "PDU {} in generation",
            if on { "kept" } else { "dropped" }
        ));
        if on {
            self.project
                .rules
                .excluded_pdus
                .retain(|existing| *existing != id);
        } else if !self.project.rules.excluded_pdus.contains(&id) {
            self.project.rules.excluded_pdus.push(id);
            self.project.rules.excluded_pdus.sort();
        }
        self.touch_rules(cx);
        cx.notify();
    }

    /// Double-click in the Name column edits in place; the entity lives on the
    /// workbench so nothing is lost when the grid repaints.
    fn start_cell_edit(
        &mut self,
        element_id: u32,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let Some(element) = self.project.model.element(element_id) else {
            return;
        };
        let initial = element.name.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        self.editing = Some((element_id, input.clone()));
        if let Some(state) = self.grids.get(&Page::DataElements).cloned() {
            grid::begin_edit(&state, element_id, input.clone(), cx);
            self.watch_edit(input, element_id, &state, cx);
        }
        self.selected = Some(Key::new(Kind::DataElement, element_id));
        self.sync_inspector(window, cx);
        cx.notify();
    }

    fn watch_edit(
        &mut self,
        input: Entity<InputState>,
        element_id: u32,
        state: &Entity<TableState<GridDelegate>>,
        cx: &mut Context<Workbench>,
    ) {
        let table = state.clone();
        let sub = cx.subscribe(&input, move |this: &mut Workbench, input, event, cx| {
            let done = matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur);
            if !done {
                return;
            }
            let value = input.read(cx).value().to_string();
            let taken = this
                .project
                .model
                .elements
                .iter()
                .any(|element| element.id != element_id && element.name == value);
            if !value.trim().is_empty() && !taken {
                if let Some(element) = this.project.model.element_mut(element_id)
                    && element.name != value
                {
                    element.name = value;
                    if element.status == GenStatus::Generated {
                        element.status = GenStatus::Modified;
                    }
                    this.project.dirty = true;
                    this.project.touch();
                }
                this.field_error = None;
            } else if taken {
                this.field_error =
                    Some(format!("{value} is already used by another data element."));
            }
            this.editing = None;
            grid::end_edit(&table, cx);
            grid::refresh(&table, &this.project, this.selected, cx);
            cx.notify();
        });
        self._subs.push(sub);
    }

    // ------------------------------------------------------------------
    // Generate / validate / import / export
    // ------------------------------------------------------------------

    /// Regenerating must not silently discard what the engineer changed.
    pub(crate) fn regenerate(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        self.begin_edit("generate interfaces");
        self.regenerate_now(window, cx);
    }

    /// Rebuild the model from the current rules without recording a step, so a
    /// command that recorded its own label stays one undo step.
    pub(crate) fn regenerate_now(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        if self.project.is_empty() {
            let text = "Nothing to generate from: import a matrix or load the sample model first.";
            self.project.log(Phase::Generation, text.to_string());
            window.push_notification(Notification::warning(text).title("Generate interfaces"), cx);
            self.bottom_tab = 2;
            self.show_problems = true;
            self.refresh_all(window, cx);
            return;
        }
        let report = model::apply_generation(&mut self.project);
        // The same count the Warnings and Errors chips add up to: a row only waits
        // on the operator if it is not an info row.
        let decisions = report
            .lines
            .iter()
            .filter(|line| line.issue() != model::Issue::Ok)
            .count();
        let note = if report.blocked() {
            Notification::error(format!(
                "{} Fix the rule inputs, then generate again.",
                report.headline()
            ))
        } else if decisions > 0 {
            Notification::warning(format!(
                "{} {decisions} line(s) need a decision — open the Generation Log.",
                report.headline()
            ))
        } else {
            Notification::success(format!("{} Nothing needs a decision.", report.headline()))
        };
        window.push_notification(note.title("Generate interfaces"), cx);
        self.selected = None;
        // A fresh report is a fresh queue: `F3` starts again at the top of it.
        self.review_index = None;
        self.bottom_tab = 2;
        self.show_problems = true;
        self.show_page(
            if report.blocked() {
                Page::MappingRules
            } else {
                Page::Interfaces
            },
            window,
            cx,
        );
        // Land the operator on the first thing the report asks them to decide.
        if let Some(key) = report.first_question().and_then(|line| line.object) {
            self.select(Some(key), window, cx);
        }
        self.refresh_all(window, cx);
    }

    /// Bring the last generation report on screen.
    pub(crate) fn show_report(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let text = self
            .project
            .generation
            .as_ref()
            .map(|report| report.headline())
            .unwrap_or_else(|| "Nothing has been generated or previewed yet.".into());
        self.bottom_tab = 2;
        self.show_problems = true;
        window.push_notification(Notification::info(text).title("Generation report"), cx);
        self.refresh_all(window, cx);
    }

    fn validate(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        if self.project.model.elements.is_empty() {
            let text = "Nothing to validate yet: generate interfaces first.";
            self.project.log(Phase::Validation, text.to_string());
            window.push_notification(Notification::warning(text).title("Validate model"), cx);
            self.bottom_tab = 2;
            self.show_problems = true;
            self.refresh_all(window, cx);
            return;
        }
        model::validate(&mut self.project);
        let (errors, warnings) = self.project.problem_counts();
        self.project.log(
            Phase::Validation,
            format!("Validation finished: {errors} error(s), {warnings} warning(s)."),
        );
        self.bottom_tab = 0;
        self.show_problems = true;
        let note = if errors > 0 {
            Notification::error(format!(
                "{errors} error(s) and {warnings} warning(s) found."
            ))
        } else if warnings > 0 {
            Notification::warning(format!("{warnings} warning(s) need a decision."))
        } else {
            Notification::success("No errors in the interface model.")
        };
        window.push_notification(note.title("Validate model"), cx);
        self.project.stage = Stage::Validated;
        self.refresh_all(window, cx);
    }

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
                "The built-in sample model is loaded, not a file. Import ARXML reads a real matrix.",
            )
            .title("Load sample model"),
            cx,
        );
    }

    pub(crate) fn import(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let picked = rfd::FileDialog::new()
            .add_filter("AUTOSAR ARXML", &["arxml", "xml"])
            .set_title("Import communication matrix ARXML")
            .pick_files();
        match picked {
            Some(paths) if !paths.is_empty() => {
                self.open_arxml(&paths, window, cx);
            }
            _ => {
                self.status = "Import cancelled".into();
                cx.notify();
            }
        }
    }

    /// Read one or more real communication matrices and make them the current
    /// project. The mapping rules the operator already chose are kept.
    pub(crate) fn open_arxml(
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
        let import = match crate::arxml::parse_files(paths) {
            Ok(import) => import,
            Err(error) => {
                self.project.log(Phase::Import, error.clone());
                window.push_notification(Notification::error(error).title("Import ARXML"), cx);
                self.bottom_tab = 1;
                self.show_problems = true;
                self.refresh_all(window, cx);
                return false;
            }
        };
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
        project.diagnostics.push(model::Diagnostic::new(
            Severity::Info,
            "RXA-1001",
            format!(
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
        window.push_notification(note.title("Import ARXML"), cx);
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
        let (text, mut report) = crate::export::arxml(&self.project, &plan);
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
        let path = self.export_path.clone().or_else(|| {
            rfd::FileDialog::new()
                .set_title("Choose the ARXML file to write")
                .add_filter("AUTOSAR ARXML", &["arxml"])
                .set_file_name(crate::export::default_name(&self.project.name))
                .save_file()
        });
        let Some(path) = path else {
            self.status = "Export cancelled".into();
            cx.notify();
            return;
        };
        self.export_path = Some(path.clone());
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
    fn confirm_discard(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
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

    /// Batch adjustment: one decision for every data type the rules only guessed
    /// from bit length. The dialog is the preview of what that changes.
    ///
    /// Its button calls back through the view handle rather than dispatching an
    /// action: a dialog renders outside the workbench node tree, so an action
    /// dispatched from it never reaches the handlers registered on the window.
    fn confirm_types_dialog(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let flagged = model::reviewable_types(&self.project);
        if flagged.is_empty() {
            window.push_notification(
                Notification::info("No data type is flagged for review.")
                    .title("Confirm data types"),
                cx,
            );
            return;
        }
        let elements: usize = flagged.iter().map(|(_, _, used)| *used).sum();
        let lines: Vec<String> = flagged
            .iter()
            .map(|(_, name, used)| format!("{name} — {}", plural(*used, "data element")))
            .collect();
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            dialog
                .title("Confirm data types")
                .child(
                    v_flex()
                        .gap_2()
                        .child(format!(
                            "The rules derived {} from bit length alone. Confirming {} clears the review flag on the {} that use them.",
                            plural(flagged.len(), "data type"),
                            if flagged.len() == 1 { "it" } else { "them" },
                            plural(elements, "data element")
                        ))
                        .children(lines.iter().map(|line| style::hint(line.clone())))
                        .child(style::caption(
                            "Regenerate keeps the confirmation, so the flag stays cleared.",
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().child(
                            Button::new("types-cancel").label("Keep reviewing"),
                        ))
                        .child(DialogAction::new().child(
                            Button::new("types-confirm")
                                .label("Confirm and regenerate")
                                .primary()
                                .on_click(move |_event, window, cx| {
                                    window.close_dialog(cx);
                                    workbench.clone().update(cx, |this, cx| {
                                        this.apply_type_confirmations(window, cx);
                                    });
                                }),
                        )),
                )
        });
    }

    /// Walk the queue of objects still waiting for a decision. `F3` starts at the
    /// most serious one and keeps going; the walk wraps so the operator never has
    /// to wonder whether they have seen everything.
    fn step_review(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Workbench>) {
        let queue = model::review_queue(&self.project);
        if queue.is_empty() {
            window.push_notification(
                Notification::info("Nothing is waiting for a decision.").title("Review queue"),
                cx,
            );
            return;
        }
        let next = match (self.review_index, forward) {
            (Some(at), _) if at < queue.len() => {
                if forward {
                    (at + 1) % queue.len()
                } else {
                    (at + queue.len() - 1) % queue.len()
                }
            }
            _ => 0,
        };
        self.review_index = Some(next);
        let (key, action) = &queue[next];
        self.jump_to(*key, window, cx);
        window.push_notification(
            Notification::info(format!("{} of {}: {}", next + 1, queue.len(), action))
                .title("Review queue"),
            cx,
        );
    }

    /// Confirm every type the rules flagged, then regenerate so the report and
    /// the statuses on screen match the decision.
    fn apply_type_confirmations(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let ids: Vec<u32> = model::reviewable_types(&self.project)
            .iter()
            .map(|(id, _, _)| *id)
            .collect();
        self.begin_edit("confirm data types");
        let names = model::confirm_data_types(&mut self.project, &ids);
        if names.is_empty() {
            window.push_notification(
                Notification::info("No data type is flagged for review.")
                    .title("Confirm data types"),
                cx,
            );
            return;
        }
        self.project.log(
            Phase::Generation,
            format!("Confirmed data types: {}", names.join(", ")),
        );
        self.regenerate_now(window, cx);
    }

    /// One data type at a time, from its row in the Data types table.
    fn toggle_type_confirmation(
        &mut self,
        id: u32,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let Some(data_type) = self.project.model.data_type(id) else {
            return;
        };
        let name = data_type.name.clone();
        let flagged = data_type.needs_review;
        self.begin_edit(&format!("review flag on data type {name}"));
        let confirmed = if flagged {
            model::confirm_data_types(&mut self.project, &[id])
        } else {
            model::clear_type_confirmation(&mut self.project, &name);
            vec![]
        };
        self.regenerate_now(window, cx);
        let text = if !confirmed.is_empty() {
            format!("{name} is confirmed; its review flag is cleared.")
        } else {
            format!("{name} is flagged for review again.")
        };
        window.push_notification(Notification::info(text).title("Data type"), cx);
    }

    // ------------------------------------------------------------------
    // Render
    // ------------------------------------------------------------------

    fn render_title(&self) -> AnyElement {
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

    fn render_toolbar(&self, view: &Entity<Workbench>) -> AnyElement {
        let has_model = !self.project.is_empty();
        let has_elements = has_model && !self.project.model.elements.is_empty();

        Toolbar::new("main")
            .w_full()
            .child(
                Button::new("import")
                    .label("Import ARXML")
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

    fn render_status_bar(&self, cx: &App) -> AnyElement {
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
    fn render_nav(&mut self, cx: &mut Context<Self>) -> AnyElement {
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
    fn render_center(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let page = self.page;
        let body = self.render_page(page, window, cx);

        div().size_full().min_w_0().child(body).into_any_element()
    }

    fn render_page(
        &mut self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.project.is_empty() && page != Page::Overview {
            return style::empty_state(
                "Import a communication ARXML to begin",
                IMPORT_HINT,
                Some(
                    Button::new("page-import")
                        .label("Import ARXML")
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
            grid_page => self.render_grid(grid_page, cx),
        }
    }

    fn render_grid(&mut self, page: Page, cx: &mut Context<Self>) -> AnyElement {
        let Some(state) = self.grids.get(&page).cloned() else {
            return div().size_full().into_any_element();
        };
        grid::refresh(&state, &self.project, self.selected, cx);

        let note = match page {
            Page::DataElements => {
                Some("Double-click a name to edit it; the link to its source signal is kept.")
            }
            Page::Signals => Some("Mapping shows how each signal became a data element."),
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
            .child(style::page_header(
                page.title(),
                page.description(),
                actions,
            ))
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
    fn status_chips(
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
    fn batch_actions(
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
    fn matrix_actions(&mut self, page: Page, cx: &mut Context<Self>) -> Vec<AnyElement> {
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

    fn copy_checked(&mut self, page: Page, window: &mut Window, cx: &mut Context<Workbench>) {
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
    fn hand_set_types(&self, elements: &[Key]) -> usize {
        elements
            .iter()
            .filter_map(|key| self.project.model.element(key.id))
            .filter(|element| element.status == GenStatus::Modified && element.data_type.is_some())
            .count()
    }

    /// The type list for the batch dialog, each labelled with how many of the
    /// ticked elements it would actually change. Choosing a type the elements
    /// already have must not read like a write.
    fn type_choices(&self, elements: &[Key]) -> Vec<(u32, String)> {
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
    fn assign_type_dialog(&mut self, page: Page, window: &mut Window, cx: &mut Context<Workbench>) {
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

    fn apply_type_to(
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

    /// A report table with its conclusion line, shared by the Generation Log and
    /// the Export Log tabs.
    fn report_pane(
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

    fn render_problems(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let titles = ["Problems", "Import Log", "Generation Log", "Export Log"];
        let actions = self.problems_actions(cx);
        let bar = TabBar::new("panel-tabs")
            .pill()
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
            .child(body)
            .into_any_element()
    }

    fn problems_actions(&mut self, cx: &mut Context<Self>) -> AnyElement {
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

        if self.bottom_tab == 2 || self.bottom_tab == 3 {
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
                _ => self
                    .project
                    .export_report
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
                .when(!flagged.is_empty(), |row| {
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
    fn visible_list_text(&self, cx: &App) -> String {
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

    fn render_inspector(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
                            DescriptionList::horizontal()
                                .xsmall()
                                .columns(1)
                                .label_width(px(104.))
                                .children(items),
                        )
                })),
        );

        v_flex()
            .size_full()
            .min_h_0()
            .child(head)
            .child(Separator::horizontal())
            .child(body)
            .into_any_element()
    }

    /// One property line: the label comes from the model, the value is built by
    /// the matching component (input, select, switch, link or plain text).
    fn property_item(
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
                    style::reference(
                        tag,
                        page.icon(),
                        label,
                        page.title(),
                        tap(
                            view.clone(),
                            OpenObject { key: target },
                            Workbench::action_open_object,
                        ),
                    )
                }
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
fn grid_key(state: &Entity<TableState<GridDelegate>>, row: usize, cx: &App) -> Option<Key> {
    state.read_with(cx, |state, _| grid::key_at(state, row))
}

fn problem_row_index(
    state: &Entity<TableState<ProblemDelegate>>,
    row: usize,
    cx: &App,
) -> Option<usize> {
    state.read_with(cx, |state, _| grid::problem_index_at(state, row))
}

fn row_of_diagnostic(project: &Project, key: Key) -> Option<usize> {
    project
        .diagnostics
        .iter()
        .position(|diagnostic| diagnostic.object == Some(key))
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.pending_sample {
            self.pending_sample = false;
            self.load_sample(None, window, cx);
            self.select(Some(Key::new(Kind::Signal, 0)), window, cx);
            if self.pending_generate {
                self.pending_generate = false;
                self.regenerate(window, cx);
            }
        }
        if !self.pending_open.is_empty() {
            let paths = std::mem::take(&mut self.pending_open);
            if self.open_arxml(&paths, window, cx) && self.pending_generate {
                self.pending_generate = false;
                self.regenerate(window, cx);
            }
        }
        if self.pending_rules {
            self.pending_rules = false;
            self.show_page(Page::MappingRules, window, cx);
        }
        let view = cx.entity();
        let nav = self.render_nav(cx);
        let center = self.render_center(window, cx);
        let inspector = self.render_inspector(window, cx);
        let problems = self.render_problems(window, cx);

        let columns = h_resizable("columns")
            .child(
                resizable_panel()
                    .size(px(320.))
                    .flex_none()
                    .visible(self.show_explorer)
                    .child(nav),
            )
            .child(resizable_panel().child(center))
            .child(
                resizable_panel()
                    .size(px(272.))
                    .flex_none()
                    .visible(self.show_properties)
                    .child(inspector),
            );

        let body = v_resizable("rows")
            .child(resizable_panel().flex_1().child(columns))
            .child(
                resizable_panel()
                    .size(px(224.))
                    .flex_none()
                    .visible(self.show_problems)
                    .child(problems),
            );

        div()
            .id("workbench")
            .track_focus(&self.focus)
            .key_context("RoxyWorkbench")
            .size_full()
            .flex()
            .flex_col()
            .on_action(cx.listener(Self::action_import))
            .on_action(cx.listener(Self::action_load_sample))
            .on_action(cx.listener(Self::action_generate))
            .on_action(cx.listener(Self::action_validate))
            .on_action(cx.listener(Self::action_export))
            .on_action(cx.listener(Self::action_refresh))
            .on_action(cx.listener(Self::action_new_project))
            .on_action(cx.listener(Self::action_open_project))
            .on_action(cx.listener(Self::action_save_project))
            .on_action(cx.listener(Self::action_save_project_as))
            .on_action(cx.listener(Self::action_toggle_explorer))
            .on_action(cx.listener(Self::action_toggle_properties))
            .on_action(cx.listener(Self::action_toggle_problems))
            .on_action(cx.listener(Self::action_reset_layout))
            .on_action(cx.listener(Self::action_open_rules))
            .on_action(cx.listener(Self::action_browse_signals))
            .on_action(cx.listener(Self::action_browse_pdus))
            .on_action(cx.listener(Self::action_review_changes))
            .on_action(cx.listener(Self::action_open_object))
            .on_action(cx.listener(Self::action_select_panel_tab))
            .on_action(cx.listener(Self::action_filter_problems))
            .on_action(cx.listener(Self::action_filter_report))
            .on_action(cx.listener(Self::action_apply_fix))
            .on_action(cx.listener(Self::action_rename_object))
            .on_action(cx.listener(Self::action_delete_object))
            .on_action(cx.listener(Self::action_edit_matrix_object))
            .on_action(cx.listener(Self::action_new_matrix_object))
            .on_action(cx.listener(Self::action_edit_selected_matrix))
            .on_action(cx.listener(Self::action_rename_selected))
            .on_action(cx.listener(Self::action_delete_selected))
            .on_action(cx.listener(Self::action_review_next))
            .on_action(cx.listener(Self::action_review_prev))
            .on_action(cx.listener(Self::action_find))
            .on_action(cx.listener(Self::action_undo))
            .on_action(cx.listener(Self::action_redo))
            .on_action(cx.listener(Self::action_confirm_types))
            .on_action(cx.listener(Self::action_toggle_type_confirmation))
            .on_action(cx.listener(Self::action_reset_element))
            .on_action(cx.listener(Self::action_preferences))
            .on_action(cx.listener(Self::action_copy_problems))
            .on_action(cx.listener(Self::action_about))
            .on_action(cx.listener(Self::action_quit))
            .child(TitleBar::new().child(self.render_title()))
            .child(div().w_full().flex_shrink_0().child(self.menu_bar.clone()))
            .child(
                h_flex()
                    .w_full()
                    .flex_shrink_0()
                    .px_2()
                    .py_1()
                    .child(self.render_toolbar(&view)),
            )
            .child(div().flex_1().min_h_0().child(body))
            .child(self.render_status_bar(cx))
    }
}

// ---------------------------------------------------------------------------
// Action handlers
// ---------------------------------------------------------------------------

impl Workbench {
    fn action_import(&mut self, _: &ImportArxml, window: &mut Window, cx: &mut Context<Self>) {
        self.import(window, cx);
    }

    fn action_load_sample(
        &mut self,
        _: &LoadSampleModel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.load_sample(None, window, cx);
    }

    fn action_generate(
        &mut self,
        _: &GenerateInterfaces,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.project.is_empty() {
            return;
        }
        let modified = self
            .project
            .model
            .elements
            .iter()
            .filter(|element| element.status == GenStatus::Modified)
            .count();
        if modified == 0 {
            self.regenerate(window, cx);
            return;
        }
        // Replacing the model is a large change, so it needs an explicit ok.
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            dialog
                .title("Regenerate interfaces?")
                .child(
                    v_flex()
                        .gap_2()
                        .child(format!(
                            "{} were edited by hand. They are kept and stay marked Modified.",
                            plural(modified, "data element")
                        ))
                        .child(style::hint(
                            "Everything generated earlier is replaced by the current rules.",
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new()
                                .child(Button::new("cancel-generate").label("Cancel")),
                        )
                        .child(
                            DialogAction::new().child(
                                Button::new("do-generate")
                                    .label("Regenerate")
                                    .primary()
                                    .on_click(move |_event, window, cx| {
                                        window.close_dialog(cx);
                                        workbench.clone().update(cx, |this, cx| {
                                            this.regenerate(window, cx);
                                        });
                                    }),
                            ),
                        ),
                )
        });
    }

    fn action_validate(&mut self, _: &ValidateModel, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.is_empty() {
            return;
        }
        self.validate(window, cx);
    }

    fn action_export(&mut self, _: &ExportArxml, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.is_empty() {
            return;
        }
        self.export(window, cx);
    }

    fn action_refresh(&mut self, _: &RefreshModel, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.is_empty() {
            return;
        }
        self.project.log(
            Phase::Import,
            "Re-read the loaded model and re-applied the rules.",
        );
        self.regenerate(window, cx);
    }

    fn action_new_project(&mut self, _: &NewProject, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.dirty {
            self.confirm_discard(window, cx);
            return;
        }
        self.reset_project(window, cx);
    }

    /// Empty the workbench without the unsaved-changes prompt. The prompt's own
    /// Discard button calls this, so going through `NewProject` again would ask
    /// a second time.
    fn reset_project(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        self.history.reset();
        self.project = Project::default();
        self.project.touch();
        self.selected = None;
        self.page = Page::Overview;
        self.status = "New project".into();
        self.refresh_all(window, cx);
    }

    fn action_open_project(
        &mut self,
        _: &OpenProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Roxy project", &[project_file::PROJECT_EXTENSION])
            .set_title("Open project")
            .pick_file()
        else {
            return;
        };
        match project_file::load(&path) {
            Ok(loaded) => {
                self.history.reset();
                self.project = loaded;
                self.project.touch();
                self.apply_layouts(cx);
                self.selected = None;
                self.status = format!("Opened {}", path.display()).into();
                self.refresh_all(window, cx);
                window.push_notification(
                    Notification::success(path.display().to_string()).title("Project opened"),
                    cx,
                );
            }
            Err(error) => {
                self.status = "Open failed".into();
                self.project
                    .log(Phase::Import, format!("Open failed: {error}"));
                window.push_notification(
                    Notification::error(error).title("Could not open the project"),
                    cx,
                );
                self.refresh_all(window, cx);
            }
        }
    }

    fn action_save_project(
        &mut self,
        _: &SaveProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_project(window, cx);
    }

    /// Write the project file, asking where to put it when it has no path yet.
    /// Write how the grids are currently left into the project, so `Save Project`
    /// keeps the sort, the state chip and the dragged widths. Only pages that differ
    /// from the default are recorded.
    fn sync_layout(&mut self, cx: &mut Context<Workbench>) {
        let pages: Vec<Page> = self.grids.keys().copied().collect();
        let mut saved = vec![];
        for page in pages {
            let Some(state) = self.grids.get(&page) else {
                continue;
            };
            let layout = grid::layout_of(state.read(cx), page.title());
            if layout.sort.is_some() || layout.filter.is_some() || !layout.widths.is_empty() {
                saved.push(layout);
            }
        }
        self.project.layout = saved;
    }

    /// Put a saved layout back onto its grid. A page name that no longer has a grid
    /// is left alone rather than guessed at.
    fn apply_layouts(&mut self, cx: &mut Context<Workbench>) {
        let saved = self.project.layout.clone();
        for layout in saved.iter() {
            let found = self
                .grids
                .iter()
                .find(|(page, _)| *page.title() == layout.page)
                .map(|(_, state)| state.clone());
            if let Some(state) = found {
                grid::apply_layout(&state, layout, cx);
            }
        }
    }

    /// What the operator arranged on one table, in words they can act on.
    fn describe_layout(layout: &model::PageLayout) -> String {
        let mut parts: Vec<String> = vec![];
        if let Some((column, descending)) = &layout.sort {
            parts.push(format!(
                "sorted by {column}{}",
                if *descending { " (descending)" } else { "" }
            ));
        }
        if let Some(filter) = &layout.filter {
            parts.push(format!("showing {filter} only"));
        }
        if !layout.widths.is_empty() {
            parts.push(format!("{} dragged column width(s)", layout.widths.len()));
        }
        if parts.is_empty() {
            "default layout".into()
        } else {
            parts.join(" · ")
        }
    }

    /// The one place that shows what the project remembers about the tables, and
    /// the way back to the defaults without editing every table by hand.
    fn action_preferences(&mut self, _: &Preferences, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_layout(cx);
        let rows: Vec<(String, String)> = self
            .project
            .layout
            .iter()
            .map(|layout| (layout.page.clone(), Self::describe_layout(layout)))
            .collect();
        // Buttons inside a dialog are their own node tree, so they call back
        // through the view handle instead of dispatching an action.
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            dialog.title("Preferences").child(
                v_flex()
                    .gap_2()
                    .child(
                        "Table layout saved with this project: sort column, state filter and dragged widths.",
                    )
                    .when(rows.is_empty(), |this| {
                        this.child(style::hint(
                            "Every table is on its default layout.",
                        ))
                    })
                    .children(rows.iter().cloned().map(|(page, detail)| {
                        let view = workbench.clone();
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Label::new(format!("{page} — {detail}"))),
                            )
                            .child(
                                Button::new(format!("pref-clear-{page}"))
                                    .label("Clear")
                                    .ghost()
                                    .xsmall()
                                    .tooltip("Put this table back to its default layout")
                                    .on_click(move |_event, _window, cx| {
                                        let page = page.clone();
                                        view.clone().update(cx, |this, cx| {
                                            this.clear_page_layout(&page, cx);
                                        });
                                    }),
                            )
                            .into_any_element()
                    })),
            )
        });
    }

    fn clear_page_layout(&mut self, page: &str, cx: &mut Context<Workbench>) {
        let found = self
            .grids
            .iter()
            .find(|(at, _)| *at.title() == *page)
            .map(|(_, state)| state.clone());
        if let Some(state) = found {
            grid::apply_layout(
                &state,
                &model::PageLayout {
                    page: page.into(),
                    ..Default::default()
                },
                cx,
            );
        }
        self.sync_layout(cx);
        self.project.dirty = true;
        cx.notify();
    }

    fn save_project(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        self.sync_layout(cx);
        let path = self.project.path.clone().or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Roxy project", &[project_file::PROJECT_EXTENSION])
                .set_file_name(format!(
                    "{}.{}",
                    self.project.name,
                    project_file::PROJECT_EXTENSION
                ))
                .save_file()
        });
        let Some(path) = path else { return };
        match project_file::save(&path, &self.project) {
            Ok(()) => {
                self.project.path = Some(path.to_path_buf());
                self.project.dirty = false;
                self.project.log(
                    Phase::Import,
                    format!("Saved the project to {}.", path.display()),
                );
                self.status = format!("Saved {}", path.display()).into();
                window.push_notification(
                    Notification::success(path.display().to_string()).title("Project saved"),
                    cx,
                );
                self.refresh_all(window, cx);
            }
            Err(error) => {
                window.push_notification(Notification::error(error).title("Save failed"), cx);
            }
        }
    }

    fn action_save_project_as(
        &mut self,
        _: &SaveProjectAs,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.project.path = None;
        self.action_save_project(&SaveProject, window, cx);
    }

    fn action_toggle_explorer(
        &mut self,
        _: &ToggleExplorer,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_explorer = !self.show_explorer;
        self.refresh_menus(cx);
        cx.notify();
    }

    fn action_toggle_properties(
        &mut self,
        _: &ToggleProperties,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_properties = !self.show_properties;
        self.refresh_menus(cx);
        cx.notify();
    }

    fn action_toggle_problems(
        &mut self,
        _: &ToggleProblems,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_problems = !self.show_problems;
        self.refresh_menus(cx);
        cx.notify();
    }

    fn action_reset_layout(
        &mut self,
        _: &ResetLayout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_explorer = true;
        self.show_properties = true;
        self.show_problems = true;
        self.bottom_tab = 0;
        self.refresh_menus(cx);
        let _ = window;
        cx.notify();
    }

    fn action_open_rules(
        &mut self,
        _: &OpenMappingRules,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_page(Page::MappingRules, window, cx);
    }

    fn action_browse_signals(
        &mut self,
        _: &BrowseSignals,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_page(Page::Signals, window, cx);
    }

    fn action_browse_pdus(&mut self, _: &BrowsePdus, window: &mut Window, cx: &mut Context<Self>) {
        self.show_page(Page::Pdus, window, cx);
    }

    fn action_review_changes(
        &mut self,
        _: &ReviewChanges,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_page(Page::DataElements, window, cx);
    }

    fn action_about(&mut self, _: &AboutRoxy, window: &mut Window, cx: &mut Context<Self>) {
        window.open_dialog(cx, |dialog, _window, _cx| {
            dialog.title("Roxy ARXML").child(
                v_flex()
                    .gap_2()
                    .child(
                        "Browse a communication matrix, generate the software interface model, \
                         validate it and export ARXML for System Composer.",
                    )
                    .child(
                        "Reads a FIBEX communication matrix, writes the interface model as ARXML.",
                    )
                    .child(style::hint("界面文本使用英文；中文由系统字体回退显示。")),
            )
        });
    }

    fn action_quit(&mut self, _: &Quit, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.dirty {
            self.confirm_discard(window, cx);
            return;
        }
        cx.quit();
    }

    // Handlers for the targets carried by cells, links and the tree.

    pub(crate) fn action_open_object(
        &mut self,
        action: &OpenObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.jump_to(action.key, window, cx);
    }

    fn action_select_panel_tab(
        &mut self,
        action: &SelectPanelTab,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bottom_tab = action.index;
        cx.notify();
    }

    fn action_filter_problems(
        &mut self,
        action: &FilterProblems,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.problem_filter = action.severity;
        self.bottom_tab = 0;
        grid::refresh_problems(&self.problems, &self.project, self.problem_filter, cx);
        cx.notify();
    }

    fn action_filter_report(
        &mut self,
        action: &FilterReport,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.report_filter = action.severity;
        cx.notify();
    }

    /// The button on a report row. A row whose object no longer waits for this
    /// fix says so instead of running the opposite command, because the report is
    /// a snapshot of one generation and the model may have moved on since.
    fn action_apply_fix(&mut self, action: &ApplyFix, window: &mut Window, cx: &mut Context<Self>) {
        let fix = action.fix;
        if !self.project.fix_applies(fix) {
            window.push_notification(
                Notification::info(format!(
                    "{} does not apply any more: this row is from an earlier generation.",
                    fix.label()
                ))
                .title("Report"),
                cx,
            );
            return;
        }
        match fix {
            model::Fix::ConfirmType(id) => self.toggle_type_confirmation(id, window, cx),
            model::Fix::ResetElement(id) => {
                self.action_reset_element(&ResetElement { id }, window, cx);
                // The row promised to resolve, so the report has to be rebuilt: the
                // command on its own only writes the element back.
                self.regenerate_now(window, cx);
            }
        }
    }

    pub(crate) fn action_edit_matrix_object(
        &mut self,
        action: &EditMatrixObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.matrix_form(action.key.kind, Some(action.key), window, cx);
    }

    fn action_new_matrix_object(
        &mut self,
        action: &NewMatrixObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.matrix_form(action.kind, None, window, cx);
    }

    fn action_edit_selected_matrix(
        &mut self,
        _: &EditSelectedMatrix,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.selected.filter(|key| key.kind.is_matrix()) else {
            window.push_notification(
                Notification::info("Select a matrix row first.").title("Communication matrix"),
                cx,
            );
            return;
        };
        self.matrix_form(key.kind, Some(key), window, cx);
    }

    fn action_rename_selected(
        &mut self,
        _: &RenameSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.selected.filter(|key| key.kind.is_matrix()) else {
            window.push_notification(
                Notification::info("Select a matrix row first.").title("Communication matrix"),
                cx,
            );
            return;
        };
        self.action_rename_object(&RenameObject { key }, window, cx);
    }

    fn action_delete_selected(
        &mut self,
        _: &DeleteSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.selected.filter(|key| key.kind.is_matrix()) else {
            window.push_notification(
                Notification::info("Select a matrix row first.").title("Communication matrix"),
                cx,
            );
            return;
        };
        self.action_delete_object(&DeleteObject { key }, window, cx);
    }

    pub(crate) fn action_rename_object(
        &mut self,
        action: &RenameObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = action.key;
        let Some(current) = matrix::object_name(&self.project.comm, key) else {
            window.push_notification(
                Notification::info("That object is no longer in the matrix.")
                    .title("Communication matrix"),
                cx,
            );
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current));
        let workbench = cx.entity();
        let kind = key.kind;
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            let field = input.clone();
            let read = input.clone();
            dialog
                .title(format!("Rename {}", matrix::label(kind)))
                .child(
                    v_flex()
                        .gap_2()
                        .child(Input::new(&field).small())
                        .child(style::caption(
                            "Undo puts the old name back; the matrix file on disk is not changed.",
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new().child(Button::new("rename-cancel").label("Cancel")),
                        )
                        .child(DialogAction::new().child(
                            Button::new("rename-ok")
                                .label("Rename")
                                .primary()
                                .on_click(move |_event, window, cx| {
                                    let value = read.read(cx).value();
                                    window.close_dialog(cx);
                                    workbench.clone().update(cx, |this, cx| {
                                        this.apply_rename(key, &value, window, cx);
                                    });
                                }),
                        )),
                )
        });
    }

    /// The name checks live here, not in the dialog: the same rules have to refuse a
    /// second object under one name wherever the rename is started from.
    fn apply_rename(&mut self, key: Key, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = matrix::object_name(&self.project.comm, key).unwrap_or_default();
        let name = value.trim();
        if name == current {
            return;
        }
        let label = matrix::label(key.kind);
        if name.is_empty() {
            window.push_notification(
                Notification::warning(format!("A {label} needs a name.")).title("Rename"),
                cx,
            );
            return;
        }
        if matrix::name_taken(&self.project.comm, key.kind, name, key.id) {
            window.push_notification(
                Notification::warning(format!("{name} is already used by another {label}."))
                    .title("Rename"),
                cx,
            );
            return;
        }
        self.begin_edit(&format!("rename {label}"));
        matrix::rename(&mut self.project, key, name);
        self.after_matrix_edit(
            format!("Renamed {label} {current} to {name}."),
            Some(key),
            window,
            cx,
        );
    }

    pub(crate) fn action_delete_object(
        &mut self,
        action: &DeleteObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = action.key;
        // The sentence the operator agrees to is produced by running the deletion on
        // a copy first, so it cannot describe something other than what will happen.
        let mut probe = self.project.clone();
        let removal = matrix::delete(&mut probe, key);
        if removal.is_nothing() {
            window.push_notification(
                Notification::info("That object is no longer in the matrix.")
                    .title("Communication matrix"),
                cx,
            );
            return;
        }
        let sentence = removal.sentence();
        let notes = removal.notes.clone();
        let workbench = cx.entity();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let workbench = workbench.clone();
            let body = sentence.clone();
            let lines = notes.clone();
            dialog
                .title(format!("Delete {}", matrix::label(key.kind)))
                .child(
                    v_flex()
                        .gap_2()
                        .child(body)
                        .children(lines.iter().cloned().map(style::hint))
                        .child(style::caption(
                            "Undo puts it back; the matrix file on disk is not changed.",
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new().child(Button::new("delete-cancel").label("Cancel")),
                        )
                        .child(DialogAction::new().child(
                            Button::new("delete-ok")
                                .label("Delete")
                                .primary()
                                .on_click(move |_event, window, cx| {
                                    window.close_dialog(cx);
                                    workbench.clone().update(cx, |this, cx| {
                                        this.apply_delete(key, window, cx);
                                    });
                                }),
                        )),
                )
        });
    }

    /// One form for adding and editing matrix fields. The rows depend on the kind; a
    /// value the matrix cannot accept is refused with the field named and nothing is
    /// written. The model layer checks the same rules again, so the form cannot be the
    /// only guard.
    fn matrix_form(
        &mut self,
        kind: Kind,
        key: Option<Key>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let creating = key.is_none();
        let values = form_values(&self.project, kind, key);
        let pdus: Vec<(String, u32)> = self
            .project
            .comm
            .pdus
            .iter()
            .map(|pdu| (pdu.name.clone(), pdu.id))
            .collect();
        let frames: Vec<(String, u32)> = self
            .project
            .comm
            .frames
            .iter()
            .map(|frame| (frame.name.clone(), frame.id))
            .collect();
        let ecus: Vec<(String, u32)> = self
            .project
            .comm
            .ecus
            .iter()
            .map(|ecu| (ecu.name.clone(), ecu.id))
            .collect();
        let networks: Vec<(String, u32)> = self
            .project
            .comm
            .networks
            .iter()
            .map(|network| (network.name.clone(), network.id))
            .collect();

        let name = cx.new(|cx| InputState::new(window, cx).default_value(values.name.clone()));
        let start = cx.new(|cx| InputState::new(window, cx).default_value(values.start_bit.clone()));
        let length =
            cx.new(|cx| InputState::new(window, cx).default_value(values.length.clone()));
        let factor =
            cx.new(|cx| InputState::new(window, cx).default_value(values.factor.clone()));
        let offset =
            cx.new(|cx| InputState::new(window, cx).default_value(values.offset.clone()));
        let min = cx.new(|cx| InputState::new(window, cx).default_value(values.min.clone()));
        let max = cx.new(|cx| InputState::new(window, cx).default_value(values.max.clone()));
        let unit = cx.new(|cx| InputState::new(window, cx).default_value(values.unit.clone()));
        let can_id =
            cx.new(|cx| InputState::new(window, cx).default_value(values.can_id.clone()));
        let cycle = cx.new(|cx| InputState::new(window, cx).default_value(values.cycle.clone()));
        let cluster =
            cx.new(|cx| InputState::new(window, cx).default_value(values.cluster.clone()));
        let medium = cx.new(|cx| InputState::new(window, cx).default_value(values.medium.clone()));

        let signed = cx.new(|cx| {
            SelectState::new(
                vec!["unsigned".to_string(), "signed".to_string()],
                Some(IndexPath::new(usize::from(values.signed))),
                window,
                cx,
            )
        });
        let order = cx.new(|cx| {
            SelectState::new(
                vec!["Motorola".to_string(), "Intel".to_string()],
                Some(IndexPath::new(usize::from(values.intel))),
                window,
                cx,
            )
        });
        let pdu_select = cx.new(|cx| {
            SelectState::new(
                related_items(&pdus, false),
                related_index(values.pdu, &pdus, false),
                window,
                cx,
            )
        });
        let frame_select = cx.new(|cx| {
            SelectState::new(
                related_items(&frames, true),
                related_index(values.frame, &frames, true),
                window,
                cx,
            )
        });
        let sender_select = cx.new(|cx| {
            SelectState::new(
                related_items(&ecus, true),
                related_index(values.sender.filter(|id| *id != u32::MAX), &ecus, true),
                window,
                cx,
            )
        });
        let network_select = cx.new(|cx| {
            SelectState::new(
                related_items(&networks, true),
                related_index(values.network.filter(|id| *id != u32::MAX), &networks, true),
                window,
                cx,
            )
        });

        let form = cx.new(|_| MatrixFormState { error: None });
        let workbench = cx.entity();
        let title = match key {
            Some(key) => format!(
                "Edit {} {}",
                matrix::label(key.kind),
                matrix::object_name(&self.project.comm, key).unwrap_or_default()
            ),
            None => format!("New {}", matrix::label(kind)),
        };
        window.open_dialog(cx, move |dialog, _window, cx| {
            let workbench = workbench.clone();
            let owner = form.clone();
            let mut body = v_flex().gap_2();
            body = body.child(form_row("Name", Input::new(&name).small().into_any_element()));
            match kind {
                Kind::Signal => {
                    body = body
                        .child(form_row(
                            "PDU",
                            Select::new(&pdu_select).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Start bit",
                            Input::new(&start).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Length (bit)",
                            Input::new(&length).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Byte order",
                            Select::new(&order).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Signed",
                            Select::new(&signed).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Factor",
                            Input::new(&factor).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Offset",
                            Input::new(&offset).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Minimum",
                            Input::new(&min).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Maximum",
                            Input::new(&max).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Unit",
                            Input::new(&unit).small().into_any_element(),
                        ));
                }
                Kind::Pdu => {
                    body = body
                        .child(form_row(
                            "Length (byte)",
                            Input::new(&length).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Frame",
                            Select::new(&frame_select).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Sending ECU",
                            Select::new(&sender_select).small().into_any_element(),
                        ));
                }
                Kind::Frame => {
                    body = body
                        .child(form_row(
                            "CAN id",
                            Input::new(&can_id).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Length (byte)",
                            Input::new(&length).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Cycle (ms)",
                            Input::new(&cycle).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Network",
                            Select::new(&network_select).small().into_any_element(),
                        ));
                }
                Kind::Network => {
                    body = body
                        .child(form_row(
                            "Cluster",
                            Input::new(&cluster).small().into_any_element(),
                        ))
                        .child(form_row(
                            "Medium",
                            Input::new(&medium).small().into_any_element(),
                        ));
                }
                _ => {}
            }
            if let Some(error) = form.read(cx).error.clone() {
                body = body.child(Label::new(format!("Not applied: {error}")));
            }

            let click_name = name.clone();
            let click_start = start.clone();
            let click_length = length.clone();
            let click_factor = factor.clone();
            let click_offset = offset.clone();
            let click_min = min.clone();
            let click_max = max.clone();
            let click_unit = unit.clone();
            let click_can_id = can_id.clone();
            let click_cycle = cycle.clone();
            let click_cluster = cluster.clone();
            let click_medium = medium.clone();
            let click_signed = signed.clone();
            let click_order = order.clone();
            let click_pdu = pdu_select.clone();
            let click_frame = frame_select.clone();
            let click_sender = sender_select.clone();
            let click_network = network_select.clone();
            let click_pdus = pdus.clone();
            let click_frames = frames.clone();
            let click_ecus = ecus.clone();
            let click_networks = networks.clone();
            dialog
                .title(title.clone())
                .child(body)
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new()
                                .child(Button::new("matrix-form-cancel").label("Cancel")),
                        )
                        .child(DialogAction::new().child(
                            Button::new("matrix-form-ok")
                                .label(if creating { "Create" } else { "Apply" })
                                .primary()
                                .on_click(move |_event, window, cx| {
                                    let text = |input: &Entity<InputState>| {
                                        input.read(cx).value().to_string()
                                    };
                                    let parsed = (|| -> Result<matrix::MatrixEdit, String> {
                                        let mut edit = matrix::MatrixEdit {
                                            name: Some(text(&click_name)),
                                            ..Default::default()
                                        };
                                        match kind {
                                            Kind::Signal => {
                                                edit.pdu = related_id(
                                                    click_pdu
                                                        .read(cx)
                                                        .selected_value()
                                                        .cloned()
                                                        .as_ref(),
                                                    &click_pdus,
                                                );
                                                edit.start_bit = Some(field_u32(
                                                    &text(&click_start),
                                                    "Start bit",
                                                )?);
                                                edit.length = Some(field_u32(
                                                    &text(&click_length),
                                                    "Length",
                                                )?);
                                                edit.byte_order =
                                                    Some(if click_order
                                                        .read(cx)
                                                        .selected_value()
                                                        .map(|value| value.as_str())
                                                        == Some("Intel")
                                                    {
                                                        model::ByteOrder::LeastSignificantFirst
                                                    } else {
                                                        model::ByteOrder::MostSignificantFirst
                                                    });
                                                edit.signed = Some(
                                                    click_signed
                                                        .read(cx)
                                                        .selected_value()
                                                        .map(|value| value.as_str())
                                                        == Some("signed"),
                                                );
                                                edit.factor = Some(field_f64(
                                                    &text(&click_factor),
                                                    "Factor",
                                                )?);
                                                edit.offset = Some(field_f64(
                                                    &text(&click_offset),
                                                    "Offset",
                                                )?);
                                                edit.min = Some(field_f64(
                                                    &text(&click_min),
                                                    "Minimum",
                                                )?);
                                                edit.max = Some(field_f64(
                                                    &text(&click_max),
                                                    "Maximum",
                                                )?);
                                                let unit = text(&click_unit);
                                                edit.unit = Some(
                                                    if unit.trim().is_empty() {
                                                        None
                                                    } else {
                                                        Some(unit.trim().to_string())
                                                    },
                                                );
                                                if edit.pdu.is_none() {
                                                    return Err(
                                                        "Pick the PDU the signal sits in."
                                                            .into(),
                                                    );
                                                }
                                            }
                                            Kind::Pdu => {
                                                edit.length = Some(field_u32(
                                                    &text(&click_length),
                                                    "Length",
                                                )?);
                                                edit.frame = Some(related_id(
                                                    click_frame
                                                        .read(cx)
                                                        .selected_value()
                                                        .cloned()
                                                        .as_ref(),
                                                    &click_frames,
                                                ));
                                                edit.sender = Some(
                                                    related_id(
                                                        click_sender
                                                            .read(cx)
                                                            .selected_value()
                                                            .cloned()
                                                            .as_ref(),
                                                        &click_ecus,
                                                    )
                                                    .unwrap_or(u32::MAX),
                                                );
                                            }
                                            Kind::Frame => {
                                                edit.can_id = Some(field_u32(
                                                    &text(&click_can_id),
                                                    "CAN id",
                                                )?);
                                                edit.length = Some(field_u32(
                                                    &text(&click_length),
                                                    "Length",
                                                )?);
                                                let cycle = text(&click_cycle);
                                                edit.cycle_ms = Some(
                                                    if cycle.trim().is_empty() {
                                                        None
                                                    } else {
                                                        Some(field_u32(&cycle, "Cycle")?)
                                                    },
                                                );
                                                edit.network = Some(
                                                    related_id(
                                                        click_network
                                                            .read(cx)
                                                            .selected_value()
                                                            .cloned()
                                                            .as_ref(),
                                                        &click_networks,
                                                    )
                                                    .unwrap_or(u32::MAX),
                                                );
                                            }
                                            Kind::Network => {
                                                edit.cluster = Some(text(&click_cluster));
                                                edit.medium = Some(text(&click_medium));
                                            }
                                            _ => {}
                                        }
                                        Ok(edit)
                                    })();
                                    let edit = match parsed {
                                        Ok(edit) => edit,
                                        Err(message) => {
                                            owner.update(cx, |form, cx| {
                                                form.error = Some(message);
                                                cx.notify();
                                            });
                                            return;
                                        }
                                    };
                                    let outcome = match key {
                                        Some(key) => workbench.clone().update(cx, |this, cx| {
                                            this.apply_matrix_edit(key, &edit, window, cx)
                                        }),
                                        None => workbench.clone().update(cx, |this, cx| {
                                            this.create_matrix_object(kind, &edit, window, cx)
                                        }),
                                    };
                                    match outcome {
                                        Ok(()) => window.close_dialog(cx),
                                        Err(message) => owner.update(cx, |form, cx| {
                                            form.error = Some(message);
                                            cx.notify();
                                        }),
                                    }
                                }),
                        )),
                )
        });
    }

    /// Apply the form to an existing object. The form is run on a copy first, so a
    /// refusal leaves the project and the undo history exactly as they were.
    fn apply_matrix_edit(
        &mut self,
        key: Key,
        edit: &matrix::MatrixEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let mut probe = self.project.clone();
        matrix::apply_edit(&mut probe, key, edit)?;
        self.begin_edit(&format!("edit {}", matrix::label(key.kind)));
        if let Err(error) = matrix::apply_edit(&mut self.project, key, edit) {
            return Err(error);
        }
        let name = matrix::object_name(&self.project.comm, key).unwrap_or_default();
        self.after_matrix_edit(
            format!("Changed {} {}.", matrix::label(key.kind), name),
            Some(key),
            window,
            cx,
        );
        Ok(())
    }

    /// Add one object from the form and select it, so the operator sees where it landed.
    fn create_matrix_object(
        &mut self,
        kind: Kind,
        edit: &matrix::MatrixEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let mut probe = self.project.clone();
        matrix::create(&mut probe, kind, edit)?;
        self.begin_edit(&format!("new {}", matrix::label(kind)));
        let id = match matrix::create(&mut self.project, kind, edit) {
            Ok(id) => id,
            Err(error) => return Err(error),
        };
        let key = Key::new(kind, id);
        let name = matrix::object_name(&self.project.comm, key).unwrap_or_default();
        self.after_matrix_edit(
            format!("Added {} {}.", matrix::label(kind), name),
            Some(key),
            window,
            cx,
        );
        // The object just made is on its own page; show it there, selected.
        self.show_page(page_for(kind), window, cx);
        Ok(())
    }

    fn apply_delete(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_edit(&format!("delete {}", matrix::label(key.kind)));
        let removal = matrix::delete(&mut self.project, key);
        if removal.is_nothing() {
            return;
        }
        self.after_matrix_edit(
            format!("Deleted {} {}.", matrix::label(key.kind), removal.name),
            None,
            window,
            cx,
        );
    }

    /// Every matrix edit runs back through generation before the page is trusted:
    /// the interface model is a function of the matrix, and a table that still lists
    /// a deleted signal's element would be showing something that no longer exists.
    fn after_matrix_edit(
        &mut self,
        what: String,
        keep: Option<Key>,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) {
        let report = model::apply_generation(&mut self.project);
        model::validate(&mut self.project);
        self.project.dirty = true;
        self.selected = keep;
        self.review_index = None;
        self.refresh_all(window, cx);
        let decisions = report
            .lines
            .iter()
            .filter(|line| line.issue() != model::Issue::Ok)
            .count();
        let note = if decisions > 0 {
            Notification::warning(format!("{what} {}", report.headline()))
        } else {
            Notification::success(format!("{what} {}", report.headline()))
        };
        window.push_notification(note.title("Communication matrix"), cx);
    }

    /// `Find in Model…` puts the caret in the object filter, which is what
    /// searches the model: it matches any object name in the tree and keeps its
    /// parents visible. A second entry point would only drift from it.
    fn action_find(&mut self, _: &FindInModel, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.filter.read(cx).focus_handle(cx).clone();
        window.focus(&handle, cx);
        self.status = "Type to find an object.".into();
        cx.notify();
    }

    fn action_undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.step_back(Step::Back, window, cx);
    }

    fn action_redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        self.step_back(Step::Forward, window, cx);
    }

    fn action_review_next(&mut self, _: &ReviewNext, window: &mut Window, cx: &mut Context<Self>) {
        self.step_review(true, window, cx);
    }

    fn action_review_prev(&mut self, _: &ReviewPrev, window: &mut Window, cx: &mut Context<Self>) {
        self.step_review(false, window, cx);
    }

    fn action_confirm_types(
        &mut self,
        _: &ConfirmTypes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.confirm_types_dialog(window, cx);
    }

    pub(crate) fn action_toggle_type_confirmation(
        &mut self,
        action: &ToggleTypeConfirmation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_type_confirmation(action.id, window, cx);
    }

    fn action_copy_problems(
        &mut self,
        _: &CopyProblems,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.visible_list_text(cx);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        window.push_notification(
            Notification::info("The list on this tab is on the clipboard.").title("Copy list"),
            cx,
        );
    }
}

// ---------------------------------------------------------------------------
// Menu
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct LayoutFlags {
    explorer: bool,
    properties: bool,
    problems: bool,
}

impl Default for LayoutFlags {
    fn default() -> Self {
        Self {
            explorer: true,
            properties: true,
            problems: true,
        }
    }
}

fn menu_items(
    project: &Project,
    layout: LayoutFlags,
    history: &history::History,
    review_queue: &[(crate::model::Key, String)],
    selected: Option<Key>,
) -> Vec<Menu> {
    let has_model = !project.is_empty();
    let has_elements = has_model && !project.model.elements.is_empty();
    let awaiting = !review_queue.is_empty();
    let matrix_selected = selected.is_some_and(|key| key.kind.is_matrix());

    vec![
        Menu::new("File").items([
            MenuItem::action("New Project", NewProject),
            MenuItem::action("Open Project…", OpenProject),
            MenuItem::action("Save Project", SaveProject).disabled(!has_model),
            MenuItem::action("Save Project As…", SaveProjectAs).disabled(!has_model),
            MenuItem::separator(),
            MenuItem::action("Import ARXML…", ImportArxml),
            MenuItem::action("Load Sample Model", LoadSampleModel),
            MenuItem::action("Export ARXML…", ExportArxml).disabled(!has_elements),
            MenuItem::separator(),
            MenuItem::action("Quit", Quit),
        ]),
        Menu::new("Edit").items([
            MenuItem::action("Undo", Undo).disabled(!history.can_undo()),
            MenuItem::action("Redo", Redo).disabled(!history.can_redo()),
            MenuItem::separator(),
            MenuItem::action("Find in Model…", FindInModel),
            MenuItem::action("Preferences…", Preferences),
        ]),
        Menu::new("View").items([
            MenuItem::action("Pages", ToggleExplorer).checked(layout.explorer),
            MenuItem::action("Properties", ToggleProperties).checked(layout.properties),
            MenuItem::action("Validation / Log", ToggleProblems).checked(layout.problems),
            MenuItem::separator(),
            MenuItem::action("Reset Layout", ResetLayout),
        ]),
        Menu::new("Communication").items([
            MenuItem::action("Refresh / Reparse", RefreshModel).disabled(!has_model),
            MenuItem::separator(),
            MenuItem::action("Browse Signals", BrowseSignals).disabled(!has_model),
            MenuItem::action("Browse PDUs / Frames", BrowsePdus).disabled(!has_model),
            MenuItem::separator(),
            MenuItem::action("Edit Selected…", EditSelectedMatrix).disabled(!matrix_selected),
            MenuItem::action("Rename Selected…", RenameSelected).disabled(!matrix_selected),
            MenuItem::action("Delete Selected…", DeleteSelected).disabled(!matrix_selected),
        ]),
        Menu::new("Interface Model").items([
            MenuItem::action("Generate Interfaces", GenerateInterfaces).disabled(!has_model),
            MenuItem::action("Validate Model", ValidateModel).disabled(!has_elements),
            MenuItem::action("Review Changes", ReviewChanges).disabled(!has_elements),
            MenuItem::action("Next Object to Review", ReviewNext).disabled(!awaiting),
            MenuItem::action("Previous Object to Review", ReviewPrev).disabled(!awaiting),
        ]),
        Menu::new("Rules")
            .items([MenuItem::action("Open Mapping Rules", OpenMappingRules).disabled(!has_model)]),
        Menu::new("Help").items([MenuItem::action("About Roxy ARXML", AboutRoxy)]),
    ]
}

// ---------------------------------------------------------------------------
// Page list
// ---------------------------------------------------------------------------

/// How many objects a page lists, so the row can say so. `None` for the three
/// pages that are not a list of objects.
fn page_total(project: &Project, page: Page) -> Option<usize> {
    if project.is_empty() {
        return Some(0);
    }
    let total = match page {
        Page::Ecus => project.comm.ecus.len(),
        Page::Networks => project.comm.networks.len(),
        Page::Frames => project.comm.frames.len(),
        Page::Pdus => project.comm.pdus.len(),
        Page::Signals => project.comm.signals.len(),
        Page::SignalGroups => project.comm.groups.len(),
        Page::Interfaces => project.model.interfaces.len(),
        Page::DataElements => project.model.elements.len(),
        Page::DataTypes => project.model.types.len(),
        Page::Overview | Page::MappingRules | Page::ExportPreview => return None,
    };
    Some(total)
}

/// How many objects on each page an Error or a Warning names. A hand edit is not
/// a problem to count here - the grid's own Status column already says that.
fn page_attention(tones: &HashMap<Key, style::Tone>) -> HashMap<Page, (usize, usize)> {
    let mut counts: HashMap<Page, (usize, usize)> = HashMap::new();
    for (key, tone) in tones {
        let entry = counts.entry(page_for(key.kind)).or_insert((0, 0));
        match tone {
            style::Tone::Danger => entry.0 += 1,
            style::Tone::Warning => entry.1 += 1,
            _ => {}
        }
    }
    counts.retain(|_, (errors, warnings)| *errors + *warnings > 0);
    counts
}

/// What a page row says about the work waiting there, and which colour says it.
/// An error outranks a warning on the same page, so the row never shows both.
fn attention_note(counts: Option<(usize, usize)>) -> (String, Option<style::Tone>) {
    match counts {
        Some((errors, _)) if errors > 0 => (plural(errors, "error"), Some(style::Tone::Danger)),
        Some((_, warnings)) if warnings > 0 => {
            (plural(warnings, "warning"), Some(style::Tone::Warning))
        }
        _ => (String::new(), None),
    }
}

/// Only the objects the model itself says are wrong or hand-edited get a mark;
/// `Success` is the absence of a problem, not something to point at.
fn rank(tone: &style::Tone) -> u8 {
    match tone {
        style::Tone::Danger => 3,
        style::Tone::Warning => 2,
        style::Tone::Accent => 1,
        _ => 0,
    }
}

/// Every object whose name matches, across all pages, capped so the list stays
/// scannable.
fn search_hits(project: &Project, query: &str) -> Vec<(Key, String)> {
    let mut hits: Vec<(Key, String)> = vec![];
    if project.is_empty() {
        return hits;
    }
    let mut keep = |kind: Kind, id: u32, name: &str| {
        if hits.len() < 200 && name.to_lowercase().contains(query) {
            hits.push((Key::new(kind, id), name.to_string()));
        }
    };
    for ecu in &project.comm.ecus {
        keep(Kind::Ecu, ecu.id, &ecu.name);
    }
    for network in &project.comm.networks {
        keep(Kind::Network, network.id, &network.name);
    }
    for frame in &project.comm.frames {
        keep(Kind::Frame, frame.id, &frame.name);
    }
    for pdu in &project.comm.pdus {
        keep(Kind::Pdu, pdu.id, &pdu.name);
    }
    for signal in &project.comm.signals {
        keep(Kind::Signal, signal.id, &signal.name);
    }
    for group in &project.comm.groups {
        keep(Kind::SignalGroup, group.id, &group.name);
    }
    for interface in &project.model.interfaces {
        keep(Kind::Interface, interface.id, &interface.name);
    }
    for element in &project.model.elements {
        keep(Kind::DataElement, element.id, &element.name);
    }
    for data_type in &project.model.types {
        keep(Kind::DataType, data_type.id, &data_type.name);
    }
    hits
}

/// Marks on objects: what the diagnostics say about them, worst severity first,
/// plus the hand-edit mark. An Info note is not a problem to point at.
fn object_tones(project: &Project) -> HashMap<Key, style::Tone> {
    let mut tones: HashMap<Key, style::Tone> = HashMap::new();
    for diagnostic in &project.diagnostics {
        let Some(key) = diagnostic.object else {
            continue;
        };
        let tone = match diagnostic.severity {
            Severity::Error => style::Tone::Danger,
            Severity::Warning => style::Tone::Warning,
            Severity::Info => continue,
        };
        let entry = tones.entry(key).or_insert(tone);
        if rank(&tone) > rank(entry) {
            *entry = tone;
        }
    }
    for element in &project.model.elements {
        if element.status == GenStatus::Modified {
            tones
                .entry(Key::new(Kind::DataElement, element.id))
                .or_insert(style::Tone::Accent);
        }
    }
    tones
}

/// One row of the page list or of the search results: the icon of what it opens,
/// its name, a secondary note, and a dot when something waits there.
fn nav_row<C>(
    id: impl Into<gpui_kit::ElementId>,
    icon: IconName,
    label: impl Into<SharedString>,
    note: impl Into<SharedString>,
    tone: Option<style::Tone>,
    is_current: bool,
    on_click: C,
    cx: &App,
) -> AnyElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let label: SharedString = label.into();
    let note: SharedString = note.into();
    let text = if note.is_empty() {
        Label::new(label)
    } else {
        Label::new(label).secondary(note)
    };
    ListItem::new(id)
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(Icon::new(icon).size_4().flex_shrink_0())
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(text),
                )
                .when_some(tone, |this, tone| {
                    this.child(
                        div()
                            .size(px(6.))
                            .flex_shrink_0()
                            .rounded(px(3.))
                            .bg(tone.color(cx)),
                    )
                }),
        )
        .selected(is_current)
        .on_click(on_click)
        .into_any_element()
}

pub(crate) fn page_for(kind: Kind) -> Page {
    match kind {
        Kind::Ecu => Page::Ecus,
        Kind::Network => Page::Networks,
        Kind::Frame => Page::Frames,
        Kind::Pdu => Page::Pdus,
        Kind::Signal => Page::Signals,
        Kind::SignalGroup => Page::SignalGroups,
        Kind::Interface => Page::Interfaces,
        Kind::DataElement => Page::DataElements,
        Kind::DataType => Page::DataTypes,
        Kind::Rule => Page::MappingRules,
    }
}

pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Ecu => "ECU",
        Kind::Network => "NETWORK",
        Kind::Frame => "FRAME",
        Kind::Pdu => "PDU",
        Kind::Signal => "SIGNAL",
        Kind::SignalGroup => "SIGNAL GROUP",
        Kind::Interface => "INTERFACE",
        Kind::DataElement => "DATA ELEMENT",
        Kind::DataType => "DATA TYPE",
        Kind::Rule => "MAPPING RULES",
    }
}

/// Wires a click straight to the handler a menu item would run.
///
/// What the matrix form starts with, as text the inputs can hold. A new object gets
/// the defaults written here; an existing one gets its own values.
struct FormValues {
    name: String,
    start_bit: String,
    length: String,
    factor: String,
    offset: String,
    min: String,
    max: String,
    unit: String,
    can_id: String,
    cycle: String,
    cluster: String,
    medium: String,
    signed: bool,
    intel: bool,
    pdu: Option<u32>,
    frame: Option<u32>,
    sender: Option<u32>,
    network: Option<u32>,
}

fn text_number(value: f64) -> String {
    if (value - value.round()).abs() < f64::EPSILON {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// A name the new object can take as it stands, so the form opens with something the
/// operator can accept or overwrite instead of an empty box that hides a refusal.
fn fresh_name(project: &Project, kind: Kind) -> String {
    let base = match kind {
        Kind::Ecu => "NewEcu",
        Kind::Network => "NewNetwork",
        Kind::Frame => "NewFrame",
        Kind::Pdu => "NewPdu",
        Kind::Signal => "NewSignal",
        Kind::SignalGroup => "NewGroup",
        _ => "NewObject",
    };
    let mut name = base.to_string();
    let mut suffix = 2;
    while matrix::name_taken(&project.comm, kind, &name, u32::MAX) {
        name = format!("{base}{suffix}");
        suffix += 1;
    }
    name
}

fn form_values(project: &Project, kind: Kind, key: Option<Key>) -> FormValues {
    let mut values = FormValues {
        name: fresh_name(project, kind),
        start_bit: "0".into(),
        length: "8".into(),
        factor: "1".into(),
        offset: "0".into(),
        min: "0".into(),
        max: "0".into(),
        unit: String::new(),
        can_id: "0".into(),
        cycle: String::new(),
        cluster: String::new(),
        medium: "CAN".into(),
        signed: false,
        intel: false,
        pdu: project.comm.pdus.first().map(|pdu| pdu.id),
        frame: None,
        sender: None,
        network: project.comm.networks.first().map(|network| network.id),
    };
    let Some(key) = key else {
        return values;
    };
    match kind {
        Kind::Signal => {
            if let Some(signal) = project.comm.signal(key.id) {
                values.name = signal.name.clone();
                values.pdu = Some(signal.pdu);
                values.start_bit = signal.start_bit.to_string();
                values.length = signal.length.to_string();
                values.signed = signal.signed;
                values.intel = signal.byte_order == model::ByteOrder::LeastSignificantFirst;
                values.factor = text_number(signal.factor);
                values.offset = text_number(signal.offset);
                values.min = text_number(signal.min);
                values.max = text_number(signal.max);
                values.unit = signal.unit.clone().unwrap_or_default();
            }
        }
        Kind::Pdu => {
            if let Some(pdu) = project.comm.pdu(key.id) {
                values.name = pdu.name.clone();
                values.length = pdu.length.to_string();
                values.frame = pdu.frame;
                values.sender = Some(pdu.sender);
            }
        }
        Kind::Frame => {
            if let Some(frame) = project.comm.frame(key.id) {
                values.name = frame.name.clone();
                values.can_id = format!("0x{:X}", frame.can_id);
                values.length = frame.length.to_string();
                values.cycle = frame.cycle_ms.map(|ms| ms.to_string()).unwrap_or_default();
                values.network = Some(frame.network);
            }
        }
        Kind::Ecu => {
            if let Some(ecu) = project.comm.ecu(key.id) {
                values.name = ecu.name.clone();
            }
        }
        Kind::Network => {
            if let Some(network) = project.comm.network(key.id) {
                values.name = network.name.clone();
                values.cluster = network.cluster.clone();
                values.medium = network.medium.clone();
            }
        }
        Kind::SignalGroup => {
            if let Some(group) = project.comm.group(key.id) {
                values.name = group.name.clone();
            }
        }
        _ => {}
    }
    values
}

/// One label and one control, the unit every row of the matrix form uses.
fn form_row(label: &'static str, control: AnyElement) -> AnyElement {
    h_flex()
        .w_full()
        .items_center()
        .gap_3()
        .child(div().w(px(92.)).flex_shrink_0().child(Label::new(label)))
        .child(div().flex_1().min_w_0().child(control))
        .into_any_element()
}

fn field_u32(text: &str, label: &str) -> Result<u32, String> {
    let text = text.trim();
    let (digits, radix) = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(rest) => (rest, 16),
        None => (text, 10),
    };
    if digits.is_empty() {
        return Err(format!("{label} needs a number."));
    }
    u32::from_str_radix(digits, radix)
        .map_err(|_| format!("{label}: {text:?} is not a whole number."))
}

fn field_f64(text: &str, label: &str) -> Result<f64, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("{label} needs a number."));
    }
    text.parse::<f64>()
        .map_err(|_| format!("{label}: {text:?} is not a number."))
}

/// The list the form shows for a relation starts with "— none —"; everything after it
/// maps to a real id by name.
fn related_id(chosen: Option<&String>, items: &[(String, u32)]) -> Option<u32> {
    chosen.and_then(|name| {
        items
            .iter()
            .find(|(item, _)| item == name)
            .map(|(_, id)| *id)
    })
}

fn related_items(items: &[(String, u32)], none: bool) -> Vec<String> {
    let mut names: Vec<String> = items.iter().map(|(name, _)| name.clone()).collect();
    if none {
        names.insert(0, "— none —".into());
    }
    names
}

fn related_index(id: Option<u32>, items: &[(String, u32)], none: bool) -> Option<IndexPath> {
    let offset = usize::from(none);
    id.and_then(|id| items.iter().position(|(_, item)| *item == id))
        .map(|index| IndexPath::new(index + offset))
}

/// `Window::dispatch_action` only walks the path of the node holding the window
/// focus, so a click anywhere outside that path is silently dropped - which an
/// operator reads as an interface that does nothing until something else has
/// been clicked first. Going through the view handle works on the first frame.
fn tap<A, H>(
    view: Entity<Workbench>,
    action: A,
    handler: H,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static
where
    A: gpui_kit::Action + Clone + 'static,
    H: Fn(&mut Workbench, &A, &mut Window, &mut Context<Workbench>) + 'static,
{
    move |_event, window, cx| {
        let action = action.clone();
        view.update(cx, |this, cx| handler(this, &action, window, cx));
    }
}

fn panel_button(
    id: &'static str,
    icon: IconName,
    tip: &'static str,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Button::new(id)
        .icon(icon)
        .ghost()
        .selected(on)
        .tooltip(tip)
        .on_click(on_click)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn run() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            cx.activate(true);
            bind_keys(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1440.), px(900.)),
                    cx,
                ))),
                window_min_size: Some(size(px(1180.), px(700.))),
                ..TitleBar::window_options()
            };
            let (_handle, entity) = gpui_kit::open_window(options, cx, |window, cx| {
                let view = cx.new(|cx| Workbench::new(window, cx));
                view
            })
            .expect("failed to open the workbench window");
            let _ = entity;
        });
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-i", ImportArxml, None),
        KeyBinding::new("ctrl-g", GenerateInterfaces, None),
        KeyBinding::new("ctrl-e", ExportArxml, None),
        KeyBinding::new("ctrl-s", SaveProject, None),
        KeyBinding::new("ctrl-o", OpenProject, None),
        KeyBinding::new("f3", ReviewNext, None),
        KeyBinding::new("shift-f3", ReviewPrev, None),
        KeyBinding::new("ctrl-f", FindInModel, None),
        KeyBinding::new("ctrl-z", Undo, None),
        KeyBinding::new("ctrl-shift-z", Redo, None),
    ]);
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, Bounds, Point, TestAppContext, WindowHandle, size};

    /// Opens the real workbench through the production window entry point.
    fn open(
        cx: &mut TestAppContext,
    ) -> (WindowHandle<gpui_kit::component::Root>, Entity<Workbench>) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(1440.), px(900.)),
            };
            let (handle, view) = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Workbench::new(window, cx)),
            )
            .expect("open test window");
            (
                handle
                    .downcast::<gpui_kit::component::Root>()
                    .expect("the root view"),
                view,
            )
        })
    }

    fn repaint(cx: &mut TestAppContext, handle: AnyWindowHandle) {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .expect("repaint the test window");
    }

    /// How many report rows sit at each level, and how many problems that is.
    fn report_levels(view: &Entity<Workbench>, cx: &mut TestAppContext) -> (usize, usize, usize) {
        view.read_with(cx, |view, _| {
            let report = view.project.generation.clone().expect("a report");
            let count = |severity: Severity| {
                report
                    .lines
                    .iter()
                    .filter(|line| line.severity() == severity)
                    .count()
            };
            (
                count(Severity::Warning),
                count(Severity::Info),
                view.project
                    .diagnostics
                    .iter()
                    .filter(|entry| entry.severity != Severity::Info)
                    .count(),
            )
        })
    }

    fn rebuilds(view: &Entity<Workbench>, page: Page, cx: &mut TestAppContext) -> u64 {
        cx.read(|app| {
            view.read(app)
                .grids
                .get(&page)
                .map(|grid| grid.read(app).delegate().rebuilds)
                .unwrap_or(0)
        })
    }

    #[gpui_kit::test]
    fn repaints_and_scrolling_never_rebuild_the_cells(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.load_sample(None, window, cx));
            window.render_frame(cx);
        })
        .expect("load the sample model");

        assert_eq!(
            view.read_with(cx, |view, _| view.page),
            Page::Signals,
            "loading the sample opens the Signals page"
        );
        let first = rebuilds(&view, Page::Signals, cx);
        assert!(first >= 1, "showing the page builds its cells once");

        for _ in 0..5 {
            repaint(cx, handle.into());
        }
        assert_eq!(
            rebuilds(&view, Page::Signals, cx),
            first,
            "five repaints of an unchanged model rebuilt the cells again"
        );

        let grid = view.read_with(cx, |view, _| view.grids[&Page::Signals].clone());
        cx.update_window(handle.into(), |_, window, cx| {
            grid.update(cx, |state, cx| state.scroll_to_row(24, cx));
            window.render_frame(cx);
        })
        .expect("scroll the Signals table");
        assert_eq!(
            rebuilds(&view, Page::Signals, cx),
            first,
            "scrolling the Signals table rebuilt its cells"
        );
    }

    /// The repaint fast path keys on the selection as well as the model, so a
    /// selection made in another pane must still highlight its row.
    #[gpui_kit::test]
    fn selecting_without_a_model_change_highlights_its_row(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.load_sample(None, window, cx));
            window.render_frame(cx);
        })
        .expect("load the sample model");

        let wanted = view.read_with(cx, |view, app| {
            view.grids[&Page::Signals].read(app).delegate().rows[4]
        });
        let built = rebuilds(&view, Page::Signals, cx);

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.select(Some(wanted), window, cx));
            window.render_frame(cx);
        })
        .expect("select the fifth signal");

        let grid = view.read_with(cx, |view, _| view.grids[&Page::Signals].clone());
        assert_eq!(
            grid.read_with(cx, |state, _| state.selected_row()),
            Some(4),
            "the table must highlight a selection made in the tree or inspector"
        );
        assert_eq!(
            rebuilds(&view, Page::Signals, cx),
            built,
            "moving the selection must not rebuild the cells"
        );
    }

    /// `Generate interfaces` must leave the explanation on screen, not only a
    /// toast that disappears.
    #[gpui_kit::test]
    fn generating_leaves_the_report_on_screen(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        // Take the same path `--sample --generate` takes: both run inside a render.
        cx.update(|app| {
            view.update(app, |this, _| {
                this.pending_sample = true;
                this.pending_generate = true;
            })
        });
        cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
            .expect("load the sample and generate on the first frame");

        let (tab, visible, rows, lines) = view.read_with(cx, |view, app| {
            (
                view.bottom_tab,
                view.show_problems,
                view.report.read(app).delegate().cells.len(),
                view.project
                    .generation
                    .clone()
                    .map(|report| report.lines.len())
                    .unwrap_or(0),
            )
        });
        assert!(visible, "the bottom panel is opened for the report");
        assert_eq!(tab, 2, "the Generation Log tab carries the report");
        assert_eq!(rows, lines, "every report line is a row");
        assert!(
            rows > 4,
            "the sample model reports more than the happy path"
        );

        // Generating must land the operator on the first thing to decide, not on
        // whatever was selected before.
        let (selected, wanted, first_ask) = view.read_with(cx, |view, _| {
            let report = view.project.generation.clone().expect("a report exists");
            let ask = report
                .first_question()
                .expect("the sample asks for a decision");
            (view.selected, ask.object, (ask.kind, ask.code.clone()))
        });
        assert_eq!(
            selected, wanted,
            "the inspector must explain the first object the report questions"
        );
        assert_eq!(
            first_ask,
            (model::ReportKind::Skipped, "RXA-2201".to_string()),
            "the first thing the sample report asks about is the signal it left out, \
             not one of its info rows"
        );

        // A repaint must not hand the inspector back to another grid's selection.
        repaint(cx, handle.into());
        let after = view.read_with(cx, |view, _| view.selected);
        assert_eq!(
            after, wanted,
            "the selection the report asked for survived a repaint"
        );
    }

    /// Switching a PDU out of generation is a click on the rules page, and the
    /// report must then say which signals that dropped.
    #[gpui_kit::test]
    fn excluding_a_pdu_from_the_rules_page_is_reported(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.show_page(Page::MappingRules, window, cx);
                this.rules_section = 4;
            });
            window.render_frame(cx);
        })
        .expect("open the rules page");

        let pdu = view.read_with(cx, |view, _| view.project.comm.pdus[0].id);
        let label = view.read_with(cx, |view, _| view.project.comm.pdus[0].name.clone());
        let dropped = view.read_with(cx, |view, _| view.project.comm.pdus[0].signals.len());
        cx.update_window(handle.into(), |_, window, cx| {
            window.click(("rule-pdu", pdu as usize), cx);
            window.render_frame(cx);
        })
        .expect("switch the PDU off");

        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project.rules.excluded_pdus,
                vec![pdu],
                "the checkbox must take the PDU out of generation"
            );
        });

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.regenerate(window, cx));
            window.render_frame(cx);
        })
        .expect("regenerate with the PDU excluded");

        let (skipped, reason) = view.read_with(cx, |view, _| {
            let report = view.project.generation.clone().expect("a report");
            let skipped = report.count(model::ReportKind::Skipped);
            let reason = report
                .lines
                .iter()
                .find(|line| line.reason.contains(&label))
                .map(|line| line.reason.clone());
            (skipped, reason)
        });
        assert!(
            skipped >= dropped,
            "{dropped} signals sat on that PDU, the report dropped {skipped}"
        );
        assert!(
            reason.is_some(),
            "the report must name the excluded PDU {label}"
        );
    }

    /// The chips above a report table split it by level, and every row sits at
    /// exactly one of them.
    #[gpui_kit::test]
    fn the_report_chips_split_the_table_by_level(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("generate the model");

        let all = view.read_with(cx, |view, app| view.report.read(app).delegate().cells.len());
        let mut totals = 0;
        for (id, severity) in [
            ("report-errors", Severity::Error),
            ("report-warnings", Severity::Warning),
            ("report-info", Severity::Info),
        ] {
            cx.update_window(handle.into(), |_, window, cx| {
                window.click(id, cx);
                window.render_frame(cx);
            })
            .expect("click a level chip");
            let (filter, shown, wanted) = view.read_with(cx, |view, app| {
                let report = view.project.generation.clone().expect("a report");
                (
                    view.report_filter,
                    view.report.read(app).delegate().cells.len(),
                    report
                        .lines
                        .iter()
                        .filter(|line| line.severity() == severity)
                        .count(),
                )
            });
            assert_eq!(filter, Some(severity), "{id} must register as pressed");
            assert_eq!(shown, wanted, "{id} must list exactly its own lines");
            totals += shown;
        }
        assert!(totals > 0, "the sample report has no rows at all");
        assert_eq!(
            totals, all,
            "the three levels must cover the report without double-counting a row"
        );

        cx.update_window(handle.into(), |_, window, cx| {
            window.click("report-all", cx);
            window.render_frame(cx);
        })
        .expect("click the All chip");
        view.read_with(cx, |view, app| {
            assert_eq!(
                view.report.read(app).delegate().cells.len(),
                all,
                "All brings every row back"
            );
        });
    }

    /// A report row whose fix needs no judgement carries a button, and one click
    /// runs the same command the object table offers.
    #[gpui_kit::test]
    fn a_report_row_applies_its_own_fix(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("generate the model");

        // The guessed types sit below the per-signal rows, so narrow to the
        // warnings first: the virtualised table only paints what it shows.
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("report-warnings", cx);
            window.render_frame(cx);
        })
        .expect("narrow the report to its warnings");

        let (row, apply_column, name) = view
            .read_with(cx, |view, app| {
                let report = view.project.generation.clone();
                let report = report.as_ref()?;
                let shown: Vec<&model::ReportLine> = report
                    .lines
                    .iter()
                    .filter(|line| line.severity() == Severity::Warning)
                    .collect();
                let ix = shown
                    .iter()
                    .position(|line| line.code == "RXA-2211" && line.fix.is_some())?;
                let key = shown[ix].object?;
                let state = view.report.read(app);
                let delegate = state.delegate();
                let apply_column = delegate
                    .columns
                    .iter()
                    .position(|column| column.name.as_ref() == "Apply")?;
                assert_eq!(
                    delegate.cells[ix][apply_column].text(),
                    "Confirm",
                    "the row about {} must carry the button it names",
                    shown[ix].subject
                );
                Some((
                    ix,
                    apply_column,
                    view.project
                        .model
                        .data_type(key.id)
                        .expect("the row's type")
                        .name
                        .clone(),
                ))
            })
            .expect("the sample report offers a Confirm button");

        let (before_warnings, before_infos, before_problems) = report_levels(&view, cx);

        // A row's fix is only worth naming if the button is somewhere to press it,
        // inside the window the operator has: the test window is 1440 x 900.
        let box_bounds = cx
            .update_window(handle.into(), |_, window, cx| {
                window.render_frame(cx);
                window
                    .try_find(gpui_kit::ElementId::Name(
                        format!("generation-fix-{row}-{apply_column}").into(),
                    ))
                    .map(|found| found.bounds())
            })
            .expect("measure the fix button");
        let box_bounds = box_bounds.expect("the Confirm button is painted");
        assert!(
            box_bounds.size.width.as_f32() >= 40.0 && box_bounds.size.height.as_f32() >= 16.0,
            "the button must be big enough to hit, got {} x {}",
            box_bounds.size.width.as_f32(),
            box_bounds.size.height.as_f32()
        );
        assert!(
            box_bounds.origin.x + box_bounds.size.width <= px(1440.)
                && box_bounds.origin.y + box_bounds.size.height <= px(900.),
            "the button must be inside the window, got x {} wide {} of 1440, y {} tall {} of 900",
            box_bounds.origin.x.as_f32(),
            box_bounds.size.width.as_f32(),
            box_bounds.origin.y.as_f32(),
            box_bounds.size.height.as_f32(),
        );

        cx.update_window(handle.into(), |_, window, cx| {
            window.click(format!("generation-fix-{row}-{apply_column}"), cx);
            window.render_frame(cx);
        })
        .expect("apply the fix from the report row");

        view.read_with(cx, |view, _| {
            assert!(
                view.project.confirmed_types.contains(&name),
                "{name} must be confirmed by the click"
            );
            assert_eq!(
                view.project.confirmed_types.len(),
                1,
                "one click confirms the one type the row named, not the whole batch: {:?}",
                view.project.confirmed_types
            );
            assert!(
                view.project
                    .model
                    .types
                    .iter()
                    .find(|data_type| data_type.name == name)
                    .is_some_and(|data_type| !data_type.needs_review),
                "{name} must no longer be flagged on the model behind the table"
            );
            let report = view.project.generation.clone().expect("a fresh report");
            let still_asked = report
                .lines
                .iter()
                .filter(|line| line.code == "RXA-2211")
                .count();
            assert!(
                report
                    .lines
                    .iter()
                    .any(|line| line.code == "RXA-2209" && line.subject.contains(&name)),
                "the row must answer itself instead of going quiet"
            );
            assert!(
                still_asked > 0,
                "confirming one type may not answer the types that were not clicked"
            );
        });

        // The counts the operator reads are the point of pressing the button.
        let (warnings, infos, problems) = report_levels(&view, cx);
        assert_eq!(
            warnings,
            before_warnings - 1,
            "pressing Confirm must take exactly one warning away, got {warnings} from {before_warnings}"
        );
        assert_eq!(
            infos,
            before_infos + 1,
            "the answered row must stay readable as info, not vanish"
        );
        assert_eq!(
            problems,
            before_problems - 1,
            "the answered row must leave Problems too, not only the report"
        );
    }

    /// The other button: the row saying a hand edit was kept can write the element
    /// back, and the row retires with it.
    #[gpui_kit::test]
    fn a_report_row_reset_writes_the_hand_edit_back(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("generate the model");

        let edited = view.update(cx, |view, _| {
            let index = view
                .project
                .model
                .elements
                .iter()
                .position(|element| element.source_signal.is_some())
                .expect("the sample generates elements");
            view.project.model.elements[index].name = "OperatorChosenName".into();
            view.project.model.elements[index].status = model::GenStatus::Modified;
            view.project.model.elements[index].id
        });
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.regenerate(window, cx));
            window.render_frame(cx);
        })
        .expect("report the hand edit");

        let before = report_levels(&view, cx);
        let (row, apply_column) = view
            .read_with(cx, |view, app| {
                let report = view.project.generation.clone();
                let report = report.as_ref()?;
                let rows = report
                    .lines
                    .iter()
                    .enumerate()
                    .filter(|(_, line)| line.code == "RXA-2205")
                    .map(|(ix, _)| ix)
                    .collect::<Vec<_>>();
                assert_eq!(
                    rows.len(),
                    1,
                    "the hand edit must produce exactly one Reset row, got {rows:?}"
                );
                assert_eq!(
                    report.lines[rows[0]].severity(),
                    Severity::Info,
                    "a kept hand edit is a record of what generation did, not a warning"
                );
                let state = view.report.read(app);
                let delegate = state.delegate();
                let apply_column = delegate
                    .columns
                    .iter()
                    .position(|column| column.name.as_ref() == "Apply")?;
                assert_eq!(
                    delegate.cells[rows[0]][apply_column].text(),
                    "Reset",
                    "the row about a hand edit must carry the reset button"
                );
                Some((rows[0], apply_column))
            })
            .expect("the report offers a Reset button");

        // The table only paints the rows that fit, so bring this one on screen the
        // same way the review walk does before clicking it.
        let report = view.read_with(cx, |view, _| view.report.clone());
        cx.update_window(handle.into(), |_, window, cx| {
            report.update(cx, |state, cx| state.scroll_to_row(row, cx));
            window.render_frame(cx);
        })
        .expect("scroll the Reset row into view");

        cx.update_window(handle.into(), |_, window, cx| {
            window.click(format!("generation-fix-{row}-{apply_column}"), cx);
            window.render_frame(cx);
        })
        .expect("press Reset in the report row");

        view.read_with(cx, |view, _| {
            let element = view.project.model.element(edited).expect("the element");
            assert_ne!(
                element.name, "OperatorChosenName",
                "the hand name must be written back to what the rules produce"
            );
            assert_eq!(
                element.status,
                model::GenStatus::Generated,
                "the element must read as generated again, not as a hand edit"
            );
            let report = view.project.generation.clone().expect("a fresh report");
            assert!(
                !report.lines.iter().any(|line| line.code == "RXA-2205"),
                "the row about that hand edit must be gone from the report"
            );
        });
        let after = report_levels(&view, cx);
        assert_eq!(
            after.1,
            before.1 - 1,
            "pressing Reset must retire exactly the row it answered, got {} info from {}",
            after.1,
            before.1
        );
        assert_eq!(
            after.0, before.0,
            "a kept hand edit was never a warning, so resetting it must not move that count"
        );
    }

    /// The same button has to be where the problem is listed, not only in the
    /// report: the status bar and the page dots send the operator to `Problems`.
    #[gpui_kit::test]
    fn a_problem_row_confirms_its_type(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("generate the model");

        cx.update_window(handle.into(), |_, window, cx| {
            window.within("panel-tabs").click(0usize, cx);
            window.render_frame(cx);
        })
        .expect("show the Problems tab");

        let (row, apply_column) = view
            .read_with(cx, |view, app| {
                let state = view.problems.read(app);
                let delegate = state.delegate();
                let apply_column = delegate
                    .columns
                    .iter()
                    .position(|column| column.name.as_ref() == "Apply")?;
                let code_column = delegate
                    .columns
                    .iter()
                    .position(|column| column.name.as_ref() == "Code")?;
                let row = delegate
                    .cells
                    .iter()
                    .position(|cells| cells[code_column].text() == "RXA-2211")?;
                assert_eq!(
                    delegate.cells[row][apply_column].text(),
                    "Confirm",
                    "the problem row for an unconfirmed type must carry the button"
                );
                Some((row, apply_column))
            })
            .expect("the Problems list names the unconfirmed type");

        let problems = view.read_with(cx, |view, _| view.problems.clone());
        cx.update_window(handle.into(), |_, window, cx| {
            problems.update(cx, |state, cx| state.scroll_to_row(row, cx));
            window.render_frame(cx);
        })
        .expect("scroll the problem row into view");

        cx.update_window(handle.into(), |_, window, cx| {
            window.click(format!("problems-fix-{row}-{apply_column}"), cx);
            window.render_frame(cx);
        })
        .expect("confirm the type from its problem row");

        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project.confirmed_types.len(),
                1,
                "one row answers one type: {:?}",
                view.project.confirmed_types
            );
            let answered = view
                .project
                .model
                .types
                .iter()
                .find(|data_type| data_type.name == view.project.confirmed_types[0])
                .expect("the confirmed type");
            let asked = view
                .project
                .diagnostics
                .iter()
                .filter(|entry| {
                    entry.code == "RXA-2211"
                        && entry.object == Some(Key::new(Kind::DataType, answered.id))
                })
                .count();
            assert_eq!(
                asked, 0,
                "{} must be gone from the problem list once answered",
                answered.name
            );
            let still_asked = view
                .project
                .diagnostics
                .iter()
                .filter(|entry| entry.code == "RXA-2211")
                .count();
            assert!(
                still_asked > 0,
                "one click answers one type, so the others must still be listed"
            );
        });
    }

    #[gpui_kit::test]
    fn a_model_change_rebuilds_the_page_shown_next(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.load_sample(None, window, cx));
            window.render_frame(cx);
        })
        .expect("load the sample model");
        let before = rebuilds(&view, Page::Signals, cx);

        // Generating replaces the model, so the Signals mapping column is stale.
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.regenerate(window, cx);
                this.show_page(Page::Signals, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("regenerate and reopen Signals");
        assert!(
            rebuilds(&view, Page::Signals, cx) > before,
            "showing Signals again after generating must rebuild its cells"
        );
    }

    /// A/B harness for the repaint cost: prints milliseconds for 200 repaints of
    /// an unchanged Signals page together with how many times the cells were
    /// rebuilt. Run with `cargo test --release -- --nocapture repaint_cost`.
    #[gpui_kit::test]
    fn repaint_cost_of_an_unchanged_page(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::DataElements, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("load and generate the sample model");
        let built = rebuilds(&view, Page::Signals, cx);
        // The inspector is the part that rebuilds rows from the model, so it has to
        // have something selected to be worth counting.
        view.update(cx, |view, _| {
            view.selected = Some(Key::new(
                Kind::DataElement,
                view.project.model.elements[0].id,
            ));
        });
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
        })
        .expect("select a data element");
        let rows = view.read_with(cx, |view, _| view.inspector_builds);
        assert!(
            rows > 0,
            "the first paint of the inspector must build its rows"
        );

        let start = std::time::Instant::now();
        for _ in 0..200 {
            repaint(cx, handle.into());
        }
        let elapsed = start.elapsed();
        let after = view.read_with(cx, |view, _| view.inspector_builds);
        println!(
            "repaint_cost: 200 frames in {:.1} ms ({:.3} ms/frame), cell rebuilds: {} → {}",
            elapsed.as_secs_f64() * 1000.0,
            elapsed.as_secs_f64() * 1000.0 / 200.0,
            built,
            rebuilds(&view, Page::Signals, cx)
        );
        assert_eq!(
            after, rows,
            "a repaint of an unchanged model must not rebuild the inspector rows"
        );

        // …and a real change must refresh them.
        view.update(cx, |view, _| {
            view.project.touch();
        });
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
        })
        .expect("repaint after a model change");
        assert_eq!(
            view.read_with(cx, |view, _| view.inspector_builds),
            rows + 1,
            "the inspector must follow the model, not the last cached object"
        );
    }

    /// The page row counts what waits on a page: an error outranks a warning on
    /// the same page, and nothing is listed for a page with no problems.
    #[test]
    fn the_page_row_names_the_severity_it_counted() {
        let mut project = mock::sample(None);
        project.rules.interface_prefix = "If_".into();
        model::apply_generation(&mut project);
        let attention = page_attention(&object_tones(&project));
        assert!(
            !attention.is_empty(),
            "the sample leaves something to look at"
        );
        for (page, (errors, warnings)) in &attention {
            assert!(
                *errors + *warnings > 0,
                "{page:?} is listed with nothing to see"
            );
            let (note, tone) = attention_note(Some((*errors, *warnings)));
            if *errors > 0 {
                assert_eq!(tone, Some(style::Tone::Danger), "{page:?} holds an error");
                assert!(
                    note.contains("error") && !note.contains("warning"),
                    "a page with an error counts errors, not warnings: {note}"
                );
            } else {
                assert_eq!(tone, Some(style::Tone::Warning));
                assert!(
                    note.contains("warning"),
                    "a page with only warnings counts them: {note}"
                );
            }
        }
    }

    /// Renaming an element by hand is a fact about that row, not a problem the
    /// page row should count - but the object keeps its mark in the search list.
    #[test]
    fn a_hand_edit_alone_adds_nothing_to_the_page_row() {
        let mut project = mock::sample(None);
        model::apply_generation(&mut project);
        let before = page_attention(&object_tones(&project));
        let clean = project
            .model
            .elements
            .iter()
            .find(|element| {
                !project.diagnostics.iter().any(|diagnostic| {
                    diagnostic.object == Some(Key::new(Kind::DataElement, element.id))
                        && diagnostic.severity != Severity::Info
                })
            })
            .expect("a generated element nothing complains about");
        let key = Key::new(Kind::DataElement, clean.id);
        let mut edited = project.clone();
        for element in &mut edited.model.elements {
            if element.id == clean.id {
                element.status = GenStatus::Modified;
            }
        }
        let tones = object_tones(&edited);
        assert_eq!(
            page_attention(&tones).get(&Page::DataElements).copied(),
            before.get(&Page::DataElements).copied(),
            "a hand edit must not change what the page row counts"
        );
        assert!(
            tones.contains_key(&key),
            "the hand-edited row is still marked where the operator searches for it"
        );
    }

    /// The page list is the only navigation, so a click there has to work on the
    /// very first frame with nothing focused - the state in which the old tab
    /// strip answered nothing.
    #[gpui_kit::test]
    fn a_page_click_switches_pages_before_anything_is_focused(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.show_page(Page::Overview, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("load the sample");
        assert_eq!(
            view.read_with(cx, |view, _| view.page),
            Page::Overview,
            "the overview is where the operator starts"
        );

        cx.update_window(handle.into(), |_, window, cx| {
            window.blur(cx);
            window.render_frame(cx);
            window.click(("nav-page", 5usize), cx);
            window.render_frame(cx);
        })
        .expect("click the Signals row with nothing focused");
        assert_eq!(
            view.read_with(cx, |view, _| view.page),
            Page::Signals,
            "clicking a page row must switch pages before any row has been selected"
        );
    }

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

    /// Shortcuts reach the workbench through the focus path, so the window has
    /// to open with the workbench already holding the focus.
    #[gpui_kit::test]
    fn the_window_opens_with_the_workbench_focused(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        let focused = cx
            .update_window(handle.into(), |_, window, cx| {
                view.read(cx).focus.is_focused(window)
            })
            .expect("ask where the new window put its focus");
        assert!(
            focused,
            "a keystroke must reach the workbench without the operator clicking first"
        );
    }

    /// The editor used to stay on the previously double-clicked row, because
    /// which row was editing had been baked into the cached cells.
    #[gpui_kit::test]
    fn the_inline_editor_follows_the_latest_double_click(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::DataElements, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("generate interfaces and open Data Elements");

        let (first, second) = view.read_with(cx, |view, app| {
            let rows = view.grids[&Page::DataElements]
                .read(app)
                .delegate()
                .rows
                .clone();
            (rows[0].id, rows[1].id)
        });
        let built = rebuilds(&view, Page::DataElements, cx);

        for id in [first, second] {
            cx.update_window(handle.into(), |_, window, cx| {
                view.update(cx, |this, cx| this.start_cell_edit(id, window, cx));
                window.render_frame(cx);
            })
            .expect("double-click a name cell");
        }

        let grid = view.read_with(cx, |view, _| view.grids[&Page::DataElements].clone());
        let row = grid.read_with(cx, |state, _| state.delegate().edited_row());
        assert_eq!(
            row,
            Some(1),
            "the editor must sit on the row double-clicked last, not the one before it"
        );
        assert_eq!(
            rebuilds(&view, Page::DataElements, cx),
            built,
            "starting an edit is a paint-time decision and must not rebuild cells"
        );
    }

    /// Row selection stays single, so a tick box per row is what lets one action
    /// cover several objects. These clicks go through the tick boxes themselves.
    #[gpui_kit::test]
    fn ticking_rows_selects_more_than_one_row_at_a_time(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::DataElements, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("open Data Elements");

        let rows = view.read_with(cx, |view, app| {
            view.grids[&Page::DataElements]
                .read(app)
                .delegate()
                .rows
                .clone()
        });
        let tick = |row: usize| {
            gpui_kit::ElementId::Name(format!("{}-tick-{row}", Page::DataElements.title()).into())
        };
        cx.update_window(handle.into(), |_, window, cx| {
            window.click(tick(0), cx);
            window.render_frame(cx);
            window.click(tick(2), cx);
            window.render_frame(cx);
            window.click(tick(0), cx);
            window.render_frame(cx);
        })
        .expect("tick two rows, then untick the first");

        view.read_with(cx, |view, app| {
            let checked = grid::checked_keys(view.grids[&Page::DataElements].read(app));
            assert_eq!(
                checked,
                vec![rows[2]],
                "unticking one row must leave the other tick: {checked:?}"
            );
        });
    }

    #[gpui_kit::test]
    fn copying_ticked_rows_leaves_the_other_rows_out(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::DataElements, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("open Data Elements");

        let tick = |row: usize| {
            gpui_kit::ElementId::Name(format!("{}-tick-{row}", Page::DataElements.title()).into())
        };
        let names = view.read_with(cx, |view, app| {
            view.grids[&Page::DataElements]
                .read(app)
                .delegate()
                .rows
                .iter()
                .take(4)
                .filter_map(|key| view.project.model.element(key.id).map(|e| e.name.clone()))
                .collect::<Vec<String>>()
        });
        cx.update_window(handle.into(), |_, window, cx| {
            window.click(tick(0), cx);
            window.render_frame(cx);
            window.click(tick(1), cx);
            window.render_frame(cx);
            window.click("batch-copy", cx);
            window.render_frame(cx);
        })
        .expect("tick two rows and copy them");

        let copied = view.read_with(cx, |_, app| {
            app.read_from_clipboard()
                .expect("the ticked rows must reach the clipboard")
                .text()
                .expect("the clipboard holds text")
        });
        assert!(
            copied.starts_with("Name\t"),
            "the copy must carry the column titles: {copied}"
        );
        assert_eq!(
            copied.lines().count(),
            3,
            "only the two ticked rows may be copied: {copied}"
        );
        assert!(
            copied.contains(&names[0]) && copied.contains(&names[1]),
            "the two ticked names must be there: {copied}"
        );
        assert!(
            !copied.contains(&names[2]),
            "an unticked row must not be copied: {copied}"
        );
    }

    #[gpui_kit::test]
    fn setting_a_data_type_writes_every_ticked_element(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::DataElements, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("open Data Elements");

        let tick = |row: usize| {
            gpui_kit::ElementId::Name(format!("{}-tick-{row}", Page::DataElements.title()).into())
        };
        cx.update_window(handle.into(), |_, window, cx| {
            window.click(tick(0), cx);
            window.render_frame(cx);
            window.click(tick(1), cx);
            window.render_frame(cx);
        })
        .expect("tick two data elements");

        let (keys, before, wanted) = view.read_with(cx, |view, app| {
            let keys = grid::checked_keys(view.grids[&Page::DataElements].read(app));
            let before: Vec<Option<u32>> = keys
                .iter()
                .filter_map(|key| view.project.model.element(key.id))
                .map(|element| element.data_type)
                .collect();
            let pick = view
                .project
                .model
                .types
                .iter()
                .find(|data_type| !before.contains(&Some(data_type.id)))
                .expect("a type neither element already uses")
                .id;
            (keys, before, pick)
        });
        assert_eq!(keys.len(), 2, "both ticks must still stand");

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.assign_type_dialog(Page::DataElements, window, cx);
            });
            window.render_frame(cx);
            window.render_frame(cx);
            window.click(
                gpui_kit::ElementId::Name(format!("type-{wanted}").into()),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("pick one type for both rows");

        let after = view.read_with(cx, |view, _| {
            keys.iter()
                .filter_map(|key| view.project.model.element(key.id))
                .map(|element| (element.data_type, element.status))
                .collect::<Vec<(Option<u32>, model::GenStatus)>>()
        });
        for (data_type, status) in &after {
            assert_eq!(*data_type, Some(wanted), "both rows must take the type");
            assert_eq!(
                *status,
                model::GenStatus::Modified,
                "a type set by hand must read as Modified, not Generated"
            );
        }

        cx.update_window(handle.into(), |_, window, cx| {
            window.dispatch_action(Box::new(Undo), cx);
            window.render_frame(cx);
        })
        .expect("undo the batch write");

        let undone = view.read_with(cx, |view, _| {
            keys.iter()
                .filter_map(|key| view.project.model.element(key.id))
                .map(|element| element.data_type)
                .collect::<Vec<Option<u32>>>()
        });
        assert_eq!(
            undone, before,
            "one undo must roll back the whole batch, not one row"
        );
    }

    /// The batch dialog has to say what each choice really changes, and name the
    /// hand-picked types it is about to replace.
    #[gpui_kit::test]
    fn the_batch_type_list_says_what_each_choice_changes(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::DataElements, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("open Data Elements");

        let keys: Vec<Key> = view.read_with(cx, |view, _| {
            view.project
                .model
                .elements
                .iter()
                .take(3)
                .map(|element| Key::new(Kind::DataElement, element.id))
                .collect()
        });
        let (labels, hand) = view.read_with(cx, |view, _| {
            (view.type_choices(&keys), view.hand_set_types(&keys))
        });
        assert_eq!(hand, 0, "a fresh generation has no hand-picked types");
        assert!(
            labels.iter().all(|(_, label)| label.contains("changes")),
            "every choice must state its effect: {labels:?}"
        );

        // Pick one type by hand, then ask again.
        let chosen = view.read_with(cx, |view, _| {
            let first = view.project.model.elements[0].data_type.expect("a type");
            view.project
                .model
                .types
                .iter()
                .find(|data_type| data_type.id != first)
                .expect("another type")
                .id
        });
        view.update(cx, |view, _| {
            let element = view.project.model.element_mut(keys[0].id).expect("element");
            element.data_type = Some(chosen);
            element.status = model::GenStatus::Modified;
            view.project.touch();
        });

        let (labels, hand, current) = view.read_with(cx, |view, _| {
            let current: Vec<Option<u32>> = keys
                .iter()
                .filter_map(|key| view.project.model.element(key.id))
                .map(|element| element.data_type)
                .collect();
            (
                view.type_choices(&keys),
                view.hand_set_types(&keys),
                current,
            )
        });
        assert_eq!(hand, 1, "one element now carries a hand-picked type");
        assert_eq!(current.len(), keys.len(), "the sample rows must resolve");
        for (id, label) in &labels {
            let expected = current.iter().filter(|at| **at != Some(*id)).count();
            assert!(
                label.contains(&format!("changes {expected}"))
                    || (expected == 0 && label.contains("already set on all of them")),
                "{label} must state that it changes {expected} of {}",
                current.len()
            );
        }
    }

    /// §4.3: with nothing loaded the main actions are disabled, and the ones still
    /// reachable have to say why they did nothing rather than report a success the
    /// project cannot support.
    #[gpui_kit::test]
    fn an_empty_project_answers_with_a_reason_not_a_fake_success(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.regenerate(window, cx);
                this.validate(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("run the main actions with nothing loaded");

        view.read_with(cx, |view, _| {
            assert!(view.project.is_empty(), "an empty project must stay empty");
            assert!(
                view.project.model.elements.is_empty() && view.project.generation.is_none(),
                "no report may be written for a matrix that was never read"
            );
            let logs: Vec<String> = view
                .project
                .logs
                .iter()
                .map(|line| line.text.clone())
                .collect();
            assert!(
                logs.iter()
                    .any(|line| line.contains("Nothing to generate from")),
                "the attempt must be explained in the log: {logs:?}"
            );
            assert!(
                logs.iter()
                    .any(|line| line.contains("Nothing to validate yet")),
                "validation must say the same: {logs:?}"
            );
            assert!(
                !logs.iter().any(|line| line.contains("Validation finished")),
                "an empty model must not be reported as validated: {logs:?}"
            );
        });
    }

    /// The chips are the column filter: they list the states the page holds with
    /// their counts, and picking one leaves only those rows on screen.
    #[gpui_kit::test]
    fn a_state_chip_narrows_the_grid_to_the_rows_that_need_looking_at(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::Signals, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("open Signals");

        let (all, choices) = view.read_with(cx, |view, app| {
            let grid = view.grids[&Page::Signals].read(app).delegate();
            (grid.rows.len(), grid.status_choices.clone())
        });
        assert!(
            choices.iter().any(|(label, _)| label == "Unmapped"),
            "the sample leaves signals unmapped: {choices:?}"
        );
        assert_eq!(
            choices.iter().map(|(_, count)| count).sum::<usize>(),
            all,
            "the chips must account for every row on the page"
        );
        let unmapped = choices
            .iter()
            .find(|(label, _)| label == "Unmapped")
            .expect("Unmapped")
            .1;

        let chip = |label: &str| {
            gpui_kit::ElementId::Name(format!("chip-{}-{label}", Page::Signals.title()).into())
        };
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click(chip("Unmapped"), cx);
            window.render_frame(cx);
        })
        .expect("click the Unmapped chip");

        let shown = view.read_with(cx, |view, app| {
            let grid = view.grids[&Page::Signals].read(app).delegate();
            (
                grid.rows.len(),
                grid.filter.clone(),
                grid.status_choices.len(),
            )
        });
        assert_eq!(shown.0, unmapped, "only the unmapped rows may stay");
        assert_eq!(shown.1.as_deref(), Some("Unmapped"));
        assert_eq!(
            shown.2,
            choices.len(),
            "the chips must keep offering the states the page holds"
        );

        cx.update_window(handle.into(), |_, window, cx| {
            window.click(chip("all"), cx);
            window.render_frame(cx);
        })
        .expect("clear the chip");

        let back = view.read_with(cx, |view, app| {
            let grid = view.grids[&Page::Signals].read(app).delegate();
            (grid.rows.len(), grid.filter.clone())
        });
        assert_eq!(back.0, all, "All must give the whole page back");
        assert_eq!(back.1, None);
    }

    /// The chip, the sort and a dragged width are the operator's arrangement of the
    /// table. Saving and reopening must give that arrangement back.
    #[gpui_kit::test]
    fn the_layout_on_screen_is_the_layout_that_comes_back(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::Signals, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("open Signals");

        let grid = view.read_with(cx, |view, _| view.grids[&Page::Signals].clone());
        let file = std::env::temp_dir().join("roxy-layout-test.roxyproj");
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click(
                gpui_kit::ElementId::Name(
                    format!("chip-{}-Unmapped", Page::Signals.title()).into(),
                ),
                cx,
            );
            window.render_frame(cx);
            view.update(cx, |this, cx| {
                let count = this.grids[&Page::Signals].read(cx).delegate().columns.len();
                grid::note_widths(&grid, &vec![gpui_kit::px(211.); count], cx);
                this.project.path = Some(file.clone());
                this.save_project(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("filter, drag a width and save");

        let loaded = project_file::load(&file).expect("reopen the project file");
        let recorded = loaded
            .layout
            .iter()
            .find(|layout| layout.page == Page::Signals.title())
            .expect("the Signals layout");
        assert_eq!(recorded.filter.as_deref(), Some("Unmapped"), "{recorded:?}");
        assert!(
            recorded.widths.iter().any(|(_, width)| *width == 211.),
            "the dragged width must be saved: {:?}",
            recorded.widths
        );

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.project = loaded.clone();
                this.apply_layouts(cx);
            });
            window.render_frame(cx);
        })
        .expect("apply the saved layout");

        let back = view.read_with(cx, |view, app| {
            let grid = view.grids[&Page::Signals].read(app).delegate();
            (
                grid.filter.clone(),
                grid.rows.len(),
                grid.columns
                    .iter()
                    .any(|column| column.width.as_f32() == 211.),
            )
        });
        assert_eq!(back.0.as_deref(), Some("Unmapped"));
        assert!(back.2, "the dragged width must come back");
        let choices = view.read_with(cx, |view, app| {
            view.grids[&Page::Signals]
                .read(app)
                .delegate()
                .status_choices
                .clone()
        });
        assert_eq!(
            back.1,
            choices
                .iter()
                .find(|(label, _)| label == "Unmapped")
                .expect("Unmapped")
                .1,
            "the reopened chip must narrow the page to the same rows"
        );
    }

    /// `Preferences` is the way back from a saved table layout: it lists what the
    /// project remembers and clears it one table at a time.
    #[gpui_kit::test]
    fn preferences_clears_a_saved_table_layout(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::Signals, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("open Signals");

        let all = view.read_with(cx, |view, app| {
            view.grids[&Page::Signals].read(app).delegate().rows.len()
        });
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click(
                gpui_kit::ElementId::Name(
                    format!("chip-{}-Unmapped", Page::Signals.title()).into(),
                ),
                cx,
            );
            window.render_frame(cx);
            view.update(cx, |this, cx| this.sync_layout(cx));
        })
        .expect("filter the Signals table");

        let remembered = view.read_with(cx, |view, _| {
            view.project.layout.iter().any(|layout| {
                layout.page == Page::Signals.title() && layout.filter.as_deref() == Some("Unmapped")
            })
        });
        assert!(
            remembered,
            "the chip must be remembered before it can be cleared"
        );

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.action_preferences(&Preferences, window, cx);
            });
            for _ in 0..3 {
                window.render_frame(cx);
            }
            window.click(
                gpui_kit::ElementId::Name(format!("pref-clear-{}", Page::Signals.title()).into()),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("open preferences and clear the Signals layout");

        let back = view.read_with(cx, |view, app| {
            let grid = view.grids[&Page::Signals].read(app).delegate();
            (grid.filter.clone(), grid.rows.len())
        });
        assert_eq!(back.0, None, "the state chip must be off again");
        assert_eq!(back.1, all, "every row must be back on the table");
        assert!(
            view.read_with(cx, |view, _| view
                .project
                .layout
                .iter()
                .all(|layout| layout.page != Page::Signals.title())),
            "a cleared table must not be remembered any more"
        );
    }

    /// Unticking the last ECU used to fall back to "no ECU ticked", which the export
    /// reads as *every* ECU — the scope widened when the operator narrowed it.
    #[gpui_kit::test]
    fn unticking_the_last_ecu_does_not_widen_the_export(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.load_sample(None, window, cx));
            window.render_frame(cx);
        })
        .expect("load the sample");

        let ecus: Vec<u32> = view.read_with(cx, |view, _| {
            view.project.comm.ecus.iter().map(|ecu| ecu.id).collect()
        });
        assert!(ecus.len() > 2, "the sample must carry several ECUs");
        let all_text = view.read_with(cx, |view, _| crate::panels::export_scope(&view.project));
        assert!(
            all_text.starts_with("Exporting all "),
            "nothing ticked off means every ECU, and it must say so: {all_text}"
        );

        let last = ecus[ecus.len() - 1];
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                for id in ecus.iter().take(ecus.len() - 1) {
                    this.set_export_ecu(*id, false, window, cx);
                }
            });
            window.render_frame(cx);
        })
        .expect("narrow the export to one ECU");

        let one = view.read_with(cx, |view, _| view.project.export_ecus.clone());
        assert_eq!(one, vec![last], "only the last ECU may stay: {one:?}");
        let scope = view.read_with(cx, |view, _| crate::panels::export_scope(&view.project));
        assert!(scope.starts_with("Exporting 1 of "), "{scope}");

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.set_export_ecu(last, false, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("try to untick the last ECU");

        let after = view.read_with(cx, |view, _| {
            (
                view.project.export_ecus.clone(),
                crate::panels::export_scope(&view.project),
            )
        });
        assert_eq!(
            after.0, one,
            "unticking the last ECU must not fall back to every ECU"
        );
        assert!(
            after.1.starts_with("Exporting 1 of "),
            "the scope line must still name one ECU: {}",
            after.1
        );
    }

    /// The `Kept` line tells the operator to reset a hand edit, so the command has
    /// to be reachable from that row and step back as one undo.
    #[gpui_kit::test]
    fn resetting_a_row_rejoins_the_rules_in_one_undo(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
                this.show_page(Page::DataElements, window, cx);
            });
            window.render_frame(cx);
        })
        .expect("open Data Elements");

        let (id, rule_name) = view.read_with(cx, |view, _| {
            (
                view.project.model.elements[0].id,
                view.project.model.elements[0].name.clone(),
            )
        });
        view.update(cx, |view, _| {
            let element = view.project.model.element_mut(id).expect("element");
            element.name = "OperatorChosenName".into();
            element.status = model::GenStatus::Modified;
            view.project.dirty = true;
            view.project.touch();
        });
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
        })
        .expect("repaint after the hand edit");

        let offered = view.read_with(cx, |view, app| {
            view.grids[&Page::DataElements]
                .read(app)
                .delegate()
                .hand_edited
                .contains(&id)
        });
        assert!(offered, "the hand-edited row must offer the reset");

        cx.update_window(handle.into(), |_, window, cx| {
            window.dispatch_action(Box::new(ResetElement { id }), cx);
            window.render_frame(cx);
        })
        .expect("reset the row to the rules");

        view.read_with(cx, |view, _| {
            let element = view.project.model.element(id).expect("element");
            assert_eq!(element.name, rule_name, "the rule's name must come back");
            assert_eq!(element.status, model::GenStatus::Generated);
        });

        cx.update_window(handle.into(), |_, window, cx| {
            window.dispatch_action(Box::new(Undo), cx);
            window.render_frame(cx);
        })
        .expect("undo the reset");

        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project.model.element(id).expect("element").name,
                "OperatorChosenName",
                "undo must give the hand edit back"
            );
        });
    }

    /// The report head carries the batch decision: one click confirms every type
    /// the rules only guessed, through a dialog that says what it changes.
    #[gpui_kit::test]
    fn the_report_head_confirms_every_flagged_type_in_one_go(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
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
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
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
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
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
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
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
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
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
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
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
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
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
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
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

    /// The page-list mark for an object comes from the diagnostics that name it,
    /// and only from those: an Info note must not look like a problem.
    #[test]
    fn object_tones_carry_the_worst_severity_and_ignore_info() {
        let mut project = mock::sample(None);
        let clean = (0..project.comm.signals.len() as u32)
            .map(|id| Key::new(Kind::Signal, id))
            .find(|key| {
                !project
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.object == Some(*key))
            })
            .expect("a signal nothing complains about");
        assert_eq!(object_tones(&project).get(&clean), None);

        project.diagnostics.push(
            model::Diagnostic::new(Severity::Info, "TEST", "note", Phase::Generation).object(clean),
        );
        assert_eq!(
            object_tones(&project).get(&clean),
            None,
            "an info note is not a warning"
        );

        project.diagnostics.push(
            model::Diagnostic::new(Severity::Warning, "TEST", "note", Phase::Generation)
                .object(clean),
        );
        assert_eq!(
            object_tones(&project).get(&clean),
            Some(&style::Tone::Warning)
        );

        project.diagnostics.push(
            model::Diagnostic::new(Severity::Error, "TEST", "note", Phase::Generation)
                .object(clean),
        );
        assert_eq!(
            object_tones(&project).get(&clean),
            Some(&style::Tone::Danger),
            "an error outranks the warning on the same object"
        );
    }

    /// After a real generation the marks must land on the objects the report
    /// asked about, whatever kind they are.
    #[test]
    fn generating_the_sample_marks_the_objects_it_flagged() {
        let mut project = mock::sample(None);
        project.rules.interface_prefix = "If_".into();
        // One interface per sending ECU is what puts the sample's two door signals
        // in the same interface, so there is an error to mark.
        project.rules.grouping = model::Grouping::PerSendingEcu;
        model::apply_generation(&mut project);
        let marks = object_tones(&project);
        assert!(
            marks.values().any(|tone| *tone == style::Tone::Danger),
            "the sample's duplicate name must be marked as an error"
        );
        let flagged = project
            .model
            .types
            .iter()
            .find(|data_type| data_type.needs_review)
            .expect("the sample leaves a type unconfirmed");
        assert_eq!(
            marks.get(&Key::new(Kind::DataType, flagged.id)),
            Some(&style::Tone::Warning),
            "an unconfirmed data type must be marked in the page list"
        );
        let skipped = project
            .comm
            .signals
            .iter()
            .find(|signal| {
                project.diagnostics.iter().any(|diagnostic| {
                    diagnostic.code == "RXA-2201"
                        && diagnostic.object == Some(Key::new(Kind::Signal, signal.id))
                })
            })
            .expect("the sample skips a duplicate signal");
        assert_eq!(
            marks.get(&Key::new(Kind::Signal, skipped.id)),
            Some(&style::Tone::Warning),
            "a skipped signal must be findable in the page list, not only in the report"
        );
    }

    /// The hand-edit guard asks before replacing the model, and its answer has
    /// to reach the workbench: a dialog is its own node tree, so the button
    /// cannot dispatch an action the way a toolbar item does.
    #[gpui_kit::test]
    fn the_regenerate_confirmation_reaches_the_workbench(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("generate once");

        let name = view.read_with(cx, |view, _| view.project.model.elements[0].name.clone());
        view.update(cx, |view, _| {
            view.project.model.elements[0].name = "HandName".into();
            view.project.model.elements[0].status = GenStatus::Modified;
            view.project.touch();
        });

        cx.update_window(handle.into(), |_, window, cx| {
            window.dispatch_action(Box::new(GenerateInterfaces), cx);
            window.render_frame(cx);
        })
        .expect("ask the guard");
        view.read_with(cx, |view, _| {
            assert!(
                view.project
                    .generation
                    .as_ref()
                    .is_some_and(|report| report.lines.iter().all(|line| line.code != "RXA-2205")),
                "the hand edit is not reported until generation runs again"
            );
        });

        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            window.click("do-generate", cx);
            window.render_frame(cx);
        })
        .expect("confirm the regeneration");

        view.read_with(cx, |view, _| {
            let element = &view.project.model.elements[0];
            assert_eq!(element.name, "HandName", "the hand name must survive");
            let report = view.project.generation.as_ref().expect("a fresh report");
            assert!(
                report
                    .lines
                    .iter()
                    .any(|line| line.code == "RXA-2205" && line.reason.contains(&name)),
                "the confirmation must have run generation, naming {name} as the rule's answer"
            );
        });
    }

    /// A matrix rename is an edit of the source model, so the interfaces must be
    /// rebuilt from it, the project must read as unsaved, and Undo must put the old
    /// name back without a second command.
    #[gpui_kit::test]
    fn a_matrix_rename_reaches_the_interfaces_and_undo_puts_it_back(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate_now(window, cx);
            });
        })
        .expect("the sample");

        let (key, before) = view.read_with(cx, |view, _| {
            let signal = view
                .project
                .comm
                .signals
                .iter()
                .find(|signal| signal.duplicate_of.is_none())
                .expect("the sample has signals");
            (Key::new(Kind::Signal, signal.id), signal.name.clone())
        });
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.apply_rename(key, "RenamedByHand", window, cx);
            });
            window.render_frame(cx);
        })
        .expect("rename the signal");

        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project
                    .comm
                    .signal(key.id)
                    .map(|signal| signal.name.as_str()),
                Some("RenamedByHand"),
                "the matrix object must carry the new name"
            );
            assert!(
                view.project.matrix_edited,
                "the project must know its matrix was edited"
            );
            assert!(view.project.dirty, "the project must read as unsaved");
            assert_eq!(
                view.project.origin_name(key),
                Some(before.as_str()),
                "the name it was read under has to be kept"
            );
            assert!(
                view.project
                    .model
                    .elements
                    .iter()
                    .any(|element| element.name == "RenamedByHand"),
                "the interface model must be rebuilt from the renamed signal"
            );
        });

        // A name another signal already answers to is refused, not applied.
        let taken = view.read_with(cx, |view, _| {
            view.project
                .comm
                .signals
                .iter()
                .find(|signal| signal.id != key.id)
                .map(|signal| signal.name.clone())
                .expect("the sample has more than one signal")
        });
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.apply_rename(key, &taken, window, cx);
            });
        })
        .expect("refuse the taken name");
        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project
                    .comm
                    .signal(key.id)
                    .map(|signal| signal.name.as_str()),
                Some("RenamedByHand"),
                "the refused rename must leave the name alone"
            );
        });

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.step_back(Step::Back, window, cx));
            window.render_frame(cx);
        })
        .expect("undo the rename");
        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project
                    .comm
                    .signal(key.id)
                    .map(|signal| signal.name.as_str()),
                Some(before.as_str()),
                "undo must put the source name back"
            );
            assert!(
                !view.project.matrix_edited,
                "the project is what it was read as again"
            );
        });
    }

    /// Deleting a PDU is a destructive edit of the source model: its signals go with
    /// it, the interface model is rebuilt without them, and Undo brings it all back.
    /// The button the dialog says is the button that runs.
    #[gpui_kit::test]
    fn a_matrix_delete_from_the_dialog_takes_its_signals_and_undo_restores_them(
        cx: &mut TestAppContext,
    ) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate_now(window, cx);
            });
        })
        .expect("the sample");

        let (key, signals, pdus) = view.read_with(cx, |view, _| {
            let pdu = view
                .project
                .comm
                .pdus
                .iter()
                .find(|pdu| !pdu.signals.is_empty())
                .expect("the sample has a PDU with signals");
            (
                Key::new(Kind::Pdu, pdu.id),
                view.project.comm.signals.len(),
                view.project.comm.pdus.len(),
            )
        });
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.show_page(Page::Pdus, window, cx);
                this.selected = Some(key);
                this.refresh_all(window, cx);
            });
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("show the PDU page with the row selected");
        view.read_with(cx, |this, _| {
            assert_eq!(this.page, Page::Pdus, "the PDU page must be the one shown");
            assert_eq!(
                this.selected,
                Some(key),
                "the PDU row must stay selected, or its header command is disabled"
            );
        });
        let header_button = cx
            .update_window(handle.into(), |_, window, _cx| {
                window
                    .try_find(gpui_kit::ElementId::Name("matrix-delete".into()))
                    .map(|found| found.bounds())
            })
            .expect("measure the header command");
        let header_button = header_button.expect("the Delete command is on the page header");
        assert!(
            header_button.size.width.as_f32() >= 40.0,
            "the header command must be a real button, got {:?}",
            header_button.size
        );

        // The harness cannot deliver a click into the page header (it does not route
        // through that subtree), so the dialog is opened the way the command does;
        // the button itself was measured above, and the live path was checked by hand.
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.action_delete_object(&DeleteObject { key }, window, cx);
            });
            window.render_frame(cx);
            window.render_frame(cx);
            window.click("delete-ok", cx);
            window.render_frame(cx);
        })
        .expect("delete the PDU");

        view.read_with(cx, |view, _| {
            assert!(
                view.project.matrix_edited,
                "the confirmed dialog must have run the delete"
            );
            assert!(
                view.project.comm.pdu(key.id).is_none(),
                "the PDU must be gone"
            );
            assert_eq!(view.project.comm.pdus.len(), pdus - 1);
            assert!(
                view.project.comm.signals.len() < signals,
                "its signals go with it"
            );
            assert!(
                view.project
                    .comm
                    .signals
                    .iter()
                    .all(|signal| view.project.comm.pdu(signal.pdu).is_some()),
                "no signal may be left pointing at the deleted PDU"
            );
            assert!(
                view.project.generation.as_ref().is_some_and(|report| report
                    .lines
                    .iter()
                    .any(|line| line.kind == model::ReportKind::Removed)),
                "generation must report the data elements the delete dropped"
            );
        });

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.step_back(Step::Back, window, cx));
            window.render_frame(cx);
        })
        .expect("undo the delete");
        view.read_with(cx, |view, _| {
            assert!(
                view.project.comm.pdu(key.id).is_some(),
                "undo brings the PDU back"
            );
            assert_eq!(
                view.project.comm.signals.len(),
                signals,
                "and every signal it carried"
            );
        });
    }

    /// The form's submit path: an encoding change rewrites the signal and the interface
    /// model is regenerated from it, so the type on the data element follows the bits.
    #[gpui_kit::test]
    fn a_matrix_field_edit_reaches_the_generated_type(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate_now(window, cx);
            });
        })
        .expect("the sample");

        let (key, element) = view.read_with(cx, |view, _| {
            let signal = view
                .project
                .comm
                .signals
                .iter()
                .find(|signal| signal.length > 8 && signal.duplicate_of.is_none())
                .expect("the sample has a signal wider than one byte");
            let element = view
                .project
                .model
                .elements
                .iter()
                .find(|element| element.source_signal == Some(signal.id))
                .map(|element| element.id)
                .expect("its data element");
            (Key::new(Kind::Signal, signal.id), element)
        });
        let length = view.read_with(cx, |view, _| {
            view.project.comm.signal(key.id).unwrap().length
        });

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                let edit = matrix::MatrixEdit {
                    length: Some(8),
                    ..Default::default()
                };
                this.apply_matrix_edit(key, &edit, window, cx)
                    .expect("8 bits fit the same PDU");
            });
            window.render_frame(cx);
        })
        .expect("edit the signal");

        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project.comm.signal(key.id).unwrap().length,
                8,
                "the matrix must carry the new bit length"
            );
            let data_type = view
                .project
                .model
                .element(element)
                .and_then(|element| element.data_type)
                .and_then(|id| view.project.model.data_type(id))
                .expect("the element keeps a type");
            assert_eq!(
                data_type.size_bits, 8,
                "the data element's type must follow the new width"
            );
        });

        // Undo is one step: the old width and the old type come back together.
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| this.step_back(Step::Back, window, cx));
            window.render_frame(cx);
        })
        .expect("undo the edit");
        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project.comm.signal(key.id).unwrap().length,
                length,
                "undo must put the source width back"
            );
        });
    }

    /// The form's create path adds the object, selects it and lets generation see it.
    #[gpui_kit::test]
    fn a_new_matrix_object_is_added_selected_and_generated(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate_now(window, cx);
            });
        })
        .expect("the sample");
        let (pdu, before) = view.read_with(cx, |view, _| {
            let pdu = view
                .project
                .comm
                .pdus
                .iter()
                .find(|pdu| !pdu.signals.is_empty())
                .map(|pdu| pdu.id)
                .expect("a PDU with signals");
            (pdu, view.project.comm.signals.len())
        });

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                let edit = matrix::MatrixEdit {
                    name: Some("BrakeLamp".into()),
                    pdu: Some(pdu),
                    start_bit: Some(0),
                    length: Some(1),
                    ..Default::default()
                };
                this.create_matrix_object(Kind::Signal, &edit, window, cx)
                    .expect("a fresh signal");
            });
            window.render_frame(cx);
        })
        .expect("create the signal");

        view.read_with(cx, |view, _| {
            assert_eq!(view.project.comm.signals.len(), before + 1);
            let key = view.selected.expect("the new signal is selected");
            assert_eq!(key.kind, Kind::Signal);
            assert_eq!(
                matrix::object_name(&view.project.comm, key).as_deref(),
                Some("BrakeLamp"),
                "the selection must be the object that was just made"
            );
            assert!(
                view.project
                    .model
                    .elements
                    .iter()
                    .any(|element| element.source_signal == Some(key.id)),
                "the new signal must reach the interface model"
            );
            assert_eq!(view.page, Page::Signals, "the operator stays on the page");
        });

        // A refused name changes nothing and leaves no undo step behind.
        let steps = view.read_with(cx, |view, _| view.history.can_undo());
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                let edit = matrix::MatrixEdit {
                    name: Some("BrakeLamp".into()),
                    pdu: Some(pdu),
                    ..Default::default()
                };
                assert!(
                    this.create_matrix_object(Kind::Signal, &edit, window, cx)
                        .is_err(),
                    "a second signal called BrakeLamp must be refused"
                );
            });
        })
        .expect("refuse the duplicate");
        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project.comm.signals.len(),
                before + 1,
                "the refused create must not add anything"
            );
            assert_eq!(
                view.history.can_undo(),
                steps,
                "a refused create must not leave an undo step"
            );
        });
    }

    /// The form's Create button adds the object under the name it opened with, selects
    /// it, regenerates, and stays on its page; reopening it and applying the shown
    /// values changes nothing else.
    #[gpui_kit::test]
    fn the_matrix_form_creates_the_object_it_shows(cx: &mut TestAppContext) {
        let (handle, view) = open(cx);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.load_sample(None, window, cx);
                this.regenerate_now(window, cx);
            });
        })
        .expect("the sample");
        let count = view.read_with(cx, |view, _| view.project.comm.signals.len());

        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                this.matrix_form(Kind::Signal, None, window, cx);
            });
            window.render_frame(cx);
            window.render_frame(cx);
            window.click("matrix-form-ok", cx);
            window.render_frame(cx);
        })
        .expect("create the prefilled signal");

        view.read_with(cx, |view, _| {
            assert_eq!(view.project.comm.signals.len(), count + 1);
            let key = view.selected.expect("the new signal is selected");
            assert_eq!(
                matrix::object_name(&view.project.comm, key).as_deref(),
                Some("NewSignal"),
                "the form creates the name it showed"
            );
            assert!(view.project.dirty);
            assert_eq!(view.page, Page::Signals);
            assert!(
                view.project
                    .model
                    .elements
                    .iter()
                    .any(|element| element.source_signal == Some(key.id)),
                "the new signal reaches the interface model"
            );
        });

        // Reopening the object shows its values, and applying them is one undo step.
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |this, cx| {
                let key = this.selected.expect("still selected");
                this.matrix_form(key.kind, Some(key), window, cx);
            });
            window.render_frame(cx);
            window.render_frame(cx);
            window.click("matrix-form-ok", cx);
            window.render_frame(cx);
        })
        .expect("apply the untouched edit");
        view.read_with(cx, |view, _| {
            assert_eq!(
                view.project.comm.signals.len(),
                count + 1,
                "an edit adds nothing"
            );
            assert!(view.history.can_undo(), "the applied form is an undo step");
        });
    }
}
