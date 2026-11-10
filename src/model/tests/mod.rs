//! Tests for the domain model, split by the question each group asks.

use super::*;
use crate::mock;

mod flexray;
mod generation;
mod query;
mod review;
mod rules;
mod validation;

/// The sample matrix under a grouping that puts one ECU's signals in one
/// interface, so collisions and merges are visible.
fn sample() -> Project {
    let mut project = mock::sample(None);
    // The fixture asks for one interface per sending ECU, because that is what
    // puts its two same-named door signals (which ride in two frames) into one
    // interface, so the collision and merge rows are there to be tested.
    project.rules.grouping = Grouping::PerSendingEcu;
    project
}

/// The sample is fully specified, so tests about a guessed type take one
/// storage declaration away first.
fn sample_with_guess() -> Project {
    let mut project = sample();
    for signal in project.comm.signals.iter_mut() {
        if matches!(signal.name.as_str(), "EngineSpeed" | "OilPressure")
            && signal.duplicate_of.is_none()
        {
            signal.base_type = None;
        }
    }
    project
}

fn line<'a>(
    report: &'a GenerationReport,
    kind: ReportKind,
    needle: &str,
) -> Option<&'a ReportLine> {
    report.lines.iter().find(|candidate| {
        candidate.kind == kind
            && (candidate.subject.contains(needle) || candidate.reason.contains(needle))
    })
}

/// Every report code, for the failure messages.
fn codes(report: &GenerationReport) -> Vec<String> {
    report.lines.iter().map(|line| line.code.clone()).collect()
}

/// The same thing the button in the report row does.
fn press_fix(project: &mut Project, fix: Fix) {
    match fix {
        Fix::ConfirmType(id) => {
            confirm_data_types(project, &[id]);
        }
        Fix::ResetElement(id) => {
            reset_to_rules(project, id);
        }
    }
    apply_generation(project);
}
