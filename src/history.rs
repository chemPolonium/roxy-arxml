//! Undo history for the operator's own edits.
//!
//! Snapshots rather than inverse operations: the model is small, the edits touch
//! rules, the model and the confirmation lists at once, and a snapshot cannot
//! drift from what the screen shows.

use crate::model::Project;

/// How many steps back `Undo` can go. Each step is a clone of the project, which
/// is kilobytes for a matrix this tool reads.
const LIMIT: usize = 25;

struct Step {
    label: String,
    state: Project,
}

#[derive(Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

impl History {
    /// Remember the state before an edit, so `undo` can put it back. `label` says
    /// what is about to change and reaches the operator in the notification.
    pub fn record(&mut self, label: &str, project: &Project) {
        // Repeating the same edit — each keystroke in one field — must stay one
        // undo step, so keep the state from before the first of them.
        if self.undo.last().is_some_and(|step| step.label == label) {
            return;
        }
        self.undo.push(Step {
            label: label.to_string(),
            state: project.clone(),
        });
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// How many steps `Undo` can still take. Tests use it to prove that a run of
    /// keystrokes stayed one step.
    #[cfg(test)]
    pub fn depth(&self) -> usize {
        self.undo.len()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Step back over the last edit, keeping `current` so `redo` can return to it.
    pub fn undo(&mut self, current: &Project) -> Option<(String, Project)> {
        let step = self.undo.pop()?;
        self.redo.push(Step {
            label: step.label.clone(),
            state: current.clone(),
        });
        Some((step.label, step.state))
    }

    /// Step forward again over what was just undone.
    pub fn redo(&mut self, current: &Project) -> Option<(String, Project)> {
        let step = self.redo.pop()?;
        self.undo.push(Step {
            label: step.label.clone(),
            state: current.clone(),
        });
        Some((step.label, step.state))
    }

    /// A different project on screen invalidates the previous one's history.
    pub fn reset(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock;

    fn project(prefix: &str) -> Project {
        let mut project = mock::sample(None);
        project.rules.interface_prefix = prefix.into();
        project
    }

    /// Ten keystrokes in one field are one edit as far as the operator is
    /// concerned, so the run must stay one step and undo back to its start.
    #[test]
    fn a_run_of_the_same_edit_stays_one_step() {
        let mut history = History::default();
        let before = project("");
        for value in ["I", "If", "If_"] {
            history.record("change the interface prefix", &before);
            assert_eq!(history.depth(), 1, "{value} must not add a second step");
        }
        let (_, restored) = history.undo(&project("If_")).expect("one step back");
        assert_eq!(
            restored.rules.interface_prefix, "",
            "undo must return to the state before the first keystroke"
        );
        assert!(!history.can_undo(), "the whole run was one step");
    }

    #[test]
    fn different_edits_stack_and_a_new_edit_drops_the_redone_path() {
        let mut history = History::default();
        history.record("rename data element 1", &project("a"));
        history.record("change the package path", &project("b"));
        assert_eq!(history.depth(), 2);

        let (label, _) = history.undo(&project("c")).expect("two steps exist");
        assert_eq!(
            label, "change the package path",
            "the newest edit goes first"
        );
        assert_eq!(history.depth(), 1);
        assert!(history.can_redo());

        history.record("confirm data types", &project("d"));
        assert!(
            !history.can_redo(),
            "editing after an undo abandons the redone branch"
        );
    }

    #[test]
    fn the_history_stays_bounded() {
        let mut history = History::default();
        for index in 0..(LIMIT + 40) {
            history.record(&format!("edit {index}"), &project("x"));
        }
        assert_eq!(history.depth(), LIMIT, "steps are dropped from the oldest");
    }
}
