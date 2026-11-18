//! Planning a generation: turn every signal into an interface, element and type,
//! and explain every decision that was not mechanical.

use super::*;

// ---------------------------------------------------------------------------
// Generation
// ---------------------------------------------------------------------------

/// PDUs the generator treats as carrying a secured payload inherit the
/// secured wrapper's directions when the payload states none of its own.
fn pdu_senders_for_signal(project: &Project, pdu: &Pdu) -> Vec<EcuId> {
    let mut senders = project.comm.pdu_relation_senders(pdu.id);
    if senders.is_empty()
        && let Some(secured) = project.comm.secured_parent(pdu.id)
    {
        senders = project.comm.pdu_relation_senders(secured);
    }
    senders
}

fn pdu_receivers_for_signal(project: &Project, pdu: &Pdu) -> Vec<EcuId> {
    let mut receivers = project.comm.pdu_relation_receivers(pdu.id);
    if receivers.is_empty()
        && let Some(secured) = project.comm.secured_parent(pdu.id)
    {
        receivers = project.comm.pdu_relation_receivers(secured);
    }
    receivers
}

/// The interface group a signal's rule choice puts it in. Generation and the rules
/// page example both ask this, so the example cannot name an interface the
/// generator would not have written.
fn soad_bundle_for<'a>(project: &'a Project, pdu: &Pdu) -> Option<&'a SoAdBundle> {
    project
        .comm
        .soad_bundles
        .iter()
        .find(|bundle| bundle.pdus.iter().any(|route| route.pdu == pdu.id))
}

pub(crate) fn group_key(rules: &Rules, project: &Project, signal: &Signal, pdu: &Pdu) -> String {
    let frame = project
        .comm
        .carrying_frame(pdu.id)
        .and_then(|id| project.comm.frame(id));
    let sender = pdu_senders_for_signal(project, pdu)
        .first()
        .copied()
        .unwrap_or(EcuId::NONE);
    match rules.grouping {
        Grouping::PerFrame => frame
            .map(|frame| frame.name.clone())
            .or_else(|| soad_bundle_for(project, pdu).map(|bundle| bundle.name.clone()))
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
    // data element, the encoding it was made from and its bit length. A matrix
    // that carries the same signal in two frames must produce one data element,
    // not a name collision, and that element gets one application type.
    let mut placed: HashMap<(InterfaceId, String), (DataElementId, String, u32)> = HashMap::new();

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

    for pdu in project
        .comm
        .pdus
        .iter()
        .filter(|pdu| pdu.kind == PduKind::Secured)
    {
        let payload = project
            .comm
            .secured_payload(pdu.id)
            .and_then(|id| project.comm.pdu(id))
            .map(|payload| payload.name.clone())
            .unwrap_or_else(|| "no payload".into());
        let cryptographic = pdu
            .secured
            .as_ref()
            .is_some_and(|secured| secured.use_as_cryptographic_ipdu);
        let detail = if cryptographic {
            format!(
                "It carries the authenticator in a separate message; the protected signals are generated from payload {payload}, which travels in its own frame."
            )
        } else {
            format!(
                "Its application signals come from payload {payload}; the freshness value and authenticator are not generated as data elements."
            )
        };
        lines.push(
            ReportLine::new(
                ReportKind::Note,
                "RXA-2216",
                Some(Key::new(Kind::Pdu, pdu.id)),
                format!("Secured PDU {}", pdu.name),
                detail,
            )
            .action("Apply SecOC protection in the component or gateway; the interface carries the application signals."),
        );
    }

    for signal in &project.comm.signals {
        let pdu_id = project.comm.pdu_of(signal.id);
        let included = pdu_id.is_some_and(|id| {
            let secured_included = project.comm.secured_parent(id).is_none_or(|parent| {
                project
                    .comm
                    .pdu(parent)
                    .and_then(|pdu| pdu.secured.as_ref())
                    .is_some_and(|secured| secured.use_as_cryptographic_ipdu)
                    || rules.includes(parent.get())
            });
            rules.includes(id.get())
                && secured_included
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
        if let Some(type_path) = &signal.structured_type {
            let type_name = type_path.rsplit('/').next().unwrap_or(type_path);
            lines.push(
                ReportLine::new(
                    ReportKind::Skipped,
                    "RXA-2217",
                    Some(Key::new(Kind::Signal, signal.id)),
                    format!("Signal {}", signal.name),
                    format!(
                        "Its data type {type_name} is an array, record or union, which this tool \
                         does not model yet. The signal stays in the matrix, but no data element \
                         is generated for it (see the import warning RXA-1162)."
                    ),
                )
                .action(
                    "Model the structured type, or leave the PDU out of the interface export \
                     until structured types are supported.",
                ),
            );
            continue;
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
                        pdu_id
                            .map(|id| id.to_string())
                            .unwrap_or_else(|| "?".into())
                    ),
                )
                .action("Check the import diagnostics for the broken PDU reference."),
            );
            continue;
        };
        for issue in signal_range_issues(&project.comm, signal) {
            lines.push(
                ReportLine::new(
                    ReportKind::NeedsReview,
                    "RXA-1149",
                    Some(Key::new(Kind::Signal, signal.id)),
                    format!("Signal {}", signal.name),
                    issue.reason,
                )
                .action(issue.action),
            );
        }
        let sender = pdu_senders_for_signal(project, pdu)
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
        let type_shape = type_fingerprint(&type_name, signal);

        let name = element_name(rules, project, signal, sender);

        let access = if pdu_receivers_for_signal(project, pdu).is_empty() {
            "read"
        } else {
            "readWrite"
        };
        if let Some((kept, kept_shape, kept_length)) = placed.get(&(interface_id, name.clone()))
            && *kept_shape == type_shape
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
        let type_id = build.data_type(
            &type_name,
            size_bits,
            review,
            signal,
            rules.data_type_sharing,
        );
        let element_id = build.element(
            name.clone(),
            interface_id,
            type_id,
            signal.id,
            access,
            signal.init_value,
        );
        placed.insert(
            (interface_id, name.clone()),
            (element_id, type_shape, signal.length),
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
    // Every element owns its application type, so the type count tracks the
    // element count rather than the number of distinct encodings. Say so once:
    // the operator should not have to infer it from a changed headline.
    if !model.types.is_empty() {
        let mut bases: Vec<&str> = model
            .types
            .iter()
            .map(|data_type| data_type.impl_type.as_str())
            .collect();
        bases.sort_unstable();
        bases.dedup();
        lines.push(ReportLine::new(
            ReportKind::Created,
            "RXA-2213",
            None,
            "Application data types".to_string(),
            format!(
                "{}: {} type(s) over {} implementation base type(s), each with a DATA-TYPE-MAP.",
                if rules.data_type_sharing == DataTypeSharing::PerEncoding {
                    "Elements with the same encoding share an ApplicationDataType, named after the first signal that uses it"
                } else {
                    "Every data element gets its own ApplicationDataType, named after its signal"
                },
                model.types.len(),
                bases.len()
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
    let sender = pdu_senders_for_signal(project, pdu)
        .first()
        .copied()
        .unwrap_or(EcuId::NONE);
    let (missing, hint) = match rules.grouping {
        Grouping::PerFrame
            if project.comm.carrying_frame(pdu.id).is_none()
                && soad_bundle_for(project, pdu).is_none() =>
        (
            "This PDU is not mapped to a frame or a SoAd bundle, so it has no message to group by"
                .into(),
            "Map the PDU to a frame or SoAd bundle, or group by sending ECU instead.",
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
        Grouping::PerSignalGroup if project.comm.groups_of_signal(signal.id).is_empty() => (
            "The signal is not a member of any signal group".into(),
            "Add it to a signal group, or group by sending ECU instead.",
        ),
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

/// AUTOSAR model short names start with a capital letter; the guide's examples
/// are CamelCase, and a leading capital also keeps a signal called `int` from
/// becoming a C keyword.
fn upper_first(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The application type is named after the signal, which is the element's
/// source of meaning. With one element per signal and signal short names unique
/// in the matrix, no sequence number is needed. The fallback for a malformed
/// matrix that really repeats a name is the old marked `X2` rename.
fn type_name(signal: &Signal) -> String {
    let name = upper_first(&crate::export::identifier(&signal.name));
    if name.is_empty() {
        "Signal".into()
    } else {
        name.chars().take(128).collect()
    }
}

/// Two data elements can still produce the same type name if the matrix repeats
/// a signal short name. The later type gets a visible suffix and a review row;
/// a normal matrix never reaches this.
fn rename_duplicate_types(model: &mut IfModel, lines: &mut Vec<ReportLine>) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for index in 0..model.types.len() {
        let name = model.types[index].name.clone();
        if let Some(first) = seen.get(&name).copied() {
            let first_name = model.types[first].name.clone();
            let stem: String = name.chars().take(120).collect();
            let mut suffix = 2;
            let renamed = loop {
                let candidate = format!("{stem}X{suffix}");
                if !seen
                    .keys()
                    .any(|taken| taken.eq_ignore_ascii_case(&candidate))
                {
                    break candidate;
                }
                suffix += 1;
            };
            model.types[index].name = renamed.clone();
            seen.insert(renamed.clone(), index);
            lines.push(ReportLine::new(
                ReportKind::NeedsReview,
                "RXA-2208",
                Some(Key::new(Kind::DataType, model.types[index].id)),
                format!("Data type {first_name}"),
                format!(
                    "Two data elements produced the same type name {name}; the later one is now \"{renamed}\"."
                ),
            )
            .action("Rename one of the source signals so the matrix names are unique."));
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

/// The encoding a data type has to carry. Two signals that agree on it may be
/// folded into one data element in one interface; the element then still gets
/// one type of its own.
fn type_fingerprint(base: &str, signal: &Signal) -> String {
    format!(
        "{base}|{}|{}|{}|{:?}",
        trim_number(signal.factor),
        trim_number(signal.offset),
        signal.unit.clone().unwrap_or_default(),
        signal.values
    )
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

pub(crate) fn name_bits(name: &str) -> u32 {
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
    shared_types: HashMap<String, DataTypeId>,
}

impl Builder {
    fn interface(
        &mut self,
        group: &str,
        package: &str,
        prefix: &str,
        source: String,
    ) -> InterfaceId {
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
            edited: false,
            comment: None,
        });
        id
    }

    /// Every element gets a fresh application type, even when two elements have
    /// the same base type and scaling. That keeps a later edit to one element's
    /// type from silently changing another; the type still carries its signal's
    /// scaling, unit, text table and base type.
    fn data_type(
        &mut self,
        name: &str,
        size_bits: u32,
        review: bool,
        signal: &Signal,
        sharing: DataTypeSharing,
    ) -> DataTypeId {
        let display = type_name(signal);
        let key = format!(
            "{name}|{size_bits}|{review}|{}|{}|{:?}|{:?}",
            signal.factor, signal.offset, signal.unit, signal.values
        );
        if sharing == DataTypeSharing::PerEncoding
            && let Some(id) = self.shared_types.get(&key)
        {
            return *id;
        }
        let id = DataTypeId(self.types.len() as u32);
        if sharing == DataTypeSharing::PerEncoding {
            self.shared_types.insert(key, id);
        }
        self.types.push(DataType {
            id,
            name: display,
            category: TypeCategory::Application,
            impl_type: name.to_string(),
            size_bits,
            unit: signal.unit.clone(),
            compu_method: None,
            values: signal.values.clone(),
            factor: (signal.factor != 1.0).then_some(signal.factor),
            offset: (signal.offset != 0.0).then_some(signal.offset),
            needs_review: review,
            edited: false,
            comment: None,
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
        init_value: Option<f64>,
    ) -> DataElementId {
        let id = DataElementId(self.elements.len() as u32);
        self.elements.push(DataElement {
            id,
            name,
            interface_id,
            data_type: Some(type_id),
            source_signal: Some(signal_id),
            init_value,
            access: access.to_string(),
            status: GenStatus::Generated,
            note: None,
            comment: None,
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
