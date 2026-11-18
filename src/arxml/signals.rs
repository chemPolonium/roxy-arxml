//! Signals: encodings, positions, ports, groups and duplicate detection.

use super::*;

/// The numbers a `COMPU-METHOD` (or one signal's reference to it) states.
struct ScaleFacts {
    factor: f64,
    offset: f64,
    unit: Option<String>,
    min: Option<f64>,
    max: Option<f64>,
    min_open: bool,
    max_open: bool,
    linear_scales: usize,
}

impl<'a> Reader<'a> {
    pub(super) fn read_signals(&mut self, comm: &mut Comm, _pdu_ids: &HashMap<String, u32>) {
        let signals = self.nodes("I-SIGNAL");
        // A matrix may state the physical scaling on the SYSTEM-SIGNAL (that is where
        // Vector puts it) rather than on the I-SIGNAL. Read those first, keyed by the
        // path the I-SIGNAL refers to.
        let system_compu: HashMap<String, String> = self
            .nodes("SYSTEM-SIGNAL")
            .into_iter()
            .filter_map(|(path, node)| {
                reference(node, "COMPU-METHOD-REF").map(|compu| (path, compu))
            })
            .collect();
        // A repeated short name is only a duplicate definition when the encoding
        // matches too: two different signals that happen to share a name (the
        // same switch in two frames) are not one signal defined twice. Signals
        // that name the same SYSTEM-SIGNAL are fan-out instances, not duplicates.
        let mut first_of: HashMap<
            String,
            (
                IsignalId,
                (u32, bool, bool, f64, f64, Option<String>),
                Option<SystemSignalId>,
            ),
        > = HashMap::new();
        for (path, node) in signals {
            let name = short_name(node);
            let length = match number(node, "LENGTH") {
                Some(length) => length as u32,
                None => {
                    self.report(
                        Severity::Error,
                        "RXA-1105",
                        format!("Signal {name} has no LENGTH, so its bit width is unknown."),
                        &path,
                    );
                    0
                }
            };
            let base_path = reference(node, "BASE-TYPE-REF");
            let base_node = base_path
                .as_deref()
                .and_then(|path| self.objects.get(path))
                .copied();
            let base_name = base_node.map(short_name);
            if base_path.is_some() && base_node.is_none() {
                self.report_action(
                    Severity::Error,
                    "RXA-1101",
                    format!(
                        "Signal {name} refers to a SW-BASE-TYPE that is not defined by the files read, so signedness is unknown."
                    ),
                    &path,
                    "Add the file that defines the SW-BASE-TYPE to the import; the signal is read as unsigned.",
                );
            }
            // The declared encoding and width are the fact; the short name is only
            // what the author called it.
            let declared = base_node.and_then(declared_base);
            if declared.is_none() {
                // Both ways the storage type ends up as a choice, and that choice is
                // questioned once per type by RXA-2211 with a button to settle it. A
                // matrix that states no base type is normal (that is how a DBC-style
                // export reads), and a character array is outside what this tool
                // writes, so this row only states which of the two it was. A base
                // type that is named but missing is already the Error RXA-1101;
                // repeating it here would only add a second row for one defect.
                if !(base_path.is_some() && base_node.is_none()) {
                    let (why, action) = match base_node {
                        Some(base) => (
                            unsupported_base_reason(base),
                            if character_array(base) {
                                "Exclude its PDU under Mapping Rules / Signal selection, or confirm the integer type if those bytes really are one number."
                            } else {
                                "Open Data Types and confirm the type the reader guessed, or replace it on the elements that use it."
                            },
                        ),
                        None => (
                            "names no base type, so signedness cannot be decided".to_string(),
                            "Open Data Types and confirm the type the reader guessed, or replace it on the elements that use it.",
                        ),
                    };
                    self.report_action(
                        Severity::Info,
                        "RXA-1106",
                        format!("Signal {name} {why}."),
                        &path,
                        action,
                    );
                }
            }
            let signed = declared
                .as_deref()
                .map(|base| base.starts_with("sint"))
                .unwrap_or_else(|| {
                    base_name
                        .as_deref()
                        .is_some_and(|base| base.starts_with("sint") || base.starts_with("sfloat"))
                });
            let system_ref = reference(node, "SYSTEM-SIGNAL-REF");
            let synthetic_system = system_ref
                .as_deref()
                .is_some_and(|path| self.synthetic_systems.contains(path));
            let system_signal = system_ref.as_deref().and_then(|path| {
                if self.synthetic_systems.contains(path) {
                    None
                } else {
                    self.system_signal_ids.get(path).copied()
                }
            });
            if system_ref.is_some() && system_signal.is_none() && !synthetic_system {
                self.report(
                    Severity::Warning,
                    "RXA-1123",
                    format!(
                        "Signal {name} names a SYSTEM-SIGNAL that is not defined by the files read; its logical identity is kept as its own."
                    ),
                    &path,
                );
            }
            let compu = reference(node, "COMPU-METHOD-REF").or_else(|| {
                system_ref
                    .as_deref()
                    .and_then(|signal| system_compu.get(signal).cloned())
            });
            let compu_node = compu
                .as_deref()
                .and_then(|path| self.objects.get(path))
                .copied();
            if compu.is_some() && compu_node.is_none() {
                self.report(
                    Severity::Warning,
                    "RXA-1109",
                    format!(
                        "Signal {name} refers to a COMPU-METHOD that is not defined by the files read, so its physical values are unknown."
                    ),
                    &path,
                );
            }
            let scaling = match compu_node {
                Some(node) => self.scaling(node, &name, &path),
                None => (1.0, 0.0, None, None, None, false, false),
            };
            let constraint = self
                .data_constraint(node, &name, &path, scaling.0, scaling.1)
                .or_else(|| {
                    system_ref
                        .as_deref()
                        .and_then(|target| self.objects.get(target).copied())
                        .and_then(|system| {
                            self.data_constraint(system, &name, &path, scaling.0, scaling.1)
                        })
                })
                .or_else(|| self.type_constraint(node, &name, &path, scaling.0, scaling.1))
                .or_else(|| {
                    system_ref
                        .as_deref()
                        .and_then(|target| self.objects.get(target).copied())
                        .and_then(|system| {
                            self.type_constraint(system, &name, &path, scaling.0, scaling.1)
                        })
                });
            let (min, max, min_open, max_open) =
                constraint.unwrap_or((scaling.3, scaling.4, scaling.5, scaling.6));
            let values = compu_node
                .map(|node| self.text_table(node))
                .unwrap_or_default();
            let base_type = base_path
                .as_deref()
                .and_then(|path| self.base_type_ids.get(path))
                .copied();

            // A supplier may type a signal with an array or record. The matrix
            // model has no shape for those yet, so keep the bits but report the
            // type instead of letting the width guess turn it into a scalar.
            let structured = self.structured_type(node).or_else(|| {
                system_ref
                    .as_deref()
                    .and_then(|target| self.objects.get(target).copied())
                    .and_then(|system| self.structured_type(system))
            });
            if let Some((type_path, kind)) = &structured {
                let type_name = type_path.rsplit('/').next().unwrap_or(type_path);
                let article = if *kind == "array" { "an" } else { "a" };
                self.report_action(
                    Severity::Warning,
                    "RXA-1162",
                    format!(
                        "Signal {name} uses {article} {kind} data type {type_name}, which this tool does not model; its bits stay in the matrix, but no interface data element is generated for it."
                    ),
                    &path,
                    "Model the structured type (PLAN G3); until then the signal stays in the matrix without an interface data element.",
                );
            }

            let mapping = self.mappings.get(&path).copied();
            let Some(mapping) = mapping else {
                self.report_action(
                    Severity::Warning,
                    "RXA-1107",
                    format!(
                        "Signal {name} is not mapped into any PDU, so it is not part of the traffic."
                    ),
                    &path,
                    "Map the signal into a PDU in the database; an unmapped signal gets no data element.",
                );
                continue;
            };
            let encoding = (
                length,
                signed,
                mapping.big_endian,
                scaling.0,
                scaling.1,
                scaling.2.clone(),
            );
            let duplicate_of = match first_of.get(&name) {
                Some((first, kept, first_system))
                    if kept == &encoding && first_system.is_none() && system_signal.is_none() =>
                {
                    Some(*first)
                }
                _ => None,
            };
            match duplicate_of {
                Some(first) => self.report(
                    Severity::Info,
                    "RXA-1108",
                    format!(
                        "Signal {name} is defined more than once with the same encoding (first as #{first}); the later definition is marked as a duplicate."
                    ),
                    &path,
                ),
                None => {
                    if !first_of.contains_key(&name) {
                        first_of.insert(
                            name.clone(),
                            (
                                IsignalId(comm.signals.len() as u32),
                                encoding.clone(),
                                system_signal,
                            ),
                        );
                    }
                }
            }

            let id = IsignalId(comm.signals.len() as u32);
            self.signal_ids.insert(path.clone(), id);
            let byte_order = if mapping.big_endian {
                ByteOrder::MostSignificantFirst
            } else {
                ByteOrder::LeastSignificantFirst
            };
            comm.isignal_pdu_mappings.push(IsignalPduMapping {
                id: IsignalPduMappingId(comm.isignal_pdu_mappings.len() as u32),
                isignal: id,
                pdu: mapping.pdu,
                start_bit: mapping.start_bit,
                byte_order,
                update_bit: mapping.update_bit,
            });
            let init_value = below(node, "INIT-VALUE")
                .and_then(|value| below(value, "VALUE"))
                .and_then(|value| value.text()?.trim().parse::<f64>().ok());
            let signal = Signal {
                id,
                name: name.clone(),
                system_signal,
                length,
                init_value,
                signed,
                factor: scaling.0,
                offset: scaling.1,
                min,
                max,
                min_open,
                max_open,
                unit: scaling.2,
                compu_method: None,
                values,
                base_type,
                structured_type: structured.map(|(path, _)| path),
                comment: comment(node),
                duplicate_of,
            };
            for issue in crate::model::signal_range_issues(comm, &signal) {
                self.report_action(
                    Severity::Warning,
                    "RXA-1149",
                    format!("Signal {}: {}", signal.name, issue.reason),
                    &path,
                    issue.action,
                );
            }
            comm.signals.push(signal);
        }
    }

    /// Point each imported object back at the file and ARXML path it came from.
    /// A name that occurs twice in the read files is skipped rather than
    /// attributed to the wrong one; that case is already reported as RXA-1108.
    pub(super) fn record_provenance(&mut self, comm: &Comm) {
        let objects: Vec<(String, String)> = self
            .objects
            .iter()
            .map(|(path, node)| (path.clone(), node.tag_name().name().to_string()))
            .collect();
        let mut repeated: HashSet<(String, String)> = HashSet::new();
        let mut seen: HashSet<(String, String)> = HashSet::new();
        for (path, tag) in &objects {
            let name = path.rsplit('/').next().unwrap_or_default().to_string();
            if !seen.insert((tag.clone(), name.clone())) {
                repeated.insert((tag.clone(), name));
            }
        }
        for (path, tag) in objects {
            let name = match path.rsplit('/').next() {
                Some(name) => name,
                None => continue,
            };
            if repeated.contains(&(tag.clone(), name.to_string())) {
                continue;
            }
            let key = match tag.as_str() {
                "ECU-INSTANCE" => comm
                    .ecus
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Ecu, item.id)),
                "CAN-CLUSTER" => comm
                    .networks
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Network, item.id)),
                "CAN-FRAME" => comm
                    .frames
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Frame, item.id)),
                "I-SIGNAL-I-PDU" => comm
                    .pdus
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Pdu, item.id)),
                "CONTAINER-I-PDU" => comm
                    .pdus
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Pdu, item.id)),
                "I-SIGNAL" => comm
                    .signals
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::Signal, item.id)),
                "I-SIGNAL-GROUP" => comm
                    .groups
                    .iter()
                    .find(|item| item.name == name)
                    .map(|item| Key::new(Kind::SignalGroup, item.id)),
                _ => None,
            };
            if let Some(key) = key {
                self.note(key, &path);
            }
        }
        // A text table is a meaning, not a scaling; generation keeps the raw integer,
        // so say how many signals carry one instead of silently dropping the table.
        let enumerated = comm
            .signals
            .iter()
            .filter(|signal| !signal.values.is_empty())
            .count();
        if enumerated > 0 {
            self.report(
                Severity::Info,
                "RXA-1120",
                format!(
                    "{enumerated} signal(s) carry a text table (enumerated values); generation keeps their raw integers and Properties shows the table."
                ),
                "/",
            );
        }
    }

    /// The structured data type an object names, if any: `(path, kind)`. Both
    /// the signal and its SYSTEM-SIGNAL may carry the type reference, so the
    /// caller checks both nodes.
    fn structured_type(&self, node: Node) -> Option<(String, &'static str)> {
        for tag in [
            "APPLICATION-DATA-TYPE-REF",
            "IMPLEMENTATION-DATA-TYPE-REF",
            "DATA-TYPE-REF",
            "TYPE-TREF",
        ] {
            let Some(target) = reference(node, tag) else {
                continue;
            };
            let Some(type_node) = self.objects.get(&target).copied() else {
                continue;
            };
            let kind = match type_node.tag_name().name() {
                "APPLICATION-ARRAY-DATA-TYPE" => "array",
                "APPLICATION-RECORD-DATA-TYPE" => "record",
                "IMPLEMENTATION-DATA-TYPE" => {
                    match child_text(type_node, "CATEGORY").as_deref().map(str::trim) {
                        Some("ARRAY") => "array",
                        Some("STRUCTURE") => "record",
                        Some("UNION") => "union",
                        _ => continue,
                    }
                }
                _ => continue,
            };
            return Some((target, kind));
        }
        None
    }

    /// A type-level DATA-CONSTR applies when the I-Signal or SystemSignal
    /// references an application/implementation data type that carries one.
    fn type_constraint(
        &mut self,
        node: Node,
        signal: &str,
        path: &str,
        factor: f64,
        offset: f64,
    ) -> Option<(Option<f64>, Option<f64>, bool, bool)> {
        for tag in [
            "APPLICATION-DATA-TYPE-REF",
            "IMPLEMENTATION-DATA-TYPE-REF",
            "DATA-TYPE-REF",
            "TYPE-TREF",
        ] {
            let Some(target) = reference(node, tag) else {
                continue;
            };
            let Some(type_node) = self.objects.get(&target).copied() else {
                continue;
            };
            if let Some(constraint) = self.data_constraint(type_node, signal, path, factor, offset)
            {
                return Some(constraint);
            }
        }
        None
    }

    /// An explicit `DATA-CONSTR-REF` on the I-Signal or its SystemSignal wins
    /// over the CompuMethod scale limits. Bounds are physical values; `-INF`
    /// and `INF` mean unbounded, and `INTERVAL-TYPE=OPEN` excludes the bound.
    fn data_constraint(
        &mut self,
        node: Node,
        signal: &str,
        path: &str,
        factor: f64,
        offset: f64,
    ) -> Option<(Option<f64>, Option<f64>, bool, bool)> {
        let target = reference(node, "DATA-CONSTR-REF")?;
        let Some(data_constr) = self.objects.get(&target).copied() else {
            self.report(
                Severity::Warning,
                "RXA-1101",
                format!(
                    "Signal {signal} refers to data constraint {target}, which is not defined by the files read; its range falls back to the CompuMethod."
                ),
                path,
            );
            return None;
        };
        let read_limit = |constraints: Node, tag: &str| -> Option<(Option<f64>, bool)> {
            let element = below(constraints, tag)?;
            let text = element.text()?.trim();
            let open = element
                .attribute("INTERVAL-TYPE")
                .is_some_and(|kind| kind == "OPEN" || kind == "INFINITE");
            let value = match text {
                "-INF" | "INF" | "+INF" | "INFINITE" => None,
                _ => Some(text.parse::<f64>().ok()?),
            };
            Some((value, open))
        };
        let read_pair = |constraints: Node| -> Option<(Option<f64>, Option<f64>, bool, bool)> {
            let lower = read_limit(constraints, "LOWER-LIMIT");
            let upper = read_limit(constraints, "UPPER-LIMIT");
            if lower.is_none() && upper.is_none() {
                return None;
            }
            Some((
                lower.and_then(|(value, _)| value),
                upper.and_then(|(value, _)| value),
                lower.is_some_and(|(_, open)| open),
                upper.is_some_and(|(_, open)| open),
            ))
        };
        let mut combined: Option<(Option<f64>, Option<f64>, bool, bool)> = None;
        for rule in data_constr
            .descendants()
            .filter(|node| node.has_tag_name("DATA-CONSTR-RULE"))
        {
            let (constraints, internal) = if let Some(physical) = below(rule, "PHYS-CONSTRS") {
                (physical, false)
            } else if let Some(internal) = below(rule, "INTERNAL-CONSTRS") {
                (internal, true)
            } else {
                continue;
            };
            let Some((mut lower, mut upper, mut lower_open, mut upper_open)) =
                read_pair(constraints)
            else {
                continue;
            };
            if internal && factor != 0.0 {
                lower = lower.map(|value| offset + factor * value);
                upper = upper.map(|value| offset + factor * value);
                if factor < 0.0 {
                    std::mem::swap(&mut lower, &mut upper);
                    std::mem::swap(&mut lower_open, &mut upper_open);
                }
            }
            combined = Some(match combined {
                None => (lower, upper, lower_open, upper_open),
                Some((current_lower, current_upper, current_lower_open, current_upper_open)) => {
                    let (lower, lower_open) = match (current_lower, lower) {
                        (None, _) | (_, None) => (None, false),
                        (Some(a), Some(b)) if b > a => (Some(b), lower_open),
                        (Some(a), Some(b)) if a > b => (Some(a), current_lower_open),
                        (Some(a), Some(_)) => (Some(a), current_lower_open || lower_open),
                    };
                    let (upper, upper_open) = match (current_upper, upper) {
                        (None, _) | (_, None) => (None, false),
                        (Some(a), Some(b)) if b < a => (Some(b), upper_open),
                        (Some(a), Some(b)) if a < b => (Some(a), current_upper_open),
                        (Some(a), Some(_)) => (Some(a), current_upper_open || upper_open),
                    };
                    (lower, upper, lower_open, upper_open)
                }
            });
        }
        combined
    }

    /// `factor`, `offset`, `unit`, `min`, `max` from a COMPU-METHOD. A pure text
    /// table (`COMPU-CONST`) carries no scaling; a combined linear + text table
    /// uses its one linear scale, which is the part our model can carry.
    fn scaling(
        &mut self,
        node: Node,
        signal: &str,
        path: &str,
    ) -> (
        f64,
        f64,
        Option<String>,
        Option<f64>,
        Option<f64>,
        bool,
        bool,
    ) {
        let facts = self.scale_facts(node);
        if facts.linear_scales > 1 {
            self.report(
                Severity::Warning,
                "RXA-1144",
                format!(
                    "Signal {signal} has {} linear scales; only the first is modeled, because the interface type can carry one linear scaling.",
                    facts.linear_scales
                ),
                path,
            );
        }
        (
            facts.factor,
            facts.offset,
            facts.unit,
            facts.min,
            facts.max,
            facts.min_open,
            facts.max_open,
        )
    }

    /// The numeric facts of one COMPU-METHOD. The catalog import and the signal
    /// reader must see exactly the same numbers; only the reader reports the
    /// multi-scale warning.
    fn scale_facts(&self, node: Node) -> ScaleFacts {
        let unit = reference(node, "UNIT-REF")
            .as_deref()
            .and_then(|path| self.objects.get(path))
            .and_then(|unit| child_text(*unit, "DISPLAY-NAME").or_else(|| Some(short_name(*unit))));
        let scales: Vec<Node> = node
            .descendants()
            .filter(|scale| scale.has_tag_name("COMPU-SCALE"))
            .collect();
        let linear: Vec<Node> = scales
            .iter()
            .copied()
            .filter(|scale| {
                below(*scale, "COMPU-RATIONAL-COEFFS").is_some()
                    || below(*scale, "COMPU-NUMERATOR").is_some()
            })
            .collect();
        let linear_scales = linear.len();
        let Some(scale) = linear.first().copied() else {
            // A pure text table carries meanings, not a physical scaling or a
            // physical range. Its values are read separately as the value table.
            return ScaleFacts {
                factor: 1.0,
                offset: 0.0,
                unit,
                min: None,
                max: None,
                min_open: false,
                max_open: false,
                linear_scales,
            };
        };
        let limit = |tag: &str| -> Option<(Option<f64>, bool)> {
            let element = below(scale, tag)?;
            let text = element.text()?.trim();
            let open = element
                .attribute("INTERVAL-TYPE")
                .is_some_and(|kind| kind == "OPEN" || kind == "INFINITE");
            let value = match text {
                "-INF" | "INF" | "INFINITE" => None,
                _ => Some(text.parse::<f64>().ok()?),
            };
            Some((value, open))
        };
        let mut lower = limit("LOWER-LIMIT").unwrap_or((None, false));
        let mut upper = limit("UPPER-LIMIT").unwrap_or((None, false));
        let numerator: Vec<f64> = below(scale, "COMPU-NUMERATOR")
            .into_iter()
            .flat_map(|node| node.children())
            .filter_map(|value| value.text()?.trim().parse().ok())
            .collect();
        let denominator = below(scale, "COMPU-DENOMINATOR")
            .and_then(|node| node.children().next())
            .and_then(|value| value.text()?.trim().parse::<f64>().ok())
            .filter(|value| *value != 0.0)
            .unwrap_or(1.0);
        let offset = numerator.first().copied().unwrap_or_default() / denominator;
        let factor = numerator.get(1).copied().unwrap_or(1.0) / denominator;
        if lower.0.is_none() && upper.0.is_none() {
            return ScaleFacts {
                factor,
                offset,
                unit,
                min: None,
                max: None,
                min_open: false,
                max_open: false,
                linear_scales,
            };
        }
        if factor < 0.0 {
            std::mem::swap(&mut lower, &mut upper);
        }
        ScaleFacts {
            factor,
            offset,
            unit,
            min: lower.0.map(|value| offset + factor * value),
            max: upper.0.map(|value| offset + factor * value),
            min_open: lower.1,
            max_open: upper.1,
            linear_scales,
        }
    }

    /// Import the file's own COMPU-METHOD catalog, names included. `sync` runs
    /// after the import and matches by content, so a signal picks the method the
    /// file named instead of creating a second copy named after the signal.
    pub(super) fn read_compu_methods(&mut self, comm: &mut Comm) {
        for (_path, node) in self.nodes("COMPU-METHOD") {
            let name = short_name(node);
            if name.trim().is_empty() {
                continue;
            }
            let facts = self.scale_facts(node);
            let values = self.text_table(node);
            let unit = facts
                .unit
                .as_deref()
                .map(|display| crate::model::ensure_unit(comm, display));
            crate::model::ensure_named_method(
                comm,
                &name,
                unit,
                facts.factor,
                facts.offset,
                &values,
            );
        }
    }

    /// The value→text pairs of a TEXTTABLE compu method, in the matrix's order.
    fn text_table(&self, node: Node) -> Vec<(i64, String)> {
        node.descendants()
            .filter(|scale| scale.has_tag_name("COMPU-SCALE"))
            .filter_map(|scale| {
                let value = number(scale, "LOWER-LIMIT")?;
                let text =
                    below(scale, "COMPU-CONST").and_then(|constant| child_text(constant, "VT"))?;
                let text = text.trim();
                if text.is_empty() {
                    return None;
                }
                Some((value as i64, text.to_string()))
            })
            .collect()
    }

    /// A matrix may carry the ECU usage on signal ports instead of PDU groups: every
    /// I-SIGNAL-TRIGGERING lists the ports of one signal, and a port belongs to the
    /// ECU whose connector owns it. Fill a PDU's sender and receivers from those
    /// ports when no OUT group named them; nothing a group set is overwritten.
    pub(super) fn read_signal_ports(&mut self, comm: &mut Comm) {
        let port_nodes = self.nested_nodes("I-SIGNAL-PORT");
        let triggering_nodes = self.nested_nodes("I-SIGNAL-TRIGGERING");
        if port_nodes.is_empty() || triggering_nodes.is_empty() {
            return;
        }

        // The port short name is unique enough to match the I-SIGNAL-PORT-REF tail;
        // its ECU is the ECU-INSTANCE it sits in.
        let mut ports: HashMap<String, (String, EcuId)> = HashMap::new();
        for node in port_nodes {
            let Some(ecu_name) = ancestor_ecu(node) else {
                continue;
            };
            let Some(ecu) = comm.ecus.iter().find(|ecu| ecu.name == ecu_name) else {
                continue;
            };
            let direction = child_text(node, "COMMUNICATION-DIRECTION").unwrap_or_default();
            ports.insert(short_name(node), (direction, ecu.id));
        }
        if ports.is_empty() {
            return;
        }

        let mut usage: HashMap<String, (Vec<EcuId>, Vec<EcuId>)> = HashMap::new();
        for node in triggering_nodes {
            let Some(signal) = reference(node, "I-SIGNAL-REF") else {
                continue;
            };
            let name = signal.rsplit('/').next().unwrap_or_default().to_string();
            let entry = usage.entry(name).or_default();
            for port in references(node, "I-SIGNAL-PORT-REF") {
                let Some((direction, ecu)) =
                    port.rsplit('/').next().and_then(|port| ports.get(port))
                else {
                    continue;
                };
                match direction.as_str() {
                    "OUT" if !entry.0.contains(ecu) => entry.0.push(*ecu),
                    "IN" if !entry.1.contains(ecu) => entry.1.push(*ecu),
                    _ => {}
                }
            }
        }
        if usage.is_empty() {
            return;
        }

        let mut out_by_pdu: HashMap<PduId, Vec<EcuId>> = HashMap::new();
        let mut in_by_pdu: HashMap<PduId, Vec<EcuId>> = HashMap::new();
        for signal in &comm.signals {
            let Some((out, input)) = usage.get(&signal.name) else {
                continue;
            };
            let Some(pdu_id) = comm.pdu_of(signal.id) else {
                continue;
            };
            for ecu in out {
                let list = out_by_pdu.entry(pdu_id).or_default();
                if !list.contains(ecu) {
                    list.push(*ecu);
                }
            }
            for ecu in input {
                let list = in_by_pdu.entry(pdu_id).or_default();
                if !list.contains(ecu) {
                    list.push(*ecu);
                }
            }
        }

        let mut inferred = 0;
        let disagreed: Vec<String> = vec![];
        for pdu_id in comm.pdus.iter().map(|pdu| pdu.id).collect::<Vec<_>>() {
            if let Some(input) = in_by_pdu.remove(&pdu_id) {
                for ecu in input {
                    comm.ensure_pdu_ecu(pdu_id, ecu, RelationRole::Receiver);
                }
            }
            let had_senders = !comm.pdu_relation_senders(pdu_id).is_empty();
            if let Some(senders) = out_by_pdu.get(&pdu_id)
                && !had_senders
            {
                for ecu in senders {
                    comm.ensure_pdu_ecu(pdu_id, *ecu, RelationRole::Sender);
                }
            }
            if !had_senders && !comm.pdu_relation_senders(pdu_id).is_empty() {
                inferred += 1;
            }
        }
        if inferred > 0 {
            let note = if disagreed.is_empty() {
                String::new()
            } else {
                format!(
                    " {} PDU(s) named more than one sending ECU, and the first was taken: {}.",
                    disagreed.len(),
                    disagreed.join(", ")
                )
            };
            self.report(
                Severity::Info,
                "RXA-1119",
                format!(
                    "{inferred} PDU(s) named no sender in a PDU group; their sender was taken from the I-SIGNAL-PORT directions.{note}"
                ),
                "/",
            );
        }
    }

    /// Signal groups are stated beside the signals, not inside the PDUs. Their
    /// members are resolved against the signals that made it into the traffic;
    /// membership is a grouping rule input, not an encoding.
    pub(super) fn read_signal_groups(&mut self, comm: &mut Comm) {
        let groups = self.nodes("I-SIGNAL-GROUP");
        if groups.is_empty() {
            return;
        }
        let mut read = 0usize;
        let mut merged: HashMap<String, SignalGroupId> = HashMap::new();
        let mut members_by_group: HashMap<SignalGroupId, BTreeSet<IsignalId>> = HashMap::new();
        for (path, node) in groups {
            let name = short_name(node);
            // Per-PDU I-SIGNAL-GROUPs share one SYSTEM-SIGNAL-GROUP. Reading
            // them back as one logical group keeps the matrix model stable.
            let system_group = node
                .children()
                .find(|child| child.has_tag_name("SYSTEM-SIGNAL-GROUP-REF"))
                .and_then(|child| child.text())
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_string);
            let key = system_group
                .clone()
                .unwrap_or_else(|| format!("/Name/{name}"));
            let group_id = match merged.get(&key) {
                Some(id) => *id,
                None => {
                    let logical = system_group
                        .as_deref()
                        .and_then(|path| path.rsplit('/').next())
                        .filter(|text| !text.is_empty())
                        .unwrap_or(&name)
                        .to_string();
                    let id = SignalGroupId(comm.groups.len() as u32);
                    comm.groups.push(SignalGroup { id, name: logical });
                    comm.set_description(Key::new(Kind::SignalGroup, id), desc(node).as_deref());
                    merged.insert(key, id);
                    read += 1;
                    id
                }
            };
            let members = members_by_group.entry(group_id).or_default();
            for reference_node in node
                .descendants()
                .filter(|child| child.has_tag_name("I-SIGNAL-REF"))
            {
                let Some(target) = reference_node
                    .text()
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                else {
                    continue;
                };
                match self.signal_ids.get(target).copied() {
                    Some(id) => {
                        members.insert(id);
                    }
                    None => self.report_action(
                        Severity::Warning,
                        "RXA-1122",
                        format!(
                            "Signal group {name} names {target}, which is not a signal in the read traffic, so that member was dropped."
                        ),
                        &path,
                        "Add the file that defines the signal to the import, or remove the member in the matrix.",
                    ),
                }
            }
        }
        for (group_id, members) in members_by_group {
            if members.is_empty() {
                continue;
            }
            let members: Vec<IsignalId> = members.into_iter().collect();
            comm.replace_group_members(group_id, &members);
        }
        if read > 0 {
            self.report(
                Severity::Info,
                "RXA-1121",
                format!("{read} signal group(s) read from the matrix."),
                "/",
            );
        }
    }

    /// What the reader could not decide, phrased against the finished model.
    pub(super) fn note_duplicates(&mut self, comm: &Comm) {
        let unmapped = comm
            .pdus
            .iter()
            .filter(|pdu| {
                !(pdu.kind == PduKind::Secured
                    && pdu
                        .secured
                        .as_ref()
                        .is_some_and(|secured| secured.use_as_cryptographic_ipdu))
                    && comm.pdu_signal_ids(pdu.id).is_empty()
            })
            .count();
        if unmapped > 0 {
            self.report(
                Severity::Info,
                "RXA-1111",
                format!("{unmapped} PDU(s) in this file carry no signal."),
                "/",
            );
        }
        let senderless = comm
            .pdus
            .iter()
            .filter(|pdu| {
                comm.pdu_relation_senders(pdu.id).is_empty()
                    && comm.contained_mapping(pdu.id).is_none()
                    && comm.multiplexed_parent(pdu.id).is_none()
                    && comm.secured_parent(pdu.id).is_none()
                    && !(pdu.kind == PduKind::Secured
                        && comm
                            .secured_payload(pdu.id)
                            .is_some_and(|payload| !comm.pdu_relation_senders(payload).is_empty()))
            })
            .count();
        if senderless > 0 {
            self.report_action(
                Severity::Warning,
                "RXA-1112",
                format!(
                    "{senderless} PDU(s) are not in any ECU's OUT PDU group, so their sender is unknown."
                ),
                "/",
                "Put these PDUs into an ECU's OUT PDU group, or group interfaces by network instead of by sending ECU.",
            );
        }
    }
}
