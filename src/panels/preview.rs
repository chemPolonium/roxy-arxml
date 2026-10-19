//! The export plan as a table, and its one-line summary.

use super::*;

/// One line of the export plan. The table renders only the rows in view, so a plan
/// with several hundred objects scrolls like any other grid.
pub(crate) struct PreviewRow {
    pub result: &'static str,
    pub name: String,
    pub detail: String,
    pub tone: Tone,
}

/// The rows and the one-line summary above the table.
pub(crate) fn build_preview_rows(plan: &ExportPlan) -> (String, Vec<PreviewRow>) {
    let errors = plan
        .blockers
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .count();
    let summary = format!(
        "{} interfaces · {} data elements · {} data types · {} excluded · {} error(s) · {} warning(s)",
        plan.interfaces.len(),
        plan.elements.len(),
        plan.types.len(),
        plan.excluded.len(),
        errors,
        plan.blockers.len() - errors
    );
    let mut rows: Vec<PreviewRow> = vec![];
    rows.extend(plan.interfaces.iter().map(|item| PreviewRow {
        result: "Export",
        name: item.name.clone(),
        detail: item.detail.clone(),
        tone: Tone::Accent,
    }));
    rows.extend(plan.elements.iter().map(|item| PreviewRow {
        result: "Export",
        name: item.name.clone(),
        detail: item.detail.clone(),
        tone: Tone::Success,
    }));
    rows.extend(plan.types.iter().map(|item| PreviewRow {
        result: "Export",
        name: item.name.clone(),
        detail: item.detail.clone(),
        tone: Tone::Neutral,
    }));
    rows.extend(plan.excluded.iter().map(|(_, name, reason, _)| PreviewRow {
        result: "Excluded",
        name: name.clone(),
        detail: reason.clone(),
        tone: Tone::Muted,
    }));
    rows.extend(plan.blockers.iter().map(|diagnostic| PreviewRow {
        result: "Unresolved",
        name: diagnostic.code.clone(),
        detail: diagnostic.message.clone(),
        tone: if diagnostic.severity == Severity::Error {
            Tone::Danger
        } else {
            Tone::Warning
        },
    }));
    (summary, rows)
}

/// The export plan as a table: Result / Object / Detail.
pub struct PreviewDelegate {
    pub rows: std::rc::Rc<Vec<PreviewRow>>,
    /// Model revision the rows were built for.
    pub built: Option<u64>,
    columns: Vec<Column>,
}

impl PreviewDelegate {
    pub fn new() -> Self {
        Self {
            rows: std::rc::Rc::new(vec![]),
            built: None,
            columns: vec![
                Column::new("result", "Result")
                    .width(px(104.))
                    .min_width(px(80.))
                    .resizable(true),
                Column::new("object", "Object")
                    .width(px(260.))
                    .min_width(px(120.))
                    .resizable(true),
                Column::new("detail", "Detail")
                    .width(px(420.))
                    .min_width(px(160.))
                    .resizable(true),
            ],
        }
    }
}

/// The table state for the export plan, built once with the workbench.
pub fn preview_state(
    window: &mut Window,
    cx: &mut App,
) -> Entity<TableState<PreviewDelegate>> {
    let delegate = PreviewDelegate::new();
    cx.new(|cx| {
        TableState::new(delegate, window, cx)
            .row_selectable(true)
            .sortable(true)
    })
}

impl TableDelegate for PreviewDelegate {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        self.columns[col_ix].clone()
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(row) = self.rows.get(row_ix) else {
            return div().into_any_element();
        };
        match col_ix {
            0 => h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(style::marker(row.tone, cx))
                .child(Label::new(row.result))
                .into_any_element(),
            1 => div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(row.name.clone())
                .into_any_element(),
            _ => div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(Label::new(row.detail.clone()))
                .into_any_element(),
        }
    }

    fn render_empty(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div().size_full().into_any_element()
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, _: &App) -> String {
        let Some(row) = self.rows.get(row_ix) else {
            return String::new();
        };
        match col_ix {
            0 => row.result.to_string(),
            1 => row.name.clone(),
            _ => row.detail.clone(),
        }
    }
}

/// True when the ECU sends or receives any signal that is in the plan.
pub(super) fn plan_touches(plan: &ExportPlan, project: &Project, ecu: u32) -> bool {
    if project.export_ecus.is_empty() {
        return true;
    }
    project.export_ecus.contains(&ecu)
        || plan
            .elements
            .iter()
            .any(|item| element_reaches(item.key, project, ecu))
}

fn element_reaches(key: Key, project: &Project, ecu: u32) -> bool {
    let Some(element) = project.model.element(key.id) else {
        return false;
    };
    let Some(signal) = element.source_signal.and_then(|id| project.comm.signal(id)) else {
        return false;
    };
    project
        .comm
        .pdu(signal.pdu)
        .is_some_and(|pdu| pdu.sender == ecu || pdu.receivers.contains(&ecu))
}

