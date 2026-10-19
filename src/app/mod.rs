//! The workbench window: title bar, menu, toolbar, page list, single
//! workspace, inspector, problems panel and status bar.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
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

/// Whether two paths name the same file. A target that does not exist yet is
/// compared as spelled; a source always exists, so its canonical path is stable.
fn same_file(left: &std::path::Path, right: &std::path::Path) -> bool {
    let canonical = |path: &std::path::Path| {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    };
    canonical(left) == canonical(right)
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
        ImportDbc,
        LoadSampleModel,
        ExportArxml,
        SaveMatrixArxml,
        GenerateInterfaces,
        ValidateModel,
        ReviewChanges,
        RefreshModel,
        BrowseSignals,
        BrowsePdus,
        OpenMappingRules,
        OpenHelp,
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

mod actions;
mod form;
mod inspector;
mod io;
mod menu;
mod render;
mod review;
mod run;
mod state;
#[cfg(all(test, feature = "test-support"))]
mod tests;
mod types;
mod view;

pub use types::{
    ApplyFix, ConfirmTypes, CopyProblems, DeleteObject, DeleteSelected, EditMatrixObject,
    EditSelectedMatrix, FilterProblems, FilterReport, IMPORT_HINT, NewMatrixObject, OpenObject,
    Page, RenameObject, RenameSelected, ResetElement, ReviewNext, ReviewPrev, SelectPanelTab,
    ToggleTypeConfirmation,
};
use inspector::{grid_key, problem_row_index, row_of_diagnostic};
use form::*;
use menu::{LayoutFlags, attention_note, menu_items, nav_row, object_tones, page_attention, page_total, search_hits};
use types::{MatrixFormState, MemberSelection, Step};
pub use menu::kind_name;
pub(crate) use menu::page_for;
pub use run::run;
use run::panel_button;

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
    matrix_table: Entity<TableState<ReportDelegate>>,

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
    /// The plan's rows, built once per revision and handed to the preview table.
    export_rows: Option<(u64, String, std::rc::Rc<Vec<crate::panels::PreviewRow>>)>,
    /// The export plan as a table, so a few hundred rows scroll like any other grid.
    pub(crate) preview_table: Entity<TableState<crate::panels::PreviewDelegate>>,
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
        let prefix_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Interface prefix"));
        let package_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("/ApplicationDataTypes"));
        let type_select =
            cx.new(|cx| SelectState::new(Vec::<String>::new(), None, window, cx).searchable(true));
        let problems = grid::problems_state(window, cx);
        let preview_table = crate::panels::preview_state(window, cx);
        let report = grid::report_state(window, "generation", cx);
        let export_table = grid::report_state(window, "export", cx);
        let matrix_table = grid::report_state(window, "matrix", cx);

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
            matrix_table,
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
            export_rows: None,
            preview_table,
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
    pub(crate) fn prime(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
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
            (self.matrix_table.clone(), Page::Overview),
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
}
