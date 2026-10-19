//! The three non-grid pages: Overview, Mapping Rules and Export Preview.
//!
//! Each page is an `impl Workbench` block in its own file; the small pieces they
//! share (cards, impact rows, the export scope line) live here.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::description_list::{DescriptionItem, DescriptionList};
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::table::{Column, DataTable, TableDelegate, TableState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement, Styled as _,
    Window, div, px,
};

use crate::app::{ExportArxml, GenerateInterfaces, Page, SaveProject, ValidateModel, Workbench};
use crate::model::{
    self, ExportPlan, Grouping, Issue, Key, Naming, Phase, Project, Severity, TypeMapping,
};
use crate::style::{self, Tone};

mod export;
mod overview;
mod preview;
mod rules;

pub use preview::{PreviewDelegate, preview_state};
pub(crate) use preview::{PreviewRow, build_preview_rows};
use preview::plan_touches;

const GROUPING: &[(Grouping, &str, &str)] = &[
    (
        Grouping::PerFrame,
        "Per frame",
        "One interface per frame the PDU is carried in.",
    ),
    (
        Grouping::PerSendingEcu,
        "Per sending ECU",
        "One interface per ECU that sends the PDU.",
    ),
    (
        Grouping::PerNetwork,
        "Per network",
        "One interface per network the frame belongs to.",
    ),
    (
        Grouping::PerSignalGroup,
        "Per signal group",
        "One interface per declared signal group; others fall back to one interface.",
    ),
    (
        Grouping::SingleInterface,
        "Single interface",
        "Everything into one sender-receiver interface.",
    ),
];

const NAMING: &[(Naming, &str)] = &[
    (Naming::KeepSignalName, "Keep signal name"),
    (Naming::UpperCamel, "Upper camel case"),
    (Naming::PrefixEcu, "Prefix sending ECU"),
];

const TYPE_MAPPING: &[(TypeMapping, &str)] = &[
    (TypeMapping::Conservative, "Flag the guessed type"),
    (TypeMapping::WithApplicationTypes, "Accept the guessed type"),
];

const SECTIONS: [(&str, &str); 5] = [
    (
        "Interface grouping",
        "Which signals share one sender-receiver interface.",
    ),
    (
        "Data element naming",
        "How a signal name becomes a data element name.",
    ),
    (
        "Data type mapping",
        "How a bit length and its scaling choose a data type.",
    ),
    (
        "ECU export filtering",
        "Which ECUs are written; dependencies are always collected.",
    ),
    (
        "Signal selection",
        "Which PDUs generation may read; excluded ones are reported signal by signal.",
    ),
];

// ---------------------------------------------------------------------------
// Small pieces
// ---------------------------------------------------------------------------

/// What the ECU selection means in the operator's terms. An empty selection is not
/// "nothing" — it is every ECU in the matrix — so say which of the two is on screen.
pub(crate) fn export_scope(project: &Project) -> String {
    let total = project.comm.ecus.len();
    if project.export_ecus.is_empty() {
        return format!(
            "Exporting all {total} ECUs in the matrix. Untick one to narrow it; at least one must stay ticked."
        );
    }
    let names: Vec<String> = project
        .export_ecus
        .iter()
        .filter_map(|id| project.comm.ecu(*id))
        .map(|ecu| ecu.name.clone())
        .collect();
    format!(
        "Exporting {} of {total} ECUs: {}.",
        names.len(),
        names.join(", ")
    )
}

fn overview_card(
    title: &'static str,
    rows: Vec<(String, String)>,
    note: Option<(&'static str, Tone)>,
    _cx: &App,
) -> AnyElement {
    GroupBox::new()
        .id(title)
        .title(Label::new(title))
        .when_some(note, |card, (text, tone)| {
            card.child(style::pill(text, tone))
        })
        .child(
            DescriptionList::vertical()
                .columns(1)
                .label_width(px(120.))
                .children(
                    rows.into_iter()
                        .map(|(label, value)| DescriptionItem::new(label).value(value)),
                ),
        )
        .w(px(340.))
        .flex_shrink_0()
        .into_any_element()
}

/// One line per choice of a rule, showing what it would produce on the matrix
/// that is loaded. The current choice is marked; the numbers come from a trial
/// generation, so they match what `Generate Interfaces` then reports.
fn impact_rows(rows: &[(String, String, bool)]) -> AnyElement {
    if rows.is_empty() {
        return Label::new("Import a matrix to compare the choices.").into_any_element();
    }
    v_flex()
        .w_full()
        .gap_1()
        .children(rows.iter().map(|(name, result, current)| {
            h_flex()
                .w_full()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(style::caption(name.clone())),
                )
                .when(*current, |row| {
                    row.child(style::pill("current", Tone::Accent))
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(style::hint(result.clone())),
                )
        }))
        .into_any_element()
}

fn field(label: &'static str, detail: &str, control: AnyElement) -> AnyElement {
    v_flex()
        .w_full()
        .flex_shrink_0()
        .gap_2()
        .child(Label::new(label).secondary(detail))
        .child(control)
        .into_any_element()
}

/// A rule input that stops generation, shown above the editors.
fn rule_problem_row(diagnostic: &model::Diagnostic) -> AnyElement {
    let action = diagnostic
        .suggested_action
        .as_deref()
        .map(|action| format!(" {action}"))
        .unwrap_or_default();
    h_flex()
        .w_full()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .px_3()
        .py_1()
        .child(style::pill("BLOCKS GENERATION", Tone::Danger))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(style::hint(format!("{}{action}", diagnostic.message))),
        )
        .into_any_element()
}

fn info(label: &'static str, text: &str, _cx: &App) -> AnyElement {
    GroupBox::new()
        .id(format!("info-{label}"))
        .title(Label::new(label))
        .child(Label::new(text.to_string()))
        .into_any_element()
}
