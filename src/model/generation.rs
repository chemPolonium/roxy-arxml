//! Planning a generation: turn every signal into an interface, element and type,
//! and explain every decision that was not mechanical.

use super::*;

// ---------------------------------------------------------------------------
// Generation
// ---------------------------------------------------------------------------

/// The interface group a signal's rule choice puts it in. Generation and the rules
/// page example both ask this, so the example cannot name an interface the
/// generator would not have written.
pub(crate) fn group_key(rules: &Rules, project: &Project, signal: &Signal, pdu: &Pdu) -> String {
    let frame = project
        .comm
        .carrying_frame(pdu.id)
        .and_then(|id| project.comm.frame(id));
    let sender = project
        .comm
        .pdu_senders(pdu.id)
        .first()
        .copied()
        .unwrap_or(EcuId::NONE);
    match rules.grouping {
        Grouping::PerFrame => frame
            .map(|frame| frame.name.clone())
            .unwrap_or_else(|| "Unframed".into()),
        Grouping::PerSendingEcu if sender.is_none() => "Unassigned".into(),
        Grouping::PerSendingEcu => project
            .comm
            .ecu(sender)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| format!("Ecu{}", sender.get())),
        Grouping::PerNetwork => frame
            .and_then(|frame| project.comm.network(frame.network))
            .map(|network| network.name.clone())
            .unwrap_or_else(|| "Unassigned".into()),
        Grouping::PerSignalGroup => project
            .comm
            .groups_of_signal(signal.id)
            .first()
            .and_then(|id| project.comm.group(*id))
            .map(|group| group.name.clone())
            .unwrap_or_else(|| "Ungrouped".into()),
        Grouping::SingleInterface => "Common".into(),
    }
}

/// The data element name the naming rule gives a signal.
pub(crate) fn element_name(
    rules: &Rules,
    project: &Project,
    signal: &Signal,
    sender: EcuId,
) -> String {
    match rules.naming {
        Naming::KeepSignalName => signal.name.clone(),
        Naming::UpperCamel => upper_camel(&signal.name),
        Naming::PrefixEcu => format!(
            "{}{}",
            project
                .comm
                .ecu(sender)
                .map(|ecu| ecu.name.clone())
                .unwrap_or_default(),
            upper_camel(&signal.name)
        ),
    }
}

/// Build the interface model for the current rules and report every decision.
pub fn plan_generation(project: &Project) -> (IfModel, GenerationReport) {
    let rules = &project.rules;
    let mut build = Builder::default();
    let mut lines: Vec<ReportLine> = vec![];
    let mut created = 0usize;
    // What is already placed in an interface: `(interface, element name)` to the
    // data element, its type and the bit length it was made from. A matrix that
    // carries the same signal in two frames must produce one data element, not
    // a name collision.
    let mut placed: HashMap<(InterfaceId, String), (DataElementId, DataTypeId, u32)> = HashMap::new();

    if let Some(line) = grouping_cause(rules, project) {
        lines.push(line);
    }
    for pdu in project
        .comm
        .pdus
        .iter()
        .filter(|pdu| pdu.kind == PduKind::Multiplexed)
    {
        lines.push(
            ReportLine::new(
                ReportKind::Note,
                "RXA-2215",
                Some(Key::new(Kind::Pdu, pdu.id)),
                format!("Multiplexed PDU {}", pdu.name),
                format!(
                    "Every selector branch is exported as a data element; the selector value is not applied as a condition. {}",
                    multiplex_summary(&project.comm, pdu)
                ),
            )
            .action("Use the selector data element in the component to select the active variant."),
        );
    }

    for signal in &project.comm.signals {
        let pdu_id = project.comm.pdu_of(signal.id);
        let included = pdu_id.is_some_and(|id| {
            rules.includes(id.get())
                && project
                    .comm
                    .multiplexed_parent(id)
                    .is_none_or(|parent| rules.includes(parent.get()))
        });
        if !included {
            let pdu = pdu_id
                .and_then(|id| project.comm.pdu(id))
                .map(|pdu| pdu.name.clone())
                .unwrap_or_else(|| {
                    pdu_id
                        .map(|id| format!("PDU #{}", id.get()))
                        .unwrap_or_else(|| "no PDU".into())
                });
            lines.push(
                ReportLine::new(
                    ReportKind::Skipped,
                    "RXA-2201",
                    Some(Key::new(Kind::Signal, signal.id)),
                    format!("Signal {}", signal.name),
                    format!("Its PDU {pdu} is excluded from generation."),
                )
                .action("Turn the PDU back on under Mapping Rules / Signal selection."),
            );
            continue;
        }
        if let Some(duplicate) = signal.duplicate_of {
            if rules.skip_duplicate_signals {
                let other = project
                    .comm
                    .signal(duplicate)
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| format!("signal #{duplicate}"));
                lines.push(
                    ReportLine::new(
                        // A duplicate is a property of the source matrix, and the
                        // rule leaves it out; the generated model is still valid,
                        // so this is Information, not a warning about the output.
                        ReportKind::Note,
                        "RXA-2201",
                        Some(Key::new(Kind::Signal, signal.id)),
                        format!("Signal {}", signal.name),
                        format!(
                            "Marked as a duplicate of {other}, and skip-duplicate-signals is on."
                        ),
                    )
                    .action("Turn the option off to generate a data element for it as well."),
                );
                continue;
            }
        }
        let Some(pdu) = pdu_id.and_then(|id| project.comm.pdu(id)) else {
            lines.push(
                ReportLine::new(
                    ReportKind::Skipped,
                    "RXA-2201",
                    Some(Key::new(Kind::Signal, signal.id)),
                    format!("Signal {}", signal.name),
                    format!(
                        "It maps to PDU #{}, which the imported matrix does not contain.",
                        pdu_id.map(|id| id.to_string()).unwrap_or_else(|| "?".into())
                    ),
                )
                .action("Check the import diagnostics for the broken PDU reference."),
            );
            continue;
        };
        let sender = project
            .comm
            .pdu_relation_senders(pdu.id)
            .first()
            .copied()
            .unwrap_or(EcuId::NONE);
        let group_key = group_key(rules, project, signal, pdu);
        if let Some(line) = grouping_note(rules, signal, pdu, &group_key, project) {
            lines.push(line);
        }

        let interface_id = build.interface(
            &group_key,
            &rules.package,
            &rules.interface_prefix,
            describe_grouping(rules.grouping),
        );

        let (type_name, size_bits, declared) =
            candidate_type(&project.comm, signal, rules.preserve_signal_width);
        let review = !declared && rules.type_mapping == TypeMapping::Conservative;
        let type_id = build.data_type(&type_name, size_bits, review, signal);

        let name = element_name(rules, project, signal, sender);

        let access = if project.comm.pdu_relation_receivers(pdu.id).is_empty() {
            "read"
        } else {
            "readWrite"
        };
        if let Some((kept, kept_type, kept_length)) = placed.get(&(interface_id, name.clone()))
            && *kept_type == type_id
            && *kept_length == signal.length
        {
            lines.push(
                ReportLine::new(
                    ReportKind::Note,
                    "RXA-2214",
                    Some(Key::new(Kind::Signal, signal.id)),
                    format!("Signal {}", signal.name),
                    format!(
                        "It arrives again on {} with the same name and encoding as data element \
                     #{kept} in this interface, so no second element was made. Nothing was lost: \
                     one element carries both.",
                        pdu.name
                    ),
                )
                .action("Rename one of the signals if they really are two different items."),
            );
            continue;
        }
        let element_id = build.element(name.clone(), interface_id, type_id, signal.id, access);
        placed.insert(
            (interface_id, name.clone()),
            (element_id, type_id, signal.length),
        );
        created += 1;

        // A signal narrower than its type is not a decision: the storage types are
        // 1, 8, 16, 32 and 64 bit, so a 3-bit signal is carried by uint8 in every
        // tool. Say it once as a fact, and ask for nothing.
        if signal.length > 1 && size_bits != signal.length {
            lines.push(ReportLine::new(
                ReportKind::Note,
                "RXA-2203",
                Some(Key::new(Kind::DataElement, element_id)),
                format!("Data element {name}"),
                format!(
                    "The signal is {} bit wide, so {type_name} carries it with {} bit spare - \
                     the storage types are 1, 8, 16, 32 and 64 bit.",
                    signal.length,
                    size_bits - signal.length
                ),
            ));
        }
    }

    // Two signals that map to the same element name *inside one interface*
    // collide - a data element name only has to be unique within its interface,
    // so the same name in two interfaces is fine. The generator keeps both and
    // marks the second so the engineer decides, instead of guessing.
    let mut seen: HashMap<(InterfaceId, String), usize> = HashMap::new();
    for index in 0..build.elements.len() {
        let name = build.elements[index].name.clone();
        let interface_id = build.elements[index].interface_id;
        let key = (interface_id, name.clone());
        if let Some(first) = seen.get(&key).copied() {
            let other_id = build.elements[first].id;
            let other_signal = build.elements[first]
                .source_signal
                .and_then(|id| project.comm.signal(id))
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "an unknown source".into());
            let this_signal = build.elements[index]
                .source_signal
                .and_then(|id| project.comm.signal(id))
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "an unknown source".into());
            let reason = format!(
                "The naming rule produced this name for signal {this_signal} as well as for signal {other_signal} (data element #{other_id})."
            );
            build.elements[index].status = GenStatus::Conflict;
            build.elements[index].note = Some(format!(
                "Same name as data element #{other_id}; rename one of them or change the naming rule."
            ));
            lines.push(
                ReportLine::new(
                    ReportKind::Conflict,
                    "RXA-2202",
                    Some(Key::new(Kind::DataElement, build.elements[index].id)),
                    format!("Data element {name}"),
                    reason,
                )
                .action("Rename one of them in Properties, or change the naming rule."),
            );
        } else {
            seen.insert(key, index);
        }
    }

    let mut model = build.finish();
    rename_duplicate_types(&mut model, &mut lines);
    // Folding every signal of one bit length onto one type used to throw the
    // scaling away. The types are split now, so say once per base type what each
    // of them carries - the count moved without the operator asking for it.
    let mut bases: Vec<(String, Vec<usize>)> = vec![];
    for data_type in &model.types {
        match bases
            .iter_mut()
            .find(|(base, _)| *base == data_type.impl_type)
        {
            Some((_, ids)) => ids.push(data_type.id.get() as usize),
            None => bases.push((
                data_type.impl_type.clone(),
                vec![data_type.id.get() as usize],
            )),
        }
    }
    for (base, ids) in bases {
        if ids.len() < 2 {
            continue;
        }
        let listed = ids
            .iter()
            .filter_map(|id| model.data_type(*id as u32))
            .map(|data_type| format!("{} ({})", data_type.name, scaling_of(data_type)))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(ReportLine::new(
            ReportKind::Created,
            "RXA-2213",
            None,
            format!("Base type {base}"),
            format!(
                "The signals on {base} do not share one scaling or unit, so each form became its \
                 own type and keeps its own: {listed}."
            ),
        ));
    }
    // The decision about a guessed type is taken once for the type, not once per
    // element, so the type itself gets a line and a mark on the page list.
    for data_type in &model.types {
        if !data_type.needs_review {
            continue;
        }
        let used = model
            .elements
            .iter()
            .filter(|element| element.data_type == Some(data_type.id))
            .count();
        lines.push(
            ReportLine::new(
                ReportKind::NeedsReview,
                "RXA-2211",
                Some(Key::new(Kind::DataType, data_type.id)),
                format!("Data type {}", data_type.name),
                format!(
                    "The matrix stated a bit length and a sign but no storage type for the signals \
                 using it, so this type was chosen from the width, and {} data element(s) use it.",
                    used
                ),
            )
            .action("Confirm this data type, or replace it on the elements that use it.")
            .fix(Fix::ConfirmType(data_type.id.get())),
        );
    }
    apply_type_confirmations(&mut model, &project.confirmed_types, &mut lines);
    for interface in &model.interfaces {
        lines.push(ReportLine::new(
            ReportKind::Created,
            "RXA-2200",
            Some(Key::new(Kind::Interface, interface.id)),
            format!("Interface {}", interface.name),
            format!(
                "{} data elements, grouped by {}",
                interface.elements.len(),
                interface.source
            ),
        ));
    }
    let report = GenerationReport {
        stamp: crate::stamp(),
        applied: false,
        rules: rules.clone(),
        created,
        interfaces: model.interfaces.len(),
        types: model.types.len(),
        lines,
    };
    (model, report)
}

/// Frame names that more than one frame carries, so grouping by frame is known
/// to be merging two frames into one interface.
fn frame_name_clashes(project: &Project) -> Vec<&str> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for frame in &project.comm.frames {
        *seen.entry(frame.name.as_str()).or_default() += 1;
    }
    seen.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name)
        .collect()
}

/// A note about a signal that did not land in the group the rule asks for.
/// When the chosen grouping cannot apply to anything in this matrix, name the
/// cause once. The per-signal lines still follow; this is the line that tells the
/// operator the rule choice itself, not the objects, is what needs looking at.
fn grouping_cause(rules: &Rules, project: &Project) -> Option<ReportLine> {
    let (reason, action): (String, String) = match rules.grouping {
        Grouping::PerFrame
            if project.comm.frames.is_empty()
                || project
                    .comm
                    .pdus
                    .iter()
                    .all(|pdu| project.comm.carrying_frame(pdu.id).is_none()) =>
        {
            (
                "No PDU in this matrix is mapped to a frame, so grouping by frame cannot place any \
                 signal."
                .into(),
                "Group by sending ECU instead, or import the part of the matrix that maps PDUs to frames."
                    .into(),
            )
        }
        Grouping::PerFrame => {
            let mut shared: Vec<&str> = frame_name_clashes(project);
            shared.sort();
            shared.dedup();
            if shared.is_empty() {
                return None;
            }
            (
                format!(
                    "{} frame name(s) in this matrix belong to more than one frame, so their signals \
                     are merged into one interface: {}.",
                    shared.len(),
                    shared.join(", ")
                ),
                "Rename the frames in the matrix so each one gets its own interface, or group by \
                 sending ECU."
                    .into(),
            )
        }
        Grouping::PerSignalGroup if project.comm.groups.is_empty() => (
            "This matrix declares no signal groups, so grouping by signal group cannot place any signal."
                .into(),
            "Choose another grouping, or import a matrix that declares signal groups.".into(),
        ),
        Grouping::PerNetwork
            if project
                .comm
                .pdus
                .iter()
                .all(|pdu| project.comm.carrying_frame(pdu.id).is_none()) =>
        (
            "No PDU in this matrix is mapped to a frame, so grouping by network cannot place any signal."
                .into(),
            "Group by sending ECU instead, or import the part of the matrix that maps PDUs to frames."
                .into(),
        ),
        Grouping::PerSendingEcu if project.comm.ecus.is_empty() => (
            "This matrix names no ECUs, so grouping by sending ECU cannot place any signal.".into(),
            "Choose another grouping, or check the ECU list from the import.".into(),
        ),
        _ => return None,
    };
    Some(
        ReportLine::new(
            ReportKind::NeedsReview,
            "RXA-2212",
            None,
            "Mapping rules".to_string(),
            reason,
        )
        .action(action),
    )
}

fn grouping_note(
    rules: &Rules,
    signal: &Signal,
    pdu: &Pdu,
    group: &str,
    project: &Project,
) -> Option<ReportLine> {
    let sender = project
        .comm
        .pdu_senders(pdu.id)
        .first()
        .copied()
        .unwrap_or(EcuId::NONE);
    let (missing, hint) = match rules.grouping {
        Grouping::PerFrame if project.comm.carrying_frame(pdu.id).is_none() => (
            "This PDU is not mapped to a frame, so it has no frame to group by".into(),
            "Map the PDU to a frame in the matrix, or group by sending ECU instead.",
        ),
        Grouping::PerSendingEcu if sender.is_none() => (
            "No ECU sends this PDU in the matrix".into(),
            "Check the ECU list from the import; the sender cannot be guessed.",
        ),
        Grouping::PerSendingEcu if project.comm.ecu(sender).is_none() => (
            format!("Sender ECU #{sender} is not in the matrix"),
            "Check the ECU list from the import.",
        ),
        Grouping::PerNetwork if project.comm.carrying_frame(pdu.id).is_none() => (
            "This PDU is not mapped to a frame, so it has no network".into(),
            "Map the PDU to a frame, or group by sending ECU instead.",
        ),
        Grouping::PerSignalGroup
            if project.comm.groups_of_signal(signal.id).is_empty() =>
        {
            (
                "The signal is not a member of any signal group".into(),
                "Add it to a signal group, or group by sending ECU instead.",
            )
        }
        _ => return None,
    };
    Some(
        ReportLine::new(
            ReportKind::NeedsReview,
            "RXA-2204",
            Some(Key::new(Kind::Signal, signal.id)),
            format!("Signal {}", signal.name),
            format!("{missing}; it went into interface group \"{group}\" instead."),
        )
        .action(hint),
    )
}

/// The name a type carries: its base type, plus what sets it apart from the other
/// types built on that base - the unit, or the signal whose text table or
/// unstated scaling gives the type its meaning. A raw `X0001` scaling suffix is
/// not a name: AUTOSAR asks a short name to document its meaning.
fn type_display(name: &str, signal: &Signal) -> String {
    if !signal.values.is_empty() {
        return format!("{name}{}", upper_camel(&signal.name));
    }
    match signal
        .unit
        .as_deref()
        .map(|unit| upper_camel(&crate::export::identifier(unit)))
    {
        Some(unit) if !unit.is_empty() => format!("{name}{unit}"),
        _ => format!("{name}{}", upper_camel(&signal.name)),
    }
}

/// Two encodings can collapse onto one type name; the second gets a numeric
/// suffix and a report line, because the name is now the only thing telling the
/// engineer the types differ.
fn rename_duplicate_types(model: &mut IfModel, lines: &mut Vec<ReportLine>) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for index in 0..model.types.len() {
        let name = model.types[index].name.clone();
        if let Some(first) = seen.get(&name).copied() {
            let first_name = model.types[first].name.clone();
            let mut suffix = 2;
            let renamed = loop {
                let candidate = format!("{name}X{suffix}");
                if !seen.contains_key(&candidate) {
                    break candidate;
                }
                suffix += 1;
            };
            let impl_type = model.types[index].impl_type.clone();
            model.types[index].name = renamed.clone();
            seen.insert(renamed.clone(), index);
            lines.push(ReportLine::new(
                ReportKind::NeedsReview,
                "RXA-2208",
                Some(Key::new(Kind::DataType, model.types[index].id)),
                format!("Data type {first_name}"),
                format!(
                    "Two encodings produced the same name from base type {impl_type}; the later one is now \"{renamed}\"."
                ),
            )
            .action("Rename them, or merge the signals onto one type."));
        } else {
            seen.insert(name, index);
        }
    }
}

/// Clear the review flag on the data types the engineer confirmed, then rewrite
/// the lines that flagged them so the report still explains the difference
/// between what the rules would have said and what was written.
fn apply_type_confirmations(
    model: &mut IfModel,
    confirmed: &[String],
    lines: &mut Vec<ReportLine>,
) {
    if confirmed.is_empty() {
        return;
    }
    let mut answered: HashMap<DataTypeId, String> = HashMap::new();
    for data_type in model.types.iter_mut() {
        if !confirmed.iter().any(|name| *name == data_type.name) {
            continue;
        }
        data_type.needs_review = false;
        answered.insert(data_type.id, data_type.name.clone());
    }
    if answered.is_empty() {
        return;
    }
    for line in lines.iter_mut() {
        if line.code != "RXA-2211" {
            continue;
        }
        let type_id = line
            .object
            .filter(|key| key.kind == Kind::DataType)
            .map(|key| key.id);
        if !type_id.is_some_and(|id| answered.contains_key(&DataTypeId(id))) {
            continue;
        }
        // The decision is made, so this row is a record, not a question: it goes
        // to Info, leaves Problems, and stops counting as something to review.
        line.kind = ReportKind::Note;
        line.code = "RXA-2209".into();
        line.reason = format!(
            "{} You confirmed this data type, so its review flag was cleared.",
            line.reason
        );
        line.action = None;
        line.fix = None;
    }
}

fn multiplex_summary(comm: &Comm, pdu: &Pdu) -> String {
    let selector = pdu
        .selector
        .as_ref()
        .and_then(|selector| selector.signal)
        .and_then(|id| comm.signal(id))
        .map(|signal| signal.name.as_str())
        .unwrap_or("none");
    let mut branches = vec![];
    let mut static_names = vec![];
    for part in comm.multiplexed_parts(pdu.id) {
        let names: Vec<&str> = comm
            .pdu_direct_signal_ids(part.part)
            .into_iter()
            .filter_map(|id| comm.signal(id))
            .map(|signal| signal.name.as_str())
            .collect();
        match part.selector_code {
            Some(code) => branches.push(format!(
                "m{code}{} = {}",
                if part.initial { " (initial)" } else { "" },
                if names.is_empty() {
                    "—".to_string()
                } else {
                    names.join(", ")
                }
            )),
            None => static_names.extend(names),
        }
    }
    if !static_names.is_empty() {
        branches.push(format!("static = {}", static_names.join(", ")));
    }
    format!("selector = {selector}; {}", branches.join("; "))
}

/// The type a signal gets: the base type the matrix named, when this tool can
/// write it as a platform type; otherwise a guess from the bit length. The third
/// value says which of the two it was - only a guess is worth asking about.
fn candidate_type(comm: &Comm, signal: &Signal, preserve_width: bool) -> (String, u32, bool) {
    if preserve_width && signal.length > 1 && signal.length <= 64 {
        let name = format!(
            "{}{}",
            if signal.signed { "sint" } else { "uint" },
            signal.length
        );
        return (name, signal.length, true);
    }
    if let Some(base) = signal
        .base_type
        .and_then(|id| comm.base_type(id))
        .and_then(BaseType::platform_name)
        .filter(|base| known_base(base))
    {
        return (base.clone(), name_bits(&base), true);
    }
    let name = if signal.length <= 1 {
        "boolean"
    } else if signal.length <= 8 {
        if signal.signed { "sint8" } else { "uint8" }
    } else if signal.length <= 16 {
        if signal.signed { "sint16" } else { "uint16" }
    } else if signal.length <= 32 {
        if signal.signed { "sint32" } else { "uint32" }
    } else {
        "uint64"
    };
    (name.to_string(), name_bits(name), false)
}

fn name_bits(name: &str) -> u32 {
    match name {
        "boolean" => 1,
        "sint8" | "uint8" => 8,
        "sint16" | "uint16" => 16,
        "sint32" | "uint32" | "float32" => 32,
        _ => 64,
    }
}

fn upper_camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut cap = true;
    for ch in name.chars() {
        if ch == '_' || ch == ' ' || ch == '-' {
            cap = true;
            continue;
        }
        if ch == '.' {
            continue;
        }
        if cap {
            out.extend(ch.to_uppercase());
        } else {
            out.push(ch);
        }
        cap = false;
    }
    out
}

#[derive(Default)]
struct Builder {
    interfaces: Vec<Interface>,
    elements: Vec<DataElement>,
    types: Vec<DataType>,
    interface_index: HashMap<String, InterfaceId>,
    type_index: HashMap<String, DataTypeId>,
}

impl Builder {
    fn interface(&mut self, group: &str, package: &str, prefix: &str, source: String) -> InterfaceId {
        if let Some(index) = self.interface_index.get(group) {
            return *index;
        }
        let id = InterfaceId(self.interfaces.len() as u32);
        self.interface_index.insert(group.to_string(), id);
        self.interfaces.push(Interface {
            id,
            name: format!("{prefix}{group}"),
            package: package.to_string(),
            elements: vec![],
            source,
        });
        id
    }

    /// Two signals share a type only when they agree on everything the type has
    /// to carry: base type, factor, offset and unit. The base type's own name
    /// already states the width and the sign, so the signal's bit length is not
    /// part of the type's identity - it belongs to the data element. That is what
    /// lets the type keep its scaling: the exported application type is the only
    /// place a `numerictype` slope and offset can live, so a type shared by two
    /// different scalings would have to drop one of them.
    fn data_type(&mut self, name: &str, size_bits: u32, review: bool, signal: &Signal) -> DataTypeId {
        let key = format!(
            "{name}|{}|{}|{}|{:?}",
            trim_number(signal.factor),
            trim_number(signal.offset),
            signal.unit.clone().unwrap_or_default(),
            signal.values
        );
        if let Some(index) = self.type_index.get(&key) {
            let index = index.index();
            self.types[index].needs_review |= review;
            return self.types[index].id;
        }
        let display = type_display(name, signal);
        // A unit-only or plain enum type is written as an implementation type with
        // a compu method. Any physical scaling needs an application type and a data
        // type mapping, including an enum that also carries factor/offset.
        let physical = signal.factor != 1.0 || signal.offset != 0.0;
        let id = DataTypeId(self.types.len() as u32);
        self.type_index.insert(key, id);
        self.types.push(DataType {
            id,
            name: display,
            category: if physical {
                TypeCategory::Application
            } else {
                TypeCategory::Implementation
            },
            impl_type: name.to_string(),
            size_bits,
            unit: signal.unit.clone(),
            compu_method: None,
            values: signal.values.clone(),
            factor: (signal.factor != 1.0).then_some(signal.factor),
            offset: (signal.offset != 0.0).then_some(signal.offset),
            needs_review: review,
        });
        id
    }

    fn element(
        &mut self,
        name: String,
        interface_id: InterfaceId,
        type_id: DataTypeId,
        signal_id: IsignalId,
        access: &str,
    ) -> DataElementId {
        let id = DataElementId(self.elements.len() as u32);
        self.elements.push(DataElement {
            id,
            name,
            interface_id,
            data_type: Some(type_id),
            source_signal: Some(signal_id),
            access: access.to_string(),
            status: GenStatus::Generated,
            note: None,
        });
        if let Some(interface) = self.interfaces.iter_mut().find(|i| i.id == interface_id) {
            interface.elements.push(id);
        }
        id
    }

    fn finish(self) -> IfModel {
        IfModel {
            interfaces: self.interfaces,
            elements: self.elements,
            types: self.types,
        }
    }
}
