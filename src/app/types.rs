//! The window's vocabulary: pages, actions, and the matrix form's local state.

use super::*;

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
pub(super) struct MatrixFormState {
    pub(super) error: Option<String>,
}

/// The checked rows of a receiver/member list in the matrix form.
#[derive(Default)]
pub(super) struct MemberSelection {
    pub(super) ids: Vec<u32>,
}

impl MemberSelection {
    pub(super) fn set(&mut self, id: u32, checked: bool) {
        if checked {
            if !self.ids.contains(&id) {
                self.ids.push(id);
            }
        } else {
            self.ids.retain(|other| *other != id);
        }
        self.ids.sort();
    }
}

/// Which way `step_back` moves through the history.
#[derive(Clone, Copy)]
pub(crate) enum Step {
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
    "Import reads a communication matrix (ARXML or DBC) into the model.";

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
    Help,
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
            Self::Help => "Help",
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
            Self::Help => IconName::BookOpenText,
        }
    }

    /// Every destination, in the order the page list shows them.
    pub const ALL: [Page; 13] = [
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
        Page::Help,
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
            Self::Overview | Self::MappingRules | Self::ExportPreview | Self::Help => None,
        }
    }
}


