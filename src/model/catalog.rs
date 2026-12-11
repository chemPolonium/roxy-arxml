//! The reusable Unit and CompuMethod catalogs.
//!
//! AUTOSAR treats `UNIT` and `COMPU-METHOD` as packageable objects. Roxy keeps
//! the matrix's Signal fields as a denormalised cache, but this module gives each
//! encoding a stable catalog entry so the UI can edit and reuse it like the
//! generated ARXML does.

use super::*;
use crate::export::identifier;

pub fn sync(project: &mut Project) {
    let signals = project.comm.signals.clone();
    for signal in &signals {
        let unit = signal
            .unit
            .as_deref()
            .filter(|unit| !unit.trim().is_empty())
            .map(|unit| ensure_unit(&mut project.comm, unit));
        let id = ensure_method(
            &mut project.comm,
            &signal.name,
            unit,
            signal.factor,
            signal.offset,
            &signal.values,
        );
        let unit_display = unit.and_then(|unit| {
            project
                .comm
                .units
                .iter()
                .find(|item| item.id == unit)
                .map(|item| item.display_name.clone())
        });
        if let Some(item) = project.comm.signal_mut(signal.id) {
            item.compu_method = Some(id);
            item.unit = unit_display;
        }
    }
    let types = project.model.types.clone();
    for data_type in &types {
        let unit = data_type
            .unit
            .as_deref()
            .filter(|unit| !unit.trim().is_empty())
            .map(|unit| ensure_unit(&mut project.comm, unit));
        let id = ensure_method(
            &mut project.comm,
            &data_type.name,
            unit,
            data_type.factor.unwrap_or(1.0),
            data_type.offset.unwrap_or(0.0),
            &data_type.values,
        );
        if let Some(item) = project
            .model
            .types
            .iter_mut()
            .find(|item| item.id == data_type.id)
        {
            item.compu_method = Some(id);
        }
    }
}

pub(crate) fn ensure_unit(comm: &mut Comm, display: &str) -> UnitId {
    let display = display.trim();
    if let Some(unit) = comm.units.iter().find(|unit| unit.display_name == display) {
        return unit.id;
    }
    let id = UnitId(
        comm.units
            .iter()
            .map(|unit| unit.id.get())
            .max()
            .unwrap_or(0)
            + 1,
    );
    let mut short = identifier(display);
    if short.is_empty() {
        short = format!("Unit{}", id.get());
    }
    if comm
        .units
        .iter()
        .any(|unit| unit.short_name.eq_ignore_ascii_case(&short))
    {
        short = format!("{short}{}", id.get());
    }
    comm.units.push(Unit {
        id,
        short_name: short,
        long_name: display.to_string(),
        display_name: display.to_string(),
        factor_si_to_unit: 1.0,
        offset_si_to_unit: 0.0,
    });
    id
}

/// Merge `source` into `target` and remove `source`.
///
/// Every computation method, signal and generated data type that named the
/// source unit now names the target. The two units must describe the same
/// physical scale; otherwise the merge would silently change the meaning of the
/// linked objects, so it is refused instead.
pub(crate) fn merge_units(
    project: &mut Project,
    source: UnitId,
    target: UnitId,
) -> Result<(), String> {
    if source == target {
        return Err("Pick two different units to merge.".into());
    }
    let source_unit = project
        .comm
        .units
        .iter()
        .find(|unit| unit.id == source)
        .cloned()
        .ok_or_else(|| "The unit to merge is no longer in the catalog.".to_string())?;
    let target_unit = project
        .comm
        .units
        .iter()
        .find(|unit| unit.id == target)
        .cloned()
        .ok_or_else(|| "The target unit is no longer in the catalog.".to_string())?;
    if (source_unit.factor_si_to_unit - target_unit.factor_si_to_unit).abs() > 1e-12
        || (source_unit.offset_si_to_unit - target_unit.offset_si_to_unit).abs() > 1e-12
    {
        return Err(format!(
            "Units {} and {} use different SI factors or offsets; align them before merging so the linked objects keep their physical meaning.",
            source_unit.display_name, target_unit.display_name
        ));
    }

    let methods: Vec<CompuMethodId> = project
        .comm
        .compu_methods
        .iter()
        .filter(|method| method.unit == Some(source))
        .map(|method| method.id)
        .collect();
    for method in &mut project.comm.compu_methods {
        if method.unit == Some(source) {
            method.unit = Some(target);
        }
    }
    for signal in &mut project.comm.signals {
        if signal.unit.as_deref() == Some(source_unit.display_name.as_str())
            || signal
                .compu_method
                .is_some_and(|method| methods.contains(&method))
        {
            signal.unit = Some(target_unit.display_name.clone());
        }
    }
    for data_type in &mut project.model.types {
        if data_type.unit.as_deref() == Some(source_unit.display_name.as_str())
            || data_type
                .compu_method
                .is_some_and(|method| methods.contains(&method))
        {
            data_type.unit = Some(target_unit.display_name.clone());
        }
    }
    project.comm.units.retain(|unit| unit.id != source);
    project.dirty = true;
    project.touch();
    Ok(())
}

fn category_of(factor: f64, offset: f64, values: &[(i64, String)]) -> CompuMethodCategory {
    if values.is_empty() {
        CompuMethodCategory::Linear
    } else if factor != 1.0 || offset != 0.0 {
        CompuMethodCategory::ScaleLinearAndTextTable
    } else {
        CompuMethodCategory::TextTable
    }
}

/// The same encoding may be reached from several signals. The first signal gives
/// it a readable name; every later signal reuses the catalog entry.
fn ensure_method(
    comm: &mut Comm,
    hint: &str,
    unit: Option<UnitId>,
    factor: f64,
    offset: f64,
    values: &[(i64, String)],
) -> CompuMethodId {
    let category = category_of(factor, offset, values);
    if let Some(id) = method_id(comm, category, unit, factor, offset, values) {
        return id;
    }
    let mut name = identifier(&format!("{hint}Encoding"));
    if name.is_empty() {
        let id = next_method_id(comm);
        name = format!("Encoding{}", id.get());
    }
    push_method(comm, name, category, unit, factor, offset, values)
}

/// Keep the name a supplier file gave a COMPU-METHOD. Imported methods are added
/// before `sync` runs; content matching then makes every signal reuse the file's
/// entry instead of creating a second, signal-named copy.
pub(crate) fn ensure_named_method(
    comm: &mut Comm,
    name: &str,
    unit: Option<UnitId>,
    factor: f64,
    offset: f64,
    values: &[(i64, String)],
) -> CompuMethodId {
    let category = category_of(factor, offset, values);
    if let Some(id) = method_id(comm, category, unit, factor, offset, values) {
        return id;
    }
    let mut name = identifier(name);
    if name.is_empty() {
        name = format!("Encoding{}", next_method_id(comm).get());
    }
    push_method(comm, name, category, unit, factor, offset, values)
}

fn method_id(
    comm: &Comm,
    category: CompuMethodCategory,
    unit: Option<UnitId>,
    factor: f64,
    offset: f64,
    values: &[(i64, String)],
) -> Option<CompuMethodId> {
    comm.compu_methods
        .iter()
        .find(|method| {
            method.category == category
                && method.unit == unit
                && method.factor == factor
                && method.offset == offset
                && method.values == values
        })
        .map(|method| method.id)
}

fn next_method_id(comm: &Comm) -> CompuMethodId {
    CompuMethodId(
        comm.compu_methods
            .iter()
            .map(|method| method.id.get())
            .max()
            .unwrap_or(0)
            + 1,
    )
}

fn push_method(
    comm: &mut Comm,
    mut name: String,
    category: CompuMethodCategory,
    unit: Option<UnitId>,
    factor: f64,
    offset: f64,
    values: &[(i64, String)],
) -> CompuMethodId {
    let id = next_method_id(comm);
    if comm
        .compu_methods
        .iter()
        .any(|method| method.name.eq_ignore_ascii_case(&name))
    {
        name = format!("{name}{}", id.get());
    }
    comm.compu_methods.push(CompuMethod {
        id,
        name,
        category,
        unit,
        factor,
        offset,
        values: values.to_vec(),
    });
    id
}
