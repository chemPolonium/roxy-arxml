//! The menu bar, the page list's shared data and the search index.

use super::*;

pub(super) struct LayoutFlags {
    pub(super) explorer: bool,
    pub(super) properties: bool,
    pub(super) problems: bool,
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

pub(super) fn menu_items(
    project: &Project,
    layout: LayoutFlags,
    history: &history::History,
    review_queue: &[(crate::model::Key, String)],
    selected: Option<Key>,
) -> Vec<Menu> {
    let has_model = !project.is_empty();
    let has_elements = has_model && !project.model.elements.is_empty();
    let has_matrix = !project.comm.signals.is_empty();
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
            MenuItem::action("Import DBC…", ImportDbc),
            MenuItem::action("Load Sample Model", LoadSampleModel),
            MenuItem::action("Save Matrix ARXML…", SaveMatrixArxml).disabled(!has_matrix),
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
            MenuItem::action("Save Matrix ARXML…", SaveMatrixArxml).disabled(!has_matrix),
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
        Menu::new("Help").items([
            MenuItem::action("Naming Guide", OpenHelp),
            MenuItem::separator(),
            MenuItem::action("About Roxy ARXML", AboutRoxy),
        ]),
    ]
}

// ---------------------------------------------------------------------------
// Page list
// ---------------------------------------------------------------------------

/// How many objects a page lists, so the row can say so. `None` for the three
/// pages that are not a list of objects.
pub(super) fn page_total(project: &Project, page: Page) -> Option<usize> {
    if matches!(
        page,
        Page::Overview | Page::MappingRules | Page::ExportPreview | Page::Help
    ) {
        return None;
    }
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
        Page::Overview | Page::MappingRules | Page::ExportPreview | Page::Help => return None,
    };
    Some(total)
}

/// How many objects on each page an Error or a Warning names. A hand edit is not
/// a problem to count here - the grid's own Status column already says that.
pub(super) fn page_attention(tones: &HashMap<Key, style::Tone>) -> HashMap<Page, (usize, usize)> {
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
pub(super) fn attention_note(counts: Option<(usize, usize)>) -> (String, Option<style::Tone>) {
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
pub(super) fn rank(tone: &style::Tone) -> u8 {
    match tone {
        style::Tone::Danger => 3,
        style::Tone::Warning => 2,
        style::Tone::Accent => 1,
        _ => 0,
    }
}

/// Every object whose name matches, across all pages, capped so the list stays
/// scannable.
pub(super) fn search_hits(project: &Project, query: &str) -> Vec<(Key, String)> {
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
pub(super) fn object_tones(project: &Project) -> HashMap<Key, style::Tone> {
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
pub(super) fn nav_row<C>(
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
