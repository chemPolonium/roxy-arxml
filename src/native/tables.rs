//! Page-to-table view models for the native workbench.
//!
//! Each page builds plain rows and cells from the live `Project`. The canvat
//! `TableState` only owns geometry, selection and scrolling; drawing stays here.

use crate::model::{ByteOrder, Comm, GenStatus, IfModel, Key, Kind, PduKind, Project};
use crate::native::pages::Page;
use crate::native::session::BridgeReport;
use crate::snapshot::Snapshot;
use canvat::text_width;
use std::collections::{BTreeMap, BTreeSet};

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowTarget {
    Socket(u32),
    Bundle(u32),
    SomeIp(u32),
    Gateway(u32),
    RoutingGroup(String),
    RuleOption {
        section: String,
        option: String,
    },
    Composition(crate::model::SwCompositionId),
    Prototype(
        crate::model::SwCompositionId,
        crate::model::SwComponentPrototypeId,
    ),
    Connector(crate::model::SwCompositionId, crate::model::SwConnectorId),
    Deployment(crate::model::SwcDeploymentId),
    Mapping(crate::model::SystemMappingId),
    Runnable(crate::model::RunnableId),
    RunnableEvent(crate::model::RunnableId, crate::model::RunnableEventId),
    DataAccess(crate::model::RunnableId, crate::model::DataAccessId),
    ServerCall(crate::model::RunnableId, crate::model::ServerCallPointId),
    ParameterAccess(crate::model::RunnableId, crate::model::ParameterAccessId),
    PerInstanceMemory(crate::model::PerInstanceMemoryId),
    InterRunnableVariable(crate::model::InterRunnableVariableId),
    BswServiceNeed(crate::model::BswServiceNeedId),
}

#[derive(Clone, Debug)]
pub struct TableRow {
    pub key: Option<Key>,
    pub target: Option<RowTarget>,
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

/// Cell for the AUTOSAR `DESC` text of one object (`—` when none is set).
fn description_cell(project: &Project, key: Key) -> Cell {
    Cell::muted(
        project
            .description(key)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .unwrap_or("—")
            .to_string(),
    )
}

fn row(key: Option<Key>, cells: Vec<Cell>) -> TableRow {
    TableRow {
        key,
        target: None,
        cells,
    }
}

fn target_row(target: RowTarget, cells: Vec<Cell>) -> TableRow {
    TableRow {
        key: None,
        target: Some(target),
        cells,
    }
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
        Page::Ethernet => ethernet(project),
        Page::SomeIp => someip(project),
        Page::Gateways => gateways(project),
        Page::Traffic => traffic(project),
        Page::Visualization => visualization(project),
        Page::DictionaryTypes => dictionary_types(project),
        Page::DictionaryInterfaces => dictionary_interfaces(project),
        Page::DictionaryUnits => dictionary_units(project),
        Page::SoftwareComponents => software_components(project),
        Page::SoftwarePorts => software_ports(project),
        Page::Compositions => compositions(project),
        Page::SystemMappings => system_mappings(project),
        Page::InternalBehavior => internal_behavior(project),
        Page::SystemTrace | Page::TraceGraph => system_trace(project),
        Page::DiffView => diff_placeholder(),
        Page::PreBuild => pre_build(project),
        Page::Integration => integration(project, &BridgeReport::default()),
    }
}

fn diff_placeholder() -> TableData {
    TableData {
        columns: vec![
            column("状态", 12),
            column("域", 14),
            column("对象类型", 18),
            column("名称", 34),
            column("变更", 72),
        ],
        rows: vec![row(
            None,
            vec![
                Cell::new("提示").tone(Tone::Accent),
                Cell::new("—"),
                Cell::new("—"),
                Cell::new("尚未选择对比工程"),
                Cell::muted(
                    "在命令面板运行「对比工程文件…」，或在菜单中比较另一个 .raproj / ARXML / DBC 文件。",
                ),
            ],
        )],
    }
}

pub fn project_diff(
    before: &Project,
    after: &Project,
    reference_name: &str,
) -> (TableData, crate::model::diff::ProjectDiff) {
    let diff = crate::model::diff::diff_projects(before, after);
    let mut rows = vec![row(
        None,
        vec![
            Cell::new("汇总").tone(Tone::Accent),
            Cell::new("diff"),
            Cell::new("Project"),
            Cell::new(reference_name.to_string()),
            Cell::new(diff.headline()),
        ],
    )];
    for entry in &diff.entries {
        let tone = match entry.status {
            crate::model::diff::DiffStatus::Added => Tone::Success,
            crate::model::diff::DiffStatus::Removed => Tone::Danger,
            crate::model::diff::DiffStatus::Changed => Tone::Warning,
        };
        rows.push(row(
            None,
            vec![
                Cell::new(entry.status.label()).tone(tone),
                Cell::new(entry.area.clone()),
                Cell::new(entry.kind.clone()),
                Cell::new(entry.name.clone()),
                Cell::muted(if entry.details.is_empty() {
                    "—".into()
                } else {
                    entry.details.join("; ")
                }),
            ],
        ));
    }
    (
        TableData {
            columns: vec![
                column("状态", 12),
                column("域", 14),
                column("对象类型", 18),
                column("名称", 34),
                column("变更", 72),
            ],
            rows,
        },
        diff,
    )
}

fn pre_build(project: &Project) -> TableData {
    let report = crate::model::pre_build::pre_build_validation(project);
    let rows = report
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let tone = match diagnostic.severity {
                crate::model::pre_build::PreBuildSeverity::Error => Tone::Danger,
                crate::model::pre_build::PreBuildSeverity::Warning => Tone::Warning,
                crate::model::pre_build::PreBuildSeverity::NeedsReview => Tone::Accent,
                crate::model::pre_build::PreBuildSeverity::Info => Tone::Muted,
            };
            row(
                None,
                vec![
                    Cell::new(diagnostic.severity.label()).tone(tone),
                    Cell::new(diagnostic.code.clone()),
                    Cell::new(diagnostic.category.clone()),
                    Cell::muted(diagnostic.object.clone().unwrap_or_else(|| "—".into())),
                    Cell::new(diagnostic.message.clone()),
                    Cell::muted(diagnostic.suggestion.clone().unwrap_or_default()),
                ],
            )
        })
        .collect::<Vec<_>>();
    TableData {
        columns: vec![
            column("级别", 12),
            column("代码", 10),
            column("域", 16),
            column("对象", 24),
            column("消息", 64),
            column("建议动作", 48),
        ],
        rows,
    }
}

fn internal_behavior(project: &Project) -> TableData {
    let behavior = &project.domains.behavior;
    let software = &project.domains.software;
    let dictionary = &project.domains.dictionary;
    let component_name = |id: crate::model::SwcComponentId| {
        software
            .component(id)
            .map(|component| component.name.clone())
            .unwrap_or_else(|| format!("#{}", id.get()))
    };
    let mut rows = vec![];
    for runnable in &behavior.runnables {
        rows.push(target_row(
            RowTarget::Runnable(runnable.id),
            vec![
                Cell::new("Runnable").tone(Tone::Accent),
                Cell::new(component_name(runnable.component)),
                Cell::new(runnable.name.clone()),
                Cell::muted(format!(
                    "{} event(s) · {} data access · {} server call · {} parameter access",
                    runnable.events.len(),
                    runnable.data_accesses.len(),
                    runnable.server_call_points.len(),
                    runnable.parameter_accesses.len()
                )),
                Cell::muted(runnable.description.clone().unwrap_or_default()),
            ],
        ));
        for event in &runnable.events {
            let detail = match &event.kind {
                crate::model::behavior::RunnableEventKind::Timing { period_ms } => {
                    format!("{} · {} ms", event.kind.label(), period_ms)
                }
                _ => event.kind.label().into(),
            };
            rows.push(target_row(
                RowTarget::RunnableEvent(runnable.id, event.id),
                vec![
                    Cell::new("Event"),
                    Cell::new(component_name(runnable.component)),
                    Cell::new(event.name.clone()),
                    Cell::new(detail),
                    Cell::muted(runnable.name.clone()),
                ],
            ));
        }
        for access in &runnable.data_accesses {
            rows.push(target_row(
                RowTarget::DataAccess(runnable.id, access.id),
                vec![
                    Cell::new("DataAccess"),
                    Cell::new(component_name(runnable.component)),
                    Cell::new(access.name.clone()),
                    Cell::new(format!(
                        "{} · port #{}",
                        access.kind.label(),
                        access.port.get()
                    )),
                    Cell::muted(format!(
                        "{}.{}",
                        runnable.name,
                        access.data_element.as_deref().unwrap_or("—")
                    )),
                ],
            ));
        }
        for call in &runnable.server_call_points {
            rows.push(target_row(
                RowTarget::ServerCall(runnable.id, call.id),
                vec![
                    Cell::new("ServerCall"),
                    Cell::new(component_name(runnable.component)),
                    Cell::new(call.name.clone()),
                    Cell::new(format!(
                        "{} · {}",
                        call.kind.label(),
                        call.operation.as_deref().unwrap_or("—")
                    )),
                    Cell::muted(format!(
                        "port #{} · timeout {} ms",
                        call.port.get(),
                        call.timeout_ms.unwrap_or(0.0)
                    )),
                ],
            ));
        }
        for access in &runnable.parameter_accesses {
            rows.push(target_row(
                RowTarget::ParameterAccess(runnable.id, access.id),
                vec![
                    Cell::new("ParameterAccess"),
                    Cell::new(component_name(runnable.component)),
                    Cell::new(access.name.clone()),
                    Cell::new(format!(
                        "{} · {}",
                        access.kind.label(),
                        access.data_element.as_deref().unwrap_or("—")
                    )),
                    Cell::muted(format!("port #{}", access.port.get())),
                ],
            ));
        }
    }
    for memory in &behavior.per_instance_memories {
        rows.push(target_row(
            RowTarget::PerInstanceMemory(memory.id),
            vec![
                Cell::new("PerInstanceMemory"),
                Cell::new(component_name(memory.component)),
                Cell::new(memory.name.clone()),
                Cell::muted(format!(
                    "{} · init {}",
                    memory
                        .ty
                        .as_ref()
                        .map(|ty| dictionary.type_ref_label(ty))
                        .unwrap_or_else(|| "—".into()),
                    memory.init_value.as_deref().unwrap_or("—")
                )),
                Cell::muted(memory.description.clone().unwrap_or_default()),
            ],
        ));
    }
    for variable in &behavior.inter_runnable_variables {
        rows.push(target_row(
            RowTarget::InterRunnableVariable(variable.id),
            vec![
                Cell::new("InterRunnableVariable"),
                Cell::new(component_name(variable.component)),
                Cell::new(variable.name.clone()),
                Cell::muted(format!(
                    "{} · {} · init {}",
                    if variable.explicit {
                        "Explicit"
                    } else {
                        "Implicit"
                    },
                    variable
                        .ty
                        .as_ref()
                        .map(|ty| dictionary.type_ref_label(ty))
                        .unwrap_or_else(|| "—".into()),
                    variable.init_value.as_deref().unwrap_or("—")
                )),
                Cell::muted(variable.description.clone().unwrap_or_default()),
            ],
        ));
    }
    for need in &behavior.bsw_service_needs {
        rows.push(target_row(
            RowTarget::BswServiceNeed(need.id),
            vec![
                Cell::new("BswServiceNeed"),
                Cell::new(component_name(need.component)),
                Cell::new(need.name.clone()),
                Cell::new(need.service.clone()),
                Cell::muted("SWC-SERVICE-DEPENDENCY"),
            ],
        ));
    }
    TableData {
        columns: vec![
            column("类别", 18),
            column("所属", 20),
            column("名称", 26),
            column("详情", 38),
            column("引用 / 说明", 36),
        ],
        rows,
    }
}

fn system_trace(project: &Project) -> TableData {
    let rows = crate::model::system_trace::cross_layer_trace(project)
        .into_iter()
        .map(|trace| {
            let comm = [
                trace.network.clone().unwrap_or_else(|| "—".into()),
                trace.frame.clone().unwrap_or_else(|| "—".into()),
                trace.pdu.clone().unwrap_or_else(|| "—".into()),
            ]
            .join(" / ");
            let software = match (&trace.port_name, &trace.interface_name, &trace.element_name) {
                (Some(port), Some(interface), Some(element)) => {
                    format!("{port} : {interface}.{element}")
                }
                _ => "—".into(),
            };
            let instance = match (
                &trace.component_name,
                &trace.prototype_name,
                &trace.runnable_name,
            ) {
                (Some(component), Some(prototype), Some(runnable)) => {
                    format!("{component} ({prototype}) → {runnable}")
                }
                (Some(component), None, Some(runnable)) => format!("{component} → {runnable}"),
                (Some(component), Some(prototype), None) => format!("{component} ({prototype})"),
                _ => "—".into(),
            };
            let tone = if trace.status == "Mapped" {
                Tone::Success
            } else {
                Tone::Warning
            };
            row(
                trace.signal,
                vec![
                    Cell::new(trace.status).tone(tone),
                    Cell::new(
                        trace
                            .system_signal_name
                            .clone()
                            .unwrap_or_else(|| "—".into()),
                    ),
                    Cell::muted(comm),
                    Cell::new(trace.mapping_name.clone().unwrap_or_else(|| "—".into())),
                    Cell::muted(software),
                    Cell::muted(instance),
                    Cell::muted(trace.simulink_element.clone().unwrap_or_else(|| "—".into())),
                    Cell::muted(if trace.ecus.is_empty() {
                        "—".into()
                    } else {
                        trace.ecus.join(", ")
                    }),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("状态", 10),
            column("SystemSignal", 18),
            column("网络 / 帧 / PDU", 28),
            column("系统映射", 24),
            column("端口 : 接口.元素", 34),
            column("实例 / 行为", 36),
            column("Simulink", 26),
            column("ECU", 20),
        ],
        rows,
    }
}

fn compositions(project: &Project) -> TableData {
    let software = &project.domains.software;
    let mut rows = vec![];
    for composition in &software.compositions {
        let prototypes = composition
            .prototypes
            .iter()
            .map(|prototype| {
                let ty = match prototype.ty {
                    crate::model::software::SwComponentTypeRef::Component(id) => software
                        .component(id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                    crate::model::software::SwComponentTypeRef::Composition(id) => software
                        .composition(id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.get())),
                };
                format!("{}: {}", prototype.name, ty)
            })
            .collect::<Vec<_>>()
            .join("; ");
        rows.push(target_row(
            RowTarget::Composition(composition.id),
            vec![
                Cell::new("组合").tone(Tone::Accent),
                Cell::new(composition.name.clone()),
                Cell::muted(composition.package.clone()),
                Cell::muted(format!("{} 原型", composition.prototypes.len())),
                Cell::new(prototypes),
            ],
        ));
        for prototype in &composition.prototypes {
            let ty = match prototype.ty {
                crate::model::software::SwComponentTypeRef::Component(id) => software
                    .component(id)
                    .map(|item| item.name.clone())
                    .unwrap_or_else(|| format!("#{}", id.get())),
                crate::model::software::SwComponentTypeRef::Composition(id) => software
                    .composition(id)
                    .map(|item| item.name.clone())
                    .unwrap_or_else(|| format!("#{}", id.get())),
            };
            rows.push(target_row(
                RowTarget::Prototype(composition.id, prototype.id),
                vec![
                    Cell::new("原型"),
                    Cell::new(prototype.name.clone()),
                    Cell::muted(composition.name.clone()),
                    Cell::new(ty),
                    Cell::muted(format!("id {}", prototype.id.get())),
                ],
            ));
        }
        for connector in &composition.connectors {
            let (kind, detail) = match connector {
                crate::model::software::SwConnector::Assembly {
                    provider,
                    requester,
                    ..
                } => (
                    "Assembly",
                    format!(
                        "{} -> {} ({} / {})",
                        endpoint_label(project, composition.id, provider),
                        endpoint_label(project, composition.id, requester),
                        provider.port.get(),
                        requester.port.get()
                    ),
                ),
                crate::model::software::SwConnector::Delegation {
                    outer_port, inner, ..
                } => (
                    "Delegation",
                    format!(
                        "outer {} -> {}",
                        software
                            .port(*outer_port)
                            .map(|port| port.name.clone())
                            .unwrap_or_else(|| format!("#{}", outer_port.get())),
                        endpoint_label(project, composition.id, inner)
                    ),
                ),
            };
            rows.push(target_row(
                RowTarget::Connector(composition.id, connector.id()),
                vec![
                    Cell::new("连接器").tone(Tone::Success),
                    Cell::new(connector.name().to_string()),
                    Cell::muted(composition.name.clone()),
                    Cell::new(kind),
                    Cell::muted(detail),
                ],
            ));
        }
    }
    TableData {
        columns: vec![
            column("类别", 10),
            column("名称", 26),
            column("所属", 24),
            column("类型 / 计数", 16),
            column("原型 / 连接", 60),
        ],
        rows,
    }
}

fn endpoint_label(
    project: &Project,
    composition: crate::model::SwCompositionId,
    endpoint: &crate::model::software::PortEndpoint,
) -> String {
    let prototype = project
        .domains
        .software
        .composition(composition)
        .and_then(|item| item.prototype(endpoint.prototype))
        .map(|item| item.name.clone())
        .unwrap_or_else(|| format!("#{}", endpoint.prototype.get()));
    let port = project
        .domains
        .software
        .port(endpoint.port)
        .map(|item| item.name.clone())
        .unwrap_or_else(|| format!("#{}", endpoint.port.get()));
    format!("{prototype}.{port}")
}

fn system_mappings(project: &Project) -> TableData {
    let software = &project.domains.software;
    let comm = &project.comm;
    let dictionary = &project.domains.dictionary;
    let mut rows = vec![];
    for deployment in &software.deployments {
        let target = match deployment.target {
            crate::model::software::SwcDeploymentTarget::Component { component } => software
                .component(component)
                .map(|item| item.name.clone())
                .unwrap_or_else(|| format!("component #{}", component.get())),
            crate::model::software::SwcDeploymentTarget::Composition { composition } => software
                .composition(composition)
                .map(|item| item.name.clone())
                .unwrap_or_else(|| format!("composition #{}", composition.get())),
            crate::model::software::SwcDeploymentTarget::Prototype { prototype } => software
                .prototype(prototype)
                .map(|(composition, prototype)| format!("{}.{}", composition.name, prototype.name))
                .unwrap_or_else(|| format!("prototype #{}", prototype.get())),
        };
        let ecu = comm
            .ecu(deployment.ecu)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| format!("#{}", deployment.ecu.get()));
        rows.push(target_row(
            RowTarget::Deployment(deployment.id),
            vec![
                Cell::new("部署").tone(Tone::Accent),
                Cell::new(deployment.name.clone()),
                Cell::new(target),
                Cell::new(ecu),
                Cell::muted(format!("ECU #{}", deployment.ecu.get())),
            ],
        ));
    }
    for mapping in &project.domains.mapping.mappings {
        let signal = comm
            .system_signal(mapping.signal)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| format!("#{}", mapping.signal.get()));
        let port = mapping
            .port
            .and_then(|id| software.port(id))
            .map(|port| port.name.clone())
            .unwrap_or_else(|| "—".into());
        let element = mapping
            .data_element
            .and_then(|id| {
                dictionary
                    .interfaces
                    .iter()
                    .flat_map(|interface| interface.elements.iter())
                    .find(|element| element.id == id)
                    .map(|element| element.name.clone())
            })
            .unwrap_or_else(|| "—".into());
        let context = match (mapping.composition, mapping.prototype) {
            (Some(composition), Some(prototype)) => {
                let comp = software
                    .composition(composition)
                    .map(|item| item.name.clone())
                    .unwrap_or_else(|| format!("#{}", composition.get()));
                let proto = software
                    .prototype(prototype)
                    .map(|(_, item)| item.name.clone())
                    .unwrap_or_else(|| format!("#{}", prototype.get()));
                format!("{comp}.{proto}")
            }
            _ => "—".into(),
        };
        let mut detail = format!(
            "{} -> {}.{}",
            signal,
            context,
            if port == "—" { "—" } else { port.as_str() }
        );
        if let Some(simulink) = &mapping.simulink_element {
            detail.push_str(" · Simulink ");
            detail.push_str(simulink);
        }
        rows.push(target_row(
            RowTarget::Mapping(mapping.id),
            vec![
                Cell::new("映射").tone(Tone::Success),
                Cell::new(mapping.name.clone()),
                Cell::new(if element == "—" {
                    "—".into()
                } else {
                    format!("{} ({})", element, signal)
                }),
                Cell::new(context),
                Cell::muted(detail),
            ],
        ));
    }
    TableData {
        columns: vec![
            column("类别", 10),
            column("名称", 28),
            column("目标 / 数据元素", 28),
            column("ECU / 实例", 26),
            column("信号 / 端口 / Simulink", 60),
        ],
        rows,
    }
}

pub fn integration(project: &Project, report: &BridgeReport) -> TableData {
    let domains = &project.domains;
    let mut rows = vec![];
    let headline = if report.headline.trim().is_empty() {
        "尚未探测 MATLAB；在命令面板运行「MATLAB Bridge：探测环境」或「MATLAB Bridge：读取模型」。"
    } else {
        report.headline.as_str()
    };
    rows.push(row(None, vec![Cell::new("状态"), Cell::new(headline)]));
    let runnables = domains.behavior.runnables.len();
    let events: usize = domains
        .behavior
        .runnables
        .iter()
        .map(|runnable| runnable.events.len())
        .sum();
    let accesses: usize = domains
        .behavior
        .runnables
        .iter()
        .map(|runnable| runnable.data_accesses.len())
        .sum();
    rows.push(row(
        None,
        vec![
            Cell::new("设计 SWC"),
            Cell::muted(format!(
                "{} 组件 · {} 端口 · {} Runnable · {} Event · {} DataAccess",
                domains.software.components.len(),
                domains.software.ports.len(),
                runnables,
                events,
                accesses
            )),
        ],
    ));
    for (label, value) in &report.rows {
        rows.push(row(
            None,
            vec![Cell::new(label.clone()), Cell::new(value.clone())],
        ));
    }
    rows.push(row(
        None,
        vec![
            Cell::new("CLI / JSON"),
            Cell::muted(
                "roxy-arxml --matlab-probe | --matlab-import | --matlab-read | --matlab-preview | --matlab-apply",
            ),
        ],
    ));
    TableData {
        columns: vec![column("项目", 22), column("报告", 90)],
        rows,
    }
}

fn dictionary_types(project: &Project) -> TableData {
    let dictionary = &project.domains.dictionary;
    let rows = dictionary
        .data_types
        .iter()
        .map(|data_type| {
            let key = Key::new(Kind::DictionaryType, data_type.id.get());
            let detail = match data_type.category {
                crate::model::dictionary::DataTypeCategory::FixedArray => format!(
                    "{} × {}",
                    data_type
                        .element_type
                        .as_ref()
                        .map(|reference| dictionary.type_ref_label(reference))
                        .unwrap_or_else(|| "—".into()),
                    data_type.length.unwrap_or(0)
                ),
                crate::model::dictionary::DataTypeCategory::Record => {
                    format!("{} 字段", data_type.fields.len())
                }
                crate::model::dictionary::DataTypeCategory::Enumeration => {
                    format!("{} 枚举值", data_type.enum_values.len())
                }
                crate::model::dictionary::DataTypeCategory::FixedPoint => format!(
                    "factor {} / offset {}",
                    data_type.factor.unwrap_or(1.0),
                    data_type.offset.unwrap_or(0.0)
                ),
                crate::model::dictionary::DataTypeCategory::Primitive => {
                    data_type.base_type.clone()
                }
            };
            let owner = match data_type.metadata.ownership.kind {
                crate::model::ownership::OwnershipKind::Manual => "手动",
                crate::model::ownership::OwnershipKind::Generated => "生成",
                crate::model::ownership::OwnershipKind::Imported => "导入",
                crate::model::ownership::OwnershipKind::ExternalSync => "外部同步",
            };
            row(
                Some(key),
                vec![
                    Cell::new(data_type.name.clone()),
                    Cell::new(data_type.role.label()),
                    Cell::new(data_type.category.label()),
                    Cell::muted(detail),
                    Cell::muted(data_type.package.clone()),
                    Cell::muted(owner),
                    description_cell(project, key),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 24),
            column("角色", 8),
            column("类别", 14),
            column("定义", 28),
            column("包", 26),
            column("所有权", 8),
            column("描述", 32),
        ],
        rows,
    }
}

fn dictionary_interfaces(project: &Project) -> TableData {
    let dictionary = &project.domains.dictionary;
    let rows = dictionary
        .interfaces
        .iter()
        .map(|interface| {
            let key = Key::new(Kind::DictionaryInterface, interface.id.get());
            let members: Vec<String> = if matches!(
                interface.kind,
                crate::model::dictionary::DictionaryInterfaceKind::SenderReceiver
                    | crate::model::dictionary::DictionaryInterfaceKind::Parameter
            ) {
                interface
                    .elements
                    .iter()
                    .map(|element| {
                        format!(
                            "{}: {}",
                            element.name,
                            element
                                .ty
                                .as_ref()
                                .map(|reference| dictionary.type_ref_label(reference))
                                .unwrap_or_else(|| "—".into())
                        )
                    })
                    .collect()
            } else {
                interface
                    .operations
                    .iter()
                    .map(|operation| {
                        let args = operation
                            .arguments
                            .iter()
                            .map(|arg| {
                                format!(
                                    "{}:{}:{}",
                                    arg.name,
                                    arg.direction.label(),
                                    arg.ty
                                        .as_ref()
                                        .map(|reference| dictionary.type_ref_label(reference))
                                        .unwrap_or_else(|| "—".into())
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("{}({args})", operation.name)
                    })
                    .collect()
            };
            row(
                Some(key),
                vec![
                    Cell::new(interface.name.clone()),
                    Cell::new(interface.kind.label()),
                    Cell::muted(interface.package.clone()),
                    Cell::muted(if members.is_empty() {
                        "—".into()
                    } else {
                        members.join("; ")
                    }),
                    description_cell(project, key),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 24),
            column("类别", 16),
            column("包", 26),
            column("成员", 48),
            column("描述", 32),
        ],
        rows,
    }
}

fn dictionary_units(project: &Project) -> TableData {
    let rows = project
        .domains
        .dictionary
        .units
        .iter()
        .map(|unit| {
            let key = Key::new(Kind::DictionaryUnit, unit.id.get());
            row(
                Some(key),
                vec![
                    Cell::new(unit.name.clone()),
                    Cell::new(unit.display_name.clone()),
                    Cell::new(fmt_num(unit.factor_si_to_unit)).right(),
                    Cell::new(fmt_num(unit.offset_si_to_unit)).right(),
                    description_cell(project, key),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("短名", 14),
            column("显示名", 16),
            right_column("SI→单位系数", 12),
            right_column("偏移", 10),
            column("描述", 32),
        ],
        rows,
    }
}

fn software_components(project: &Project) -> TableData {
    let software = &project.domains.software;
    let rows = software
        .components
        .iter()
        .map(|component| {
            let key = Key::new(Kind::SoftwareComponent, component.id.get());
            row(
                Some(key),
                vec![
                    Cell::new(component.name.clone()),
                    Cell::new(component.kind.label()),
                    Cell::muted(component.package.clone()),
                    Cell::new(software.ports_of(component.id).len().to_string()).right(),
                    description_cell(project, key),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 24),
            column("类型", 16),
            column("包", 26),
            right_column("端口", 7),
            column("描述", 32),
        ],
        rows,
    }
}

fn software_ports(project: &Project) -> TableData {
    let software = &project.domains.software;
    let dictionary = &project.domains.dictionary;
    let rows = software
        .ports
        .iter()
        .map(|port| {
            let key = Key::new(Kind::SoftwarePort, port.id.get());
            let component = software
                .component(port.component().unwrap_or(crate::model::SwcComponentId(0)))
                .map(|component| component.name.clone())
                .unwrap_or_else(|| format!("#{}", port.owner.label()));
            let interface = port
                .interface
                .and_then(|id| dictionary.interface(id))
                .map(|interface| interface.name.clone())
                .unwrap_or_else(|| "—".into());
            row(
                Some(key),
                vec![
                    Cell::new(port.name.clone()),
                    Cell::muted(component),
                    Cell::new(port.direction.label()),
                    Cell::muted(interface),
                    Cell::new(if port.com_spec.is_queued {
                        "是"
                    } else {
                        "否"
                    }),
                    Cell::new(
                        port.com_spec
                            .init_value
                            .map(fmt_num)
                            .unwrap_or_else(|| "—".into()),
                    ),
                    description_cell(project, key),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 20),
            column("组件", 22),
            column("方向", 10),
            column("接口", 24),
            column("队列", 6),
            right_column("初始值", 10),
            column("描述", 30),
        ],
        rows,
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
            let key = Key::new(Kind::Network, network.id.get());
            row(
                Some(key),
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
                    description_cell(project, key),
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
            column("描述", 32),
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
            let key = Key::new(Kind::Ecu, ecu.id.get());
            row(
                Some(key),
                vec![
                    Cell::new(ecu.name.clone()),
                    Cell::muted(network_names),
                    Cell::muted(ecu.ethernet_mac.clone().unwrap_or_else(|| "—".into())),
                    description_cell(project, key),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("名称", 22),
            column("网络", 34),
            column("以太网 MAC", 22),
            column("描述", 32),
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
                ),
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
                    Cell::new(text).tone(if flexray || ethernet {
                        Tone::Muted
                    } else {
                        Tone::Default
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
            let key = Key::new(Kind::Frame, frame.id.get());
            cells.push(description_cell(project, key));
            row(Some(key), cells)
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
            column("描述", 32),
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
            let key = Key::new(Kind::Pdu, pdu.id.get());
            row(
                Some(key),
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
                    description_cell(project, key),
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
            column("描述", 32),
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
            let key = Key::new(Kind::Signal, signal.id.get());
            row(
                Some(key),
                vec![
                    {
                        let mut cell = Cell::new(signal.name.clone());
                        if let Some(system) = &system_signal {
                            cell = cell.detail(system.clone());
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
                    )),
                    Cell::new(signal.unit.clone().unwrap_or_else(|| "—".into())),
                    Cell::new(base_type),
                    description_cell(project, key),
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
            column("描述", 32),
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
            let key = Key::new(Kind::SignalGroup, group.id.get());
            row(
                Some(key),
                vec![
                    Cell::new(group.name.clone()),
                    Cell::muted(if member_names.is_empty() {
                        "—".into()
                    } else {
                        member_names.join(", ")
                    }),
                    description_cell(project, key),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![column("名称", 24), column("成员", 64), column("描述", 40)],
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
            let key = Key::new(Kind::Interface, interface.id.get());
            row(
                Some(key),
                vec![
                    Cell::new(interface.name.clone()),
                    Cell::new(interface.package.clone()),
                    Cell::new(interface.elements.len().to_string()).right(),
                    Cell::new(label_for_issue(issue)).tone(issue),
                    Cell::muted(interface.source.clone()),
                    description_cell(project, key),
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
            column("描述", 32),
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
            let key = Key::new(Kind::DataElement, element.id.get());
            row(
                Some(key),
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
                    description_cell(project, key),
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
            column("描述", 32),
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
            let key = Key::new(Kind::DataType, data_type.id.get());
            row(
                Some(key),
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
                    description_cell(project, key),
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
            column("描述", 32),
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
    for ecu in &plan.ecus {
        let mut ports = vec![];
        for port in &ecu.sent {
            ports.push(format!(
                "TX {} ({}){}",
                port.name,
                port.elements.join(", "),
                if port.exported { "" } else { " [未导出]" }
            ));
        }
        for port in &ecu.received {
            ports.push(format!(
                "RX {} ({}){}",
                port.name,
                port.elements.join(", "),
                if port.exported { "" } else { " [未导出]" }
            ));
        }
        for port in &ecu.provided_services {
            ports.push(format!(
                "Server {} {}/{}",
                port.name, port.service_id, port.instance_id
            ));
        }
        for port in &ecu.required_services {
            ports.push(format!(
                "Client {} {}/{}",
                port.name, port.service_id, port.instance_id
            ));
        }
        for missing in &ecu.missing {
            ports.push(format!("缺失 {}：{}", missing.name, missing.reason));
        }
        rows.push(row(
            Some(ecu.key),
            vec![
                Cell::new("ECU 端口").tone(Tone::Accent),
                Cell::new(ecu.name.clone()),
                Cell::muted(if ports.is_empty() {
                    "—".into()
                } else {
                    ports.join("; ")
                }),
            ],
        ));
    }
    for service in &plan.services {
        rows.push(row(
            None,
            vec![
                Cell::new("SOME/IP 服务").tone(Tone::Accent),
                Cell::new(service.name.clone()),
                Cell::muted(format!(
                    "{}#{} v{}.{} · 事件组 {} / 事件 {} / 字段 {} / 方法 {} / 参数 {} / 消费方 {}{}",
                    service.service_id,
                    service.instance_id,
                    service.major_version,
                    service.minor_version,
                    service.event_groups,
                    service.events,
                    service.fields,
                    service.methods,
                    service.arguments,
                    service.consumers,
                    if service.exported {
                        ""
                    } else {
                        " · 未导出操作"
                    }
                )),
            ],
        ));
    }
    for route in &plan.gateway_routes {
        rows.push(row(
            None,
            vec![
                Cell::new("网关").tone(Tone::Accent),
                Cell::new(format!("{} → {}", route.gateway, route.target_pdu)),
                Cell::muted(format!(
                    "{}:{} → {}:{} · 信号映射 {}",
                    route.source_network,
                    route.source_pdu,
                    route.target_network,
                    route.target_pdu,
                    route.signal_mappings
                )),
            ],
        ));
    }
    for mux in &plan.multiplexed {
        let mut variants = vec![];
        for variant in &mux.dynamic {
            variants.push(format!(
                "m{}{}: {}",
                variant.code,
                if variant.initial { "·初始" } else { "" },
                variant
                    .signals
                    .iter()
                    .map(|signal| format!(
                        "{}{}",
                        signal.name,
                        if signal.exported { "" } else { "(未导出)" }
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !mux.static_signals.is_empty() {
            variants.push(format!(
                "静态: {}",
                mux.static_signals
                    .iter()
                    .map(|signal| signal.name.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        rows.push(row(
            Some(mux.pdu),
            vec![
                Cell::new("多路复用").tone(Tone::Accent),
                Cell::new(mux.name.clone()),
                Cell::muted(format!(
                    "{}{}",
                    mux.selector
                        .as_ref()
                        .map(|signal| format!("选择器 {} · ", signal.name))
                        .unwrap_or_default(),
                    variants.join("; ")
                )),
            ],
        ));
    }
    if let Some(baseline) = &project.mapping_baseline {
        let diff = baseline.diff(project);
        rows.push(row(
            None,
            vec![
                Cell::new("基线").tone(Tone::Accent),
                Cell::new(format!("基线 {}", diff.stamp)),
                Cell::muted(format!(
                    "{} 接口一致 · {} 已更改 · {} 新增 · {} 移除 · {} 服务变更 · {} ECU 端口变更 · {} 矩阵变更",
                    diff.unchanged,
                    diff.changed,
                    diff.added,
                    diff.removed,
                    diff.services_changed + diff.services_added + diff.services_removed,
                    diff.ports_changed,
                    diff.matrix_changed
                )),
            ],
        ));
        for entry in diff
            .entries
            .iter()
            .filter(|entry| format!("{:?}", entry.status) != "Unchanged")
            .take(60)
        {
            rows.push(row(
                entry.key,
                vec![
                    Cell::new("基线变更").tone(Tone::Warning),
                    Cell::new(entry.name.clone()),
                    Cell::muted(format!(
                        "{} · {} · {}",
                        entry.kind,
                        format!("{:?}", entry.status),
                        entry.changes.join("; ")
                    )),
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
            rows.push(target_row(
                RowTarget::RuleOption {
                    section: section.to_string(),
                    option: option.name.clone(),
                },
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
    rows.push(row(
        Some(Key::new(Kind::Rule, 0u32)),
        vec![
            Cell::new("基础"),
            Cell::new("按信号位宽"),
            Cell::muted(if rules.preserve_signal_width {
                "是"
            } else {
                "否"
            }),
            Cell::muted("生成与信号精确等宽的自定义 SW-BASE-TYPE"),
        ],
    ));
    rows.push(row(
        Some(Key::new(Kind::Rule, 0u32)),
        vec![
            Cell::new("基础"),
            Cell::new("数据类型共享"),
            Cell::muted(match rules.data_type_sharing {
                crate::model::DataTypeSharing::PerElement => "每元素独立",
                crate::model::DataTypeSharing::PerEncoding => "按相同编码共享",
            }),
            Cell::muted("生成时每个元素拥有类型，或共享相同编码类型"),
        ],
    ));
    TableData {
        columns: vec![
            column("分组", 18),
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
        ("Ctrl+O", "打开 .raproj 工程文件"),
        ("Ctrl+S", "保存工程文件"),
        ("Ctrl+E", "导出接口 ARXML"),
        ("Ctrl+Shift+E", "导出矩阵 ARXML"),
        ("Ctrl+T", "切换 Roxy / Orange / Dark 主题"),
        ("Ctrl+Z / Ctrl+Y", "撤销 / 重做"),
        ("Ctrl+G", "生成接口模型"),
        ("Ctrl+R", "校验生成模型"),
        (
            "Tab / Shift+Tab",
            "在页面、筛选、表格、报告与属性之间切换焦点",
        ),
        ("Enter", "在表格中打开/编辑选中对象"),
        (
            "Insert",
            "在当前页面新建对象（矩阵对象 / 目录 / SoAd / 服务 / 网关）",
        ),
        ("Delete", "删除当前选中的可删除对象（确认后可撤销）"),
        ("F2", "重命名选中的矩阵对象"),
        ("Ctrl+D", "编辑选中对象的 AUTOSAR DESC 说明"),
        ("右键", "在表格行上打开上下文菜单"),
        (
            "分隔条",
            "拖动调整页面栏 / 属性栏 / 报告栏大小；双击重置；Ctrl+0 重置全部",
        ),
        ("Ctrl+1 / 2 / 3", "折叠或展开页面栏 / 属性栏 / 报告栏"),
        (
            "表头排序",
            "点击列标题切换升序 / 降序 / 取消排序（恢复原始顺序）",
        ),
        (
            "悬停表格单元格",
            "仅当文本被截断或单元格含有未显示的详情时弹出 tooltip",
        ),
        (
            "模态表单",
            "Tab/Shift+Tab 切换字段 · Enter 打开下拉/确认 · Ctrl+Enter 保存 · Esc 取消",
        ),
        (
            "下拉/多选",
            "Up/Down 移动 · 输入筛选 · Enter 确认/勾选 · Space 勾选 · Esc 关闭",
        ),
        (
            "供应商比较",
            "Space 选择/取消 · A 全选 · Enter 应用所选 · N 添加全部新对象 · C 导出 CSV",
        ),
        (
            "类型页 Enter",
            "确认全部需复核的数据类型；右键可清除人工确认",
        ),
        ("单位右键", "合并到其他单位（更新所有引用并删除当前单位）"),
        (
            "属性引用链接",
            "右侧属性面板中被引用对象显示为青色下划线链接，点击跳转并选中目标",
        ),
        (
            "属性栏滚动",
            "属性内容超出时显示滚动条，可用滚轮或拖动滚动条上下滚动",
        ),
        ("Esc", "关闭最上层浮层 / 退出时确认保存"),
        ("拖放文件", "把 ARXML / DBC 拖入窗口并导入矩阵"),
        (
            "Ctrl+K",
            "命令面板同时搜索命令、页面与全部矩阵/生成模型对象",
        ),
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

fn ethernet(project: &Project) -> TableData {
    let comm = &project.comm;
    let ecu_name = |id: Option<crate::model::EcuId>| {
        id.and_then(|id| comm.ecu(id))
            .map(|ecu| ecu.name.clone())
            .unwrap_or_else(|| "—".into())
    };
    let network_name = |id: Option<crate::model::NetworkId>| {
        id.and_then(|id| comm.network(id))
            .map(|network| network.name.clone())
            .unwrap_or_else(|| "—".into())
    };
    let mut rows = vec![];
    for socket in &comm.socket_addresses {
        let address = match &socket.ip_address {
            Some(ip) => {
                let mut value = ip.clone();
                if let Some(mask) = &socket.network_mask {
                    value.push_str(&format!(" / {mask}"));
                }
                value
            }
            None => "—".into(),
        };
        let mut services = String::new();
        for service in &socket.provided_services {
            if !services.is_empty() {
                services.push_str(", ");
            }
            services.push_str("P ");
            services.push_str(service);
        }
        for service in &socket.consumed_services {
            if !services.is_empty() {
                services.push_str(", ");
            }
            services.push_str("C ");
            services.push_str(service);
        }
        let endpoint = socket.endpoint.clone().unwrap_or_default();
        rows.push(target_row(
            RowTarget::Socket(socket.id.get()),
            vec![
                Cell::new("SocketAddress").tone(Tone::Accent),
                Cell::new(socket.name.clone()),
                Cell::muted(ecu_name(socket.ecu)),
                Cell::muted(format!(
                    "{}{}",
                    network_name(socket.network),
                    socket
                        .vlan_id
                        .map(|vlan| format!(" · VLAN {vlan}"))
                        .unwrap_or_default()
                )),
                Cell::new(address).detail(if endpoint.is_empty() {
                    String::new()
                } else {
                    endpoint
                }),
                Cell::new(format!(
                    "{}{}",
                    socket.transport,
                    socket
                        .port
                        .map(|port| format!(":{port}"))
                        .unwrap_or_default()
                )),
                Cell::muted(if services.is_empty() {
                    "—".into()
                } else {
                    services
                }),
            ],
        ));
    }
    for bundle in &comm.soad_bundles {
        let client = bundle
            .client
            .and_then(|id| comm.socket_addresses.iter().find(|socket| socket.id == id))
            .map(|socket| socket.name.clone())
            .unwrap_or_else(|| "—".into());
        let server = bundle
            .server
            .and_then(|id| comm.socket_addresses.iter().find(|socket| socket.id == id))
            .map(|socket| socket.name.clone())
            .unwrap_or_else(|| "—".into());
        let routes = bundle
            .pdus
            .iter()
            .map(|route| {
                let pdu = comm
                    .pdu(route.pdu)
                    .map(|pdu| pdu.name.clone())
                    .unwrap_or_else(|| format!("PDU {}", route.pdu.get()));
                let mut text = pdu;
                if let Some(header_id) = route.header_id {
                    text.push_str(&format!(" · 报头 {header_id}"));
                }
                if !route.routing_groups.is_empty() {
                    text.push_str(&format!(" · {}", route.routing_groups.join(", ")));
                }
                text
            })
            .collect::<Vec<_>>();
        rows.push(target_row(
            RowTarget::Bundle(bundle.id.get()),
            vec![
                Cell::new("SoAd Bundle").tone(Tone::Accent),
                Cell::new(bundle.name.clone()),
                Cell::muted(format!("{client} → {server}")),
                Cell::muted(format!(
                    "{}{}",
                    network_name(bundle.network),
                    bundle
                        .vlan_id
                        .map(|vlan| format!(" · VLAN {vlan}"))
                        .unwrap_or_default()
                )),
                Cell::muted(if routes.is_empty() {
                    "—".into()
                } else {
                    routes.join("; ")
                }),
                Cell::muted(bundle.pdus.len().to_string()),
                Cell::muted(""),
            ],
        ));
    }
    let mut groups: BTreeMap<String, (usize, BTreeSet<String>)> = BTreeMap::new();
    for bundle in &comm.soad_bundles {
        for route in &bundle.pdus {
            for reference in &route.routing_groups {
                let name = reference
                    .split('/')
                    .filter(|part| !part.is_empty())
                    .next_back()
                    .unwrap_or(reference)
                    .to_string();
                let entry = groups.entry(name).or_default();
                entry.0 += 1;
                entry.1.insert(reference.clone());
            }
        }
    }
    for (name, (routes, references)) in groups {
        rows.push(target_row(
            RowTarget::RoutingGroup(name.clone()),
            vec![
                Cell::new("RoutingGroup").tone(Tone::Accent),
                Cell::new(name),
                Cell::muted(format!("{routes} 条路由引用")),
                Cell::muted(""),
                Cell::muted(references.into_iter().collect::<Vec<_>>().join(", ")),
                Cell::muted(""),
                Cell::muted(""),
            ],
        ));
    }
    if rows.is_empty() {
        rows.push(row(
            None,
            vec![
                Cell::new("空").tone(Tone::Muted),
                Cell::new("没有 SocketAddress 或 SoAd 连接束"),
                Cell::muted(""),
                Cell::muted(""),
                Cell::muted(""),
                Cell::muted(""),
                Cell::muted(""),
            ],
        ));
    }
    TableData {
        columns: vec![
            column("类型", 14),
            column("名称", 24),
            column("ECU / 端", 22),
            column("网络 / VLAN", 20),
            column("IPv4 / 路由", 34),
            column("传输 / 数量", 14),
            column("服务 / 引用", 44),
        ],
        rows,
    }
}

fn someip(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .someip_services
        .iter()
        .map(|service| {
            let provider = service
                .provider
                .and_then(|id| comm.ecu(id))
                .map(|ecu| ecu.name.clone())
                .unwrap_or_else(|| "—".into());
            let network = service
                .network
                .and_then(|id| comm.network(id))
                .map(|network| network.name.clone())
                .unwrap_or_else(|| "—".into());
            let events: usize = service
                .event_groups
                .iter()
                .map(|group| group.events.len())
                .sum();
            let methods = service.methods.len();
            let arguments: usize = service
                .methods
                .iter()
                .map(|method| method.arguments.len())
                .sum();
            let consumers = service
                .consumers
                .iter()
                .map(|consumer| {
                    let ecu = comm
                        .ecu(consumer.ecu)
                        .map(|ecu| ecu.name.clone())
                        .unwrap_or_else(|| format!("ECU {}", consumer.ecu.get()));
                    let socket = consumer
                        .socket
                        .and_then(|id| comm.socket_addresses.iter().find(|item| item.id == id))
                        .map(|socket| format!(" · {}", socket.name))
                        .unwrap_or_default();
                    format!("{ecu}{socket}")
                })
                .collect::<Vec<_>>();
            target_row(
                RowTarget::SomeIp(service.id.get()),
                vec![
                    Cell::new(service.name.clone()),
                    Cell::new(format!(
                        "0x{:04X} · #{} · v{}.{}",
                        service.service_id,
                        service.instance_id,
                        service.major_version,
                        service.minor_version
                    )),
                    Cell::new(provider),
                    Cell::new(network),
                    Cell::muted(format!(
                        "事件组 {} / 事件 {events} / 字段 {}",
                        service.event_groups.len(),
                        service.fields.len()
                    )),
                    Cell::muted(format!("方法 {methods} / 参数 {arguments}")),
                    Cell::muted(if consumers.is_empty() {
                        "—".into()
                    } else {
                        consumers.join("; ")
                    }),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("服务", 24),
            column("ID / 实例 / 版本", 26),
            column("提供方", 18),
            column("网络", 14),
            column("契约", 30),
            column("方法", 16),
            column("消费方", 38),
        ],
        rows,
    }
}

fn root_pdu_id(comm: &Comm, pdu_id: crate::model::PduId) -> crate::model::PduId {
    let mut current = pdu_id;
    for _ in 0..comm.pdus.len() {
        let Some(pdu) = comm.pdu(current) else {
            break;
        };
        let parent = comm
            .pdu_container(pdu.id)
            .or_else(|| comm.multiplexed_parent(pdu.id))
            .or_else(|| comm.secured_parent(pdu.id));
        let Some(parent) = parent else {
            break;
        };
        current = parent;
    }
    current
}

fn cycle_on(
    comm: &Comm,
    pdu_id: crate::model::PduId,
    network: crate::model::NetworkId,
) -> Option<u32> {
    let root = root_pdu_id(comm, pdu_id);
    comm.frames
        .iter()
        .find(|frame| frame.network == network && comm.frame_pdu_id(frame.id) == Some(root))
        .and_then(|frame| frame.cycle_ms)
}

fn gateways(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .gateway_routes
        .iter()
        .map(|route| {
            let gateway = comm
                .ecu(route.gateway)
                .map(|ecu| ecu.name.clone())
                .unwrap_or_else(|| "—".into());
            let network_name = |id| {
                comm.network(id)
                    .map(|network| network.name.clone())
                    .unwrap_or_else(|| "—".into())
            };
            let pdu_name = |id| {
                comm.pdu(id)
                    .map(|pdu| pdu.name.clone())
                    .unwrap_or_else(|| "—".into())
            };
            let source_cycle = cycle_on(comm, route.source_pdu, route.source_network);
            let target_cycle = cycle_on(comm, route.target_pdu, route.target_network);
            let cycle = match (source_cycle, target_cycle) {
                (None, None) => "—".into(),
                (source, target) => format!(
                    "{} → {} ms",
                    source
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".into()),
                    target
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".into())
                ),
            };
            let mappings = route
                .signal_mappings
                .iter()
                .map(|mapping| {
                    let source = comm
                        .signal(mapping.source)
                        .map(|signal| signal.name.clone())
                        .unwrap_or_else(|| "—".into());
                    let target = comm
                        .signal(mapping.target)
                        .map(|signal| signal.name.clone())
                        .unwrap_or_else(|| "—".into());
                    format!(
                        "{source} → {target} (×{} +{})",
                        fmt_num(mapping.factor),
                        fmt_num(mapping.offset)
                    )
                })
                .collect::<Vec<_>>();
            target_row(
                RowTarget::Gateway(route.id.get()),
                vec![
                    Cell::new(gateway),
                    Cell::new(network_name(route.source_network)),
                    Cell::new(pdu_name(route.source_pdu)),
                    Cell::muted(cycle),
                    Cell::new(network_name(route.target_network)),
                    Cell::new(pdu_name(route.target_pdu)),
                    Cell::muted(if mappings.is_empty() {
                        "—".into()
                    } else {
                        mappings.join("; ")
                    }),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("网关", 18),
            column("源网络", 14),
            column("源 PDU", 20),
            column("周期", 14),
            column("目标网络", 14),
            column("目标 PDU", 20),
            column("信号映射", 54),
        ],
        rows,
    }
}

fn traffic_status_label(status: crate::model::TrafficStatus) -> (&'static str, Tone) {
    match status {
        crate::model::TrafficStatus::Ok => ("正常", Tone::Success),
        crate::model::TrafficStatus::High => ("偏高", Tone::Warning),
        crate::model::TrafficStatus::Over => ("超载", Tone::Danger),
        crate::model::TrafficStatus::Unknown => ("未知", Tone::Muted),
    }
}

fn fmt_opt(value: Option<f64>, suffix: &str) -> String {
    value
        .map(|value| format!("{}{suffix}", fmt_num(value)))
        .unwrap_or_else(|| "—".into())
}

fn traffic(project: &Project) -> TableData {
    let report = crate::model::plan_traffic(project);
    let mut rows = vec![];
    for network in report.networks {
        let (status, tone) = traffic_status_label(network.status);
        let network_key = Key::new(Kind::Network, network.key.id);
        rows.push(row(
            Some(network_key),
            vec![
                Cell::new(network.name.clone()),
                Cell::new("网络合计").tone(Tone::Accent),
                Cell::muted(format!(
                    "{} 帧 · {} 周期 / {} 事件",
                    network.frame_count, network.cyclic_frames, network.event_frames
                )),
                Cell::muted(format!("{} 条说明", network.notes.len()))
                    .title(network.notes.join(" · ")),
                Cell::new(status).tone(tone),
                Cell::new(fmt_num(network.payload_bytes_per_second)).right(),
                Cell::new(fmt_opt(network.utilization_percent, "%")).right(),
                Cell::new(fmt_opt(network.estimated_bus_load_percent, "%")).right(),
                description_cell(project, network_key),
            ],
        ));
        for frame in network.frames {
            rows.push(row(
                Some(frame.key),
                vec![
                    Cell::new(network.name.clone()),
                    Cell::new(frame.name.clone()),
                    Cell::muted(format!("{} B", frame.length)),
                    Cell::muted(
                        frame
                            .cycle_ms
                            .map(|cycle| format!("{cycle} ms"))
                            .unwrap_or_else(|| "事件".into()),
                    ),
                    Cell::muted(if frame.periodic {
                        format!("{:.2}", frame.frames_per_second)
                    } else {
                        "—".into()
                    }),
                    Cell::new(format!("{:.2}", frame.bytes_per_second)).right(),
                    Cell::new(fmt_opt(frame.share_percent, "%")).right(),
                    Cell::new(fmt_opt(frame.bus_share_percent, "%")).right(),
                    description_cell(project, frame.key),
                ],
            ));
        }
    }
    for gateway in report.gateways {
        rows.push(row(
            None,
            vec![
                Cell::new(gateway.name.clone()),
                Cell::new("网关转发").tone(Tone::Accent),
                Cell::muted(gateway.networks.join(" ↔ ")),
                Cell::muted(format!(
                    "发送 {} 帧 / 接收 {} 帧",
                    gateway.sent_frames, gateway.received_frames
                )),
                Cell::muted(""),
                Cell::muted(""),
                Cell::muted(""),
                Cell::muted(""),
            ],
        ));
    }
    if !report.notes.is_empty() {
        rows.push(row(
            None,
            vec![
                Cell::new("说明"),
                Cell::muted(report.notes.join(" · ")),
                Cell::muted(""),
                Cell::muted(""),
                Cell::muted(""),
                Cell::muted(""),
                Cell::muted(""),
                Cell::muted(""),
            ],
        ));
    }
    let columns = vec![
        column("网络", 14),
        column("对象", 22),
        column("长度 / 统计", 24),
        column("周期 / 说明", 20),
        column("状态 / 频率", 12),
        right_column("载荷 B/s", 12),
        right_column("份额 %", 10),
        right_column("总线负载 %", 11),
        column("描述", 32),
    ];
    for row in &mut rows {
        while row.cells.len() < columns.len() {
            row.cells.push(Cell::muted(""));
        }
    }
    TableData { columns, rows }
}

fn frame_layout_text(comm: &Comm, frame: &crate::model::Frame) -> String {
    let Some(pdu_id) = comm.frame_pdu_id(frame.id) else {
        return "—".into();
    };
    let mut signals: Vec<_> = comm
        .pdu_signal_ids(pdu_id)
        .into_iter()
        .filter_map(|id| comm.signal(id))
        .collect();
    signals.sort_by_key(|signal| {
        (
            comm.signal_start_bit(signal.id).unwrap_or(u32::MAX),
            signal.id,
        )
    });
    if signals.is_empty() {
        return format!(
            "{} · 无直接信号",
            comm.pdu(pdu_id)
                .map(|pdu| pdu.name.clone())
                .unwrap_or_else(|| "—".into())
        );
    }
    signals
        .into_iter()
        .map(|signal| {
            let start = comm.signal_start_bit(signal.id).unwrap_or(0);
            format!(
                "[{}..{}) {} ({}b {})",
                start,
                start + signal.length,
                signal.name,
                signal.length,
                comm.signal_byte_order(signal.id)
                    .map(|order| match order {
                        ByteOrder::MostSignificantFirst => "M",
                        ByteOrder::LeastSignificantFirst => "I",
                    })
                    .unwrap_or("?")
            )
        })
        .collect::<Vec<_>>()
        .join("  ")
}

fn visualization(project: &Project) -> TableData {
    let comm = &project.comm;
    let rows = comm
        .frames
        .iter()
        .map(|frame| {
            let network = comm.network(frame.network);
            let schedule = if let Some(schedule) = &frame.flexray {
                format!(
                    "FlexRay Slot {} · base {} · repetition {} · {}",
                    schedule.slot_id,
                    schedule.base_cycle,
                    schedule.cycle_repetition,
                    schedule.channel.label()
                )
            } else if frame.ethernet.is_some()
                || network.is_some_and(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
            {
                match frame.vlan_id {
                    Some(vlan) => format!("Ethernet · VLAN {vlan}"),
                    None => "Ethernet · untagged".into(),
                }
            } else {
                format!(
                    "CAN 0x{:X}{}{}",
                    frame.can_id,
                    if frame.extended { " 扩展" } else { "" },
                    if frame.can_fd { " · FD" } else { "" }
                )
            };
            let key = Key::new(Kind::Frame, frame.id.get());
            row(
                Some(key),
                vec![
                    Cell::new(frame.name.clone()),
                    Cell::muted(
                        network
                            .map(|network| network.name.clone())
                            .unwrap_or_else(|| "—".into()),
                    ),
                    Cell::new(schedule),
                    Cell::new(format!("{} B", frame.length)),
                    Cell::new(frame_layout_text(comm, frame)),
                    description_cell(project, key),
                ],
            )
        })
        .collect();
    TableData {
        columns: vec![
            column("帧", 22),
            column("网络", 14),
            column("地址 / 调度", 34),
            right_column("长度", 8),
            column("信号位布局", 110),
            column("描述", 32),
        ],
        rows,
    }
}

/// Tooltip text for a cell rendered in `width` columns, or `None` when the
/// visible cell already shows all of its information.
///
/// A tooltip appears only in two cases:
/// - the cell text is clipped by the column width, in which case the full
///   text (plus any extra detail) is shown;
/// - the cell carries hidden detail/title text that is not already visible in
///   the cell, in which case only that extra information is shown.
///
/// Duplicate title/detail values and values identical to the visible cell text
/// are ignored so a fully visible cell never gets a redundant tooltip.
pub fn cell_tooltip(cell: &Cell, width: u16) -> Option<String> {
    let displayed = format!(" {} ", cell.text);
    let clipped = text_width(&displayed) > width;
    let visible = cell.text.trim();
    let mut extras: Vec<String> = Vec::new();
    for value in [cell.title.as_deref(), cell.detail.as_deref()]
        .into_iter()
        .flatten()
    {
        let value = value.trim();
        if value.is_empty() || value == visible {
            continue;
        }
        // A title such as "name — source file" only needs to show the part
        // that is not already visible in the cell.
        let extra = [format!("{visible} — "), format!("{visible} · ")]
            .into_iter()
            .find_map(|prefix| value.strip_prefix(&prefix))
            .map(str::trim)
            .filter(|rest| !rest.is_empty())
            .unwrap_or(value);
        if !extras.iter().any(|existing| existing == extra) {
            extras.push(extra.to_string());
        }
    }
    if clipped {
        if visible.is_empty() {
            return (!extras.is_empty()).then(|| extras.join(" — "));
        }
        let mut text = visible.to_string();
        for extra in extras {
            if !text.contains(&extra) {
                text.push_str(" — ");
                text.push_str(&extra);
            }
        }
        Some(text)
    } else if extras.is_empty() {
        None
    } else {
        Some(extras.join(" — "))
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

/// Measured content width (including the one-cell render padding on each
/// side) for every column, used by `TableState` auto-fit and double-click
/// divider auto-fit.
pub fn content_widths(data: &TableData) -> Vec<u16> {
    let mut widths = vec![0u16; data.columns.len()];
    for row in &data.rows {
        for (index, cell) in row.cells.iter().enumerate() {
            let Some(slot) = widths.get_mut(index) else {
                break;
            };
            let width = text_width(&format!(" {} ", cell.text));
            *slot = (*slot).max(width);
        }
    }
    widths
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_widths_measure_padded_cell_text() {
        let data = TableData {
            columns: vec![column("名称", 20), column("描述", 20)],
            rows: vec![row(
                None,
                vec![Cell::new("短"), Cell::new("long description")],
            )],
        };
        let widths = content_widths(&data);
        assert_eq!(widths[0], text_width(" 短 "));
        assert_eq!(widths[1], text_width(" long description "));
    }

    #[test]
    fn desc_capable_pages_show_a_description_column() {
        let project = Project::default();
        for page in [
            Page::Networks,
            Page::Ecus,
            Page::Frames,
            Page::Pdus,
            Page::Signals,
            Page::Groups,
            Page::Interfaces,
            Page::Elements,
            Page::Types,
            Page::Traffic,
            Page::Visualization,
        ] {
            let table = build(&project, page);
            assert!(
                table.columns.iter().any(|col| col.label == "描述"),
                "{} page is missing the description column",
                page.title()
            );
        }
    }

    #[test]
    fn full_cells_do_not_get_redundant_tooltips() {
        assert_eq!(cell_tooltip(&Cell::new("EngineSpeed"), 20), None);
        let duplicate = Cell::new("EngineSpeed").title("EngineSpeed");
        assert_eq!(cell_tooltip(&duplicate, 20), None);
        let same_detail = Cell::new("EngineSpeed")
            .detail("EngineSpeed")
            .title("EngineSpeed");
        assert_eq!(cell_tooltip(&same_detail, 20), None);
    }

    #[test]
    fn clipped_cells_show_their_full_text() {
        let cell = Cell::new("VeryLongSignalNameThatDoesNotFit");
        assert_eq!(
            cell_tooltip(&cell, 10).as_deref(),
            Some("VeryLongSignalNameThatDoesNotFit")
        );
    }

    #[test]
    fn hidden_details_and_clipped_text_combine_without_duplicates() {
        let hidden = Cell::new("EngineA 等 2 个").title("EngineA, EngineB");
        assert_eq!(
            cell_tooltip(&hidden, 30).as_deref(),
            Some("EngineA, EngineB")
        );
        let project = Cell::new("Demo").title("Demo — samples/demo.arxml");
        assert_eq!(
            cell_tooltip(&project, 30).as_deref(),
            Some("samples/demo.arxml")
        );
        let clipped = Cell::new("VeryLongSignalName").detail("EngineSpeed");
        assert_eq!(
            cell_tooltip(&clipped, 10).as_deref(),
            Some("VeryLongSignalName — EngineSpeed")
        );
    }
}
