//! What a generation reports: one row per decision, grouped by kind and severity.

use super::*;

// ---------------------------------------------------------------------------
// Report types
// ---------------------------------------------------------------------------

/// One decision the generator took.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReportKind {
    Created,
    Kept,
    Changed,
    Skipped,
    Conflict,
    NeedsReview,
    /// A fact worth reading but not a decision: nothing waits on it, so it is
    /// neither a warning nor an error.
    Note,
    Removed,
    Blocked,
}

impl ReportKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Created => "Created",
            Self::Kept => "Kept",
            Self::Changed => "Changed",
            Self::Skipped => "Skipped",
            Self::Conflict => "Conflict",
            Self::NeedsReview => "Needs Review",
            Self::Note => "Info",
            Self::Removed => "Removed",
            Self::Blocked => "Blocked",
        }
    }

    pub fn issue(self) -> Issue {
        match self {
            Self::Created => Issue::Ok,
            // A kept hand edit and a rewrite by the new rules are both records of
            // what generation did, not questions: the model is already what it is,
            // and the row stays in the report at Info so the counts mean something.
            Self::Kept => Issue::Ok,
            Self::Changed => Issue::Ok,
            Self::Skipped => Issue::Warning,
            Self::Conflict => Issue::Error,
            Self::NeedsReview => Issue::Warning,
            Self::Note => Issue::Ok,
            Self::Removed => Issue::Warning,
            Self::Blocked => Issue::Error,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportLine {
    pub kind: ReportKind,
    pub code: String,
    pub object: Option<Key>,
    /// What the line is about, e.g. `Signal EngineSpeed`.
    pub subject: String,
    /// Why the generator did what it did.
    pub reason: String,
    pub action: Option<String>,
    /// The fix, when the tool can carry it out itself. A row with one of these
    /// gets a button; a row without one only names what the operator must decide.
    #[serde(default)]
    pub fix: Option<Fix>,
}

/// A report row's fix that needs no judgement: it is the same command the object
/// tables already offer, just aimed at this row's object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fix {
    /// Accept the data type the generator picked from the bit length.
    ConfirmType(u32),
    /// Write a hand-edited data element back the way the rules would have it.
    ResetElement(u32),
}

impl Fix {
    pub fn label(self) -> &'static str {
        match self {
            Self::ConfirmType(_) => "Confirm",
            Self::ResetElement(_) => "Reset",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::ConfirmType(_) => "Accept this data type and generate again",
            Self::ResetElement(_) => "Write this data element back the way the rules would have it",
        }
    }
}

impl ReportLine {
    pub(crate) fn new(
        kind: ReportKind,
        code: &str,
        object: Option<Key>,
        subject: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            code: code.into(),
            object,
            subject: subject.into(),
            reason: reason.into(),
            action: None,
            fix: None,
        }
    }

    pub(crate) fn action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    pub(crate) fn fix(mut self, fix: Fix) -> Self {
        self.fix = Some(fix);
        self
    }

    pub fn issue(&self) -> Issue {
        self.kind.issue()
    }

    /// The level the row is filed at - the same three words the `Problems` list
    /// uses, so one row never has to be read two ways.
    pub fn severity(&self) -> Severity {
        match self.kind.issue() {
            Issue::Ok => Severity::Info,
            Issue::Warning => Severity::Warning,
            Issue::Error => Severity::Error,
        }
    }

    /// The same statement as a diagnostic, so it reaches the Problems list.
    pub fn diagnostic(&self) -> Diagnostic {
        Diagnostic {
            severity: self.severity(),
            code: self.code.clone(),
            message: {
                let mut message = format!("{}: {}", self.subject, self.reason);
                if !message.ends_with('.') {
                    message.push('.');
                }
                message
            },
            object: self.object,
            arxml_path: None,
            source_file: None,
            suggested_action: self.action.clone(),
            phase: Phase::Generation,
            fix: self.fix,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GenerationReport {
    pub stamp: String,
    /// False for a preview: the model was left alone.
    pub applied: bool,
    pub rules: Rules,
    pub created: usize,
    pub interfaces: usize,
    pub types: usize,
    pub lines: Vec<ReportLine>,
}

impl GenerationReport {
    pub fn count(&self, kind: ReportKind) -> usize {
        self.lines.iter().filter(|line| line.kind == kind).count()
    }

    /// The first line that waits on the operator. Info and Created lines never
    /// count: they say what happened, they do not ask for anything.
    pub fn first_question(&self) -> Option<&ReportLine> {
        self.lines
            .iter()
            .find(|line| line.issue() != Issue::Ok && line.object.is_some())
    }

    pub fn blocked(&self) -> bool {
        self.count(ReportKind::Blocked) > 0
    }

    /// One line that says what happened, in the same words as the log.
    pub fn headline(&self) -> String {
        if self.blocked() {
            return format!(
                "Generation stopped: {} rule input(s) invalid. Nothing was changed.",
                self.count(ReportKind::Blocked)
            );
        }
        let mut parts = vec![format!(
            "{} data elements in {} interfaces, {} data types",
            self.created, self.interfaces, self.types
        )];
        for (kind, word) in [
            (ReportKind::Changed, "changed"),
            (ReportKind::Conflict, "conflict"),
            (ReportKind::NeedsReview, "needs review"),
            (ReportKind::Skipped, "skipped"),
            (ReportKind::Kept, "hand edit kept"),
            (ReportKind::Removed, "removed"),
        ] {
            let count = self.count(kind);
            if count > 0 {
                parts.push(format!("{count} {word}"));
            }
        }
        if self.applied {
            format!("Generated {}", parts.join(" · "))
        } else {
            format!("Preview of these rules: {}", parts.join(" · "))
        }
    }

    pub fn rules_digest(&self) -> String {
        format!(
            "grouping: {} · naming: {} · types: {} · package: {} · prefix: {} · skip duplicates: {}",
            describe_grouping(self.rules.grouping),
            describe_naming(self.rules.naming),
            describe_type_mapping(self.rules.type_mapping),
            self.rules.package,
            if self.rules.interface_prefix.is_empty() {
                "(none)"
            } else {
                &self.rules.interface_prefix
            },
            if self.rules.skip_duplicate_signals {
                "yes"
            } else {
                "no"
            },
        )
    }
}
