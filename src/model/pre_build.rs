//! Unified Pre-Build Validation across communication, dictionary, software,
//! behavior, mappings, deployments and downstream export compatibility.

use serde::{Deserialize, Serialize};

use super::software::SwcDeploymentTarget;
use super::{Project, ReportKind, Severity};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreBuildSeverity {
    Error,
    Warning,
    NeedsReview,
    Info,
}

impl PreBuildSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warning => "Warning",
            Self::NeedsReview => "NeedsReview",
            Self::Info => "Info",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreBuildDiagnostic {
    pub severity: PreBuildSeverity,
    pub code: String,
    pub category: String,
    #[serde(default)]
    pub object: Option<String>,
    pub message: String,
    #[serde(default)]
    pub suggestion: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreBuildCheck {
    pub name: String,
    pub status: String,
    pub diagnostics: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreBuildReport {
    pub stamp: String,
    pub checks: Vec<PreBuildCheck>,
    pub diagnostics: Vec<PreBuildDiagnostic>,
}

impl PreBuildReport {
    pub fn count(&self, severity: PreBuildSeverity) -> usize {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == severity)
            .count()
    }

    pub fn error_count(&self) -> usize {
        self.count(PreBuildSeverity::Error)
    }

    pub fn warning_count(&self) -> usize {
        self.count(PreBuildSeverity::Warning)
    }

    pub fn needs_review_count(&self) -> usize {
        self.count(PreBuildSeverity::NeedsReview)
    }

    pub fn info_count(&self) -> usize {
        self.count(PreBuildSeverity::Info)
    }

    /// Pre-Build passes when there is no blocking Error; warnings and
    /// NeedsReview entries stay visible for review and do not block output.
    pub fn passed(&self) -> bool {
        self.error_count() == 0
    }

    pub fn blocked(&self) -> bool {
        !self.passed()
    }

    pub fn headline(&self) -> String {
        format!(
            "Pre-Build Validation {}: {} error(s), {} warning(s), {} need(s) review, {} info",
            if self.passed() { "passed" } else { "blocked" },
            self.error_count(),
            self.warning_count(),
            self.needs_review_count(),
            self.info_count()
        )
    }

    pub fn exit_code(&self) -> i32 {
        if self.passed() { 0 } else { 1 }
    }

    pub fn to_csv(&self) -> String {
        let mut out = String::from("Severity,Code,Category,Object,Message,Suggestion\n");
        for diagnostic in &self.diagnostics {
            let row = [
                diagnostic.severity.label().to_string(),
                diagnostic.code.clone(),
                diagnostic.category.clone(),
                diagnostic.object.clone().unwrap_or_default(),
                diagnostic.message.clone(),
                diagnostic.suggestion.clone().unwrap_or_default(),
            ];
            out.push_str(
                &row.iter()
                    .map(|value| csv_field(value))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            out.push('\n');
        }
        out
    }
}

fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn issue_object(issue: &str) -> Option<String> {
    for marker in [
        " references ",
        " uses ",
        " needs ",
        " names ",
        " has ",
        " is ",
        " connects ",
        " outer port ",
        " provider port ",
        " requester port ",
        " direction ",
        " in composition ",
        " of runnable ",
    ] {
        if let Some(index) = issue.find(marker) {
            let prefix = issue[..index].trim();
            if !prefix.is_empty() {
                return Some(prefix.to_string());
            }
        }
    }
    let words: Vec<&str> = issue.split_whitespace().take(4).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

fn push(
    diagnostics: &mut Vec<PreBuildDiagnostic>,
    severity: PreBuildSeverity,
    code: &str,
    category: &str,
    object: Option<String>,
    message: impl Into<String>,
    suggestion: impl Into<String>,
) {
    diagnostics.push(PreBuildDiagnostic {
        severity,
        code: code.to_string(),
        category: category.to_string(),
        object,
        message: message.into(),
        suggestion: Some(suggestion.into()),
    });
}

fn check(name: &str, diagnostics: &[PreBuildDiagnostic], category: &str) -> PreBuildCheck {
    let count = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.category == category)
        .count();
    let has_error = diagnostics.iter().any(|diagnostic| {
        diagnostic.category == category && diagnostic.severity == PreBuildSeverity::Error
    });
    PreBuildCheck {
        name: name.to_string(),
        status: if has_error {
            "error".into()
        } else if count > 0 {
            "warning".into()
        } else {
            "pass".into()
        },
        diagnostics: count,
    }
}

fn object_label(
    project: &Project,
    key: Option<super::Key>,
    arxml_path: Option<&str>,
    source: Option<&str>,
) -> Option<String> {
    if let Some(key) = key {
        let name = project.describe(key).unwrap_or_default();
        let kind = format!("{:?}", key.kind);
        return Some(if name.is_empty() {
            format!("{kind} #{}", key.id)
        } else {
            format!("{kind} {}", name)
        });
    }
    arxml_path
        .map(str::to_string)
        .or_else(|| source.map(str::to_string))
}

pub fn pre_build_validation(project: &Project) -> PreBuildReport {
    let mut diagnostics: Vec<PreBuildDiagnostic> = vec![];

    // Existing import/generation/validation/export diagnostics.
    for diagnostic in &project.diagnostics {
        let severity = match diagnostic.severity {
            Severity::Error => PreBuildSeverity::Error,
            Severity::Warning => PreBuildSeverity::Warning,
            Severity::Info => PreBuildSeverity::Info,
        };
        let category = match diagnostic.phase {
            super::Phase::Import => "communication",
            super::Phase::Generation => "generation",
            super::Phase::Validation => "communication",
            super::Phase::Export => "export",
        };
        push(
            &mut diagnostics,
            severity,
            &diagnostic.code,
            category,
            object_label(
                project,
                diagnostic.object,
                diagnostic.arxml_path.as_deref(),
                diagnostic.source_file.as_deref(),
            ),
            &diagnostic.message,
            diagnostic.suggested_action.clone().unwrap_or_else(|| {
                "Review the source object and resolve the reported problem.".into()
            }),
        );
    }

    // Needs-review report rows stay visible as a distinct non-blocking level.
    if let Some(report) = &project.generation {
        for line in &report.lines {
            if line.kind != ReportKind::NeedsReview {
                continue;
            }
            let duplicate = diagnostics.iter().any(|diagnostic| {
                diagnostic.code == line.code && diagnostic.message.contains(&line.subject)
            });
            if duplicate {
                continue;
            }
            push(
                &mut diagnostics,
                PreBuildSeverity::NeedsReview,
                &line.code,
                "generation",
                Some(line.subject.clone()),
                &line.reason,
                line.action.clone().unwrap_or_else(|| {
                    "Review this generation decision before pre-build sign-off.".into()
                }),
            );
        }
    }

    // Data dictionary.
    for issue in project.domains.dictionary.validate() {
        let object = issue_object(&issue);
        push(
            &mut diagnostics,
            PreBuildSeverity::Error,
            "RXA-4208",
            "dictionary",
            object,
            issue,
            "Fix the dictionary type/interface/unit reference or remove the invalid object.",
        );
    }

    // Software architecture, compositions and ports.
    for issue in project
        .domains
        .software
        .validate(&project.domains.dictionary)
    {
        let object = issue_object(&issue);
        if issue.starts_with("Deployment") {
            push(
                &mut diagnostics,
                PreBuildSeverity::Error,
                "RXA-4214",
                "deployment",
                object,
                issue,
                "Resolve the deployment conflict: one component prototype must not map to multiple ECUs.",
            );
        } else {
            push(
                &mut diagnostics,
                PreBuildSeverity::Error,
                "RXA-4209",
                "software",
                object,
                issue,
                "Fix the component, port, composition prototype or connector reference/wiring.",
            );
        }
    }

    // Deployment and ECU consistency.
    for issue in project
        .domains
        .software
        .validate_deployments_against_comm(&project.comm)
    {
        let object = issue_object(&issue);
        push(
            &mut diagnostics,
            PreBuildSeverity::Error,
            "RXA-4214",
            "deployment",
            object,
            issue,
            "Deploy a valid prototype to an existing ECU in the communication matrix.",
        );
    }
    for deployment in &project.domains.software.deployments {
        if !matches!(deployment.target, SwcDeploymentTarget::Prototype { .. }) {
            push(
                &mut diagnostics,
                PreBuildSeverity::Error,
                "RXA-4214",
                "deployment",
                Some(format!("Deployment {}", deployment.name)),
                format!(
                    "Deployment {} must target a component prototype for standard SWC-TO-ECU-MAPPING output.",
                    deployment.name
                ),
                "Bind the deployment to a prototype inside a composition.",
            );
        }
    }

    // InternalBehavior and references.
    for issue in project
        .domains
        .behavior
        .validate(&project.domains.dictionary, &project.domains.software)
    {
        let object = issue_object(&issue);
        push(
            &mut diagnostics,
            PreBuildSeverity::Error,
            "RXA-4209",
            "behavior",
            object,
            issue,
            "Fix the runnable, event, data access, server call, parameter access, PIM, IRV or service need reference.",
        );
    }

    // System mappings and cross-domain traceability bindings.
    for issue in project.domains.mapping.validate(
        &project.comm,
        &project.domains.dictionary,
        &project.domains.software,
        &project.domains.behavior,
    ) {
        let object = issue_object(&issue);
        push(
            &mut diagnostics,
            PreBuildSeverity::Error,
            "RXA-4215",
            "mapping",
            object,
            issue,
            "Bind the mapping to valid signal, element, port, prototype, composition and direction.",
        );
    }

    // Interface export compatibility (only when there is generated interface material).
    if !project.model.interfaces.is_empty() || !project.model.elements.is_empty() {
        let plan = super::export::plan_export(project);
        for diagnostic in &plan.blockers {
            let category = "interface_export";
            if diagnostics.iter().any(|existing| {
                existing.code == diagnostic.code && existing.message == diagnostic.message
            }) {
                continue;
            }
            push(
                &mut diagnostics,
                match diagnostic.severity {
                    Severity::Error => PreBuildSeverity::Error,
                    Severity::Warning => PreBuildSeverity::Warning,
                    Severity::Info => PreBuildSeverity::Info,
                },
                &diagnostic.code,
                category,
                object_label(
                    project,
                    diagnostic.object,
                    diagnostic.arxml_path.as_deref(),
                    None,
                ),
                &diagnostic.message,
                diagnostic.suggested_action.clone().unwrap_or_else(|| {
                    "Resolve the export blocker before generating ARXML.".into()
                }),
            );
        }
    }

    // System/domain export compatibility when there is domain design content.
    let has_domain = !project.domains.dictionary.data_types.is_empty()
        || !project.domains.dictionary.interfaces.is_empty()
        || !project.domains.software.components.is_empty()
        || !project.domains.software.compositions.is_empty();
    if has_domain
        && !diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == PreBuildSeverity::Error)
    {
        let (text, report) = crate::system_export::arxml(project);
        if text.is_empty() && report.blocked() {
            for line in &report.lines {
                if line.kind == ReportKind::Blocked {
                    push(
                        &mut diagnostics,
                        PreBuildSeverity::Error,
                        &line.code,
                        "system_export",
                        Some(line.subject.clone()),
                        &line.reason,
                        line.action
                            .clone()
                            .unwrap_or_else(|| "Resolve the ARXML export blocker.".into()),
                    );
                }
            }
        }
    }

    // Stable ordering: blocking errors first, then review levels, by category and code.
    diagnostics.sort_by(|left, right| {
        (
            left.severity,
            &left.category,
            &left.code,
            left.object.as_deref().unwrap_or(""),
            &left.message,
        )
            .cmp(&(
                right.severity,
                &right.category,
                &right.code,
                right.object.as_deref().unwrap_or(""),
                &right.message,
            ))
    });

    let checks = vec![
        check("communication", &diagnostics, "communication"),
        check("generation", &diagnostics, "generation"),
        check("dictionary", &diagnostics, "dictionary"),
        check("software", &diagnostics, "software"),
        check("deployment", &diagnostics, "deployment"),
        check("behavior", &diagnostics, "behavior"),
        check("mapping", &diagnostics, "mapping"),
        check("export", &diagnostics, "export"),
        check("interface_export", &diagnostics, "interface_export"),
        check("system_export", &diagnostics, "system_export"),
    ];
    PreBuildReport {
        stamp: crate::stamp(),
        checks,
        diagnostics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SchemaVersion;

    #[test]
    fn clean_system_project_passes_pre_build() {
        let project = crate::domain_export::sample_system_project(SchemaVersion::R21_11);
        let report = pre_build_validation(&project);
        assert!(
            report.passed(),
            "{:?}",
            report
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == PreBuildSeverity::Error)
                .collect::<Vec<_>>()
        );
        assert_eq!(report.exit_code(), 0);
        assert!(!report.checks.is_empty());
    }

    #[test]
    fn deliberate_errors_are_classified_located_and_actionable() {
        let mut project = crate::domain_export::sample_system_project(SchemaVersion::R21_11);
        // Dictionary: remove a type referenced by a dictionary type/interface.
        project
            .domains
            .dictionary
            .data_types
            .retain(|item| item.name != "Speed");
        // Software: drop all connectors so composition ports are disconnected.
        if let Some(composition) = project.domains.software.compositions.first_mut() {
            composition.connectors.clear();
        }
        // Deployment conflict: same prototype mapped to a second ECU.
        if let Some(existing) = project.domains.software.deployments.first().cloned() {
            let mut duplicate = existing;
            duplicate.id = crate::model::SwcDeploymentId(99);
            duplicate.name = "ConflictingDeployment".into();
            duplicate.ecu = crate::model::EcuId(3);
            project.domains.software.deployments.push(duplicate);
        }
        // Behavior: invalid server call timeout and parameter access element.
        if let Some(runnable) = project
            .domains
            .behavior
            .runnables
            .iter_mut()
            .find(|item| item.name == "SpeedRunnable")
        {
            runnable.server_call_points[0].timeout_ms = Some(0.0);
            runnable.parameter_accesses[0].data_element = Some("Missing".into());
        }
        // Mapping: invalid direction/port binding.
        if let Some(mapping) = project.domains.mapping.mappings.first_mut() {
            mapping.port = None;
        }
        let report = pre_build_validation(&project);
        assert!(!report.passed());
        assert_eq!(report.exit_code(), 1);
        assert!(
            report.diagnostics.iter().any(|diagnostic| {
                diagnostic.category == "deployment"
                    && diagnostic.code == "RXA-4214"
                    && diagnostic.message.contains("Deployment conflict")
            }),
            "{:?}",
            report.diagnostics
        );
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.category == "behavior"
                && diagnostic.code == "RXA-4209"
                && diagnostic.message.contains("positive timeout")
                && diagnostic.suggestion.is_some()
                && diagnostic.object.is_some()
        }));
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.category == "mapping"
                && diagnostic.code == "RXA-4215"
                && diagnostic.message.contains("not bound to a SWC port")
        }));
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.category == "software"
                && diagnostic.code == "RXA-4209"
                && diagnostic.message.contains("Unconnected port")
        }));
        let csv = report.to_csv();
        assert!(csv.starts_with("Severity,Code,Category,Object,Message,Suggestion"));
        assert!(csv.contains("RXA-4215"));
        assert!(report.headline().contains("error"));
    }
}
