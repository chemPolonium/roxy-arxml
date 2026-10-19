//! Rows and columns for the model pages.

use super::*;

pub(super) fn sort_rows(rows: &mut Vec<Key>, cells: &mut Vec<Vec<Cell>>, column: usize, sort: ColumnSort) {
    let mut paired: Vec<(Key, Vec<Cell>)> = std::mem::take(rows)
        .into_iter()
        .zip(std::mem::take(cells))
        .collect();
    paired.sort_by(|left, right| {
        let a = left.1.get(column).map(Cell::sortable).unwrap_or_default();
        let b = right.1.get(column).map(Cell::sortable).unwrap_or_default();
        match sort {
            ColumnSort::Descending => b.cmp(&a),
            _ => a.cmp(&b),
        }
    });
    let (keys, body): (Vec<Key>, Vec<Vec<Cell>>) = paired.into_iter().unzip();
    *rows = keys;
    *cells = body;
}

// ---------------------------------------------------------------------------
// Columns and rows per page
// ---------------------------------------------------------------------------

fn column(key: &'static str, name: &'static str, width: f32) -> Column {
    Column::new(key, name)
        .width(px(width))
        .min_width(px(64.))
        .sortable()
        // The operator may drag any column to the width they need; the drag is
        // remembered with the project.
        .resizable(true)
}

fn right(key: &'static str, name: &'static str, width: f32) -> Column {
    column(key, name, width).text_right()
}

pub(super) fn columns_for(page: Page) -> Vec<Column> {
    match page {
        Page::Ecus => vec![
            column("name", "Name", 200.),
            column("networks", "Networks", 200.),
            right("sent", "Sent PDUs", 96.),
            right("received", "Received PDUs", 120.),
            column("export", "In export", 96.),
        ],
        Page::Networks => vec![
            column("name", "Name", 200.),
            column("cluster", "Cluster", 120.),
            column("medium", "Medium", 100.),
            column("ecus", "ECUs", 260.),
        ],
        Page::Frames => vec![
            column("name", "Name", 190.),
            right("can_id", "CAN-ID", 96.),
            column("network", "Network", 150.),
            right("length", "Length", 84.),
            right("cycle", "Cycle", 92.),
            column("pdu", "PDU", 190.),
        ],
        Page::Pdus => vec![
            column("name", "Name", 190.),
            right("length", "Length", 84.),
            column("sender", "Sender", 170.),
            column("receivers", "Receivers", 220.),
            right("signals", "Signals", 92.),
            column("frame", "Frame", 190.),
        ],
        Page::Signals => vec![
            column("name", "Name", 200.),
            column("sender", "Sender ECU", 160.),
            column("pdu", "PDU", 180.),
            column("frame", "Frame", 170.),
            right("start", "Start bit", 78.),
            right("length", "Length", 76.),
            column("signed", "Signed", 72.),
            column("order", "Byte order", 100.),
            right("factor", "Factor", 80.),
            right("offset", "Offset", 80.),
            column("unit", "Unit", 76.),
            column("mapping", "Mapping", 110.),
            column("element", "Generated data element", 200.),
        ],
        Page::SignalGroups => vec![
            column("name", "Name", 220.),
            right("signals", "Signals", 96.),
            column("pdus", "PDUs", 220.),
        ],
        Page::Interfaces => vec![
            column("name", "Name", 220.),
            column("package", "Package", 220.),
            right("count", "Data elements", 120.),
            column("validation", "Validation", 130.),
            column("source", "Source / Rule", 260.),
        ],
        Page::DataElements => vec![
            column("name", "Name", 210.),
            column("interface", "Interface", 180.),
            column("type", "Data type", 130.),
            column("signal", "Source signal", 190.),
            column("status", "Status", 120.),
            column("validation", "Validation", 130.),
            column("access", "Access", 90.),
            column("note", "Note", 300.),
        ],
        Page::DataTypes => vec![
            column("name", "Name", 150.),
            column("category", "Category", 130.),
            column("base", "Implementation type", 160.),
            right("size", "Size", 80.),
            column("scaling", "Scaling", 160.),
            column("unit", "Unit", 80.),
            column("validation", "Validation", 130.),
            column("used", "Used by", 120.),
        ],
        Page::Overview | Page::MappingRules | Page::ExportPreview | Page::Help => vec![],
    }
}

/// Which column carries the row's state, so a page can be narrowed to the rows
/// that need looking at. The pages without such a column offer no chips.
pub(super) fn state_column(page: Page) -> Option<usize> {
    match page {
        Page::Signals => columns_for(page)
            .iter()
            .position(|column| column.name == *"Mapping"),
        Page::Interfaces | Page::DataTypes => columns_for(page)
            .iter()
            .position(|column| column.name == *"Validation"),
        Page::DataElements => columns_for(page)
            .iter()
            .position(|column| column.name == *"Status"),
        _ => None,
    }
}

/// How many rows carry each state in one column.
pub(super) fn tally(cells: &[Vec<Cell>], column: usize) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for row in cells {
        let label = row.get(column).map(Cell::text).unwrap_or_default();
        if label.is_empty() {
            continue;
        }
        match out.iter_mut().find(|(name, _)| *name == label) {
            Some((_, count)) => *count += 1,
            None => out.push((label, 1)),
        }
    }
    out.sort();
    out
}

pub(super) fn build_rows(delegate: &GridDelegate, project: &Project) -> Vec<(Key, Vec<Cell>)> {
    let Some(kind) = delegate.page.kind() else {
        return vec![];
    };
    let mut out = vec![];
    match kind {
        Kind::Ecu => {
            for ecu in &project.comm.ecus {
                let sent = project
                    .comm
                    .pdus
                    .iter()
                    .filter(|p| p.sender == ecu.id)
                    .count();
                let received = project
                    .comm
                    .pdus
                    .iter()
                    .filter(|p| p.receivers.contains(&ecu.id))
                    .count();
                out.push((
                    Key::new(Kind::Ecu, ecu.id),
                    vec![
                        Cell::Text(ecu.name.clone()),
                        Cell::Muted(names(
                            &ecu.networks
                                .iter()
                                .filter_map(|id| project.comm.network(*id))
                                .map(|n| n.name.clone())
                                .collect::<Vec<_>>(),
                        )),
                        Cell::Right(sent.to_string()),
                        Cell::Right(received.to_string()),
                        Cell::Bool(project.export_ecus.contains(&ecu.id)),
                    ],
                ));
            }
        }
        Kind::Network => {
            for network in &project.comm.networks {
                out.push((
                    Key::new(Kind::Network, network.id),
                    vec![
                        Cell::Text(network.name.clone()),
                        Cell::Text(network.cluster.clone()),
                        Cell::Text(network.medium.clone()),
                        Cell::Muted(names(
                            &network
                                .ecus
                                .iter()
                                .filter_map(|id| project.comm.ecu(*id))
                                .map(|e| e.name.clone())
                                .collect::<Vec<_>>(),
                        )),
                    ],
                ));
            }
        }
        Kind::Frame => {
            for frame in &project.comm.frames {
                out.push((
                    Key::new(Kind::Frame, frame.id),
                    vec![
                        Cell::Text(frame.name.clone()),
                        Cell::Right(format!("0x{:X}", frame.can_id)),
                        ref_cell(
                            project
                                .comm
                                .network(frame.network)
                                .map(|n| (n.name.clone(), Key::new(Kind::Network, n.id))),
                        ),
                        Cell::Right(frame.length.to_string()),
                        Cell::Right(
                            frame
                                .cycle_ms
                                .map(|cycle| format!("{cycle} ms"))
                                .unwrap_or_else(|| "event".into()),
                        ),
                        ref_cell(
                            project
                                .comm
                                .pdu(frame.pdu)
                                .map(|p| (p.name.clone(), Key::new(Kind::Pdu, p.id))),
                        ),
                    ],
                ));
            }
        }
        Kind::Pdu => {
            for pdu in &project.comm.pdus {
                out.push((
                    Key::new(Kind::Pdu, pdu.id),
                    vec![
                        Cell::Text(pdu.name.clone()),
                        Cell::Right(pdu.length.to_string()),
                        ref_cell(
                            project
                                .comm
                                .ecu(pdu.sender)
                                .map(|e| (e.name.clone(), Key::new(Kind::Ecu, e.id))),
                        ),
                        Cell::Muted(names(
                            &pdu.receivers
                                .iter()
                                .filter_map(|id| project.comm.ecu(*id))
                                .map(|e| e.name.clone())
                                .collect::<Vec<_>>(),
                        )),
                        Cell::Right(pdu.signals.len().to_string()),
                        ref_cell(
                            pdu.frame
                                .and_then(|id| project.comm.frame(id))
                                .map(|f| (f.name.clone(), Key::new(Kind::Frame, f.id))),
                        ),
                    ],
                ));
            }
        }
        Kind::Signal => {
            for signal in &project.comm.signals {
                let pdu = project.comm.pdu(signal.pdu);
                let element = project
                    .model
                    .elements
                    .iter()
                    .find(|element| element.source_signal == Some(signal.id));
                out.push((
                    Key::new(Kind::Signal, signal.id),
                    vec![
                        if signal.duplicate_of.is_some() {
                            Cell::Muted(signal.name.clone())
                        } else {
                            Cell::Text(signal.name.clone())
                        },
                        ref_cell(
                            pdu.and_then(|p| project.comm.ecu(p.sender))
                                .map(|e| (e.name.clone(), Key::new(Kind::Ecu, e.id))),
                        ),
                        ref_cell(pdu.map(|p| (p.name.clone(), Key::new(Kind::Pdu, p.id)))),
                        ref_cell(
                            pdu.and_then(|p| p.frame)
                                .and_then(|id| project.comm.frame(id))
                                .map(|f| (f.name.clone(), Key::new(Kind::Frame, f.id))),
                        ),
                        Cell::Right(signal.start_bit.to_string()),
                        Cell::Right(signal.length.to_string()),
                        Cell::Bool(signal.signed),
                        Cell::Text(signal.byte_order.label().into()),
                        Cell::Right(fmt(signal.factor)),
                        Cell::Right(fmt(signal.offset)),
                        signal.unit.clone().map(Cell::Text).unwrap_or(Cell::Empty),
                        map_cell(model::signal_map_status(project, signal.id)),
                        element
                            .map(|e| Cell::Ref(e.name.clone(), Key::new(Kind::DataElement, e.id)))
                            .unwrap_or_else(|| Cell::Muted("—".into())),
                    ],
                ));
            }
        }
        Kind::SignalGroup => {
            for group in &project.comm.groups {
                let mut pdus: Vec<String> = group
                    .signals
                    .iter()
                    .filter_map(|id| project.comm.pdu_of(*id))
                    .filter_map(|id| project.comm.pdu(id))
                    .map(|pdu| pdu.name.clone())
                    .collect();
                pdus.sort();
                pdus.dedup();
                out.push((
                    Key::new(Kind::SignalGroup, group.id),
                    vec![
                        Cell::Text(group.name.clone()),
                        Cell::Right(group.signals.len().to_string()),
                        Cell::Muted(names(&pdus)),
                    ],
                ));
            }
        }
        Kind::Interface => {
            for interface in project.model.interfaces.iter() {
                let issue = model::interface_status(project, interface);
                out.push((
                    Key::new(Kind::Interface, interface.id),
                    vec![
                        Cell::Text(interface.name.clone()),
                        Cell::Mono(interface.package.clone()),
                        Cell::Right(interface.elements.len().to_string()),
                        Cell::Pill(issue.label().into(), Tone::of_issue(issue)),
                        Cell::Muted(interface.source.clone()),
                    ],
                ));
            }
        }
        Kind::DataElement => {
            for element in project.model.elements.iter() {
                let (status, issue) = model::element_status(project, element);
                out.push((
                    Key::new(Kind::DataElement, element.id),
                    vec![
                        Cell::Text(element.name.clone()),
                        ref_cell(
                            project
                                .model
                                .interface(element.interface_id)
                                .map(|i| (i.name.clone(), Key::new(Kind::Interface, i.id))),
                        ),
                        match element.data_type.and_then(|id| project.model.data_type(id)) {
                            Some(data_type) => Cell::Ref(
                                data_type.name.clone(),
                                Key::new(Kind::DataType, data_type.id),
                            ),
                            None => Cell::Pill("No type".into(), Tone::Danger),
                        },
                        match element.source_signal.and_then(|id| project.comm.signal(id)) {
                            Some(signal) => {
                                Cell::Ref(signal.name.clone(), Key::new(Kind::Signal, signal.id))
                            }
                            None => Cell::Pill("Manual".into(), Tone::Muted),
                        },
                        Cell::Pill(status.label().into(), tone_of_status(status)),
                        Cell::Pill(issue.label().into(), Tone::of_issue(issue)),
                        Cell::Text(element.access.clone()),
                        element.note.clone().map(Cell::Muted).unwrap_or(Cell::Empty),
                    ],
                ));
            }
        }
        Kind::DataType => {
            for data_type in project.model.types.iter() {
                let used_by = project
                    .model
                    .elements
                    .iter()
                    .filter(|element| element.data_type == Some(data_type.id))
                    .count();
                let issue = if data_type.needs_review {
                    Issue::Warning
                } else {
                    Issue::Ok
                };
                out.push((
                    Key::new(Kind::DataType, data_type.id),
                    vec![
                        Cell::Text(data_type.name.clone()),
                        Cell::Text(data_type.category.label().into()),
                        Cell::Mono(data_type.impl_type.clone()),
                        Cell::Right(data_type.size_bits.to_string()),
                        Cell::Text(model::scaling_of(data_type)),
                        data_type
                            .unit
                            .clone()
                            .map(Cell::Text)
                            .unwrap_or(Cell::Empty),
                        Cell::Pill(issue.label().into(), Tone::of_issue(issue)),
                        Cell::UsedBy {
                            count: used_by,
                            key: Key::new(Kind::DataType, data_type.id),
                        },
                    ],
                ));
            }
        }
        Kind::Rule => return vec![],
    }
    out
}

fn names(items: &[String]) -> String {
    if items.is_empty() {
        "—".into()
    } else {
        items.join(", ")
    }
}

fn ref_cell(target: Option<(String, Key)>) -> Cell {
    target
        .map(|(label, key)| Cell::Ref(label, key))
        .unwrap_or(Cell::Empty)
}

fn map_cell(status: MapStatus) -> Cell {
    match status {
        MapStatus::Mapped => Cell::Pill("Mapped".into(), Tone::Success),
        MapStatus::Unmapped => Cell::Pill("Unmapped".into(), Tone::Muted),
        MapStatus::Conflict => Cell::Pill("Conflict".into(), Tone::Danger),
    }
}

fn tone_of_status(status: GenStatus) -> Tone {
    match status {
        GenStatus::Generated => Tone::Accent,
        GenStatus::Modified => Tone::Warning,
        GenStatus::Conflict | GenStatus::Orphaned => Tone::Danger,
    }
}

fn fmt(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}


