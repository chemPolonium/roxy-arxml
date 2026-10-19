//! The Problems grid.

use super::*;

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
