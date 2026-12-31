//! Checking that every reference in a finished file resolves inside it.

use super::*;

pub fn check_references(text: &str) -> Vec<String> {
    let Ok(doc) = roxmltree::Document::parse(text) else {
        return vec!["the generated document is not well-formed XML".into()];
    };
    let mut defined: BTreeSet<String> = BTreeSet::new();
    collect(doc.root_element(), "", &mut defined);
    let mut problems = vec![];
    for node in doc.descendants().filter(|node| node.is_element()) {
        let name = node.tag_name().name();
        if !name.ends_with("-REF") || name == "SHORT-NAME" {
            continue;
        }
        // Container IREF elements such as P-PORT-IN-COMPOSITION-INSTANCE-REF
        // end in -REF but hold nested reference children instead of text.
        if node.children().any(|child| child.is_element()) {
            continue;
        }
        let Some(target) = node.text().map(|text| text.trim().to_string()) else {
            continue;
        };
        if target.is_empty() {
            problems.push(format!("{name} has an empty target"));
        } else if !defined.contains(&target) {
            problems.push(format!(
                "{name} points at {target}, which the file does not define"
            ));
        }
    }
    problems
}

/// The absolute path of every named object, including objects nested inside
/// another (ports, triggerings, controllers). AUTOSAR references reach those by
/// their full path, which is the path the real matrices write.
fn collect(node: roxmltree::Node, path: &str, out: &mut BTreeSet<String>) {
    for child in node.children().filter(|child| child.is_element()) {
        let name = child
            .children()
            .find(|child| child.has_tag_name("SHORT-NAME"))
            .and_then(|child| child.text())
            .unwrap_or_default()
            .to_string();
        let child_path = if name.is_empty() {
            path.to_string()
        } else {
            format!("{path}/{name}")
        };
        if !name.is_empty() {
            out.insert(child_path.clone());
        }
        collect(child, &child_path, out);
    }
}

/// The objects the plan says are excluded, phrased for the export report.
pub fn excluded_lines(project: &model::Project, plan: &ExportPlan) -> Vec<ReportLine> {
    plan.excluded
        .iter()
        .map(|(key, _name, reason, action)| {
            ReportLine::new(
                // An excluded object is a deliberate scope decision, not a
                // defect in the written file; it is Information.
                ReportKind::Note,
                "RXA-3204",
                Some(*key),
                project.describe(*key).unwrap_or_default(),
                reason.clone(),
            )
            .action(action.clone())
        })
        .collect()
}
