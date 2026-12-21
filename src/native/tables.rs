//! Page-to-table view models for the native workbench.
//!
//! Each page builds plain rows and cells from the live `Project`. The canvat
//! `TableState` only owns geometry, selection and scrolling; drawing stays here.

use crate::model::{ByteOrder, Comm, GenStatus, IfModel, Key, Kind, PduKind, Project};
use crate::native::pages::Page;
use crate::server::Snapshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Default,
    Muted,
    Accent,
    Success,
    Warning,
    Danger,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub text: String,
    pub tone: Tone,
    pub detail: Option<String>,
    pub title: Option<String>,
    pub right: bool,
}

impl Cell {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone: Tone::Default,
            detail: None,
            title: None,
            right: false,
        }
    }

    pub fn muted(text: impl Into<String>) -> Self {
        Self::new(text).tone(Tone::Muted)
    }

    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

#[derive(Clone, Debug)]
pub struct TableRow {
    pub key: Option<Key>,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug)]
pub struct ColumnSpec {
    pub label: String,
    pub width: u16,
    pub right: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TableData {
    pub columns: Vec<ColumnSpec>,
    pub rows: Vec<TableRow>,
}

fn column(label: &str, width: u16) -> ColumnSpec {
    ColumnSpec {
        label: label.to_string(),
        width,
        right: false,
    }
}

fn right_column(label: &str, width: u16) -> ColumnSpec {
    ColumnSpec {
        label: label.to_string(),
        width,
        right: true,
    }
}

fn row(key: Option<Key>, cells: Vec<Cell>) -> TableRow {
    TableRow { key, cells }
}

fn fmt_num(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value as i64)
    } else {
        let rounded = (value * 1_000_000.0).round() / 1_000_000.0;
        format!("{rounded}")
    }
}

fn format_bit_rate(rate: f64) -> String {
    if rate >= 1_000_000.0 {
        format!("{} Mbit/s", fmt_num(rate / 1_000_000.0))
    } else if rate >= 1_000.0 {
        format!("{} kbit/s", fmt_num(rate / 1_000.0))
    } else {
        format!("{} bit/s", fmt_num(rate))
    }
}

fn nominal_rate(cluster: &str) -> Option<f64> {
    let mut number = String::new();
    let bytes = cluster.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if byte.is_ascii_digit() || *byte == b'.' {
            number.push(*byte as char);
        } else if !number.is_empty() {
            let rest = cluster[index..].to_ascii_lowercase();
            if rest.starts_with("bit/s") || rest.starts_with(' ') {
                break;
            }
            number.clear();
        }
    }
    number.parse::<f64>().ok()
}

fn cluster_label(network: &crate::model::Network) -> String {
    let nominal = nominal_rate(&network.cluster);
    if network.medium.eq_ignore_ascii_case("Ethernet") {
        return nominal.map_or_else(|| "Ethernet".into(), format_bit_rate);
    }
    if network.can_fd {
        let nominal_label = nominal.map_or_else(|| "标称速率".into(), format_bit_rate);
        let data_label = network
            .data_rate
            .map_or_else(|| "数据速率".into(), |rate| format_bit_rate(rate as f64));
        return format!("{nominal_label} 标称 / {data_label} 数据");
    }
    nominal.map_or_else(|| network.cluster.clone(), format_bit_rate)
}

fn names(ids: &[crate::model::EcuId], comm: &Comm) -> String {
    if ids.is_empty() {
        return "—".into();
    }
    ids.iter()
        .map(|id| comm.ecu(*id).map(|ecu| ecu.name.as_str()).unwrap_or("—"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn sender_cell(ids: &[crate::model::EcuId], comm: &Comm) -> Cell {
    let labels: Vec<&str> = ids
        .iter()
        .filter_map(|id| comm.ecu(*id))
        .map(|ecu| ecu.name.as_str())
        .collect();
    if labels.is_empty() {
        return Cell::muted("—");
    }
    if labels.len() == 1 {
        return Cell::new(labels[0]);
    }
    Cell::new(format!("{} 等 {} 个", labels[0], labels.len())).title(labels.join(", "))
}

fn status_for(element: &crate::model::DataElement, model: &IfModel) -> Tone {
    let data_type = element.data_type.and_then(|id| model.data_type(id));
    if matches!(element.status, GenStatus::Conflict | GenStatus::Orphaned) {
        return Tone::Danger;
    }
    if element.data_type.is_none() {
        return Tone::Danger;
    }
    if element.status == GenStatus::Modified
        || data_type.is_some_and(|data_type| data_type.needs_review)
    {
        return Tone::Warning;
    }
    Tone::Success
}

fn label_for_issue(issue: Tone) -> &'static str {
    match issue {
        Tone::Danger => "无效",
        Tone::Warning => "需复核",
        Tone::Success => "有效",
        _ => "—",
    }
}

fn worst(issues: impl IntoIterator<Item = Tone>) -> Tone {
    let mut worst = Tone::Success;
    for issue in issues {
        if issue == Tone::Danger {
            return Tone::Danger;
        }
        if issue == Tone::Warning {
            worst = Tone::Warning;
        }
    }
    worst
}

fn scaling_of(data_type: &crate::model::DataType) -> String {
    let mut parts = vec![];
    if !data_type.values.is_empty() {
        parts.push(format!("文本表，{} 个值", data_type.values.len()));
    }
    if let Some(factor) = data_type.factor {
        parts.push(format!("系数 {}", fmt_num(factor)));
    }
    if let Some(offset) = data_type.offset {
        parts.push(format!("偏移 {}", fmt_num(offset)));
    }
    if let Some(unit) = &data_type.unit {
        parts.push(format!("单位 {unit}"));
    }
    if parts.is_empty() {
        "无缩放".into()
    } else {
        parts.join(", ")
    }
}

fn base_type_platform(name: &str) -> &'static str {
    match name {
        "boolean" => "boolean",
        "uint8" => "uint8",
        "sint8" => "sint8",
        "uint16" => "uint16",
        "sint16" => "sint16",
        "uint32" => "uint32",
        "sint32" => "sint32",
        "uint64" => "uint64",
        "sint64" => "sint64",
        "float32" => "float32",
        "float64" => "float64",
        _ => "—",
    }
}

fn pdu_kind_label(kind: PduKind) -> &'static str {
    match kind {
        PduKind::Signal => "信号",
        PduKind::Container => "容器",
        PduKind::Multiplexed => "多路复用",
        PduKind::Secured => "安全",
    }
}

fn pdu_carried_by<'a>(
    project: &'a Project,
    pdu_id: crate::model::PduId,
) -> Option<&'a crate::model::Pdu> {
    let comm = &project.comm;
    comm.pdu_container(pdu_id)
        .or_else(|| comm.multiplexed_parent(pdu_id))
        .or_else(|| comm.secured_parent(pdu_id))
        .and_then(|id| comm.pdu(id))
}

fn pdu_signal_count(project: &Project, pdu: &crate::model::Pdu) -> usize {
    let comm = &project.comm;
    match pdu.kind {
        PduKind::Signal => comm.pdu_direct_signal_ids(pdu.id).len(),
        PduKind::Container => comm
            .container_pdus(pdu.id)
            .iter()
            .map(|child| comm.pdu_direct_signal_ids(child.id).len())
            .sum(),
        PduKind::Multiplexed => comm
            .multiplexed_parts(pdu.id)
            .iter()
            .map(|part| comm.pdu_direct_signal_ids(part.part).len())
            .sum(),
        PduKind::Secured => {
            if pdu
                .secured
                .as_ref()
                .is_some_and(|secured| secured.use_as_cryptographic_ipdu)
            {
                0
            } else {
                comm.secured_payload(pdu.id)
                    .and_then(|id| comm.pdu(id))
                    .map(|payload| comm.pdu_direct_signal_ids(payload.id).len())
                    .unwrap_or(0)
            }
        }
    }
}

pub fn build(project: &Project, page: Page) -> TableData {
    match page {
        Page::Overview => overview(project),
        Page::Communication => communication(project),
        Page::Networks => networks(project),
        Page::Ecus => ecus(project),
        Page::Frames => frames(project),
        Page::Pdus => pdus(project),
        Page::Groups => groups(project),
        Page::Signals => signals(project),
        Page::Interfaces => interfaces(project),
        Page::Elements => elements(project),
        Page::Types => types(project),
        Page::BaseTypes => base_types(project),
        Page::Units => units(project),
        Page::CompuMethods => compu_methods(project),
        Page::Export => export_preview(project),
        Page::Rules => rules(project),
        Page::Help => help(),
        Page::Visualization | Page::Traffic | Page::Ethernet | Page::SomeIp | Page::Gateways => {
            pending(page)
        }
    }
}

fn overview(project: &Project) -> TableData {
    let counts = project.counts();
    let (errors, warnings) = project.problem_counts();
    let source = project
        .source_file
        .clone()
        .unwrap_or_else(|| "（未导入）".into());
    let mut rows = vec![
        row(
            None,
            vec![
                Cell::new("工程").tone(Tone::Muted),
                Cell::new(project.name.clone()).title(project.title()),
            ],
        ),
        row(
            None,
            vec![Cell::new("来源").tone(Tone::Muted), Cell::new(source)],
        ),
        row(
            None,
            vec![
                Cell::new("阶段").tone(Tone::Muted),
                Cell::new(project.stage.label()),
            ],
        ),
        row(
            None,
            vec![
                Cell::new("信号 / PDU / 帧 / ECU / 网络").tone(Tone::Muted),
                Cell::new(format!(
                    "{} / {} / {} / {} / {}",
                    counts.signals, counts.pdus, counts.frames, counts.ecus, counts.networks
                )),
            ],
        ),
        row(
            None,
            vec![
                Cell::new("接口 / 数据元素 / 数据类型").tone(Tone::Muted),
                Cell::new(format!(
                    "{} / {} / {}",
                    counts.interfaces, counts.elements, counts.types
                )),
            ],
        ),
        row(
            None,
            vec![
                Cell::new("问题").tone(Tone::Muted),
                Cell::new(format!("{errors} 个错误 · {warnings} 个警告")).tone(if errors > 0 {
                    Tone::Danger
                } else if warnings > 0 {
                    Tone::Warning
                } else {
                    Tone::Success
                }),
            ],
        ),
    ];
    if let Some(export) = &project.last_export {
        rows.push(row(
            None,
            vec![
                Cell::new("最近导出").tone(Tone::Muted),
                Cell::new(export.clone()),
            ],
        ));
    }
    TableData {
        columns: vec![column("指标", 24), column("值", 70)],
        rows,
    }
}

fn communication(project: &Project) -> TableData {
    let comm = &project.comm;
    let matrix = comm.communication_matrix();
    let ecu_name = |id: crate::model::EcuId| {
        comm.ecu(id)
            .map(|ecu| ecu.name.clone())
            .unwrap_or_else(|| format!("ECU {}", id.get()))
    };
    let rows = matrix
        .links
        .iter()
        .map(|link| {
            let messages: Vec<String> = link
                .messages
                .iter()
                .map(|message| {
                    if let Some(bundle) = message.bundle {
                        comm.soad_bundles
                            .iter()
                            .find(|bundle_item| bundle_item.id == bundle)
                            .map(|item| item.name.clone())
                            .unwrap_or_else(|| format!("SoAd bundle {}", bundle.get()))
                    } else if !message.frame.is_none() {
                        comm.frame(message.frame)
                            .map(|frame| frame.name.clone())
                            .unwrap_or_else(|| format!("Frame {}", message.frame.get()))
                    } else {
                        "—".into()
                    }
                })
                .collect();
            let total_signals: u32 = link.messages.iter().map(|message| message.signals).sum();
            let key = link
                .messages
                .first()
                .filter(|message| !message.frame.is_none())
                .map(|message| Key::new(Kind::Frame, message.frame.get()));
            row(
                key,
                vec![
                    Cell::new(ecu_name(link.sender)),
                    Cell::new(ecu_name(link.receiver)),
                    Cell::new(link.messages.len().to_string()).right(),
                    Cell::new(total_signals.to_string()).right(),
                    Cell::new(messages.join(", ")).tone(Tone::Muted),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("发送方", 22),
            column("接收方", 22),
            right_column("消息", 6),
            right_column("信号", 6),
            column("帧 / Bundle", 56),
        ],
        rows,
    }
}

fn networks(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .networks
        .iter()
        .map(|network| {
            let vlans = if network.medium.eq_ignore_ascii_case("Ethernet") {
                if network.vlans.is_empty() {
                    "Untagged".into()
                } else {
                    network
                        .vlans
                        .iter()
                        .map(|vlan| vlan.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            } else {
                "—".into()
            };
            let ecus = comm.ecus_of_network(network.id);
            row(
                Some(Key::new(Kind::Network, network.id.get())),
                vec![
                    Cell::new(network.name.clone()),
                    Cell::new(cluster_label(network)),
                    Cell::new(if network.medium == "CAN" && network.can_fd {
                        "CAN FD"
                    } else {
                        network.medium.as_str()
                    }),
                    Cell::muted(vlans),
                    Cell::muted(names(&ecus, comm)),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 18),
            column("通信簇", 34),
            column("介质", 10),
            column("VLAN", 14),
            column("ECU", 42),
        ],
        rows,
    }
}

fn ecus(project: &Project) -> TableData {
    let comm = &project.comm;
    let network_name = |id: crate::model::NetworkId| {
        comm.network(id)
            .map(|network| network.name.clone())
            .unwrap_or_else(|| "—".into())
    };
    let rows = comm
        .ecus
        .iter()
        .map(|ecu| {
            let networks = comm.networks_of_ecu(ecu.id);
            let network_names = if networks.is_empty() {
                "—".into()
            } else {
                networks
                    .iter()
                    .map(|id| network_name(*id))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            row(
                Some(Key::new(Kind::Ecu, ecu.id.get())),
                vec![
                    Cell::new(ecu.name.clone()),
                    Cell::muted(network_names),
                    Cell::muted(ecu.ethernet_mac.clone().unwrap_or_else(|| "—".into())),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 22),
            column("网络", 34),
            column("以太网 MAC", 22),
        ],
        rows,
    }
}

fn frames(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .frames
        .iter()
        .map(|frame| {
            let network = comm.network(frame.network);
            let ethernet = frame.ethernet.is_some()
                || network.is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"));
            let flexray = frame.flexray.is_some()
                || network.is_some_and(|network| network.medium.eq_ignore_ascii_case("FlexRay"));
            let pdu_id = comm.frame_pdu_id(frame.id);
            let mapping = comm.frame_pdu_mapping(frame.id);
            let sender_ids = comm.frame_senders(frame.id);
            let mut cells = vec![
                Cell::new(frame.name.clone()),
                {
                    let mut cell = Cell::muted(
                        network
                            .map(|item| item.name.clone())
                            .unwrap_or_else(|| "—".into()),
                    );
                    if ethernet {
                        cell = cell.detail(match frame.vlan_id {
                            Some(vlan) => format!("VLAN {vlan}"),
                            None => "VLAN untagged".into(),
                        });
                    }
                    cell
                },
                Cell::muted(
                    pdu_id
                        .and_then(|id| comm.pdu(id))
                        .map(|pdu| pdu.name.clone())
                        .unwrap_or_else(|| "—".into()),
                ),
                Cell::muted(
                    mapping
                        .map(|mapping| {
                            format!(
                                "{} bit · {}",
                                mapping.start_position,
                                match mapping.byte_order {
                                    ByteOrder::MostSignificantFirst => "Motorola",
                                    ByteOrder::LeastSignificantFirst => "Intel",
                                }
                            )
                        })
                        .unwrap_or_else(|| "—".into()),
                )
                .title("PDU 到帧映射的起始位置与打包字节序"),
                sender_cell(&sender_ids, comm),
                {
                    let text = if flexray {
                        let schedule = frame.flexray.clone().unwrap_or_default();
                        format!(
                            "Slot {} · {}+{} · {}",
                            schedule.slot_id,
                            schedule.base_cycle,
                            schedule.cycle_repetition,
                            schedule.channel.label()
                        )
                    } else if ethernet {
                        "—".into()
                    } else {
                        format!(
                            "0x{:X}{}{}",
                            frame.can_id,
                            if frame.extended { " 扩展" } else { "" },
                            if frame.can_fd { " · FD" } else { "" }
                        )
                    };
                    Cell::new(text)
                        .tone(if flexray || ethernet {
                            Tone::Muted
                        } else {
                            Tone::Default
                        })
                        .title(if flexray {
                            "FlexRay slot / base cycle+repetition / channel"
                        } else if ethernet {
                            "以太网帧没有 CAN ID"
                        } else {
                            "CAN ID"
                        })
                },
                Cell::new(format!("{} B", frame.length)).right(),
                {
                    let cycle = if flexray {
                        match (
                            network.and_then(|network| network.flexray.as_ref()),
                            frame.flexray.as_ref(),
                        ) {
                            (Some(cluster), Some(schedule)) => Some(format!(
                                "{:.3} ms",
                                f64::from(cluster.cycle_length_us)
                                    * f64::from(schedule.cycle_repetition)
                                    / 1000.0
                            )),
                            _ => None,
                        }
                    } else {
                        frame.cycle_ms.map(|cycle| format!("{cycle} ms"))
                    };
                    Cell::new(cycle.unwrap_or_else(|| "—".into())).right()
                },
            ];
            // Keep compiler happy about an intentionally unused mutable cell vec.
            let _ = &mut cells;
            row(Some(Key::new(Kind::Frame, frame.id.get())), cells)
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 20),
            column("网络", 16),
            column("PDU", 20),
            column("PDU 映射", 22),
            column("发送方", 18),
            column("地址 / 调度", 30),
            right_column("长度", 7),
            right_column("周期", 11),
        ],
        rows,
    }
}

fn pdus(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .pdus
        .iter()
        .map(|pdu| {
            let carried_by = pdu_carried_by(project, pdu.id);
            let frame_name = comm
                .pdu_frame(pdu.id)
                .and_then(|id| comm.frame(id))
                .map(|frame| frame.name.clone())
                .unwrap_or_else(|| "—".into());
            let senders = comm.pdu_senders(pdu.id);
            let receivers = comm.pdu_receivers(pdu.id);
            let signal_count = pdu_signal_count(project, pdu);
            row(
                Some(Key::new(Kind::Pdu, pdu.id.get())),
                vec![
                    Cell::new(pdu.name.clone()),
                    Cell::new(pdu_kind_label(pdu.kind)).tone(if pdu.kind == PduKind::Signal {
                        Tone::Muted
                    } else {
                        Tone::Accent
                    }),
                    if let Some(parent) = carried_by {
                        Cell::muted(format!("属于 {}", parent.name))
                    } else {
                        Cell::muted(frame_name)
                    },
                    sender_cell(&senders, comm),
                    Cell::muted(names(&receivers, comm)),
                    Cell::new(signal_count.to_string()).right(),
                    Cell::new(format!("{} B", pdu.length)).right(),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 20),
            column("类型", 10),
            column("帧 / 父对象", 22),
            column("发送方", 18),
            column("接收方", 28),
            right_column("信号", 6),
            right_column("长度", 7),
        ],
        rows,
    }
}

fn signals(project: &Project) -> TableData {
    let comm = &project.comm;
    let model = &project.model;
    let rows = comm
        .signals
        .iter()
        .map(|signal| {
            let element = model
                .elements
                .iter()
                .find(|element| element.source_signal == Some(signal.id));
            let pdu = comm
                .pdu_of(signal.id)
                .and_then(|id| comm.pdu(id))
                .map(|pdu| pdu.name.clone())
                .unwrap_or_else(|| "—".into());
            let system_signal = signal
                .system_signal
                .and_then(|id| comm.system_signal(id))
                .map(|system| system.name.clone());
            let start = comm.signal_start_bit(signal.id).unwrap_or(0);
            let byte_order = comm.signal_byte_order(signal.id).unwrap_or_default();
            let element_cell = match element {
                Some(element) => {
                    let status = status_for(element, model);
                    Cell::new(element.name.clone()).tone(status)
                }
                None => Cell::new(if signal.duplicate_of.is_some() {
                    "重复，已跳过".to_string()
                } else {
                    "未映射".to_string()
                })
                .tone(Tone::Warning),
            };
            let base_type = signal
                .base_type
                .and_then(|id| comm.base_type(id))
                .map(|base| base.name.clone())
                .unwrap_or_else(|| "—".into());
            row(
                Some(Key::new(Kind::Signal, signal.id.get())),
                vec![
                    {
                        let mut cell = Cell::new(signal.name.clone());
                        if let Some(system) = &system_signal {
                            cell = cell.detail(system.clone()).title(system.clone());
                        }
                        cell
                    },
                    element_cell,
                    Cell::muted(pdu),
                    Cell::new(start.to_string()).right(),
                    Cell::new(signal.length.to_string()).right(),
                    Cell::muted(format!(
                        "{} · {}",
                        if signal.signed {
                            "有符号"
                        } else {
                            "无符号"
                        },
                        match byte_order {
                            ByteOrder::MostSignificantFirst => "Motorola",
                            ByteOrder::LeastSignificantFirst => "Intel",
                        }
                    )),
                    Cell::new(format!(
                        "{} / {}",
                        fmt_num(signal.factor),
                        fmt_num(signal.offset)
                    ))
                    .title(format!(
                        "系数 {} · 偏移 {}",
                        fmt_num(signal.factor),
                        fmt_num(signal.offset)
                    )),
                    Cell::new(signal.unit.clone().unwrap_or_else(|| "—".into())),
                    Cell::new(base_type),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 22),
            column("数据元素", 22),
            column("PDU", 18),
            right_column("起始 (bit)", 10),
            right_column("长度 (bit)", 10),
            column("符号 · 字节序", 18),
            column("系数 / 偏移", 16),
            column("单位", 8),
            column("存储", 10),
        ],
        rows,
    }
}

fn groups(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .groups
        .iter()
        .map(|group| {
            let members = comm.group_members(group.id);
            let member_names: Vec<String> = members
                .iter()
                .filter_map(|id| comm.signal(*id))
                .map(|signal| signal.name.clone())
                .collect();
            row(
                Some(Key::new(Kind::SignalGroup, group.id.get())),
                vec![
                    Cell::new(group.name.clone()),
                    Cell::muted(if member_names.is_empty() {
                        "—".into()
                    } else {
                        member_names.join(", ")
                    }),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![column("名称", 24), column("成员", 86)],
        rows,
    }
}

fn interfaces(project: &Project) -> TableData {
    let model = &project.model;
    let rows = model
        .interfaces
        .iter()
        .map(|interface| {
            let elements: Vec<_> = interface
                .elements
                .iter()
                .filter_map(|id| model.element(*id))
                .collect();
            let issue = worst(elements.iter().map(|element| status_for(element, model)));
            row(
                Some(Key::new(Kind::Interface, interface.id.get())),
                vec![
                    Cell::new(interface.name.clone()),
                    Cell::new(interface.package.clone()),
                    Cell::new(interface.elements.len().to_string()).right(),
                    Cell::new(label_for_issue(issue)).tone(issue),
                    Cell::muted(interface.source.clone()),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 26),
            column("包", 28),
            right_column("元素", 6),
            column("状态", 8),
            column("来源", 36),
        ],
        rows,
    }
}

fn elements(project: &Project) -> TableData {
    let model = &project.model;
    let comm = &project.comm;
    let rows = model
        .elements
        .iter()
        .map(|element| {
            let issue = status_for(element, model);
            let interface = model
                .interface(element.interface_id)
                .map(|item| item.name.clone())
                .unwrap_or_else(|| "—".into());
            let data_type = element
                .data_type
                .and_then(|id| model.data_type(id))
                .map(|data_type| data_type.name.clone());
            let source = element.source_signal.and_then(|id| comm.signal(id));
            row(
                Some(Key::new(Kind::DataElement, element.id.get())),
                vec![
                    Cell::new(element.name.clone()),
                    Cell::muted(interface),
                    match data_type {
                        Some(name) => Cell::new(name),
                        None => Cell::new("—").tone(Tone::Danger),
                    },
                    match source {
                        Some(signal) => Cell::new(signal.name.clone()),
                        None => Cell::muted("手动"),
                    },
                    Cell::muted(label_for_issue(issue)).tone(issue),
                    Cell::muted(element.note.clone().unwrap_or_else(|| "—".into())),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 24),
            column("接口", 24),
            column("数据类型", 24),
            column("源信号", 24),
            column("状态", 8),
            column("备注", 36),
        ],
        rows,
    }
}

fn types(project: &Project) -> TableData {
    let model = &project.model;
    let rows = model
        .types
        .iter()
        .map(|data_type| {
            let used = model
                .elements
                .iter()
                .filter(|element| element.data_type == Some(data_type.id))
                .count();
            row(
                Some(Key::new(Kind::DataType, data_type.id.get())),
                vec![
                    Cell::new(data_type.name.clone()),
                    Cell::new(data_type.category.label()),
                    Cell::new(data_type.impl_type.clone()),
                    Cell::new(data_type.size_bits.to_string()).right(),
                    Cell::muted(scaling_of(data_type)),
                    Cell::new(data_type.unit.clone().unwrap_or_else(|| "—".into())),
                    Cell::new(if data_type.needs_review {
                        "需复核"
                    } else {
                        "有效"
                    })
                    .tone(if data_type.needs_review {
                        Tone::Warning
                    } else {
                        Tone::Success
                    }),
                    Cell::new(used.to_string()),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 24),
            column("类别", 12),
            column("实现", 12),
            right_column("大小", 7),
            column("缩放", 28),
            column("单位", 8),
            column("状态", 8),
            column("被引用次数", 10),
        ],
        rows,
    }
}

fn base_types(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .base_types
        .iter()
        .map(|base| {
            let used = comm
                .signals
                .iter()
                .filter(|signal| signal.base_type == Some(base.id))
                .count();
            row(
                Some(Key::new(Kind::BaseType, base.id.get())),
                vec![
                    Cell::new(base.name.clone()),
                    Cell::new(format!("{} bit", base.size)).right(),
                    Cell::new(base.encoding.clone()),
                    Cell::new(base_type_platform(&base.name)),
                    Cell::new(used.to_string()),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 18),
            right_column("位宽", 9),
            column("编码", 16),
            column("平台类型", 14),
            column("被引用次数", 12),
        ],
        rows,
    }
}

fn units(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .units
        .iter()
        .map(|unit| {
            let used = comm
                .compu_methods
                .iter()
                .filter(|method| method.unit == Some(unit.id))
                .count();
            row(
                Some(Key::new(Kind::Unit, unit.id.get())),
                vec![
                    Cell::new(unit.short_name.clone()),
                    Cell::new(unit.display_name.clone()),
                    Cell::muted(unit.long_name.clone()),
                    Cell::new(fmt_num(unit.factor_si_to_unit)).right(),
                    Cell::new(fmt_num(unit.offset_si_to_unit)).right(),
                    Cell::new(used.to_string()).right(),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("短名", 14),
            column("显示名", 10),
            column("长名", 28),
            right_column("SI 系数", 10),
            right_column("SI 偏移", 10),
            right_column("被引用次数", 12),
        ],
        rows,
    }
}

fn compu_methods(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .compu_methods
        .iter()
        .map(|method| {
            let unit = method
                .unit
                .and_then(|id| comm.units.iter().find(|unit| unit.id == id));
            let used = comm
                .signals
                .iter()
                .filter(|signal| signal.compu_method == Some(method.id))
                .count();
            row(
                Some(Key::new(Kind::CompuMethod, method.id.get())),
                vec![
                    Cell::new(method.name.clone()),
                    Cell::new(method.category.label()),
                    match unit {
                        Some(unit) => Cell::new(unit.display_name.clone()),
                        None => Cell::muted("—"),
                    },
                    Cell::new(fmt_num(method.factor)).right(),
                    Cell::new(fmt_num(method.offset)).right(),
                    Cell::muted(if method.values.is_empty() {
                        "无文本表".into()
                    } else {
                        format!("文本表，{} 个值", method.values.len())
                    }),
                    Cell::new(used.to_string()).right(),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 26),
            column("类别", 18),
            column("单位", 10),
            right_column("系数", 10),
            right_column("偏移", 10),
            column("值", 22),
            right_column("被引用次数", 12),
        ],
        rows,
    }
}

fn export_preview(project: &Project) -> TableData {
    let plan = crate::model::plan_export(project);
    let mut rows = vec![];
    for (category, items) in [
        ("接口", &plan.interfaces),
        ("数据元素", &plan.elements),
        ("数据类型", &plan.types),
    ] {
        for item in items {
            rows.push(row(
                Some(item.key),
                vec![
                    Cell::new(category),
                    Cell::new(item.name.clone()),
                    Cell::muted(item.detail.clone()),
                ],
            ));
        }
    }
    for (key, name, reason, action) in &plan.excluded {
        rows.push(row(
            Some(*key),
            vec![
                Cell::new("排除").tone(Tone::Warning),
                Cell::new(name.clone()),
                Cell::muted(format!("{reason} · {action}")),
            ],
        ));
    }
    for blocker in &plan.blockers {
        rows.push(row(
            blocker.object,
            vec![
                Cell::new("阻断").tone(if blocker.severity == crate::model::Severity::Error {
                    Tone::Danger
                } else {
                    Tone::Warning
                }),
                Cell::new(format!("{} {}", blocker.code, blocker.message)),
                Cell::muted(blocker.suggested_action.clone().unwrap_or_default()),
            ],
        ));
    }
    TableData {
        columns: vec![column("类别", 10), column("名称", 32), column("详情", 70)],
        rows,
    }
}

fn rules(project: &Project) -> TableData {
    let mut rows = vec![];
    for (section, options) in crate::model::rule_options(project) {
        for option in options {
            rows.push(row(
                Some(Key::new(Kind::Rule, 0u32)),
                vec![
                    Cell::new(section),
                    Cell::new(option.name),
                    Cell::new(if option.current { "● 当前" } else { "" }).tone(if option.current {
                        Tone::Success
                    } else {
                        Tone::Muted
                    }),
                    Cell::muted(option.result),
                ],
            ));
        }
    }
    let rules = &project.rules;
    rows.push(row(
        Some(Key::new(Kind::Rule, 0u32)),
        vec![
            Cell::new("基础"),
            Cell::new("包路径"),
            Cell::muted(rules.package.clone()),
            Cell::muted("接口 ARXML 的 AR-PACKAGE 路径"),
        ],
    ));
    rows.push(row(
        Some(Key::new(Kind::Rule, 0u32)),
        vec![
            Cell::new("基础"),
            Cell::new("接口前缀"),
            Cell::muted(if rules.interface_prefix.is_empty() {
                "（无）".into()
            } else {
                rules.interface_prefix.clone()
            }),
            Cell::muted("生成接口名称的前缀"),
        ],
    ));
    rows.push(row(
        Some(Key::new(Kind::Rule, 0u32)),
        vec![
            Cell::new("基础"),
            Cell::new("跳过重复信号"),
            Cell::muted(if rules.skip_duplicate_signals {
                "是"
            } else {
                "否"
            }),
            Cell::muted("同名重复信号不重复生成数据元素"),
        ],
    ));
    TableData {
        columns: vec![
            column("分组", 12),
            column("选项", 34),
            column("当前值", 30),
            column("结果 / 说明", 60),
        ],
        rows,
    }
}

fn help() -> TableData {
    let items = [
        ("Ctrl+K", "打开命令面板，搜索并执行命令"),
        ("Ctrl+O", "打开 .roxyproj 工程文件"),
        ("Ctrl+S", "保存工程文件"),
        ("Ctrl+E", "导出接口 ARXML"),
        ("Ctrl+Shift+E", "导出矩阵 ARXML"),
        ("Ctrl+Z / Ctrl+Y", "撤销 / 重做"),
        ("Ctrl+G", "生成接口模型"),
        ("Ctrl+R", "校验生成模型"),
        (
            "Tab / Shift+Tab",
            "在页面、筛选、表格、报告与属性之间切换焦点",
        ),
        ("Enter", "在表格中激活选中行；在菜单中执行命令"),
        ("右键", "在表格行上打开上下文菜单"),
        ("Esc", "关闭最上层浮层 / 退出时确认保存"),
        ("拖放文件", "把 ARXML / DBC 拖入窗口并导入矩阵"),
        ("--web", "启动旧的浏览器工作台（迁移期间保留）"),
    ];
    let rows = items
        .iter()
        .map(|(key, description)| {
            row(
                None,
                vec![Cell::new(*key).tone(Tone::Accent), Cell::new(*description)],
            )
        })
        .collect();
    TableData {
        columns: vec![column("快捷键 / 操作", 22), column("说明", 86)],
        rows,
    }
}

fn pending(page: Page) -> TableData {
    let detail = match page {
        Page::Visualization => {
            "位布局与 FlexRay slot × cycle 调度表仍在迁移；旧浏览器界面可通过 --web 使用。"
        }
        Page::Traffic => "网络流量图仍在迁移；旧浏览器界面可通过 --web 使用。",
        Page::Ethernet => {
            "SoAd / SocketAddress / Bundle 编辑器仍在迁移；旧浏览器界面可通过 --web 使用。"
        }
        Page::SomeIp => "SOME/IP 服务编辑器仍在迁移；旧浏览器界面可通过 --web 使用。",
        Page::Gateways => "网关路由编辑器仍在迁移；旧浏览器界面可通过 --web 使用。",
        _ => "迁移中。",
    };
    TableData {
        columns: vec![column("状态", 12), column("说明", 92)],
        rows: vec![row(
            None,
            vec![Cell::new("待迁移").tone(Tone::Warning), Cell::new(detail)],
        )],
    }
}

/// Best-effort display name for a cell in current page rows.
pub fn cell_title(cell: &Cell) -> String {
    if let Some(detail) = &cell.detail {
        format!("{} · {detail}", cell.text)
    } else {
        cell.text.clone()
    }
}

/// Filter helper used by both the native app and tests.
pub fn row_matches(row: &TableRow, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    row.cells.iter().any(|cell| {
        cell.text.to_lowercase().contains(query)
            || cell
                .detail
                .as_ref()
                .is_some_and(|detail| detail.to_lowercase().contains(query))
            || cell
                .title
                .as_ref()
                .is_some_and(|title| title.to_lowercase().contains(query))
    })
}

/// Cheap lookup used by the native shell status line.
pub fn snapshot_summary(snapshot: &Snapshot) -> String {
    let counts = &snapshot.counts;
    let (errors, warnings) = (
        snapshot
            .diagnostics
            .iter()
            .filter(|item| item.severity == crate::model::Severity::Error)
            .count(),
        snapshot
            .diagnostics
            .iter()
            .filter(|item| item.severity == crate::model::Severity::Warning)
            .count(),
    );
    format!(
        "{} 信号 · {} PDU · {} 帧 · {} ECU · {errors} 错误 / {warnings} 警告",
        counts.signals, counts.pdus, counts.frames, counts.ecus
    )
}
