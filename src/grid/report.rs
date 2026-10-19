//! The generation, export and matrix report grids.

use super::*;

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
