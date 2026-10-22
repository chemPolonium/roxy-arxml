//! Physical range checks shared by import, editing, validation and generation.

use super::*;

#[derive(Clone, Debug)]
pub struct RangeIssue {
    pub reason: String,
    pub action: &'static str,
}

fn range_text(signal: &Signal) -> String {
    let lower = signal
        .min
        .map(|value| value.to_string())
        .unwrap_or_else(|| "-INF".into());
    let upper = signal
        .max
        .map(|value| value.to_string())
        .unwrap_or_else(|| "INF".into());
    format!(
        "{}{lower} … {upper}{}",
        if signal.min.is_none() || signal.min_open {
            "("
        } else {
            "["
        },
        if signal.max.is_none() || signal.max_open {
            ")"
        } else {
            "]"
        }
    )
}

/// The facts a stated range contradicts. An empty vector means the range is
/// consistent or absent.
pub fn signal_range_issues(comm: &Comm, signal: &Signal) -> Vec<RangeIssue> {
    let mut issues = vec![];
    if signal.min.is_none() && signal.max.is_none() {
        return issues;
    }
    if let (Some(lower), Some(upper)) = (signal.min, signal.max) {
        if lower > upper {
            issues.push(RangeIssue {
                reason: format!(
                    "its lower bound {lower} is above its upper bound {upper}."
                ),
                action: "Correct the range in the Signal editor or the source matrix.",
            });
            return issues;
        }
        if lower == upper && (signal.min_open || signal.max_open) {
            issues.push(RangeIssue {
                reason: format!(
                    "its open range with equal bounds ({}) contains no value.",
                    range_text(signal)
                ),
                action: "Close the bound or widen the range in the Signal editor.",
            });
            return issues;
        }
    }
    let float = signal
        .base_type
        .and_then(|id| comm.base_type(id))
        .is_some_and(|base| {
            base.platform_name()
                .is_some_and(|name| name.starts_with("float"))
        });
    let bits = signal.length;
    if !float && bits > 0 && bits <= 64 && signal.factor != 0.0 {
        let convert = |value: f64| (value - signal.offset) / signal.factor;
        let mut raw_lower = signal.min.map(convert);
        let mut raw_upper = signal.max.map(convert);
        if signal.factor < 0.0 {
            std::mem::swap(&mut raw_lower, &mut raw_upper);
        }
        let (domain_lower, domain_upper) = if signal.signed {
            (
                -(2f64.powi(bits as i32 - 1)),
                2f64.powi(bits as i32 - 1) - 1.0,
            )
        } else {
            (0.0, 2f64.powi(bits as i32) - 1.0)
        };
        if raw_lower.is_some_and(|value| value < domain_lower)
            || raw_upper.is_some_and(|value| value > domain_upper)
        {
            issues.push(RangeIssue {
                reason: format!(
                    "its physical range {} converts to a raw range outside its {bits}-bit {} domain.",
                    range_text(signal),
                    if signal.signed { "signed" } else { "unsigned" }
                ),
                action: "Widen the base type/bit length or narrow the stated range.",
            });
        }
    }
    if let Some(initial) = signal.init_value
        && signal.factor != 0.0
    {
        let physical = signal.offset + signal.factor * initial;
        let below = signal
            .min
            .is_some_and(|lower| physical < lower || (signal.min_open && physical == lower));
        let above = signal
            .max
            .is_some_and(|upper| physical > upper || (signal.max_open && physical == upper));
        if below || above {
            issues.push(RangeIssue {
                reason: format!(
                    "its raw initial value {initial} maps to physical {physical}, outside its stated physical range {}.",
                    range_text(signal)
                ),
                action: "Change the initial value or the range in the Signal editor.",
            });
        }
    }
    issues
}

/// Drop range rows whose signal is gone, so a delete cannot leave a problem
/// pointing at an object no longer in the matrix.
pub fn prune_signal_range_diagnostics(project: &mut Project) {
    let present: std::collections::HashSet<Key> = project
        .comm
        .signals
        .iter()
        .map(|signal| Key::new(Kind::Signal, signal.id))
        .collect();
    project.diagnostics.retain(|diagnostic| {
        diagnostic.code != "RXA-1149"
            || diagnostic.object.is_none_or(|key| {
                key.kind != Kind::Signal || present.contains(&key)
            })
    });
}

pub fn signal_range_diagnostics(signal: &Signal, issues: &[RangeIssue], phase: Phase) -> Vec<Diagnostic> {
    issues
        .iter()
        .map(|issue| {
            Diagnostic::new(
                Severity::Warning,
                "RXA-1149",
                format!("Signal {}: {}", signal.name, issue.reason),
                phase,
            )
            .object(Key::new(Kind::Signal, signal.id))
            .action(issue.action)
        })
        .collect()
}
