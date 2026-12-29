//! Applying a generation, walking the review queue and confirming types.

use super::*;

/// Regenerate the model and write the outcome into the project. Hand-edited and
/// hand-created objects survive; every decision is reported.
pub fn apply_generation(project: &mut Project) -> GenerationReport {
    project.diagnostics.retain(|d| d.phase != Phase::Generation);
    let blocking = rule_errors(&project.rules);
    let (model, mut report) = build_generation(project);
    let Some(model) = model else {
        project.diagnostics.extend(blocking);
        project.generation = Some(report.clone());
        project.log(Phase::Generation, report.headline());
        project.touch();
        return report;
    };

    report.applied = true;
    // Import and the editor already name range problems. The generation row
    // still explains the decision, but Problems does not repeat a range
    // problem another phase has already filed.
    let range_reported: std::collections::HashSet<Key> = project
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "RXA-1149")
        .filter_map(|diagnostic| diagnostic.object)
        .collect();
    project.diagnostics.extend(
        report
            .lines
            .iter()
            .filter(|line| line.issue() != Issue::Ok)
            .filter(|line| {
                line.code != "RXA-1149"
                    || !line.object.is_some_and(|key| range_reported.contains(&key))
            })
            .map(ReportLine::diagnostic),
    );
    project.model = model;
    let sync = project
        .domains
        .dictionary
        .sync_generated_from_if_model(&project.model, true);
    for issue in &sync.conflicts {
        let mut diagnostic = Diagnostic::new(
            Severity::Warning,
            "RXA-4100",
            issue.message.clone(),
            Phase::Generation,
        )
        .action("Review the data dictionary entry; manual or locally edited types are never overwritten.");
        if let Some(id) = issue.object {
            diagnostic = diagnostic.object(Key::new(Kind::DictionaryType, id));
        }
        project.diagnostics.push(diagnostic);
    }
    for issue in &sync.orphaned {
        let mut diagnostic = Diagnostic::new(
            Severity::Warning,
            "RXA-4101",
            issue.message.clone(),
            Phase::Generation,
        )
        .action("Keep the orphaned type for review or delete it from the data dictionary.");
        if let Some(id) = issue.object {
            diagnostic = diagnostic.object(Key::new(Kind::DictionaryType, id));
        }
        project.diagnostics.push(diagnostic);
    }
    project.stage = Stage::Generated;
    project.generation = Some(report.clone());
    project.log(Phase::Generation, report.headline());
    if sync.created + sync.updated + sync.kept + sync.conflicts.len() + sync.orphaned.len() > 0 {
        project.log(Phase::Generation, sync.headline());
    }
    project.touch();
    report
}

/// The objects still waiting for a decision, in the order the operator should
/// meet them: errors first, then warnings, each keeping the order the report
/// listed them in. `ReviewNext` walks this list.
pub fn review_queue(project: &Project) -> Vec<(Key, String)> {
    let Some(report) = project.generation.as_ref() else {
        return vec![];
    };
    let mut queue: Vec<(Key, String, Issue)> = vec![];
    for line in &report.lines {
        let (Some(key), Some(action)) = (line.object, line.action.clone()) else {
            continue;
        };
        if line.issue() == Issue::Ok {
            continue;
        };
        if let Some(existing) = queue.iter().position(|(at, _, _)| *at == key) {
            // One object is one stop on the walk; keep the more serious reason.
            if line.issue().rank() < queue[existing].2.rank() {
                queue[existing] = (key, action, line.issue());
            }
            continue;
        }
        queue.push((key, action, line.issue()));
    }
    queue.sort_by_key(|(_, _, issue)| issue.rank());
    queue
        .into_iter()
        .map(|(key, action, _)| (key, action))
        .collect()
}

/// What the current rules would produce, without writing anything.
pub fn preview_generation(project: &Project) -> GenerationReport {
    let mut report = build_generation(project).1;
    // A preview has written nothing, so nothing on its rows is yours to accept:
    // the buttons belong to a report of what was actually generated.
    for line in &mut report.lines {
        line.fix = None;
    }
    report
}

/// The data types a confirmation would answer, each with how many data elements
/// it settles. This is what the batch confirm dialog lists: the types the rules
/// had to choose for themselves, each settling every element that uses it.
pub fn reviewable_types(project: &Project) -> Vec<(u32, String, usize)> {
    let mut out: Vec<(u32, String, usize)> = project
        .model
        .types
        .iter()
        .filter(|data_type| data_type.needs_review)
        .map(|data_type| {
            let settled = project
                .model
                .elements
                .iter()
                .filter(|element| element.data_type == Some(data_type.id))
                .count();
            (data_type.id.get(), data_type.name.clone(), settled)
        })
        .collect();
    out.sort_by_key(|(id, _, _)| *id);
    out
}

/// Record a hand confirmation for the types in `ids`. Returns the names that
/// changed; the caller regenerates so the report matches the decision.
pub fn confirm_data_types(project: &mut Project, ids: &[u32]) -> Vec<String> {
    let names: Vec<String> = ids
        .iter()
        .filter_map(|id| project.model.data_type(*id))
        .map(|data_type| data_type.name.clone())
        .collect();
    for name in &names {
        if !project.confirmed_types.iter().any(|kept| kept == name) {
            project.confirmed_types.push(name.clone());
        }
    }
    if !names.is_empty() {
        project.dirty = true;
        project.touch();
    }
    names
}

/// Drop one hand confirmation, so the rules flag that type again.
pub fn clear_type_confirmation(project: &mut Project, name: &str) -> bool {
    let before = project.confirmed_types.len();
    project.confirmed_types.retain(|kept| kept != name);
    if project.confirmed_types.len() != before {
        project.dirty = true;
        project.touch();
        return true;
    }
    false
}

/// Write back what the current rules produce for one hand-edited data element, so
/// a `Kept` line can be settled instead of accepted on every run. Says what moved
/// back, e.g. `name and data type`.
pub fn reset_to_rules(project: &mut Project, element_id: u32) -> Option<String> {
    let source = project
        .model
        .element(element_id)
        .and_then(|element| element.source_signal)?;
    let (fresh, _) = plan_generation(project);
    let twin = fresh
        .elements
        .iter()
        .find(|element| element.source_signal == Some(source))?;
    // The trial model numbers its types on its own, so its type comes back by name.
    let wanted_type = twin
        .data_type
        .and_then(|id| fresh.data_type(id))
        .and_then(|data_type| {
            project
                .model
                .types
                .iter()
                .find(|candidate| candidate.name == data_type.name)
                .map(|candidate| candidate.id)
        });
    let wanted_name = twin.name.clone();
    let element = project.model.element_mut(element_id)?;
    let mut moved: Vec<&'static str> = vec![];
    if element.name != wanted_name {
        element.name = wanted_name;
        moved.push("name");
    }
    if let Some(id) = wanted_type
        && element.data_type != Some(id)
    {
        element.data_type = Some(id);
        moved.push("data type");
    }
    let stale_note = element
        .note
        .as_deref()
        .is_some_and(|note| note.starts_with("Kept:"));
    if moved.is_empty() && element.status != GenStatus::Modified && !stale_note {
        return None;
    }
    if moved.is_empty() {
        moved.push("hand-edit mark");
    }
    if stale_note {
        element.note = None;
    }
    element.status = GenStatus::Generated;
    project.dirty = true;
    project.touch();
    Some(moved.join(" and "))
}

/// Hand-edit one generated data element. The status becomes `Modified`, so the
/// generator keeps the name, type, owner and comment and reports RXA-2205.
pub fn edit_element(
    project: &mut Project,
    id: u32,
    name: Option<&str>,
    data_type: Option<u32>,
    interface: Option<u32>,
    comment: Option<&str>,
) -> Result<(), String> {
    let Some(current) = project.model.element(id) else {
        return Err("That data element is no longer in the model.".into());
    };
    let interface_id = interface.map(InterfaceId).unwrap_or(current.interface_id);
    if project.model.interface(interface_id).is_none() {
        return Err("That interface is not in the model.".into());
    }
    if let Some(name) = name {
        let name = name.trim();
        if name.is_empty() {
            return Err("A data element needs a name.".into());
        }
        if project.model.elements.iter().any(|other| {
            other.id != id
                && other.interface_id == interface_id
                && other.name.eq_ignore_ascii_case(name)
        }) {
            return Err("Another data element in this interface already uses that name.".into());
        }
    } else if interface_id != current.interface_id
        && project.model.elements.iter().any(|other| {
            other.id != id
                && other.interface_id == interface_id
                && other.name.eq_ignore_ascii_case(&current.name)
        })
    {
        return Err("Another data element in this interface already uses that name.".into());
    }
    if let Some(type_id) = data_type
        && project.model.data_type(type_id).is_none()
    {
        return Err("That data type is not in the model.".into());
    }
    let old_interface = current.interface_id;
    let Some(element) = project.model.element_mut(id) else {
        return Err("That data element is no longer in the model.".into());
    };
    if let Some(name) = name {
        element.name = name.trim().to_string();
    }
    if let Some(type_id) = data_type {
        element.data_type = Some(DataTypeId(type_id));
    }
    if let Some(comment) = comment {
        let comment = comment.trim();
        element.note = if comment.is_empty() {
            None
        } else {
            Some(comment.to_string())
        };
    }
    element.interface_id = interface_id;
    element.status = GenStatus::Modified;
    if old_interface != interface_id {
        if let Some(old) = project
            .model
            .interfaces
            .iter_mut()
            .find(|item| item.id == old_interface)
        {
            old.elements.retain(|element_id| element_id.get() != id);
        }
        if let Some(new) = project
            .model
            .interfaces
            .iter_mut()
            .find(|item| item.id == interface_id)
            && !new.elements.iter().any(|element_id| element_id.get() == id)
        {
            new.elements.push(DataElementId(id));
        }
    }
    project.dirty = true;
    project.touch();
    Ok(())
}

/// Rename one generated interface. Generation keeps the name and reports
/// RXA-2205 rather than replacing it with the grouping rule's name.
pub fn edit_interface(project: &mut Project, id: u32, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("An interface needs a name.".into());
    }
    if project
        .model
        .interfaces
        .iter()
        .any(|other| other.id.get() != id && other.name.eq_ignore_ascii_case(name))
    {
        return Err("Another interface already uses that name.".into());
    }
    let Some(interface) = project
        .model
        .interfaces
        .iter_mut()
        .find(|item| item.id.get() == id)
    else {
        return Err("That interface is no longer in the model.".into());
    };
    interface.name = name.to_string();
    interface.edited = true;
    project.dirty = true;
    project.touch();
    Ok(())
}

/// Change the fields of one generated application type. The source signals
/// stay untouched; this is an interface type decision, not a matrix edit.
pub fn edit_data_type(
    project: &mut Project,
    id: u32,
    name: &str,
    base_type: &str,
    unit: Option<&str>,
    factor: f64,
    offset: f64,
) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A data type needs a name.".into());
    }
    if project
        .model
        .types
        .iter()
        .any(|other| other.id.get() != id && other.name.eq_ignore_ascii_case(name))
    {
        return Err("Another data type already uses that name.".into());
    }
    if !super::build::known_base(base_type) {
        return Err(format!("{base_type} is not a platform base type."));
    }
    if !factor.is_finite() || factor == 0.0 {
        return Err("A data type needs a finite, non-zero factor.".into());
    }
    if !offset.is_finite() {
        return Err("A data type needs a finite offset.".into());
    }
    let bits = super::generation::name_bits(base_type);
    for element in project
        .model
        .elements
        .iter()
        .filter(|element| element.data_type.is_some_and(|type_id| type_id.get() == id))
    {
        let Some(signal) = element
            .source_signal
            .and_then(|signal_id| project.comm.signal(signal_id))
        else {
            continue;
        };
        if signal.length > 1 && signal.length > bits {
            return Err(format!(
                "Base type {base_type} is only {bits} bit and cannot carry signal {} ({} bit).",
                signal.name, signal.length
            ));
        }
    }
    let Some(data_type) = project
        .model
        .types
        .iter_mut()
        .find(|item| item.id.get() == id)
    else {
        return Err("That data type is no longer in the model.".into());
    };
    data_type.name = name.to_string();
    data_type.category = TypeCategory::Application;
    data_type.impl_type = base_type.to_string();
    data_type.size_bits = bits;
    data_type.unit = unit
        .map(str::trim)
        .filter(|unit| !unit.is_empty())
        .map(str::to_string);
    data_type.factor = (factor != 1.0).then_some(factor);
    data_type.offset = (offset != 0.0).then_some(offset);
    data_type.needs_review = false;
    data_type.edited = true;
    super::catalog::sync(project);
    project.dirty = true;
    project.touch();
    Ok(())
}
