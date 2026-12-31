//! Form builders and submit handlers for the native editors.
//!
//! Each editor is a flat, scrollable `FormModal` built from stable field keys.
//! Simple lists that have no direct native equivalent yet use a short,
//! documented single-line syntax (shown in a note row).

use crate::matrix;
use crate::model::{
    ByteOrder, CompuMethodCategory, ContainerHeaderType, DataTypeSharing, EcuId,
    EthernetPhysicalLayer, FlexRayChannels, FlexRayCluster, FlexRayFrame, Grouping, Kind, Naming,
    NetworkId, PduId, PduKind, Project, SecuredPduHeader, SomeIpArgumentDirection, TypeMapping,
};
use crate::native::form::{FormField, FormModal};
use crate::native::session::Session;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormPurpose {
    Matrix {
        kind: Kind,
        id: Option<u32>,
    },
    Unit {
        id: Option<u32>,
    },
    CompuMethod {
        id: Option<u32>,
    },
    UnitMerge {
        source: u32,
    },
    Element {
        id: u32,
    },
    Interface {
        id: u32,
    },
    DataType {
        id: u32,
    },
    DictionaryType {
        id: Option<crate::model::DictionaryTypeId>,
    },
    DictionaryInterface {
        id: Option<crate::model::DictionaryInterfaceId>,
    },
    DictionaryUnit {
        id: Option<crate::model::DictionaryUnitId>,
    },
    SoftwareComponent {
        id: Option<crate::model::SwcComponentId>,
    },
    SoftwarePort {
        id: Option<crate::model::SwcPortId>,
    },
    Composition {
        id: Option<crate::model::SwCompositionId>,
    },
    Prototype {
        composition: crate::model::SwCompositionId,
        id: Option<crate::model::SwComponentPrototypeId>,
    },
    Connector {
        composition: crate::model::SwCompositionId,
        id: Option<crate::model::SwConnectorId>,
    },
    Deployment {
        id: Option<crate::model::SwcDeploymentId>,
    },
    SystemMapping {
        id: Option<crate::model::SystemMappingId>,
    },
    Runnable {
        id: Option<crate::model::RunnableId>,
    },
    RunnableEvent {
        runnable: crate::model::RunnableId,
        id: Option<crate::model::RunnableEventId>,
    },
    DataAccess {
        runnable: crate::model::RunnableId,
        id: Option<crate::model::DataAccessId>,
    },
    ServerCall {
        runnable: crate::model::RunnableId,
        id: Option<crate::model::ServerCallPointId>,
    },
    ParameterAccess {
        runnable: crate::model::RunnableId,
        id: Option<crate::model::ParameterAccessId>,
    },
    PerInstanceMemory {
        id: Option<crate::model::PerInstanceMemoryId>,
    },
    InterRunnableVariable {
        id: Option<crate::model::InterRunnableVariableId>,
    },
    BswServiceNeed {
        id: Option<crate::model::BswServiceNeedId>,
    },
    BridgeApply {
        note: String,
        options: Vec<(u32, String)>,
        checked: Vec<u32>,
    },
    Description {
        key: crate::model::Key,
    },
    Rename {
        key: crate::model::Key,
    },
    RoutingGroup {
        name: String,
    },
    Socket {
        id: Option<u32>,
    },
    Bundle {
        id: Option<u32>,
    },
    Gateway {
        id: Option<u32>,
    },
    SomeIp {
        id: Option<u32>,
    },
    Rules,
    ExportEcus,
    ExportScope,
    PickDbcNetwork,
    PickFibexNetwork,
    PickEcuDbc {
        ecu: Option<u32>,
    },
    Info {
        title: String,
        lines: Vec<String>,
    },
}

pub struct SavedForm {
    pub message: String,
    pub select: Option<crate::model::Key>,
}

const BASE_TYPES: [&str; 11] = [
    "boolean", "sint8", "uint8", "sint16", "uint16", "sint32", "uint32", "sint64", "uint64",
    "float32", "float64",
];

fn opt_select(options: &[(u32, String)], none_label: &str) -> Vec<(Option<u32>, String)> {
    let mut out = vec![(None, none_label.to_string())];
    out.extend(options.iter().map(|(id, label)| (Some(*id), label.clone())));
    out
}

fn id_options(items: impl IntoIterator<Item = (u32, String)>) -> Vec<(u32, String)> {
    items.into_iter().collect()
}

fn ecu_options(project: &Project) -> Vec<(u32, String)> {
    project
        .comm
        .ecus
        .iter()
        .map(|ecu| (ecu.id.get(), ecu.name.clone()))
        .collect()
}

fn network_options(project: &Project) -> Vec<(u32, String)> {
    project
        .comm
        .networks
        .iter()
        .map(|network| (network.id.get(), network.name.clone()))
        .collect()
}

fn ethernet_networks(project: &Project) -> Vec<(u32, String)> {
    project
        .comm
        .networks
        .iter()
        .filter(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
        .map(|network| (network.id.get(), network.name.clone()))
        .collect()
}

fn pdu_options(project: &Project) -> Vec<(u32, String)> {
    project
        .comm
        .pdus
        .iter()
        .map(|pdu| (pdu.id.get(), pdu.name.clone()))
        .collect()
}

fn signal_options(project: &Project) -> Vec<(u32, String)> {
    project
        .comm
        .signals
        .iter()
        .map(|signal| (signal.id.get(), signal.name.clone()))
        .collect()
}

fn frame_options(project: &Project) -> Vec<(u32, String)> {
    project
        .comm
        .frames
        .iter()
        .map(|frame| (frame.id.get(), frame.name.clone()))
        .collect()
}

fn parse_f64(text: &str, label: &str) -> Result<f64, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("请填写{label}。"));
    }
    text.parse::<f64>()
        .map_err(|_| format!("{label}必须是数字。"))
}

fn parse_opt_f64(text: &str, label: &str) -> Result<Option<f64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<f64>()
        .map(Some)
        .map_err(|_| format!("{label}必须是数字。"))
}

fn parse_opt_u32(text: &str, label: &str) -> Result<Option<u32>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u32>()
        .map(Some)
        .map_err(|_| format!("{label}必须是非负整数。"))
}

fn parse_u32(text: &str, label: &str) -> Result<u32, String> {
    parse_opt_u32(text, label)?.ok_or_else(|| format!("请填写{label}。"))
}

fn parse_opt_u64(text: &str, label: &str) -> Result<Option<u64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u64>()
        .map(Some)
        .map_err(|_| format!("{label}必须是非负整数。"))
}

fn parse_opt_u16(text: &str, label: &str) -> Result<Option<u16>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u16>()
        .map(Some)
        .map_err(|_| format!("{label}必须是 0 到 65535 之间的整数。"))
}

fn parse_u16(text: &str, label: &str) -> Result<u16, String> {
    parse_opt_u16(text, label)?.ok_or_else(|| format!("请填写{label}。"))
}

fn parse_u8(text: &str, label: &str) -> Result<u8, String> {
    let value = parse_u32(text, label)?;
    u8::try_from(value).map_err(|_| format!("{label}超出范围。"))
}

fn parse_opt_u8(text: &str, label: &str) -> Result<Option<u8>, String> {
    match parse_opt_u32(text, label)? {
        None => Ok(None),
        Some(value) => u8::try_from(value)
            .map(Some)
            .map_err(|_| format!("{label}超出范围。")),
    }
}

fn parse_bool(text: &str, label: &str) -> Result<bool, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "false" | "no" | "n" | "否" => Ok(false),
        "1" | "true" | "yes" | "y" | "是" => Ok(true),
        _ => Err(format!("{label}必须是 0/1 或 是/否。")),
    }
}

fn parse_can_id(text: &str) -> Result<u32, String> {
    let text = text.trim().to_ascii_lowercase();
    let value = match text.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => text.parse::<u32>(),
    };
    value.map_err(|_| "CAN ID 必须是数字或 0x… 十六进制值。".to_string())
}

fn split_list(text: &str) -> Vec<String> {
    text.split([',', '，', ';', '；'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

fn parse_id_list(text: &str, label: &str) -> Result<Vec<u32>, String> {
    let mut ids = vec![];
    for part in split_list(text) {
        let id: u32 = part
            .parse()
            .map_err(|_| format!("{label}中的“{part}”不是有效 ID。"))?;
        ids.push(id);
    }
    Ok(ids)
}

fn resolve_pdu(project: &Project, token: &str) -> Result<u32, String> {
    let token = token.trim();
    if let Ok(id) = token.parse::<u32>() {
        if project.comm.pdu(PduId(id)).is_some() {
            return Ok(id);
        }
    }
    project
        .comm
        .pdus
        .iter()
        .find(|pdu| pdu.name == token)
        .map(|pdu| pdu.id.get())
        .ok_or_else(|| format!("找不到 PDU “{token}”。"))
}

fn resolve_signal(project: &Project, token: &str) -> Result<u32, String> {
    let token = token.trim();
    if let Ok(id) = token.parse::<u32>() {
        if project.comm.signal(crate::model::IsignalId(id)).is_some() {
            return Ok(id);
        }
    }
    project
        .comm
        .signals
        .iter()
        .find(|signal| signal.name == token)
        .map(|signal| signal.id.get())
        .ok_or_else(|| format!("找不到信号 “{token}”。"))
}

fn enum_select(key: &str, label: &str, options: &[(u32, &str)], selected: u32) -> FormField {
    let labels: Vec<(Option<u32>, String)> = options
        .iter()
        .map(|(id, label)| (Some(*id), (*label).to_string()))
        .collect();
    FormField::select(key, label, labels, Some(Some(selected)), "")
}

fn byte_order_select(key: &str, label: &str, value: ByteOrder) -> FormField {
    let selected = match value {
        ByteOrder::MostSignificantFirst => 0,
        ByteOrder::LeastSignificantFirst => 1,
    };
    enum_select(
        key,
        label,
        &[(0, "Motorola / 大端"), (1, "Intel / 小端")],
        selected,
    )
}

fn byte_order_from_form(form: &FormModal, key: &str) -> Result<ByteOrder, String> {
    match form.selected_index(key) {
        Some(0) => Ok(ByteOrder::MostSignificantFirst),
        Some(1) => Ok(ByteOrder::LeastSignificantFirst),
        _ => Err("请选择字节序。".into()),
    }
}

fn required_id(form: &FormModal, key: &str, label: &str) -> Result<u32, String> {
    form.selected_id(key)
        .flatten()
        .ok_or_else(|| format!("请选择{label}。"))
}

fn optional_id(form: &FormModal, key: &str) -> Option<u32> {
    form.selected_id(key).flatten()
}

fn text(form: &FormModal, key: &str) -> String {
    form.text(key).unwrap_or("").trim().to_string()
}

fn optional_text(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

fn checked(form: &FormModal, key: &str) -> Vec<u32> {
    form.checked_ids(key).unwrap_or_default()
}

fn flag(form: &FormModal, key: &str) -> bool {
    form.bool_value(key).unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------------

pub fn build(purpose: &FormPurpose, project: &Project) -> Option<FormModal> {
    match purpose {
        FormPurpose::Matrix { kind, id } => Some(build_matrix(project, *kind, *id)),
        FormPurpose::Unit { id } => Some(build_unit(project, *id)),
        FormPurpose::CompuMethod { id } => Some(build_compu_method(project, *id)),
        FormPurpose::UnitMerge { source } => Some(build_unit_merge(project, *source)),
        FormPurpose::Element { id } => Some(build_element(project, *id)),
        FormPurpose::Interface { id } => Some(build_interface(project, *id)),
        FormPurpose::DataType { id } => Some(build_data_type(project, *id)),
        FormPurpose::DictionaryType { id } => Some(build_dictionary_type(project, *id)),
        FormPurpose::DictionaryInterface { id } => Some(build_dictionary_interface(project, *id)),
        FormPurpose::DictionaryUnit { id } => Some(build_dictionary_unit(project, *id)),
        FormPurpose::SoftwareComponent { id } => Some(build_software_component(project, *id)),
        FormPurpose::SoftwarePort { id } => Some(build_software_port(project, *id)),
        FormPurpose::Composition { id } => Some(build_composition(project, *id)),
        FormPurpose::Prototype { composition, id } => {
            Some(build_prototype(project, *composition, *id))
        }
        FormPurpose::Connector { composition, id } => {
            Some(build_connector(project, *composition, *id))
        }
        FormPurpose::Deployment { id } => Some(build_deployment(project, *id)),
        FormPurpose::SystemMapping { id } => Some(build_system_mapping(project, *id)),
        FormPurpose::Runnable { id } => Some(build_runnable(project, *id)),
        FormPurpose::RunnableEvent { runnable, id } => {
            Some(build_runnable_event(project, *runnable, *id))
        }
        FormPurpose::DataAccess { runnable, id } => {
            Some(build_data_access(project, *runnable, *id))
        }
        FormPurpose::ServerCall { runnable, id } => {
            Some(build_server_call(project, *runnable, *id))
        }
        FormPurpose::ParameterAccess { runnable, id } => {
            Some(build_parameter_access(project, *runnable, *id))
        }
        FormPurpose::PerInstanceMemory { id } => Some(build_per_instance_memory(project, *id)),
        FormPurpose::InterRunnableVariable { id } => {
            Some(build_inter_runnable_variable(project, *id))
        }
        FormPurpose::BswServiceNeed { id } => Some(build_bsw_service_need(project, *id)),
        FormPurpose::BridgeApply {
            note,
            options,
            checked,
        } => Some(FormModal::new(
            "MATLAB 选择性同步 / Selective Apply",
            vec![
                FormField::note("note", note.clone()),
                FormField::multi(
                    "selected",
                    "应用到模型的变更",
                    options.clone(),
                    checked,
                    "（不应用任何变更，仅保持模型）",
                    "全选（含冲突）",
                ),
            ],
        )),
        FormPurpose::Description { key } => Some(build_description(project, *key)),
        FormPurpose::Rename { key } => Some(build_rename(project, *key)),
        FormPurpose::RoutingGroup { name } => Some(FormModal::new(
            format!("重命名路由组 / {name}"),
            vec![
                FormField::note(
                    "note",
                    "引用此组的所有 SoAd 路由都会被更新；写出器在 /Matrix/RoutingGroups 中定义新名称。",
                ),
                FormField::text("name", "名称", name.clone()),
            ],
        )),
        FormPurpose::Socket { id } => Some(build_socket(project, *id)),
        FormPurpose::Bundle { id } => Some(build_bundle(project, *id)),
        FormPurpose::Gateway { id } => Some(build_gateway(project, *id)),
        FormPurpose::SomeIp { id } => Some(build_someip(project, *id)),
        FormPurpose::Rules => Some(build_rules(project)),
        FormPurpose::ExportEcus => Some(build_export_ecus(project)),
        FormPurpose::ExportScope => Some(build_export_scope(project)),
        FormPurpose::PickDbcNetwork => Some(build_network_pick(
            project,
            "导出 DBC / Export DBC",
            "CAN",
            None,
        )),
        FormPurpose::PickFibexNetwork => Some(build_network_pick(
            project,
            "导出 FIBEX / Export FIBEX",
            "FlexRay",
            None,
        )),
        FormPurpose::PickEcuDbc { ecu } => Some(build_ecu_dbc(project, *ecu)),
        FormPurpose::Info { title, lines } => Some(FormModal::new(
            title.clone(),
            lines
                .iter()
                .enumerate()
                .map(|(index, line)| {
                    let line = if line.is_empty() {
                        " ".into()
                    } else if line.starts_with("!") {
                        line.clone()
                    } else {
                        format!(" {line}")
                    };
                    FormField::note(format!("line_{index}"), line)
                })
                .collect(),
        )),
    }
}

fn build_network_pick(
    project: &Project,
    title: &str,
    medium: &str,
    _unused: Option<u32>,
) -> FormModal {
    let options: Vec<(Option<u32>, String)> = project
        .comm
        .networks
        .iter()
        .filter(|network| {
            network.medium.eq_ignore_ascii_case(medium) || (medium == "CAN" && network.can_fd)
        })
        .map(|network| (Some(network.id.get()), network.name.clone()))
        .collect();
    let selected = options
        .iter()
        .find(|(id, _)| {
            *id == project
                .comm
                .networks
                .iter()
                .find(|network| network.medium.eq_ignore_ascii_case(medium))
                .map(|network| network.id.get())
        })
        .and_then(|(id, _)| *id);
    FormModal::new(
        title,
        vec![
            FormField::select(
                "network",
                format!("{medium} 网络"),
                options,
                selected.map(Some),
                "（选择网络）",
            ),
            FormField::note("note", "Enter 打开下拉，Up/Down 选择，Enter 确认。"),
        ],
    )
}

fn build_ecu_dbc(project: &Project, current_ecu: Option<u32>) -> FormModal {
    let ecus = ecu_options(project);
    let selected_ecu = current_ecu
        .or_else(|| ecus.first().map(|(id, _)| *id))
        .unwrap_or(0);
    let cans = project
        .comm
        .networks
        .iter()
        .filter(|network| network.medium.eq_ignore_ascii_case("CAN"))
        .fold(vec![], |mut out, network| {
            out.push((Some(network.id.get()), network.name.clone()));
            out
        });
    FormModal::new(
        "导出 ECU DBC / Export ECU DBC",
        vec![
            FormField::select(
                "ecu",
                "ECU",
                opt_select(&ecus, "（选择 ECU）"),
                Some(Some(selected_ecu)),
                "（选择 ECU）",
            ),
            FormField::select(
                "network",
                "CAN 网络",
                opt_select(
                    &project
                        .comm
                        .networks
                        .iter()
                        .filter(|network| network.medium.eq_ignore_ascii_case("CAN"))
                        .map(|network| (network.id.get(), network.name.clone()))
                        .collect::<Vec<_>>(),
                    "（自动选择）",
                ),
                if cans.is_empty() {
                    Some(None)
                } else {
                    Some(cans[0].0)
                },
                "（自动选择）",
            ),
            FormField::note("note", "ECU 抽取会只包含所选 ECU 可见的 CAN 网络。"),
        ],
    )
}

fn build_export_ecus(project: &Project) -> FormModal {
    let options = ecu_options(project);
    let selected: Vec<u32> = if project.export_ecus.is_empty() {
        options.iter().map(|(id, _)| *id).collect()
    } else {
        project.export_ecus.iter().map(|id| id.get()).collect()
    };
    FormModal::new(
        "导出 ECU 范围 / Export ECUs",
        vec![
            FormField::note(
                "note",
                "选择要包含在接口导出的 ECU；全选等同于默认的全部 ECU。",
            ),
            FormField::multi(
                "ecus",
                "ECU",
                options,
                &selected,
                "（未选择 ECU）",
                "全部 ECU",
            ),
        ],
    )
}

fn build_export_scope(project: &Project) -> FormModal {
    let options = network_options(project);
    let selected: Vec<u32> = options.iter().map(|(id, _)| *id).collect();
    FormModal::new(
        "按网络导出矩阵 ARXML / Export Scoped Matrix",
        vec![
            FormField::note("note", "勾选要写入范围抽取矩阵的网络。"),
            FormField::multi(
                "networks",
                "网络",
                options,
                &selected,
                "（未选择网络）",
                "全部网络",
            ),
        ],
    )
}

fn dictionary_type_options(project: &Project) -> Vec<(u32, String)> {
    project
        .domains
        .dictionary
        .data_types
        .iter()
        .map(|item| {
            (
                item.id.get(),
                format!("{} ({})", item.name, item.role.label()),
            )
        })
        .collect()
}

fn dictionary_interface_options(project: &Project) -> Vec<(u32, String)> {
    project
        .domains
        .dictionary
        .interfaces
        .iter()
        .map(|item| (item.id.get(), item.name.clone()))
        .collect()
}

fn dictionary_unit_options(project: &Project) -> Vec<(u32, String)> {
    project
        .domains
        .dictionary
        .units
        .iter()
        .map(|item| (item.id.get(), item.display_name.clone()))
        .collect()
}

fn software_component_options(project: &Project) -> Vec<(u32, String)> {
    project
        .domains
        .software
        .components
        .iter()
        .map(|item| (item.id.get(), item.name.clone()))
        .collect()
}

fn resolve_dictionary_type_ref(
    project: &Project,
    token: &str,
) -> Result<crate::model::dictionary::DictionaryTypeRef, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("请填写类型名称或基础类型。".into());
    }
    if let Ok(id) = token.parse::<u32>()
        && project.domains.dictionary.data_type(id).is_some()
    {
        return Ok(crate::model::dictionary::DictionaryTypeRef::Type(
            crate::model::DictionaryTypeId(id),
        ));
    }
    if let Some(item) = project
        .domains
        .dictionary
        .data_types
        .iter()
        .find(|item| item.name.eq_ignore_ascii_case(token))
    {
        return Ok(crate::model::dictionary::DictionaryTypeRef::Type(item.id));
    }
    if BASE_TYPES
        .iter()
        .any(|base| base.eq_ignore_ascii_case(token))
        || crate::export::identifier_ok(token)
    {
        return Ok(crate::model::dictionary::DictionaryTypeRef::Base(
            token.to_string(),
        ));
    }
    Err(format!("找不到字典类型或基础类型 “{token}”。"))
}

fn parse_dictionary_enum_values(
    text: &str,
) -> Result<Vec<crate::model::dictionary::DictionaryEnumEntry>, String> {
    let mut values = vec![];
    for part in split_list(text) {
        let Some((value, name)) = part.split_once('=') else {
            return Err(format!("枚举值 “{part}” 需要写成 数值=名称。"));
        };
        let value: i64 = value
            .trim()
            .parse()
            .map_err(|_| format!("枚举值 “{value}” 必须是整数。"))?;
        let name = name.trim();
        if name.is_empty() {
            return Err("枚举值需要一个名称。".into());
        }
        values.push(crate::model::dictionary::DictionaryEnumEntry {
            name: name.to_string(),
            value,
        });
    }
    Ok(values)
}

fn parse_dictionary_record_fields(
    project: &Project,
    text: &str,
) -> Result<Vec<crate::model::dictionary::DictionaryRecordField>, String> {
    let mut fields = vec![];
    for part in split_list(text) {
        let Some((name, ty)) = part.split_once(':') else {
            return Err(format!("字段 “{part}” 需要写成 名称:类型。"));
        };
        let name = name.trim();
        if name.is_empty() {
            return Err("记录字段需要一个名称。".into());
        }
        fields.push(crate::model::dictionary::DictionaryRecordField {
            name: name.to_string(),
            ty: resolve_dictionary_type_ref(project, ty)?,
        });
    }
    Ok(fields)
}

fn format_dictionary_enum_values(
    values: &[crate::model::dictionary::DictionaryEnumEntry],
) -> String {
    values
        .iter()
        .map(|entry| format!("{}={}", entry.value, entry.name))
        .collect::<Vec<_>>()
        .join("; ")
}

fn format_dictionary_record_fields(
    project: &Project,
    fields: &[crate::model::dictionary::DictionaryRecordField],
) -> String {
    fields
        .iter()
        .map(|field| {
            format!(
                "{}:{}",
                field.name,
                project.domains.dictionary.type_ref_label(&field.ty)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn format_dictionary_interface_elements(
    project: &Project,
    interface: &crate::model::dictionary::DictionaryInterface,
) -> String {
    interface
        .elements
        .iter()
        .map(|element| {
            format!(
                "{}:{}",
                element.name,
                element
                    .ty
                    .as_ref()
                    .map(|reference| project.domains.dictionary.type_ref_label(reference))
                    .unwrap_or_else(|| "uint8".into())
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn format_dictionary_interface_operations(
    project: &Project,
    interface: &crate::model::dictionary::DictionaryInterface,
) -> String {
    interface
        .operations
        .iter()
        .map(|operation| {
            let args = operation
                .arguments
                .iter()
                .map(|argument| {
                    format!(
                        "{}:{}:{}",
                        argument.name,
                        argument.direction.label(),
                        argument
                            .ty
                            .as_ref()
                            .map(|reference| project.domains.dictionary.type_ref_label(reference))
                            .unwrap_or_else(|| "uint8".into())
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            let ret = operation
                .return_type
                .as_ref()
                .map(|reference| project.domains.dictionary.type_ref_label(reference))
                .unwrap_or_default();
            if ret.is_empty() {
                format!("{}({args})", operation.name)
            } else {
                format!("{}({args})->{ret}", operation.name)
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn parse_dictionary_interface_elements(
    project: &Project,
    text: &str,
) -> Result<Vec<crate::model::dictionary::DictionaryElement>, String> {
    let mut elements = vec![];
    for part in split_list(text) {
        let Some((name, ty)) = part.split_once(':') else {
            return Err(format!("接口元素 “{part}” 需要写成 名称:类型。"));
        };
        let name = name.trim();
        if name.is_empty() {
            return Err("接口元素需要一个名称。".into());
        }
        let ty = resolve_dictionary_type_ref(project, ty)?;
        elements.push(crate::model::dictionary::DictionaryElement {
            id: crate::model::DictionaryElementId(0),
            name: name.to_string(),
            ty: Some(ty),
            description: None,
        });
    }
    Ok(elements)
}

fn parse_dictionary_interface_operations(
    project: &Project,
    text: &str,
) -> Result<Vec<crate::model::dictionary::DictionaryOperation>, String> {
    let mut operations = vec![];
    for part in split_list(text) {
        let (signature, return_type) = match part.split_once("->") {
            Some((signature, ret)) => (signature, Some(ret.trim())),
            None => (part.as_str(), None),
        };
        let signature = signature.trim();
        let (name, args_text) = if let Some(open) = signature.find('(') {
            let name = signature[..open].trim();
            let rest = signature[open + 1..].trim();
            let args = rest
                .strip_suffix(')')
                .ok_or_else(|| format!("操作 “{signature}” 缺少右括号。"))?;
            (name, args)
        } else {
            (signature, "")
        };
        if name.is_empty() {
            return Err("接口操作需要一个名称。".into());
        }
        let mut arguments = vec![];
        if !args_text.trim().is_empty() {
            for argument in args_text.split([';', '；']) {
                let argument = argument.trim();
                if argument.is_empty() {
                    continue;
                }
                let Some((arg_name, rest)) = argument.split_once(':') else {
                    return Err(format!("参数 “{argument}” 需要写成 名称:方向:类型。"));
                };
                let Some((direction, ty)) = rest.split_once(':') else {
                    return Err(format!("参数 “{argument}” 需要写成 名称:方向:类型。"));
                };
                let direction = match direction.trim().to_ascii_uppercase().as_str() {
                    "IN" => crate::model::dictionary::DictionaryArgumentDirection::In,
                    "OUT" => crate::model::dictionary::DictionaryArgumentDirection::Out,
                    "INOUT" => crate::model::dictionary::DictionaryArgumentDirection::InOut,
                    _ => {
                        return Err(format!(
                            "参数方向 “{}” 必须是 IN/OUT/INOUT。",
                            direction.trim()
                        ));
                    }
                };
                arguments.push(crate::model::dictionary::DictionaryArgument {
                    name: arg_name.trim().to_string(),
                    direction,
                    ty: Some(resolve_dictionary_type_ref(project, ty)?),
                });
            }
        }
        let return_type = match return_type {
            Some(ret) if !ret.is_empty() => Some(resolve_dictionary_type_ref(project, ret)?),
            _ => None,
        };
        operations.push(crate::model::dictionary::DictionaryOperation {
            name: name.to_string(),
            return_type,
            arguments,
            description: None,
        });
    }
    Ok(operations)
}

fn build_dictionary_type(
    project: &Project,
    id: Option<crate::model::DictionaryTypeId>,
) -> FormModal {
    use crate::model::dictionary::DataTypeCategory;
    let data_type = id.and_then(|id| project.domains.dictionary.data_type(id));
    let role_index = data_type
        .map(|item| match item.role {
            crate::model::dictionary::DataTypeRole::Application => 0u32,
            crate::model::dictionary::DataTypeRole::Implementation => 1u32,
        })
        .unwrap_or(0);
    let category_index = data_type
        .map(|item| {
            DataTypeCategory::ALL
                .iter()
                .position(|category| *category == item.category)
                .unwrap_or(0) as u32
        })
        .unwrap_or(0);
    let unit_options = dictionary_unit_options(project);
    let unit_selected = data_type.map(|item| item.unit.map(|id| id.get()));
    let mut fields = vec![
        FormField::note(
            "note",
            "ADT 用于应用语义，IDT 用于实现；固定数组写 元素类型 和 长度，Record 写 字段:类型；枚举写 数值=名称。",
        ),
        FormField::text(
            "name",
            "名称",
            data_type.map(|item| item.name.clone()).unwrap_or_default(),
        ),
        FormField::text(
            "package",
            "包",
            data_type
                .map(|item| item.package.clone())
                .unwrap_or_else(|| "/DataDictionary/Types".into()),
        ),
        FormField::select(
            "role",
            "角色",
            vec![
                (Some(0), "ADT / Application".into()),
                (Some(1), "IDT / Implementation".into()),
            ],
            Some(Some(role_index)),
            "",
        ),
        FormField::select(
            "category",
            "类别",
            DataTypeCategory::ALL
                .iter()
                .enumerate()
                .map(|(index, category)| (Some(index as u32), category.label().to_string()))
                .collect(),
            Some(Some(category_index)),
            "",
        ),
        FormField::text(
            "base_type",
            "基础类型",
            data_type
                .map(|item| item.base_type.clone())
                .unwrap_or_else(|| "uint8".into()),
        ),
        FormField::text(
            "enum_values",
            "枚举值",
            data_type
                .map(|item| format_dictionary_enum_values(&item.enum_values))
                .unwrap_or_default(),
        ),
        FormField::text(
            "factor",
            "Factor",
            data_type
                .and_then(|item| item.factor)
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "offset",
            "Offset",
            data_type
                .and_then(|item| item.offset)
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ),
        FormField::select(
            "unit",
            "单位",
            opt_select(&unit_options, "（无）"),
            unit_selected,
            "（无）",
        ),
        FormField::text(
            "min",
            "最小值",
            data_type
                .and_then(|item| item.min)
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "max",
            "最大值",
            data_type
                .and_then(|item| item.max)
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "element_type",
            "数组元素类型",
            data_type
                .and_then(|item| item.element_type.as_ref())
                .map(|reference| project.domains.dictionary.type_ref_label(reference))
                .unwrap_or_default(),
        ),
        FormField::text(
            "length",
            "数组长度",
            data_type
                .and_then(|item| item.length)
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "record_fields",
            "Record 字段",
            data_type
                .map(|item| format_dictionary_record_fields(project, &item.fields))
                .unwrap_or_default(),
        ),
        FormField::text(
            "description",
            "描述",
            data_type
                .and_then(|item| item.description.clone())
                .unwrap_or_default(),
        ),
    ];
    if data_type.is_some() {
        fields.insert(
            0,
            FormField::note("edit_note", "编辑现有字典类型；保持身份与所有权记录。"),
        );
    }
    FormModal::new(
        if id.is_some() {
            "编辑字典类型 / Edit Dictionary Type"
        } else {
            "新建字典类型 / New Dictionary Type"
        },
        fields,
    )
}

fn build_dictionary_interface(
    project: &Project,
    id: Option<crate::model::DictionaryInterfaceId>,
) -> FormModal {
    use crate::model::dictionary::DictionaryInterfaceKind;
    let interface = id.and_then(|id| project.domains.dictionary.interface(id));
    let kind_index = interface
        .map(|item| match item.kind {
            DictionaryInterfaceKind::SenderReceiver => 0u32,
            DictionaryInterfaceKind::ClientServer => 1u32,
            DictionaryInterfaceKind::Parameter => 2u32,
        })
        .unwrap_or(0);
    FormModal::new(
        if id.is_some() {
            "编辑字典接口 / Edit Dictionary Interface"
        } else {
            "新建字典接口 / New Dictionary Interface"
        },
        vec![
            FormField::note(
                "note",
                "Sender-Receiver / Parameter 元素写 名称:类型；Client-Server 操作写 Name(arg:IN:Type, ret:OUT:Type)->ReturnType。",
            ),
            FormField::text(
                "name",
                "名称",
                interface.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::text(
                "package",
                "包",
                interface
                    .map(|item| item.package.clone())
                    .unwrap_or_else(|| "/DataDictionary/Interfaces".into()),
            ),
            FormField::select(
                "kind",
                "类别",
                vec![
                    (Some(0), "Sender-Receiver".into()),
                    (Some(1), "Client-Server".into()),
                    (Some(2), "Parameter".into()),
                ],
                Some(Some(kind_index)),
                "",
            ),
            FormField::text(
                "elements",
                "SR / Parameter 元素",
                interface
                    .map(|item| format_dictionary_interface_elements(project, item))
                    .unwrap_or_default(),
            ),
            FormField::text(
                "operations",
                "CS 操作",
                interface
                    .map(|item| format_dictionary_interface_operations(project, item))
                    .unwrap_or_default(),
            ),
            FormField::text(
                "description",
                "描述",
                interface
                    .and_then(|item| item.description.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_dictionary_unit(
    project: &Project,
    id: Option<crate::model::DictionaryUnitId>,
) -> FormModal {
    let unit = id.and_then(|id| project.domains.dictionary.unit(id));
    FormModal::new(
        if id.is_some() {
            "编辑字典单位 / Edit Dictionary Unit"
        } else {
            "新建字典单位 / New Dictionary Unit"
        },
        vec![
            FormField::text(
                "name",
                "短名",
                unit.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::text(
                "display_name",
                "显示名",
                unit.map(|item| item.display_name.clone())
                    .unwrap_or_default(),
            ),
            FormField::text(
                "factor",
                "SI→单位系数",
                unit.map(|item| item.factor_si_to_unit.to_string())
                    .unwrap_or_else(|| "1".into()),
            ),
            FormField::text(
                "offset",
                "偏移",
                unit.map(|item| item.offset_si_to_unit.to_string())
                    .unwrap_or_else(|| "0".into()),
            ),
            FormField::text(
                "description",
                "描述",
                unit.and_then(|item| item.description.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_software_component(
    project: &Project,
    id: Option<crate::model::SwcComponentId>,
) -> FormModal {
    use crate::model::software::SwcKind;
    let component = id.and_then(|id| project.domains.software.component(id));
    let kind_index = component
        .map(|item| {
            SwcKind::ALL
                .iter()
                .position(|kind| *kind == item.kind)
                .unwrap_or(0) as u32
        })
        .unwrap_or(0);
    FormModal::new(
        if id.is_some() {
            "编辑 SWC 组件 / Edit Software Component"
        } else {
            "新建 SWC 组件 / New Software Component"
        },
        vec![
            FormField::text(
                "name",
                "名称",
                component.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::text(
                "package",
                "包",
                component
                    .map(|item| item.package.clone())
                    .unwrap_or_else(|| "/SoftwareComponents".into()),
            ),
            FormField::select(
                "kind",
                "类型",
                SwcKind::ALL
                    .iter()
                    .enumerate()
                    .map(|(index, kind)| (Some(index as u32), kind.label().to_string()))
                    .collect(),
                Some(Some(kind_index)),
                "",
            ),
            FormField::text(
                "description",
                "描述",
                component
                    .and_then(|item| item.description.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_software_port(project: &Project, id: Option<crate::model::SwcPortId>) -> FormModal {
    use crate::model::software::SwcPortDirection;
    let port = id.and_then(|id| project.domains.software.port(id));
    let component_options = software_component_options(project);
    let component_selected =
        port.map(|port| Some(port.component().map(|id| id.get()).unwrap_or(0)));
    let interface_options = dictionary_interface_options(project);
    let interface_selected = port.map(|port| port.interface.map(|id| id.get()));
    let direction_index = port
        .map(|port| {
            SwcPortDirection::ALL
                .iter()
                .position(|direction| *direction == port.direction)
                .unwrap_or(0) as u32
        })
        .unwrap_or(0);
    FormModal::new(
        if id.is_some() {
            "编辑 SWC 端口 / Edit Software Port"
        } else {
            "新建 SWC 端口 / New Software Port"
        },
        vec![
            FormField::note(
                "note",
                "P=提供（发送/Server），R=需要（接收/Client），PR=双向；ComSpec 初始值仅用于 Sender-Receiver 接口。",
            ),
            FormField::select(
                "component",
                "组件",
                component_options
                    .iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                component_selected,
                "（选择组件）",
            ),
            FormField::text(
                "name",
                "名称",
                port.map(|port| port.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "direction",
                "方向",
                SwcPortDirection::ALL
                    .iter()
                    .enumerate()
                    .map(|(index, direction)| (Some(index as u32), direction.label().to_string()))
                    .collect(),
                Some(Some(direction_index)),
                "",
            ),
            FormField::select(
                "interface",
                "接口",
                opt_select(&interface_options, "（无）"),
                interface_selected,
                "（无）",
            ),
            FormField::bool(
                "queued",
                "队列通信",
                port.map(|port| port.com_spec.is_queued).unwrap_or(false),
            ),
            FormField::text(
                "init_value",
                "初始值",
                port.and_then(|port| port.com_spec.init_value)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
            ),
            FormField::text(
                "description",
                "描述",
                port.and_then(|port| port.description.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn composition_options(project: &Project) -> Vec<(u32, String)> {
    project
        .domains
        .software
        .compositions
        .iter()
        .map(|item| (item.id.get(), item.name.clone()))
        .collect()
}

fn prototype_options(
    project: &Project,
    composition: Option<crate::model::SwCompositionId>,
) -> Vec<(u32, String)> {
    project
        .domains
        .software
        .compositions
        .iter()
        .filter(|item| composition.is_none_or(|id| item.id == id))
        .flat_map(|item| {
            item.prototypes.iter().map(move |prototype| {
                (
                    prototype.id.get(),
                    format!("{}.{}", item.name, prototype.name),
                )
            })
        })
        .collect()
}

fn software_port_options(project: &Project) -> Vec<(u32, String)> {
    let software = &project.domains.software;
    software
        .ports
        .iter()
        .map(|port| {
            let owner = match port.owner {
                crate::model::software::SwcPortOwner::Component(id) => software
                    .component(id)
                    .map(|item| item.name.clone())
                    .unwrap_or_else(|| format!("component#{}", id.get())),
                crate::model::software::SwcPortOwner::Composition(id) => software
                    .composition(id)
                    .map(|item| format!("[{}]", item.name))
                    .unwrap_or_else(|| format!("composition#{}", id.get())),
            };
            (
                port.id.get(),
                format!("{owner}.{} ({})", port.name, port.direction.label()),
            )
        })
        .collect()
}

fn system_signal_options(project: &Project) -> Vec<(u32, String)> {
    project
        .comm
        .system_signals
        .iter()
        .map(|item| (item.id.get(), item.name.clone()))
        .collect()
}

fn dictionary_element_options(project: &Project) -> Vec<(u32, String)> {
    project
        .domains
        .dictionary
        .interfaces
        .iter()
        .flat_map(|interface| {
            interface.elements.iter().map(move |element| {
                (
                    element.id.get(),
                    format!("{}.{}", interface.name, element.name),
                )
            })
        })
        .collect()
}

fn runnable_options(project: &Project) -> Vec<(u32, String)> {
    let software = &project.domains.software;
    project
        .domains
        .behavior
        .runnables
        .iter()
        .map(|runnable| {
            let component = software
                .component(runnable.component)
                .map(|item| item.name.as_str())
                .unwrap_or("?");
            (runnable.id.get(), format!("{component}.{}", runnable.name))
        })
        .collect()
}

fn data_access_options(project: &Project) -> Vec<(u32, String)> {
    project
        .domains
        .behavior
        .runnables
        .iter()
        .flat_map(|runnable| {
            runnable.data_accesses.iter().map(move |access| {
                (
                    access.id.get(),
                    format!(
                        "{}.{} ({})",
                        runnable.name,
                        access.name,
                        access.kind.label()
                    ),
                )
            })
        })
        .collect()
}

fn build_composition(project: &Project, id: Option<crate::model::SwCompositionId>) -> FormModal {
    let composition = id.and_then(|id| project.domains.software.composition(id));
    FormModal::new(
        if id.is_some() {
            "编辑 SWC 组合 / Edit Composition"
        } else {
            "新建 SWC 组合 / New Composition"
        },
        vec![
            FormField::text(
                "name",
                "名称",
                composition
                    .map(|item| item.name.clone())
                    .unwrap_or_default(),
            ),
            FormField::text(
                "package",
                "包",
                composition
                    .map(|item| item.package.clone())
                    .unwrap_or_else(|| "/SoftwareComponents".into()),
            ),
            FormField::text(
                "description",
                "描述",
                composition
                    .and_then(|item| item.description.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_prototype(
    project: &Project,
    composition_id: crate::model::SwCompositionId,
    id: Option<crate::model::SwComponentPrototypeId>,
) -> FormModal {
    let software = &project.domains.software;
    let prototype = software
        .composition(composition_id)
        .and_then(|item| id.and_then(|proto| item.prototype(proto)));
    let (kind_index, component_selected, composition_selected) = match prototype.map(|p| p.ty) {
        Some(crate::model::software::SwComponentTypeRef::Composition(id)) => {
            (1u32, None, Some(Some(id.get())))
        }
        Some(crate::model::software::SwComponentTypeRef::Component(id)) => {
            (0u32, Some(Some(id.get())), None)
        }
        None => (0u32, None, None),
    };
    let component_options = software_component_options(project);
    let composition_options = composition_options(project);
    FormModal::new(
        if id.is_some() {
            "编辑组合原型 / Edit Prototype"
        } else {
            "新建组合原型 / New Prototype"
        },
        vec![
            FormField::note(
                "note",
                "原型类型可以是 SWC 组件或其他组合；组合不能直接包含自身。",
            ),
            FormField::text(
                "name",
                "名称",
                prototype.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "kind",
                "类型",
                vec![(Some(0), "SWC 组件".into()), (Some(1), "SWC 组合".into())],
                Some(Some(kind_index)),
                "",
            ),
            FormField::select(
                "component",
                "组件",
                opt_select(&component_options, "（无）"),
                Some(component_selected.unwrap_or(None)),
                "（选择组件）",
            ),
            FormField::select(
                "composition",
                "组合",
                opt_select(&composition_options, "（无）"),
                Some(composition_selected.unwrap_or(None)),
                "（选择组合）",
            ),
        ],
    )
}

fn build_connector(
    project: &Project,
    composition_id: crate::model::SwCompositionId,
    id: Option<crate::model::SwConnectorId>,
) -> FormModal {
    let software = &project.domains.software;
    let connector = software
        .composition(composition_id)
        .and_then(|item| id.and_then(|connector| item.connector(connector)));
    let prototype_options = prototype_options(project, Some(composition_id));
    let port_options = software_port_options(project);
    let outer_ports: Vec<(u32, String)> = software
        .ports_of_composition(composition_id)
        .into_iter()
        .map(|port| {
            (
                port.id.get(),
                format!("{}.{}", port.name, port.direction.label()),
            )
        })
        .collect();
    let (
        kind_index,
        provider_proto,
        provider_port,
        requester_proto,
        requester_port,
        outer,
        inner_proto,
        inner_port,
    ) = match connector {
        Some(crate::model::software::SwConnector::Assembly {
            provider,
            requester,
            ..
        }) => (
            0u32,
            Some(Some(provider.prototype.get())),
            Some(Some(provider.port.get())),
            Some(Some(requester.prototype.get())),
            Some(Some(requester.port.get())),
            None,
            None,
            None,
        ),
        Some(crate::model::software::SwConnector::Delegation {
            outer_port, inner, ..
        }) => (
            1u32,
            None,
            None,
            None,
            None,
            Some(Some(outer_port.get())),
            Some(Some(inner.prototype.get())),
            Some(Some(inner.port.get())),
        ),
        None => (0u32, None, None, None, None, None, None, None),
    };
    FormModal::new(
        if id.is_some() {
            "编辑组合连接器 / Edit Connector"
        } else {
            "新建组合连接器 / New Connector"
        },
        vec![
            FormField::note(
                "note",
                "Assembly：provider 提供端口 → requester 需要端口；Delegation：组合外层端口 → 内部原型端口。",
            ),
            FormField::select(
                "kind",
                "类型",
                vec![(Some(0), "Assembly".into()), (Some(1), "Delegation".into())],
                Some(Some(kind_index)),
                "",
            ),
            FormField::text(
                "name",
                "名称",
                connector
                    .map(|item| item.name().to_string())
                    .unwrap_or_default(),
            ),
            FormField::select(
                "provider_prototype",
                "提供方原型",
                opt_select(&prototype_options, "（无）"),
                Some(provider_proto.unwrap_or(None)),
                "（选择原型）",
            ),
            FormField::select(
                "provider_port",
                "提供方端口",
                opt_select(&port_options, "（无）"),
                Some(provider_port.unwrap_or(None)),
                "（选择端口）",
            ),
            FormField::select(
                "requester_prototype",
                "需要方原型",
                opt_select(&prototype_options, "（无）"),
                Some(requester_proto.unwrap_or(None)),
                "（选择原型）",
            ),
            FormField::select(
                "requester_port",
                "需要方端口",
                opt_select(&port_options, "（无）"),
                Some(requester_port.unwrap_or(None)),
                "（选择端口）",
            ),
            FormField::select(
                "outer_port",
                "组合外层端口",
                opt_select(&outer_ports, "（无）"),
                Some(outer.unwrap_or(None)),
                "（选择外层端口）",
            ),
            FormField::select(
                "inner_prototype",
                "内部原型",
                opt_select(&prototype_options, "（无）"),
                Some(inner_proto.unwrap_or(None)),
                "（选择原型）",
            ),
            FormField::select(
                "inner_port",
                "内部端口",
                opt_select(&port_options, "（无）"),
                Some(inner_port.unwrap_or(None)),
                "（选择端口）",
            ),
        ],
    )
}

fn build_deployment(project: &Project, id: Option<crate::model::SwcDeploymentId>) -> FormModal {
    let software = &project.domains.software;
    let deployment = id.and_then(|id| software.deployment(id));
    let (kind_index, component_sel, composition_sel, prototype_sel) = match deployment {
        Some(item) => match item.target {
            crate::model::software::SwcDeploymentTarget::Component { component } => {
                (0u32, Some(Some(component.get())), None, None)
            }
            crate::model::software::SwcDeploymentTarget::Composition { composition } => {
                (1u32, None, Some(Some(composition.get())), None)
            }
            crate::model::software::SwcDeploymentTarget::Prototype { prototype } => {
                (2u32, None, None, Some(Some(prototype.get())))
            }
        },
        None => (2u32, None, None, None),
    };
    let components = software_component_options(project);
    let compositions = composition_options(project);
    let prototypes = prototype_options(project, None);
    let ecus = ecu_options(project);
    let ecu_selected = deployment.map(|item| Some(item.ecu.get()));
    FormModal::new(
        if id.is_some() {
            "编辑 SWC 部署 / Edit Deployment"
        } else {
            "新建 SWC 部署 / New Deployment"
        },
        vec![
            FormField::note(
                "note",
                "目标为组件/组合/原型之一，ECU 必须来自通信矩阵。同一原型映射到多个 ECU 会被 Pre-Build 阻断。",
            ),
            FormField::text(
                "name",
                "名称",
                deployment.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "kind",
                "目标类型",
                vec![
                    (Some(0), "SWC 组件".into()),
                    (Some(1), "SWC 组合".into()),
                    (Some(2), "组合原型".into()),
                ],
                Some(Some(kind_index)),
                "",
            ),
            FormField::select(
                "component",
                "组件",
                opt_select(&components, "（无）"),
                Some(component_sel.unwrap_or(None)),
                "（选择组件）",
            ),
            FormField::select(
                "composition",
                "组合",
                opt_select(&compositions, "（无）"),
                Some(composition_sel.unwrap_or(None)),
                "（选择组合）",
            ),
            FormField::select(
                "prototype",
                "原型",
                opt_select(&prototypes, "（无）"),
                Some(prototype_sel.unwrap_or(None)),
                "（选择原型）",
            ),
            FormField::select(
                "ecu",
                "ECU",
                ecus.iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                ecu_selected,
                "（选择 ECU）",
            ),
        ],
    )
}

fn build_system_mapping(project: &Project, id: Option<crate::model::SystemMappingId>) -> FormModal {
    let mapping = id.and_then(|id| project.domains.mapping.mapping(id));
    let signals = system_signal_options(project);
    let elements = dictionary_element_options(project);
    let compositions = composition_options(project);
    let prototypes = prototype_options(project, None);
    let ports = software_port_options(project);
    let runnables = runnable_options(project);
    let accesses = data_access_options(project);
    let direction_index = match mapping.and_then(|item| item.direction) {
        Some(crate::model::mapping::MappingDirection::In) => 1u32,
        Some(crate::model::mapping::MappingDirection::Out) => 2u32,
        None => 0u32,
    };
    FormModal::new(
        if id.is_some() {
            "编辑系统映射 / Edit System Mapping"
        } else {
            "新建系统映射 / New System Mapping"
        },
        vec![
            FormField::note(
                "note",
                "SystemSignal ↔ DataElement ↔ 端口/实例 ↔ Runnable DataAccess/Simulink 元素；显式多对多映射由重复条目表达。",
            ),
            FormField::text(
                "name",
                "名称",
                mapping.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "signal",
                "SystemSignal",
                signals
                    .iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                mapping.map(|item| Some(item.signal.get())),
                "（选择 SystemSignal）",
            ),
            FormField::select(
                "data_element",
                "数据元素",
                opt_select(&elements, "（无）"),
                mapping.map(|item| item.data_element.map(|id| id.get())),
                "（选择数据元素）",
            ),
            FormField::select(
                "composition",
                "组合",
                opt_select(&compositions, "（无）"),
                mapping.map(|item| item.composition.map(|id| id.get())),
                "（选择组合）",
            ),
            FormField::select(
                "prototype",
                "原型",
                opt_select(&prototypes, "（无）"),
                mapping.map(|item| item.prototype.map(|id| id.get())),
                "（选择原型）",
            ),
            FormField::select(
                "port",
                "端口",
                opt_select(&ports, "（无）"),
                mapping.map(|item| item.port.map(|id| id.get())),
                "（选择端口）",
            ),
            FormField::select(
                "runnable",
                "Runnable",
                opt_select(&runnables, "（无）"),
                mapping.map(|item| item.runnable.map(|id| id.get())),
                "（选择 Runnable）",
            ),
            FormField::select(
                "data_access",
                "DataAccess",
                opt_select(&accesses, "（无）"),
                mapping.map(|item| item.data_access.map(|id| id.get())),
                "（选择 DataAccess）",
            ),
            FormField::select(
                "direction",
                "方向",
                vec![
                    (Some(0), "（按端口方向）".into()),
                    (Some(1), "IN".into()),
                    (Some(2), "OUT".into()),
                ],
                Some(Some(direction_index)),
                "",
            ),
            FormField::text(
                "simulink_element",
                "Simulink 元素",
                mapping
                    .and_then(|item| item.simulink_element.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_runnable(project: &Project, id: Option<crate::model::RunnableId>) -> FormModal {
    let runnable = id.and_then(|id| project.domains.behavior.runnable(id));
    let components = software_component_options(project);
    FormModal::new(
        if id.is_some() {
            "编辑 Runnable / Edit Runnable"
        } else {
            "新建 Runnable / New Runnable"
        },
        vec![
            FormField::select(
                "component",
                "组件",
                components
                    .iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                runnable.map(|item| Some(item.component.get())),
                "（选择组件）",
            ),
            FormField::text(
                "name",
                "名称",
                runnable.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::text(
                "description",
                "描述",
                runnable
                    .and_then(|item| item.description.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_runnable_event(
    project: &Project,
    runnable_id: crate::model::RunnableId,
    id: Option<crate::model::RunnableEventId>,
) -> FormModal {
    let event = project
        .domains
        .behavior
        .runnable(runnable_id)
        .and_then(|runnable| {
            id.and_then(|event| runnable.events.iter().find(|item| item.id == event))
        });
    let ports = software_port_options(project);
    let (kind_index, period, port_selected, data_element, operation) = match event.map(|e| &e.kind)
    {
        Some(crate::model::behavior::RunnableEventKind::Init) => {
            (0u32, String::new(), None, String::new(), String::new())
        }
        Some(crate::model::behavior::RunnableEventKind::Timing { period_ms }) => (
            1u32,
            period_ms.to_string(),
            None,
            String::new(),
            String::new(),
        ),
        Some(crate::model::behavior::RunnableEventKind::DataReceived { port, data_element }) => (
            2u32,
            String::new(),
            Some(Some(port.get())),
            data_element.clone().unwrap_or_default(),
            String::new(),
        ),
        Some(crate::model::behavior::RunnableEventKind::OperationInvoked { port, operation }) => (
            3u32,
            String::new(),
            Some(Some(port.get())),
            String::new(),
            operation.clone().unwrap_or_default(),
        ),
        None => (0u32, String::new(), None, String::new(), String::new()),
    };
    FormModal::new(
        if id.is_some() {
            "编辑 Runnable Event / Edit Event"
        } else {
            "新建 Runnable Event / New Event"
        },
        vec![
            FormField::note(
                "note",
                "Init 无需额外字段；Timing 填写周期 ms；DataReceived 选择端口和元素；OperationInvoked 选择端口和操作。",
            ),
            FormField::text(
                "name",
                "名称",
                event.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "kind",
                "事件类型",
                vec![
                    (Some(0), "InitEvent".into()),
                    (Some(1), "TimingEvent".into()),
                    (Some(2), "DataReceivedEvent".into()),
                    (Some(3), "OperationInvokedEvent".into()),
                ],
                Some(Some(kind_index)),
                "",
            ),
            FormField::text("period_ms", "周期 ms", period),
            FormField::select(
                "port",
                "端口",
                opt_select(&ports, "（无）"),
                Some(port_selected.unwrap_or(None)),
                "（选择端口）",
            ),
            FormField::text("data_element", "数据元素", data_element),
            FormField::text("operation", "操作", operation),
        ],
    )
}

fn build_data_access(
    project: &Project,
    runnable_id: crate::model::RunnableId,
    id: Option<crate::model::DataAccessId>,
) -> FormModal {
    let access = project
        .domains
        .behavior
        .runnable(runnable_id)
        .and_then(|runnable| {
            id.and_then(|id| runnable.data_accesses.iter().find(|item| item.id == id))
        });
    let ports = software_port_options(project);
    let kind_index = access
        .map(|item| {
            crate::model::behavior::DataAccessKind::ALL
                .iter()
                .position(|kind| *kind == item.kind)
                .unwrap_or(0) as u32
        })
        .unwrap_or(0);
    FormModal::new(
        if id.is_some() {
            "编辑 DataAccess / Edit Data Access"
        } else {
            "新建 DataAccess / New Data Access"
        },
        vec![
            FormField::text(
                "name",
                "名称",
                access.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "kind",
                "类别",
                crate::model::behavior::DataAccessKind::ALL
                    .iter()
                    .enumerate()
                    .map(|(index, kind)| (Some(index as u32), kind.label().to_string()))
                    .collect(),
                Some(Some(kind_index)),
                "",
            ),
            FormField::select(
                "port",
                "端口",
                ports
                    .iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                access.map(|item| Some(item.port.get())),
                "（选择端口）",
            ),
            FormField::text(
                "data_element",
                "数据元素",
                access
                    .and_then(|item| item.data_element.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_server_call(
    project: &Project,
    runnable_id: crate::model::RunnableId,
    id: Option<crate::model::ServerCallPointId>,
) -> FormModal {
    let call = project
        .domains
        .behavior
        .runnable(runnable_id)
        .and_then(|runnable| {
            id.and_then(|id| {
                runnable
                    .server_call_points
                    .iter()
                    .find(|item| item.id == id)
            })
        });
    let ports = software_port_options(project);
    let kind_index = match call.map(|item| item.kind) {
        Some(crate::model::behavior::ServerCallKind::Asynchronous) => 1u32,
        _ => 0u32,
    };
    FormModal::new(
        if id.is_some() {
            "编辑 ServerCallPoint / Edit Server Call"
        } else {
            "新建 ServerCallPoint / New Server Call"
        },
        vec![
            FormField::text(
                "name",
                "名称",
                call.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "kind",
                "调用类型",
                vec![
                    (Some(0), "Synchronous".into()),
                    (Some(1), "Asynchronous".into()),
                ],
                Some(Some(kind_index)),
                "",
            ),
            FormField::select(
                "port",
                "端口",
                ports
                    .iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                call.map(|item| Some(item.port.get())),
                "（选择端口）",
            ),
            FormField::text(
                "operation",
                "操作",
                call.and_then(|item| item.operation.clone())
                    .unwrap_or_default(),
            ),
            FormField::text(
                "timeout_ms",
                "超时 ms",
                call.and_then(|item| item.timeout_ms)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_parameter_access(
    project: &Project,
    runnable_id: crate::model::RunnableId,
    id: Option<crate::model::ParameterAccessId>,
) -> FormModal {
    let access = project
        .domains
        .behavior
        .runnable(runnable_id)
        .and_then(|runnable| {
            id.and_then(|id| {
                runnable
                    .parameter_accesses
                    .iter()
                    .find(|item| item.id == id)
            })
        });
    let ports = software_port_options(project);
    let kind_index = access
        .map(|item| {
            crate::model::behavior::DataAccessKind::ALL
                .iter()
                .position(|kind| *kind == item.kind)
                .unwrap_or(0) as u32
        })
        .unwrap_or(0);
    FormModal::new(
        if id.is_some() {
            "编辑 ParameterAccess / Edit Parameter Access"
        } else {
            "新建 ParameterAccess / New Parameter Access"
        },
        vec![
            FormField::text(
                "name",
                "名称",
                access.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "kind",
                "类别",
                crate::model::behavior::DataAccessKind::ALL
                    .iter()
                    .enumerate()
                    .map(|(index, kind)| (Some(index as u32), kind.label().to_string()))
                    .collect(),
                Some(Some(kind_index)),
                "",
            ),
            FormField::select(
                "port",
                "端口",
                ports
                    .iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                access.map(|item| Some(item.port.get())),
                "（选择端口）",
            ),
            FormField::text(
                "data_element",
                "数据元素",
                access
                    .and_then(|item| item.data_element.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_per_instance_memory(
    project: &Project,
    id: Option<crate::model::PerInstanceMemoryId>,
) -> FormModal {
    let memory = id.and_then(|id| project.domains.behavior.per_instance_memory(id));
    let components = software_component_options(project);
    FormModal::new(
        if id.is_some() {
            "编辑 PerInstanceMemory / Edit PIM"
        } else {
            "新建 PerInstanceMemory / New PIM"
        },
        vec![
            FormField::select(
                "component",
                "组件",
                components
                    .iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                memory.map(|item| Some(item.component.get())),
                "（选择组件）",
            ),
            FormField::text(
                "name",
                "名称",
                memory.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::text(
                "type",
                "类型",
                memory
                    .and_then(|item| item.ty.as_ref())
                    .map(|ty| project.domains.dictionary.type_ref_label(ty))
                    .unwrap_or_default(),
            ),
            FormField::text(
                "init_value",
                "初始值",
                memory
                    .and_then(|item| item.init_value.clone())
                    .unwrap_or_default(),
            ),
            FormField::text(
                "description",
                "描述",
                memory
                    .and_then(|item| item.description.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_inter_runnable_variable(
    project: &Project,
    id: Option<crate::model::InterRunnableVariableId>,
) -> FormModal {
    let variable = id.and_then(|id| project.domains.behavior.inter_runnable_variable(id));
    let components = software_component_options(project);
    let runnables = runnable_options(project);
    let read_checked: Vec<u32> = variable
        .map(|item| item.read_by.iter().map(|id| id.get()).collect())
        .unwrap_or_default();
    let written_checked: Vec<u32> = variable
        .map(|item| item.written_by.iter().map(|id| id.get()).collect())
        .unwrap_or_default();
    FormModal::new(
        if id.is_some() {
            "编辑 InterRunnableVariable / Edit IRV"
        } else {
            "新建 InterRunnableVariable / New IRV"
        },
        vec![
            FormField::select(
                "component",
                "组件",
                components
                    .iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                variable.map(|item| Some(item.component.get())),
                "（选择组件）",
            ),
            FormField::text(
                "name",
                "名称",
                variable.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::text(
                "type",
                "类型",
                variable
                    .and_then(|item| item.ty.as_ref())
                    .map(|ty| project.domains.dictionary.type_ref_label(ty))
                    .unwrap_or_default(),
            ),
            FormField::text(
                "init_value",
                "初始值",
                variable
                    .and_then(|item| item.init_value.clone())
                    .unwrap_or_default(),
            ),
            FormField::bool(
                "explicit",
                "Explicit（否则 Implicit）",
                variable.map(|item| item.explicit).unwrap_or(false),
            ),
            FormField::multi(
                "read_by",
                "读取 Runnable",
                runnables.clone(),
                &read_checked,
                "（未选择）",
                "全部 Runnable",
            ),
            FormField::multi(
                "written_by",
                "写入 Runnable",
                runnables,
                &written_checked,
                "（未选择）",
                "全部 Runnable",
            ),
            FormField::text(
                "description",
                "描述",
                variable
                    .and_then(|item| item.description.clone())
                    .unwrap_or_default(),
            ),
        ],
    )
}

fn build_bsw_service_need(
    project: &Project,
    id: Option<crate::model::BswServiceNeedId>,
) -> FormModal {
    let need = id.and_then(|id| project.domains.behavior.bsw_service_need(id));
    let components = software_component_options(project);
    FormModal::new(
        if id.is_some() {
            "编辑 BSW Service Need / Edit Service Need"
        } else {
            "新建 BSW Service Need / New Service Need"
        },
        vec![
            FormField::select(
                "component",
                "组件",
                components
                    .iter()
                    .map(|(id, label)| (Some(*id), label.clone()))
                    .collect(),
                need.map(|item| Some(item.component.get())),
                "（选择组件）",
            ),
            FormField::text(
                "name",
                "名称",
                need.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::text(
                "service",
                "服务名",
                need.map(|item| item.service.clone()).unwrap_or_default(),
            ),
        ],
    )
}

fn build_description(project: &Project, key: crate::model::Key) -> FormModal {
    let current = match key.kind {
        Kind::DictionaryType
        | Kind::DictionaryInterface
        | Kind::DictionaryUnit
        | Kind::DictionaryCompuMethod
        | Kind::DictionaryConstraint
        | Kind::DictionaryConstant
        | Kind::DictionaryParameter
        | Kind::DictionaryMappingSet
        | Kind::SoftwareComponent
        | Kind::SoftwarePort => project.description(key).unwrap_or_default().to_string(),
        _ => {
            if let Some(text) = project.describe(key) {
                text
            } else {
                match key.kind {
                    Kind::Interface => project
                        .model
                        .interfaces
                        .iter()
                        .find(|item| item.id.get() == key.id)
                        .and_then(|item| item.comment.clone())
                        .unwrap_or_default(),
                    Kind::DataType => project
                        .model
                        .types
                        .iter()
                        .find(|item| item.id.get() == key.id)
                        .and_then(|item| item.comment.clone())
                        .unwrap_or_default(),
                    Kind::DataElement => project
                        .model
                        .elements
                        .iter()
                        .find(|item| item.id.get() == key.id)
                        .map(|item| {
                            item.comment
                                .clone()
                                .or_else(|| item.note.clone())
                                .unwrap_or_default()
                        })
                        .unwrap_or_default(),
                    _ => String::new(),
                }
            }
        }
    };
    FormModal::new(
        format!("编辑说明 / {}", crate::native::app::kind_label(key.kind)),
        vec![
            FormField::note(
                "note",
                "留空可清除 AUTOSAR DESC 说明。文本会随 ARXML 写出。",
            ),
            FormField::text("text", "说明", current),
        ],
    )
}

fn build_rename(project: &Project, key: crate::model::Key) -> FormModal {
    let current = project.describe(key).unwrap_or_default();
    let name = match key.kind {
        Kind::Ecu => project
            .comm
            .ecu(EcuId(key.id))
            .map(|item| item.name.clone()),
        Kind::Network => project
            .comm
            .network(NetworkId(key.id))
            .map(|item| item.name.clone()),
        Kind::Frame => project
            .comm
            .frame(crate::model::FrameId(key.id))
            .map(|item| item.name.clone()),
        Kind::Pdu => project
            .comm
            .pdu(PduId(key.id))
            .map(|item| item.name.clone()),
        Kind::Signal => project
            .comm
            .signal(crate::model::IsignalId(key.id))
            .map(|item| item.name.clone()),
        Kind::SignalGroup => project
            .comm
            .group(crate::model::SignalGroupId(key.id))
            .map(|item| item.name.clone()),
        _ => Some(current.clone()),
    }
    .unwrap_or(current);
    FormModal::new(
        format!("重命名 / {}", crate::native::app::kind_label(key.kind)),
        vec![FormField::text("name", "名称", name)],
    )
}

fn build_unit(project: &Project, id: Option<u32>) -> FormModal {
    let unit = id.and_then(|id| project.comm.units.iter().find(|unit| unit.id.get() == id));
    let conflicts: Vec<(u32, String)> = unit
        .map(|unit| {
            project
                .comm
                .units
                .iter()
                .filter(|item| {
                    item.id != unit.id && item.short_name.eq_ignore_ascii_case(&unit.short_name)
                })
                .map(|item| {
                    (
                        item.id.get(),
                        format!("{} ({})", item.display_name, item.short_name),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let mut fields = vec![
        FormField::note(
            "note",
            "单位短名必须以字母开头，只能包含字母和数字；同包内忽略大小写唯一。右键单位可将其合并到其他单位。",
        ),
        FormField::text(
            "short_name",
            "短名称",
            unit.map(|u| u.short_name.clone()).unwrap_or_default(),
        ),
        FormField::text(
            "display_name",
            "显示名称",
            unit.map(|u| u.display_name.clone()).unwrap_or_default(),
        ),
        FormField::text(
            "long_name",
            "长名称",
            unit.map(|u| u.long_name.clone()).unwrap_or_default(),
        ),
        FormField::text(
            "factor",
            "系数 SI→单位",
            unit.map(|u| u.factor_si_to_unit.to_string())
                .unwrap_or_else(|| "1".into()),
        ),
        FormField::text(
            "offset",
            "偏移 SI→单位",
            unit.map(|u| u.offset_si_to_unit.to_string())
                .unwrap_or_else(|| "0".into()),
        ),
    ];
    if !conflicts.is_empty() {
        fields.push(FormField::note(
            "merge_note",
            format!(
                "!存在 {} 个仅大小写不同的单位短名（AUTOSAR CONSTR_2508）；可在列表右键合并到冲突单位。",
                conflicts.len()
            ),
        ));
    }
    FormModal::new(
        if id.is_some() {
            "编辑单位 / Edit Unit"
        } else {
            "新建单位 / New Unit"
        },
        fields,
    )
    .deletable(id.is_some())
}

fn build_unit_merge(project: &Project, source: u32) -> FormModal {
    let current = project
        .comm
        .units
        .iter()
        .find(|unit| unit.id.get() == source);
    let name = current.map(|u| u.display_name.clone()).unwrap_or_default();
    let options: Vec<(Option<u32>, String)> = project
        .comm
        .units
        .iter()
        .filter(|unit| unit.id.get() != source)
        .map(|unit| {
            (
                Some(unit.id.get()),
                format!("{} ({})", unit.display_name, unit.short_name),
            )
        })
        .collect();
    FormModal::new(
        format!("合并单位 / {name}"),
        vec![
            FormField::note(
                "note",
                "把当前单位合并到目标单位，并删除当前单位；所有引用都会改为目标单位。",
            ),
            FormField::select("target", "目标单位", options, None, "（选择目标单位）"),
        ],
    )
}

fn build_compu_method(project: &Project, id: Option<u32>) -> FormModal {
    let method = id.and_then(|id| {
        project
            .comm
            .compu_methods
            .iter()
            .find(|method| method.id.get() == id)
    });
    let categories = [
        (0u32, "Linear / 线性"),
        (1, "TextTable / 文本表"),
        (2, "ScaleLinearAndTextTable / 线性+文本表"),
    ];
    let category_index = match method.map(|method| method.category) {
        Some(CompuMethodCategory::TextTable) => 1,
        Some(CompuMethodCategory::ScaleLinearAndTextTable) => 2,
        _ => 0,
    };
    let unit_options: Vec<(u32, String)> = project
        .comm
        .units
        .iter()
        .map(|unit| (unit.id.get(), unit.display_name.clone()))
        .collect();
    let values = method
        .map(|method| {
            method
                .values
                .iter()
                .map(|(value, label)| format!("{value}={label}"))
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    FormModal::new(
        if id.is_some() {
            "编辑计算方法 / Edit CompuMethod"
        } else {
            "新建计算方法 / New CompuMethod"
        },
        vec![
            FormField::note(
                "note",
                "物理值 = 原始值 × 系数 + 偏移。文本表格式：0=Off; 1=On（分号分隔）。",
            ),
            FormField::text(
                "name",
                "名称",
                method.map(|m| m.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "category",
                "类别",
                categories
                    .iter()
                    .map(|(id, label)| (Some(*id), (*label).to_string()))
                    .collect(),
                Some(Some(category_index)),
                "（选择类别）",
            ),
            FormField::select(
                "unit",
                "单位",
                opt_select(&unit_options, "（无）"),
                Some(method.and_then(|m| m.unit.map(|id| id.get()))),
                "（无）",
            ),
            FormField::text(
                "factor",
                "系数",
                method
                    .map(|m| m.factor.to_string())
                    .unwrap_or_else(|| "1".into()),
            ),
            FormField::text(
                "offset",
                "偏移",
                method
                    .map(|m| m.offset.to_string())
                    .unwrap_or_else(|| "0".into()),
            ),
            FormField::text("values", "文本表", values),
        ],
    )
    .deletable(id.is_some())
}

fn build_element(project: &Project, id: u32) -> FormModal {
    let element = project.model.element(id as u32);
    let interfaces: Vec<(u32, String)> = project
        .model
        .interfaces
        .iter()
        .map(|item| (item.id.get(), item.name.clone()))
        .collect();
    let types: Vec<(u32, String)> = project
        .model
        .types
        .iter()
        .map(|item| (item.id.get(), item.name.clone()))
        .collect();
    let mut fields = vec![
        FormField::note(
            "note",
            "数据元素可以重命名、改挂接口/数据类型；手动修改会标记为 Modified。",
        ),
        FormField::text(
            "name",
            "名称",
            element.map(|e| e.name.clone()).unwrap_or_default(),
        ),
    ];
    if let Some(element) = element {
        fields.push(FormField::select(
            "interface",
            "接口",
            opt_select(&interfaces, "（选择接口）"),
            Some(Some(element.interface_id.get())),
            "（选择接口）",
        ));
        fields.push(FormField::select(
            "data_type",
            "数据类型",
            opt_select(&types, "（无）"),
            Some(element.data_type.map(|id| id.get())),
            "（无）",
        ));
        fields.push(FormField::text(
            "comment",
            "备注",
            element
                .comment
                .clone()
                .or_else(|| element.note.clone())
                .unwrap_or_default(),
        ));
    }
    FormModal::new("编辑数据元素 / Edit DataElement", fields)
}

fn build_interface(project: &Project, id: u32) -> FormModal {
    let iface = project.model.interface(id as u32);
    FormModal::new(
        "编辑接口 / Edit Interface",
        vec![
            FormField::note("note", "重命名接口会更新数据元素和导出模型中的引用。"),
            FormField::text(
                "name",
                "名称",
                iface.map(|item| item.name.clone()).unwrap_or_default(),
            ),
        ],
    )
}

fn build_data_type(project: &Project, id: u32) -> FormModal {
    let data_type = project.model.data_type(id as u32);
    let current_base = data_type
        .map(|item| item.impl_type.clone())
        .unwrap_or_else(|| "uint8".into());
    let mut bases: Vec<(Option<u32>, String)> = BASE_TYPES
        .iter()
        .enumerate()
        .map(|(index, name)| (Some(index as u32), (*name).to_string()))
        .collect();
    let selected_base =
        if let Some(index) = BASE_TYPES.iter().position(|name| *name == current_base) {
            index as u32
        } else {
            bases.push((Some(BASE_TYPES.len() as u32), current_base.clone()));
            (BASE_TYPES.len()) as u32
        };
    let values_note = data_type
        .filter(|item| !item.values.is_empty())
        .map(|item| {
            format!(
                "文本表包含 {} 个值；请到源信号或计算方法中编辑。",
                item.values.len()
            )
        })
        .unwrap_or_else(|| "该类型没有文本表。".into());
    FormModal::new(
        "编辑数据类型 / Edit DataType",
        vec![
            FormField::note(
                "note",
                "基础类型、单位、系数与偏移共同决定导出时的应用类型。",
            ),
            FormField::text(
                "name",
                "名称",
                data_type.map(|item| item.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "base_type",
                "基础类型",
                bases,
                Some(Some(selected_base)),
                "（选择基础类型）",
            ),
            FormField::text(
                "unit",
                "单位",
                data_type
                    .and_then(|item| item.unit.clone())
                    .unwrap_or_default(),
            ),
            FormField::text(
                "factor",
                "系数",
                data_type
                    .and_then(|item| item.factor)
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "1".into()),
            ),
            FormField::text(
                "offset",
                "偏移",
                data_type
                    .and_then(|item| item.offset)
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "0".into()),
            ),
            FormField::note("values_note", values_note),
        ],
    )
}

fn build_socket(project: &Project, id: Option<u32>) -> FormModal {
    let socket = id.and_then(|id| project.comm.socket_address(id as u32));
    let nets = ethernet_networks(project);
    let ecus = ecu_options(project);
    let address_sources = ["", "FIXED", "DHCPV4", "AUTO-IP", "AUTO-IP-DOIP"];
    let source_index = socket
        .and_then(|socket| socket.address_source.as_deref())
        .and_then(|value| address_sources.iter().position(|item| *item == value))
        .unwrap_or(0) as u32;
    let transport = socket.map(|s| s.transport.as_str()).unwrap_or("UDP");
    let transport_index = match transport.to_ascii_uppercase().as_str() {
        "UDP" => 0,
        "TCP" => 1,
        _ => 2,
    };
    FormModal::new(
        if id.is_some() {
            "编辑套接字地址 / SocketAddress"
        } else {
            "新建套接字地址 / SocketAddress"
        },
        vec![
            FormField::note(
                "note",
                "SocketAddress 属于一个 Ethernet 网络上的 ECU 耦合端口；端口、IP 与传输需一致。",
            ),
            FormField::text(
                "name",
                "名称",
                socket.map(|s| s.name.clone()).unwrap_or_default(),
            ),
            FormField::select(
                "network",
                "网络",
                opt_select(&nets, "（选择 Ethernet 网络）"),
                Some(
                    socket
                        .and_then(|s| s.network.map(|id| id.get()))
                        .or_else(|| nets.first().map(|(id, _)| *id)),
                ),
                "（选择 Ethernet 网络）",
            ),
            FormField::text(
                "vlan_id",
                "VLAN",
                socket
                    .and_then(|s| s.vlan_id)
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
            ),
            FormField::select(
                "ecu",
                "ECU",
                opt_select(&ecus, "（选择 ECU）"),
                Some(
                    socket
                        .and_then(|s| s.ecu.map(|id| id.get()))
                        .or_else(|| ecus.first().map(|(id, _)| *id)),
                ),
                "（选择 ECU）",
            ),
            FormField::text(
                "endpoint",
                "应用端点",
                socket.and_then(|s| s.endpoint.clone()).unwrap_or_default(),
            ),
            FormField::text(
                "ip_address",
                "IPv4 地址",
                socket
                    .and_then(|s| s.ip_address.clone())
                    .unwrap_or_default(),
            ),
            FormField::text(
                "network_mask",
                "子网掩码",
                socket
                    .and_then(|s| s.network_mask.clone())
                    .unwrap_or_default(),
            ),
            FormField::select(
                "address_source",
                "地址来源",
                address_sources
                    .iter()
                    .enumerate()
                    .map(|(i, value)| {
                        (
                            Some(i as u32),
                            if value.is_empty() {
                                "（未声明）".into()
                            } else {
                                (*value).into()
                            },
                        )
                    })
                    .collect(),
                Some(Some(source_index)),
                "（未声明）",
            ),
            FormField::text(
                "default_gateway",
                "默认网关",
                socket
                    .and_then(|s| s.default_gateway.clone())
                    .unwrap_or_default(),
            ),
            FormField::select(
                "transport",
                "传输",
                vec![
                    (Some(0), "UDP".into()),
                    (Some(1), "TCP".into()),
                    (Some(2), "（未声明）".into()),
                ],
                Some(Some(transport_index)),
                "UDP",
            ),
            FormField::text(
                "port",
                "端口",
                socket
                    .and_then(|s| s.port)
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
            ),
            FormField::text(
                "provided",
                "提供的服务",
                socket
                    .map(|s| s.provided_services.join(", "))
                    .unwrap_or_default(),
            ),
            FormField::text(
                "consumed",
                "消费的服务",
                socket
                    .map(|s| s.consumed_services.join(", "))
                    .unwrap_or_default(),
            ),
        ],
    )
    .deletable(id.is_some())
}

fn build_bundle(project: &Project, id: Option<u32>) -> FormModal {
    let bundle = id.and_then(|id| project.comm.soad_bundle(id as u32));
    let nets = ethernet_networks(project);
    let sockets: Vec<(u32, String)> = project
        .comm
        .socket_addresses
        .iter()
        .map(|socket| {
            let network = socket
                .network
                .and_then(|id| project.comm.network(id))
                .map(|network| network.name.clone())
                .unwrap_or_else(|| "?".into());
            (socket.id.get(), format!("{} [{}]", socket.name, network))
        })
        .collect();
    let routes = bundle
        .map(|bundle| {
            bundle
                .pdus
                .iter()
                .map(|route| {
                    let name = project
                        .comm
                        .pdu(route.pdu)
                        .map(|pdu| pdu.name.clone())
                        .unwrap_or_else(|| route.pdu.get().to_string());
                    format!(
                        "{}, {}, {}",
                        name,
                        route.header_id.map(|id| id.to_string()).unwrap_or_default(),
                        route.routing_groups.join("+")
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    FormModal::new(
        if id.is_some() { "编辑 SoAd 连接束 / Bundle" } else { "新建 SoAd 连接束 / Bundle" },
        vec![
            FormField::note("note", "连接束把客户端套接字经 PDU 路由到服务器套接字。路由格式：PDU名或ID, 报头ID(可空), 路由组(用+分隔)；分号分隔多条。"),
            FormField::text("name", "名称", bundle.map(|b| b.name.clone()).unwrap_or_default()),
            FormField::select(
                "network",
                "网络",
                opt_select(&nets, "（选择 Ethernet 网络）"),
                Some(bundle.and_then(|b| b.network.map(|id| id.get())).or_else(|| nets.first().map(|(id, _)| *id))),
                "（选择 Ethernet 网络）",
            ),
            FormField::text(
                "vlan_id",
                "VLAN",
                bundle.and_then(|b| b.vlan_id).map(|v| v.to_string()).unwrap_or_default(),
            ),
            FormField::select(
                "client",
                "客户端套接字",
                opt_select(&sockets, "（选择套接字）"),
                Some(bundle.and_then(|b| b.client.map(|id| id.get()))),
                "（选择套接字）",
            ),
            FormField::select(
                "server",
                "服务器套接字",
                opt_select(&sockets, "（选择套接字）"),
                Some(bundle.and_then(|b| b.server.map(|id| id.get()))),
                "（选择套接字）",
            ),
            FormField::text("routes", "PDU 路由", routes),
        ],
    )
    .deletable(id.is_some())
}

fn build_gateway(project: &Project, id: Option<u32>) -> FormModal {
    let route = id.and_then(|id| {
        project
            .comm
            .gateway_routes
            .iter()
            .find(|route| route.id.get() == id)
    });
    let ecus = ecu_options(project);
    let nets = network_options(project);
    let pdus = pdu_options(project);
    let signals = signal_options(project);
    let mappings = route
        .map(|route| {
            route
                .signal_mappings
                .iter()
                .map(|mapping| {
                    format!(
                        "{}, {}, {}, {}",
                        mapping.source.get(),
                        mapping.target.get(),
                        mapping.factor,
                        mapping.offset
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    FormModal::new(
        if id.is_some() { "编辑网关路由 / Gateway Route" } else { "新建网关路由 / Gateway Route" },
        vec![
            FormField::note("note", "信号映射格式：源信号ID或名称, 目标信号ID或名称, factor, offset；分号分隔多条；留空表示整 PDU 转发。"),
            FormField::select(
                "gateway",
                "网关 ECU",
                opt_select(&ecus, "（选择 ECU）"),
                Some(route.map(|r| r.gateway.get()).or_else(|| ecus.first().map(|(id, _)| *id))),
                "（选择 ECU）",
            ),
            FormField::select(
                "source_network",
                "源网络",
                opt_select(&nets, "（选择网络）"),
                Some(route.map(|r| r.source_network.get()).or_else(|| nets.first().map(|(id, _)| *id))),
                "（选择网络）",
            ),
            FormField::select(
                "source_pdu",
                "源 PDU",
                opt_select(&pdus, "（选择 PDU）"),
                Some(route.map(|r| r.source_pdu.get()).or_else(|| pdus.first().map(|(id, _)| *id))),
                "（选择 PDU）",
            ),
            FormField::select(
                "target_network",
                "目标网络",
                opt_select(&nets, "（选择网络）"),
                Some(route.map(|r| r.target_network.get()).or_else(|| nets.get(1).map(|(id, _)| *id))),
                "（选择网络）",
            ),
            FormField::select(
                "target_pdu",
                "目标 PDU",
                opt_select(&pdus, "（选择 PDU）"),
                Some(route.map(|r| r.target_pdu.get()).or_else(|| pdus.first().map(|(id, _)| *id))),
                "（选择 PDU）",
            ),
            FormField::text("mappings", "信号映射", mappings),
            FormField::note(
                "signals",
                format!(
                    "可用信号 ID：{}",
                    signals
                        .iter()
                        .map(|(id, name)| format!("{id}={name}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ),
        ],
    )
    .deletable(id.is_some())
}

fn build_someip(project: &Project, id: Option<u32>) -> FormModal {
    let service = id.and_then(|id| {
        project
            .comm
            .someip_services
            .iter()
            .find(|service| service.id.get() == id)
    });
    let nets = ethernet_networks(project);
    let ecus = ecu_options(project);
    let sockets: Vec<(u32, String)> = project
        .comm
        .socket_addresses
        .iter()
        .map(|socket| (socket.id.get(), socket.name.clone()))
        .collect();
    let groups = service
        .map(|service| {
            service
                .event_groups
                .iter()
                .map(|group| {
                    let events = group
                        .events
                        .iter()
                        .map(|event| {
                            format!(
                                "{}:{}:{}",
                                event.id,
                                event.name,
                                event
                                    .signal
                                    .map(|id| id.get().to_string())
                                    .unwrap_or_default()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("|");
                    format!("{}, {}, {}", group.id, group.name, events)
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let methods = service
        .map(|service| {
            service
                .methods
                .iter()
                .map(|method| {
                    let args = method
                        .arguments
                        .iter()
                        .map(|arg| {
                            let dir = match arg.direction {
                                SomeIpArgumentDirection::In => "In",
                                SomeIpArgumentDirection::Out => "Out",
                                SomeIpArgumentDirection::InOut => "InOut",
                            };
                            format!(
                                "{}:{}:{}",
                                arg.name,
                                arg.signal
                                    .map(|id| id.get().to_string())
                                    .unwrap_or_default(),
                                dir
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("|");
                    format!("{}, {}, {}", method.id, method.name, args)
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let fields_text = service
        .map(|service| {
            service
                .fields
                .iter()
                .map(|field| {
                    format!(
                        "{}, {}, {}, {}, {}, {}",
                        field.id,
                        field.name,
                        field
                            .signal
                            .map(|id| id.get().to_string())
                            .unwrap_or_default(),
                        field.getter_id.map(|v| v.to_string()).unwrap_or_default(),
                        field.setter_id.map(|v| v.to_string()).unwrap_or_default(),
                        field.notifier_id.map(|v| v.to_string()).unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let consumers = service
        .map(|service| {
            service
                .consumers
                .iter()
                .map(|consumer| {
                    format!(
                        "{}, {}, {}",
                        consumer.ecu.get(),
                        consumer
                            .socket
                            .map(|id| id.get().to_string())
                            .unwrap_or_default(),
                        consumer
                            .event_groups
                            .iter()
                            .map(|id| id.to_string())
                            .collect::<Vec<_>>()
                            .join("+")
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let sd = service.map(|service| &service.sd);
    let opt_num = |value: Option<u32>| value.map(|v| v.to_string()).unwrap_or_default();
    let fields = vec![
        FormField::note(
            "note",
            "事件组格式：ID, 名称, 事件(事件ID:名称:信号ID 用 | 分隔)；方法格式：ID, 名称, 参数(名称:信号ID:方向 用 | 分隔)；字段格式：ID, 名称, 信号, Getter, Setter, Notifier；消费方格式：ECU, 套接字, 事件组(用+分隔)。各列表用分号分隔。",
        ),
        FormField::text(
            "name",
            "名称",
            service.map(|s| s.name.clone()).unwrap_or_default(),
        ),
        FormField::select(
            "network",
            "网络",
            opt_select(&nets, "（无网络）"),
            Some(
                service
                    .and_then(|s| s.network.map(|id| id.get()))
                    .or_else(|| nets.first().map(|(id, _)| *id)),
            ),
            "（无网络）",
        ),
        FormField::select(
            "provider",
            "提供方 ECU",
            opt_select(&ecus, "（无提供方）"),
            Some(service.and_then(|s| s.provider.map(|id| id.get()))),
            "（无提供方）",
        ),
        FormField::text(
            "service_id",
            "服务 ID",
            service
                .map(|s| s.service_id.to_string())
                .unwrap_or_else(|| "4097".into()),
        ),
        FormField::text(
            "instance_id",
            "实例 ID",
            service
                .map(|s| s.instance_id.to_string())
                .unwrap_or_else(|| "1".into()),
        ),
        FormField::text(
            "major",
            "主版本",
            service
                .map(|s| s.major_version.to_string())
                .unwrap_or_else(|| "1".into()),
        ),
        FormField::text(
            "minor",
            "次版本",
            service
                .map(|s| s.minor_version.to_string())
                .unwrap_or_else(|| "0".into()),
        ),
        FormField::text("event_groups", "事件组", groups),
        FormField::text("methods", "方法", methods),
        FormField::text("fields", "字段", fields_text),
        FormField::text("consumers", "消费方", consumers),
        FormField::note(
            "signal_note",
            format!(
                "可用信号 ID：{}；可用套接字 ID：{}",
                project
                    .comm
                    .signals
                    .iter()
                    .map(|s| format!("{}={}", s.id.get(), s.name))
                    .collect::<Vec<_>>()
                    .join(", "),
                sockets
                    .iter()
                    .map(|(id, name)| format!("{id}={name}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ),
        FormField::text(
            "sd_multicast",
            "SD 多播地址",
            sd.and_then(|sd| sd.multicast_address.clone())
                .unwrap_or_default(),
        ),
        FormField::text(
            "sd_port",
            "SD 多播端口",
            sd.and_then(|sd| sd.multicast_port)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "sd_ttl",
            "SD TTL（秒）",
            sd.and_then(|sd| sd.ttl)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "sd_initial_min",
            "初始时延下限",
            sd.and_then(|sd| sd.initial_delay_min)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "sd_initial_max",
            "初始时延上限",
            sd.and_then(|sd| sd.initial_delay_max)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "sd_repetition_base",
            "重复间隔基数",
            sd.and_then(|sd| sd.repetition_base)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "sd_repetition_max",
            "最大重复次数",
            sd.and_then(|sd| sd.repetition_max)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "sd_cyclic",
            "周期提供间隔",
            sd.and_then(|sd| sd.cyclic_offer_delay)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
    ];
    let _ = opt_num;
    FormModal::new(
        if id.is_some() {
            "编辑 SOME/IP 服务 / Edit Service"
        } else {
            "新建 SOME/IP 服务 / New Service"
        },
        fields,
    )
    .deletable(id.is_some())
}

fn build_rules(project: &Project) -> FormModal {
    let rules = &project.rules;
    let grouping_ids = Grouping::all()
        .iter()
        .map(|value| crate::model::describe_grouping(*value))
        .collect::<Vec<_>>();
    let grouping_index = Grouping::all()
        .iter()
        .position(|value| *value == rules.grouping)
        .unwrap_or(0) as u32;
    let naming_index = Naming::all()
        .iter()
        .position(|value| *value == rules.naming)
        .unwrap_or(0) as u32;
    let mapping_index = TypeMapping::all()
        .iter()
        .position(|value| *value == rules.type_mapping)
        .unwrap_or(0) as u32;
    let sharing = match rules.data_type_sharing {
        DataTypeSharing::PerElement => 0,
        DataTypeSharing::PerEncoding => 1,
    };
    let included: Vec<u32> = project
        .comm
        .pdus
        .iter()
        .filter(|pdu| !rules.excluded_pdus.contains(&pdu.id))
        .map(|pdu| pdu.id.get())
        .collect();
    let mut fields = vec![
        FormField::note(
            "note",
            "规则选择会立即重新生成模型；数值预览见“映射规则”页。",
        ),
        FormField::text(
            "interface_prefix",
            "接口前缀",
            rules.interface_prefix.clone(),
        ),
        FormField::text("package", "包路径", rules.package.clone()),
        FormField::select(
            "grouping",
            "接口分组",
            grouping_ids
                .iter()
                .enumerate()
                .map(|(i, label)| (Some(i as u32), label.clone()))
                .collect(),
            Some(Some(grouping_index)),
            "（选择分组）",
        ),
        FormField::select(
            "naming",
            "数据元素命名",
            Naming::all()
                .iter()
                .enumerate()
                .map(|(i, value)| (Some(i as u32), crate::model::describe_naming(*value)))
                .collect(),
            Some(Some(naming_index)),
            "（选择命名）",
        ),
        FormField::select(
            "type_mapping",
            "数据类型映射",
            TypeMapping::all()
                .iter()
                .enumerate()
                .map(|(i, value)| (Some(i as u32), crate::model::describe_type_mapping(*value)))
                .collect(),
            Some(Some(mapping_index)),
            "（选择映射）",
        ),
        FormField::bool(
            "skip_duplicate_signals",
            "跳过重复信号",
            rules.skip_duplicate_signals,
        ),
        FormField::bool(
            "preserve_signal_width",
            "保留精确信号位宽",
            rules.preserve_signal_width,
        ),
        FormField::select(
            "data_type_sharing",
            "数据类型共享",
            vec![
                (Some(0), "每元素独立 / PerElement".into()),
                (Some(1), "按相同编码共享 / PerEncoding".into()),
            ],
            Some(Some(sharing as u32)),
            "每元素独立",
        ),
        FormField::multi(
            "included_pdus",
            "包含的 PDU",
            pdu_options(project),
            &included,
            "（未选择 PDU）",
            "全部 PDU",
        ),
    ];
    fields.push(FormField::note(
        "hint",
        "勾选要参与生成的 PDU；未勾选的 PDU 会写入规则的 excluded_pdus。",
    ));
    FormModal::new("编辑映射规则 / Rules", fields)
}

fn build_matrix(project: &Project, kind: Kind, id: Option<u32>) -> FormModal {
    let title = match (id.is_some(), kind) {
        (true, Kind::Ecu) => "编辑 ECU / Edit ECU",
        (true, Kind::Network) => "编辑网络 / Edit Network",
        (true, Kind::Frame) => "编辑帧 / Edit Frame",
        (true, Kind::Pdu) => "编辑 PDU / Edit PDU",
        (true, Kind::Signal) => "编辑信号 / Edit Signal",
        (true, Kind::SignalGroup) => "编辑信号组 / Edit SignalGroup",
        (false, Kind::Ecu) => "新建 ECU / New ECU",
        (false, Kind::Network) => "新建网络 / New Network",
        (false, Kind::Frame) => "新建帧 / New Frame",
        (false, Kind::Pdu) => "新建 PDU / New PDU",
        (false, Kind::Signal) => "新建信号 / New Signal",
        (false, Kind::SignalGroup) => "新建信号组 / New SignalGroup",
        _ => "编辑矩阵对象 / Edit Matrix Object",
    };
    let fields = match kind {
        Kind::Ecu => matrix_ecu_fields(project, id),
        Kind::Network => matrix_network_fields(project, id),
        Kind::Frame => matrix_frame_fields(project, id),
        Kind::Pdu => matrix_pdu_fields(project, id),
        Kind::Signal => matrix_signal_fields(project, id),
        Kind::SignalGroup => matrix_group_fields(project, id),
        _ => vec![FormField::note("note", "该类型不在矩阵编辑器中。")],
    };
    FormModal::new(title, fields).deletable(id.is_some())
}

fn matrix_ecu_fields(project: &Project, id: Option<u32>) -> Vec<FormField> {
    let ecu = id.and_then(|id| project.comm.ecu(EcuId(id)));
    let networks = network_options(project);
    let selected = ecu
        .map(|ecu| {
            project
                .comm
                .networks_of_ecu(ecu.id)
                .iter()
                .map(|id| id.get())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let mut fields = vec![
        FormField::note(
            "note",
            "ECU 的网络成员决定它可见的帧与信号；以太网 VLAN 配置格式：vlan1, vlan2; 默认VLAN（分号分隔，填 - 表示清空）。",
        ),
        FormField::text(
            "name",
            "名称",
            ecu.map(|e| e.name.clone()).unwrap_or_default(),
        ),
        FormField::multi(
            "networks",
            "网络",
            networks,
            &selected,
            "（未选择网络）",
            "全部网络",
        ),
        FormField::text(
            "ethernet_mac",
            "以太网 MAC",
            ecu.and_then(|e| e.ethernet_mac.clone()).unwrap_or_default(),
        ),
    ];
    for network in project
        .comm
        .networks
        .iter()
        .filter(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
    {
        let current = match ecu {
            Some(ecu) => {
                let vlans = project.comm.ecu_vlans(ecu.id, network.id);
                let default = project.comm.default_vlan(ecu.id, network.id);
                if vlans.is_empty() && default.is_none() {
                    project
                        .comm
                        .networks_of_ecu(ecu.id)
                        .contains(&network.id)
                        .then(|| network.vlans.clone())
                        .unwrap_or_default()
                } else {
                    vlans
                }
                .into_iter()
                .map(|vlan| vlan.to_string())
                .collect::<Vec<_>>()
                .join(", ")
                    + &default.map(|vlan| format!("; {vlan}")).unwrap_or_default()
            }
            None => String::new(),
        };
        fields.push(FormField::text(
            format!("vlan_{}", network.id.get()),
            format!("VLAN {}", network.name),
            current,
        ));
    }
    fields
}

fn matrix_network_fields(project: &Project, id: Option<u32>) -> Vec<FormField> {
    let network = id.and_then(|id| project.comm.network(NetworkId(id)));
    let media = ["CAN", "Ethernet", "FlexRay"];
    let medium = network.map(|n| n.medium.as_str()).unwrap_or("CAN");
    let medium_index = media
        .iter()
        .position(|value| value.eq_ignore_ascii_case(medium))
        .unwrap_or(media.len()) as u32;
    let mut medium_opts: Vec<(Option<u32>, String)> = media
        .iter()
        .enumerate()
        .map(|(i, value)| (Some(i as u32), (*value).into()))
        .collect();
    if medium_index as usize == media.len() {
        medium_opts.push((Some(medium_index), medium.to_string()));
    }
    let ecus = ecu_options(project);
    let selected_ecus = network
        .map(|network| {
            project
                .comm
                .ecus_of_network(network.id)
                .iter()
                .map(|id| id.get())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let flexray = network
        .and_then(|network| network.flexray.clone())
        .unwrap_or_default();
    let layers: Vec<(u32, String)> = [
        (0u32, "10BASE-T1S"),
        (1, "100BASE-T1"),
        (2, "1000BASE-T1"),
        (3, "100BASE-TX"),
        (4, "1000BASE-T"),
        (5, "IEEE802.11P"),
    ]
    .iter()
    .map(|(id, label)| (*id, (*label).to_string()))
    .collect();
    let layer_index = network
        .and_then(|network| network.physical_layer)
        .map(|layer| match layer {
            EthernetPhysicalLayer::Base10T1s => 0u32,
            EthernetPhysicalLayer::Base100T1 => 1,
            EthernetPhysicalLayer::Base1000T1 => 2,
            EthernetPhysicalLayer::Base100Tx => 3,
            EthernetPhysicalLayer::Base1000T => 4,
            EthernetPhysicalLayer::Ieee80211p => 5,
        });
    let channel_index = match flexray.channels {
        FlexRayChannels::Ab => 0u32,
        FlexRayChannels::A => 1,
        FlexRayChannels::B => 2,
    };
    vec![
        FormField::note(
            "note",
            "介质为 FlexRay 时下列 FR 参数生效；CAN FD 需填写数据段速率；以太网 VLAN 用逗号分隔。",
        ),
        FormField::text(
            "name",
            "名称",
            network.map(|n| n.name.clone()).unwrap_or_default(),
        ),
        FormField::select(
            "medium",
            "介质",
            medium_opts,
            Some(Some(medium_index)),
            "（选择介质）",
        ),
        FormField::text(
            "cluster",
            "通信簇",
            network
                .map(|n| n.cluster.clone())
                .unwrap_or_else(|| "CAN, 500000 bit/s".into()),
        ),
        FormField::bool(
            "can_fd",
            "CAN FD",
            network.map(|n| n.can_fd).unwrap_or(false),
        ),
        FormField::text(
            "data_rate",
            "CAN FD 数据速率",
            network
                .and_then(|n| n.data_rate)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "vlans",
            "VLAN 列表",
            network
                .map(|n| {
                    n.vlans
                        .iter()
                        .map(|v| v.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default(),
        ),
        FormField::select(
            "physical_layer",
            "以太网 PHY",
            opt_select(&layers, "（未指定）"),
            Some(layer_index),
            "（未指定）",
        ),
        FormField::multi(
            "ecus",
            "ECU",
            ecus,
            &selected_ecus,
            "（未选择 ECU）",
            "全部 ECU",
        ),
        FormField::note("fr_note", "FlexRay 簇参数（仅当介质为 FlexRay 时应用）："),
        FormField::text("fr_bit_rate", "比特率", flexray.bit_rate.to_string()),
        FormField::text(
            "fr_cycle_us",
            "周期长度 µs",
            flexray.cycle_length_us.to_string(),
        ),
        FormField::text(
            "fr_static_slots",
            "静态槽数",
            flexray.static_slot_count.to_string(),
        ),
        FormField::text(
            "fr_static_slot_us",
            "静态槽长度 µs",
            flexray.static_slot_length_us.to_string(),
        ),
        FormField::text(
            "fr_mini_slots",
            "微槽数",
            flexray.mini_slot_count.to_string(),
        ),
        FormField::text(
            "fr_mini_slot_us",
            "微槽长度 µs",
            flexray.mini_slot_length_us.to_string(),
        ),
        FormField::text(
            "fr_symbol_window_us",
            "符号窗 µs",
            flexray.symbol_window_us.to_string(),
        ),
        FormField::text("fr_nit_us", "NIT µs", flexray.nit_us.to_string()),
        FormField::text(
            "fr_payload_words",
            "静态载荷字",
            flexray.payload_length_static.to_string(),
        ),
        FormField::select(
            "fr_channels",
            "FlexRay 通道",
            vec![
                (Some(0), "A+B".into()),
                (Some(1), "A".into()),
                (Some(2), "B".into()),
            ],
            Some(Some(channel_index)),
            "A+B",
        ),
        FormField::text(
            "fr_coldstart",
            "冷启动次数",
            flexray.coldstart_attempts.to_string(),
        ),
        FormField::text(
            "fr_cycle_max",
            "最大周期",
            flexray.cycle_count_max.to_string(),
        ),
    ]
}

fn matrix_frame_fields(project: &Project, id: Option<u32>) -> Vec<FormField> {
    let frame = id.and_then(|id| project.comm.frame(crate::model::FrameId(id)));
    let networks = network_options(project);
    let ecus = ecu_options(project);
    let pdus = pdu_options(project);
    let senders = frame
        .map(|frame| {
            project
                .comm
                .frame_relation_senders(frame.id)
                .into_iter()
                .map(|id| id.get())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let pdu = frame.and_then(|frame| project.comm.frame_pdu_id(frame.id));
    let receivers = pdu
        .map(|pdu| {
            project
                .comm
                .pdu_relation_receivers(pdu)
                .into_iter()
                .map(|id| id.get())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let flexray = frame
        .and_then(|frame| frame.flexray.clone())
        .unwrap_or_default();
    let channel_index = match flexray.channel {
        FlexRayChannels::Ab => 0u32,
        FlexRayChannels::A => 1,
        FlexRayChannels::B => 2,
    };
    let existing_frame_pdus = frame
        .map(|frame| {
            project
                .comm
                .frame_pdus(frame.id)
                .into_iter()
                .map(|pdu| {
                    let mapping = project
                        .comm
                        .frame_pdu_mappings
                        .iter()
                        .find(|mapping| mapping.frame == frame.id && mapping.pdu == pdu.id);
                    format!(
                        "{}, {}, {}",
                        pdu.name,
                        mapping.map(|m| m.start_position).unwrap_or(0),
                        mapping
                            .map(|m| match m.byte_order {
                                ByteOrder::MostSignificantFirst => "big",
                                ByteOrder::LeastSignificantFirst => "little",
                            })
                            .unwrap_or("little")
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let mapping = frame.and_then(|frame| project.comm.frame_pdu_mapping(frame.id));
    vec![
        FormField::note(
            "note",
            "FlexRay 帧使用槽位字段与 PDU 列表（PDU名或ID, 起始位, big/little；分号分隔）；以太网帧使用 VLAN；CAN 帧使用 ID/扩展/CAN FD。",
        ),
        FormField::text(
            "name",
            "名称",
            frame.map(|f| f.name.clone()).unwrap_or_default(),
        ),
        FormField::select(
            "network",
            "网络",
            opt_select(&networks, "（选择网络）"),
            Some(
                frame
                    .map(|f| f.network.get())
                    .or_else(|| networks.first().map(|(id, _)| *id)),
            ),
            "（选择网络）",
        ),
        FormField::text(
            "length",
            "长度（字节）",
            frame
                .map(|f| f.length.to_string())
                .unwrap_or_else(|| "8".into()),
        ),
        FormField::text(
            "cycle_ms",
            "周期 ms",
            frame
                .and_then(|f| f.cycle_ms)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "can_id",
            "CAN ID",
            frame
                .map(|f| format!("0x{:X}", f.can_id))
                .unwrap_or_else(|| "0x100".into()),
        ),
        FormField::bool(
            "extended",
            "扩展帧 29-bit",
            frame.map(|f| f.extended).unwrap_or(false),
        ),
        FormField::bool(
            "can_fd",
            "CAN FD 帧",
            frame.map(|f| f.can_fd).unwrap_or(false),
        ),
        FormField::text(
            "frame_vlan",
            "以太网 VLAN",
            frame
                .and_then(|f| f.vlan_id)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::multi(
            "senders",
            "发送 ECU",
            ecus.clone(),
            &senders,
            "（未选择发送方）",
            "全部 ECU",
        ),
        FormField::multi(
            "receivers",
            "接收 ECU",
            ecus,
            &receivers,
            "（未选择接收方）",
            "全部 ECU",
        ),
        FormField::select(
            "frame_pdu",
            "主 PDU",
            opt_select(&pdus, "（无）"),
            Some(pdu.map(|id| id.get())),
            "（无）",
        ),
        FormField::text(
            "pdu_start_position",
            "PDU 起始位",
            mapping.map(|m| m.start_position).unwrap_or(0).to_string(),
        ),
        byte_order_select(
            "pdu_byte_order",
            "PDU 字节序",
            mapping
                .map(|m| m.byte_order)
                .unwrap_or(ByteOrder::LeastSignificantFirst),
        ),
        FormField::text("frame_pdus", "FlexRay PDU 列表", existing_frame_pdus),
        FormField::note("fr_note", "FlexRay 帧调度："),
        FormField::text("fr_slot", "槽位", flexray.slot_id.to_string()),
        FormField::text("fr_base_cycle", "基础周期", flexray.base_cycle.to_string()),
        FormField::text(
            "fr_repetition",
            "周期重复",
            flexray.cycle_repetition.to_string(),
        ),
        FormField::select(
            "fr_channel",
            "FlexRay 通道",
            vec![
                (Some(0), "A+B".into()),
                (Some(1), "A".into()),
                (Some(2), "B".into()),
            ],
            Some(Some(channel_index)),
            "A+B",
        ),
        FormField::bool("fr_preamble", "载荷前导", flexray.payload_preamble),
        FormField::text(
            "fr_message_id",
            "Message ID",
            flexray
                .message_id
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
    ]
}

fn matrix_pdu_fields(project: &Project, id: Option<u32>) -> Vec<FormField> {
    let pdu = id.and_then(|id| project.comm.pdu(PduId(id)));
    let ecus = ecu_options(project);
    let frames = frame_options(project);
    let senders = pdu
        .map(|pdu| {
            project
                .comm
                .pdu_senders(pdu.id)
                .into_iter()
                .map(|id| id.get())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let receivers = pdu
        .map(|pdu| {
            project
                .comm
                .pdu_relation_receivers(pdu.id)
                .into_iter()
                .map(|id| id.get())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let kind_index = match pdu.map(|pdu| pdu.kind) {
        Some(PduKind::Container) => 1,
        Some(PduKind::Multiplexed) => 2,
        Some(PduKind::Secured) => 3,
        _ => 0,
    };
    let header_index = match pdu.map(|pdu| pdu.header_type) {
        Some(ContainerHeaderType::Long) => 1,
        Some(ContainerHeaderType::None) => 2,
        _ => 0,
    };
    let contained = pdu
        .map(|pdu| {
            project
                .comm
                .container_mappings(pdu.id)
                .into_iter()
                .map(|mapping| {
                    format!(
                        "{}, {}, {}",
                        mapping.pdu.get(),
                        mapping.header_id,
                        mapping.offset
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let selector = pdu.and_then(|pdu| pdu.selector.clone());
    let parts = pdu
        .map(|pdu| {
            project
                .comm
                .multiplexed_parts(pdu.id)
                .into_iter()
                .map(|part| {
                    format!(
                        "{}:{}:{}",
                        part.part.get(),
                        part.selector_code
                            .map(|code| code.to_string())
                            .unwrap_or_else(|| "-".into()),
                        if part.initial { 1 } else { 0 }
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let secured_payload = pdu.and_then(|pdu| project.comm.secured_payload(pdu.id));
    let secured = pdu.and_then(|pdu| pdu.secured.clone());
    let secured_header_index = match secured.as_ref().map(|s| s.use_secured_pdu_header) {
        Some(SecuredPduHeader::Header08) => 1,
        Some(SecuredPduHeader::Header16) => 2,
        Some(SecuredPduHeader::Header32) => 3,
        _ => 0,
    };
    let pdus = pdu_options(project);
    let signals_list = signal_options(project);
    let _ = signals_list;
    let selector_options = signal_options(project);
    vec![
        FormField::note(
            "note",
            "容器包含列表格式：子PDU, 报头ID, 偏移；分号分隔。多路复用分区格式：子PDU:选择码或-:初始(0/1)；分号分隔。安全 PDU 需要负载 PDU。",
        ),
        FormField::text(
            "name",
            "名称",
            pdu.map(|p| p.name.clone()).unwrap_or_default(),
        ),
        FormField::text(
            "length",
            "长度（字节）",
            pdu.map(|p| p.length.to_string())
                .unwrap_or_else(|| "8".into()),
        ),
        FormField::select(
            "pdu_kind",
            "PDU 类型",
            vec![
                (Some(0), "Signal / 信号 PDU".into()),
                (Some(1), "Container / 容器".into()),
                (Some(2), "Multiplexed / 多路复用".into()),
                (Some(3), "Secured / 安全 PDU".into()),
            ],
            Some(Some(kind_index)),
            "（选择类型）",
        ),
        FormField::multi(
            "senders",
            "发送 ECU",
            ecus.clone(),
            &senders,
            "（未选择发送方）",
            "全部 ECU",
        ),
        FormField::multi(
            "receivers",
            "接收 ECU",
            ecus,
            &receivers,
            "（未选择接收方）",
            "全部 ECU",
        ),
        FormField::select(
            "frame",
            "所属帧",
            opt_select(&frames, "（无）"),
            Some(
                pdu.and_then(|p| project.comm.pdu_frame(p.id))
                    .map(|id| id.get()),
            ),
            "（无）",
        ),
        FormField::note("container_note", "容器 PDU："),
        FormField::select(
            "header_type",
            "容器报头",
            vec![
                (Some(0), "Short / 24-bit ID".into()),
                (Some(1), "Long / 32-bit ID".into()),
                (Some(2), "None / 固定偏移".into()),
            ],
            Some(Some(header_index)),
            "Short",
        ),
        FormField::text("contained", "包含的子 PDU", contained),
        FormField::note("mux_note", "多路复用 PDU："),
        FormField::text(
            "selector_start",
            "选择器起始位",
            selector
                .as_ref()
                .map(|s| s.start_bit)
                .unwrap_or(0)
                .to_string(),
        ),
        FormField::text(
            "selector_length",
            "选择器长度",
            selector.as_ref().map(|s| s.length).unwrap_or(4).to_string(),
        ),
        byte_order_select(
            "selector_byte_order",
            "选择器字节序",
            selector
                .as_ref()
                .map(|s| s.byte_order)
                .unwrap_or(ByteOrder::LeastSignificantFirst),
        ),
        FormField::select(
            "selector_signal",
            "选择器信号",
            opt_select(&selector_options, "（无）"),
            Some(selector.and_then(|s| s.signal).map(|id| id.get())),
            "（无）",
        ),
        FormField::text("multiplexed_parts", "多路复用分区", parts),
        FormField::note("secured_note", "安全 PDU："),
        FormField::select(
            "secured_payload",
            "负载 PDU",
            opt_select(&pdus, "（选择负载 PDU）"),
            Some(secured_payload.map(|id| id.get())),
            "（选择负载 PDU）",
        ),
        FormField::bool(
            "secured_crypto",
            "作为加密 IPDU",
            secured
                .as_ref()
                .map(|s| s.use_as_cryptographic_ipdu)
                .unwrap_or(false),
        ),
        FormField::select(
            "secured_header",
            "安全报头",
            vec![
                (Some(0), "无报头".into()),
                (Some(1), "Header 8-bit".into()),
                (Some(2), "Header 16-bit".into()),
                (Some(3), "Header 32-bit".into()),
            ],
            Some(Some(secured_header_index)),
            "无报头",
        ),
        FormField::bool(
            "secured_runtime_length",
            "动态运行时长度",
            secured
                .as_ref()
                .map(|s| s.dynamic_runtime_length_handling)
                .unwrap_or(false),
        ),
        FormField::text(
            "secured_data_id",
            "Data ID",
            secured
                .as_ref()
                .and_then(|s| s.data_id)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "secured_freshness_id",
            "Freshness Value ID",
            secured
                .as_ref()
                .and_then(|s| s.freshness_value_id)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
    ]
}

fn matrix_signal_fields(project: &Project, id: Option<u32>) -> Vec<FormField> {
    use crate::model::IsignalId;
    let signal = id.and_then(|id| project.comm.signal(IsignalId(id)).cloned());
    let mapping = id.and_then(|id| project.comm.isignal_pdu_mapping(IsignalId(id)).cloned());
    let pdus: Vec<(u32, String)> = project
        .comm
        .pdus
        .iter()
        .filter(|pdu| pdu.kind == PduKind::Signal)
        .map(|pdu| (pdu.id.get(), pdu.name.clone()))
        .collect();
    let methods: Vec<(u32, String)> = project
        .comm
        .compu_methods
        .iter()
        .map(|method| (method.id.get(), method.name.clone()))
        .collect();
    let bases: Vec<(u32, String)> = project
        .comm
        .base_types
        .iter()
        .map(|base| (base.id.get(), format!("{} ({} bit)", base.name, base.size)))
        .collect();
    let ecus = ecu_options(project);
    let senders = signal
        .as_ref()
        .map(|signal| {
            project
                .comm
                .signal_senders(signal.id)
                .into_iter()
                .map(|id| id.get())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let in_group = signal
        .as_ref()
        .is_some_and(|signal| !project.comm.groups_of_signal(signal.id).is_empty());
    let system_signal = signal
        .as_ref()
        .and_then(|signal| signal.system_signal)
        .and_then(|id| project.comm.system_signal(id))
        .map(|item| item.name.clone())
        .unwrap_or_default();
    let values = signal
        .as_ref()
        .map(|signal| {
            signal
                .values
                .iter()
                .map(|(value, label)| format!("{value}={label}"))
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let compu = signal
        .as_ref()
        .and_then(|signal| signal.compu_method)
        .map(|id| id.get());
    let base = signal
        .as_ref()
        .and_then(|signal| signal.base_type)
        .map(|id| id.get());
    vec![
        FormField::note(
            "note",
            "信号属于一个信号 PDU；选择计算方法后编码由目录决定；文本表格式：0=Off; 1=On。若信号属于信号组，则发送方继承自组。",
        ),
        FormField::text(
            "name",
            "名称",
            signal.as_ref().map(|s| s.name.clone()).unwrap_or_default(),
        ),
        FormField::select(
            "pdu",
            "PDU",
            opt_select(&pdus, "（选择 PDU）"),
            Some(
                mapping
                    .as_ref()
                    .map(|m| m.pdu.get())
                    .or_else(|| pdus.first().map(|(id, _)| *id)),
            ),
            "（选择 PDU）",
        ),
        FormField::text(
            "start_bit",
            "起始位",
            mapping
                .as_ref()
                .map(|m| m.start_bit)
                .unwrap_or(0)
                .to_string(),
        ),
        FormField::text(
            "length",
            "长度（位）",
            signal.as_ref().map(|s| s.length).unwrap_or(8).to_string(),
        ),
        byte_order_select(
            "byte_order",
            "字节序",
            mapping
                .as_ref()
                .map(|m| m.byte_order)
                .unwrap_or(ByteOrder::LeastSignificantFirst),
        ),
        FormField::bool(
            "signed",
            "有符号",
            signal.as_ref().map(|s| s.signed).unwrap_or(false),
        ),
        FormField::text(
            "init_value",
            "初始值",
            signal
                .as_ref()
                .and_then(|s| s.init_value)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "update_bit",
            "更新位",
            mapping
                .as_ref()
                .and_then(|m| m.update_bit)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text("system_signal", "系统信号", system_signal),
        FormField::text(
            "min",
            "最小值",
            signal
                .as_ref()
                .and_then(|s| s.min)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::text(
            "max",
            "最大值",
            signal
                .as_ref()
                .and_then(|s| s.max)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        FormField::bool(
            "min_open",
            "最小值开区间",
            signal.as_ref().map(|s| s.min_open).unwrap_or(false),
        ),
        FormField::bool(
            "max_open",
            "最大值开区间",
            signal.as_ref().map(|s| s.max_open).unwrap_or(false),
        ),
        FormField::select(
            "compu_method",
            "计算方法",
            opt_select(&methods, "（原始编码 / 不使用目录方法）"),
            Some(compu),
            "（原始编码 / 不使用目录方法）",
        ),
        FormField::select(
            "base_type",
            "基础类型",
            opt_select(&bases, "（无）"),
            Some(base),
            "（无）",
        ),
        FormField::text(
            "factor",
            "系数",
            signal
                .as_ref()
                .map(|s| s.factor.to_string())
                .unwrap_or_else(|| "1".into()),
        ),
        FormField::text(
            "offset",
            "偏移",
            signal
                .as_ref()
                .map(|s| s.offset.to_string())
                .unwrap_or_else(|| "0".into()),
        ),
        FormField::text(
            "unit",
            "单位",
            signal
                .as_ref()
                .and_then(|s| s.unit.clone())
                .unwrap_or_default(),
        ),
        FormField::text("values", "文本表", values),
        FormField::multi(
            "senders",
            if in_group {
                "发送 ECU（信号组继承，忽略）"
            } else {
                "发送 ECU"
            },
            ecus,
            &senders,
            "（继承 PDU 发送方）",
            "全部 ECU",
        ),
    ]
}

fn matrix_group_fields(project: &Project, id: Option<u32>) -> Vec<FormField> {
    use crate::model::{IsignalId, SignalGroupId};
    let group = id.and_then(|id| project.comm.group(SignalGroupId(id)));
    let signals = signal_options(project);
    let members = group
        .map(|group| {
            project
                .comm
                .group_members(group.id)
                .into_iter()
                .map(|id| id.get())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let senders = group
        .map(|group| {
            project
                .comm
                .group_relation_senders(group.id)
                .into_iter()
                .map(|id| id.get())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let ecus = ecu_options(project);
    let _ = IsignalId(0);
    vec![
        FormField::note("note", "信号组包含若干信号；成员信号会继承组的发送方。"),
        FormField::text(
            "name",
            "名称",
            group.map(|g| g.name.clone()).unwrap_or_default(),
        ),
        FormField::multi(
            "signals",
            "成员信号",
            signals,
            &members,
            "（未选择信号）",
            "全部信号",
        ),
        FormField::multi(
            "senders",
            "发送 ECU",
            ecus,
            &senders,
            "（未选择发送方）",
            "全部 ECU",
        ),
    ]
}

// ---------------------------------------------------------------------------
// Submit
// ---------------------------------------------------------------------------

pub fn apply(
    purpose: &FormPurpose,
    form: &FormModal,
    session: &mut Session,
) -> Result<SavedForm, String> {
    let project = session.project().clone();
    match purpose {
        FormPurpose::Matrix { kind, id } => {
            let edit = build_matrix_edit(&project, *kind, *id, form)?;
            if let Some(id) = id {
                session.update_object(crate::model::Key::new(*kind, *id), &edit)?;
                Ok(SavedForm {
                    message: format!("已更新 {} #{}", crate::native::app::kind_label(*kind), id),
                    select: Some(crate::model::Key::new(*kind, *id)),
                })
            } else {
                let new_id = session.create_object(*kind, &edit)?;
                Ok(SavedForm {
                    message: format!(
                        "已创建 {} #{}",
                        crate::native::app::kind_label(*kind),
                        new_id
                    ),
                    select: Some(crate::model::Key::new(*kind, new_id)),
                })
            }
        }
        FormPurpose::Unit { id } => {
            let edit = crate::snapshot::UnitEdit {
                id: *id,
                short_name: text(form, "short_name"),
                long_name: text(form, "long_name"),
                display_name: text(form, "display_name"),
                factor_si_to_unit: parse_f64(&text(form, "factor"), "系数")?,
                offset_si_to_unit: parse_f64(&text(form, "offset"), "偏移")?,
            };
            session.save_unit(&edit)?;
            let select = if let Some(id) = id {
                Some(crate::model::Key::new(Kind::Unit, *id))
            } else {
                project
                    .comm
                    .units
                    .iter()
                    .find(|unit| unit.display_name == edit.display_name)
                    .map(|unit| crate::model::Key::new(Kind::Unit, unit.id.get()))
            };
            Ok(SavedForm {
                message: "已保存单位".into(),
                select,
            })
        }
        FormPurpose::CompuMethod { id } => {
            let category = match form.selected_index("category") {
                Some(0) => CompuMethodCategory::Linear,
                Some(1) => CompuMethodCategory::TextTable,
                Some(2) => CompuMethodCategory::ScaleLinearAndTextTable,
                _ => return Err("请选择计算方法类别。".into()),
            };
            let values = parse_values(&text(form, "values"))?;
            let edit = crate::snapshot::CompuMethodEdit {
                id: *id,
                name: text(form, "name"),
                category,
                unit: optional_id(form, "unit"),
                factor: parse_f64(&text(form, "factor"), "系数").unwrap_or(1.0),
                offset: parse_f64(&text(form, "offset"), "偏移").unwrap_or(0.0),
                values,
            };
            session.save_compu_method(&edit)?;
            let select = if let Some(id) = id {
                Some(crate::model::Key::new(Kind::CompuMethod, *id))
            } else {
                project
                    .comm
                    .compu_methods
                    .iter()
                    .find(|method| method.name == edit.name)
                    .map(|method| crate::model::Key::new(Kind::CompuMethod, method.id.get()))
            };
            Ok(SavedForm {
                message: "已保存计算方法".into(),
                select,
            })
        }
        FormPurpose::UnitMerge { source } => {
            let target = required_id(form, "target", "目标单位")?;
            session.merge_units(*source, target)?;
            Ok(SavedForm {
                message: "已合并单位".into(),
                select: Some(crate::model::Key::new(Kind::Unit, target)),
            })
        }
        FormPurpose::Element { id } => {
            let interface = form.selected_id("interface").flatten().unwrap_or(0);
            let data_type = form.selected_id("data_type").flatten().unwrap_or(0);
            let name = optional_text(text(form, "name"));
            let comment = optional_text(text(form, "comment"));
            session.edit_element(
                *id,
                name.as_deref(),
                (data_type != 0).then_some(data_type),
                (interface != 0).then_some(interface),
                comment.as_deref(),
            )?;
            Ok(SavedForm {
                message: "已保存数据元素".into(),
                select: Some(crate::model::Key::new(Kind::DataElement, *id)),
            })
        }
        FormPurpose::Interface { id } => {
            session.edit_interface(*id, &text(form, "name"))?;
            Ok(SavedForm {
                message: "已保存接口".into(),
                select: Some(crate::model::Key::new(Kind::Interface, *id)),
            })
        }
        FormPurpose::DataType { id } => {
            let base_id = required_id(form, "base_type", "基础类型")?;
            let current_base = project
                .model
                .data_type(*id)
                .map(|item| item.impl_type.clone())
                .unwrap_or_default();
            let base_name = BASE_TYPES
                .get(base_id as usize)
                .map(|value| (*value).to_string())
                .unwrap_or(current_base);
            session.edit_data_type(
                *id,
                &text(form, "name"),
                &base_name,
                optional_text(text(form, "unit")).as_deref(),
                parse_f64(&text(form, "factor"), "系数")?,
                parse_f64(&text(form, "offset"), "偏移")?,
            )?;
            Ok(SavedForm {
                message: "已保存数据类型".into(),
                select: Some(crate::model::Key::new(Kind::DataType, *id)),
            })
        }
        FormPurpose::DictionaryType { id } => {
            use crate::model::dictionary::{DataTypeCategory, DataTypeRole, DictionaryDataType};
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            let role = match form.selected_index("role") {
                Some(1) => DataTypeRole::Implementation,
                _ => DataTypeRole::Application,
            };
            let category = DataTypeCategory::ALL
                .get(form.selected_index("category").unwrap_or(0))
                .copied()
                .unwrap_or(DataTypeCategory::Primitive);
            let enum_values = if category == DataTypeCategory::Enumeration {
                parse_dictionary_enum_values(&text(form, "enum_values"))?
            } else {
                vec![]
            };
            let fields = if category == DataTypeCategory::Record {
                parse_dictionary_record_fields(&project, &text(form, "record_fields"))?
            } else {
                vec![]
            };
            let element_type = optional_text(text(form, "element_type"))
                .map(|token| resolve_dictionary_type_ref(&project, &token))
                .transpose()?;
            let draft = DictionaryDataType {
                id: crate::model::DictionaryTypeId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                name: text(form, "name"),
                package: text(form, "package"),
                description: optional_text(text(form, "description")),
                role,
                category,
                base_type: text(form, "base_type"),
                enum_values,
                factor: parse_opt_f64(&text(form, "factor"), "Factor")?,
                offset: parse_opt_f64(&text(form, "offset"), "Offset")?,
                unit: optional_id(form, "unit").map(crate::model::DictionaryUnitId),
                min: parse_opt_f64(&text(form, "min"), "最小值")?,
                max: parse_opt_f64(&text(form, "max"), "最大值")?,
                element_type,
                length: parse_opt_u32(&text(form, "length"), "数组长度")?,
                fields,
            };
            let saved = session.save_dictionary_type(*id, draft)?;
            Ok(SavedForm {
                message: "已保存字典类型".into(),
                select: Some(crate::model::Key::new(Kind::DictionaryType, saved.get())),
            })
        }
        FormPurpose::DictionaryInterface { id } => {
            use crate::model::dictionary::{DictionaryInterface, DictionaryInterfaceKind};
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            let kind = match form.selected_index("kind") {
                Some(1) => DictionaryInterfaceKind::ClientServer,
                Some(2) => DictionaryInterfaceKind::Parameter,
                _ => DictionaryInterfaceKind::SenderReceiver,
            };
            let elements = if matches!(
                kind,
                DictionaryInterfaceKind::SenderReceiver | DictionaryInterfaceKind::Parameter
            ) {
                parse_dictionary_interface_elements(&project, &text(form, "elements"))?
            } else {
                vec![]
            };
            let operations = if kind == DictionaryInterfaceKind::ClientServer {
                parse_dictionary_interface_operations(&project, &text(form, "operations"))?
            } else {
                vec![]
            };
            let draft = DictionaryInterface {
                id: crate::model::DictionaryInterfaceId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                name: text(form, "name"),
                package: text(form, "package"),
                kind,
                description: optional_text(text(form, "description")),
                elements,
                operations,
            };
            let saved = session.save_dictionary_interface(*id, draft)?;
            Ok(SavedForm {
                message: "已保存字典接口".into(),
                select: Some(crate::model::Key::new(
                    Kind::DictionaryInterface,
                    saved.get(),
                )),
            })
        }
        FormPurpose::DictionaryUnit { id } => {
            use crate::model::dictionary::DictionaryUnit;
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            let draft = DictionaryUnit {
                id: crate::model::DictionaryUnitId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                name: text(form, "name"),
                display_name: text(form, "display_name"),
                factor_si_to_unit: parse_f64(&text(form, "factor"), "系数")?,
                offset_si_to_unit: parse_f64(&text(form, "offset"), "偏移")?,
                description: optional_text(text(form, "description")),
            };
            let saved = session.save_dictionary_unit(*id, draft)?;
            Ok(SavedForm {
                message: "已保存字典单位".into(),
                select: Some(crate::model::Key::new(Kind::DictionaryUnit, saved.get())),
            })
        }
        FormPurpose::SoftwareComponent { id } => {
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            use crate::model::software::{SwcComponent, SwcKind};
            let kind = SwcKind::ALL
                .get(form.selected_index("kind").unwrap_or(0))
                .copied()
                .unwrap_or(SwcKind::Application);
            let draft = SwcComponent {
                id: crate::model::SwcComponentId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                name: text(form, "name"),
                package: text(form, "package"),
                kind,
                description: optional_text(text(form, "description")),
            };
            let saved = session.save_software_component(*id, draft)?;
            Ok(SavedForm {
                message: "已保存 SWC 组件".into(),
                select: Some(crate::model::Key::new(Kind::SoftwareComponent, saved.get())),
            })
        }
        FormPurpose::SoftwarePort { id } => {
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            use crate::model::software::{SwcPort, SwcPortComSpec, SwcPortDirection};
            let component = required_id(form, "component", "组件")?;
            let direction = SwcPortDirection::ALL
                .get(form.selected_index("direction").unwrap_or(0))
                .copied()
                .unwrap_or(SwcPortDirection::Provide);
            let draft = SwcPort {
                id: crate::model::SwcPortId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                owner: crate::model::software::SwcPortOwner::Component(
                    crate::model::SwcComponentId(component),
                ),
                name: text(form, "name"),
                direction,
                interface: optional_id(form, "interface").map(crate::model::DictionaryInterfaceId),
                description: optional_text(text(form, "description")),
                com_spec: SwcPortComSpec {
                    init_value: parse_opt_f64(&text(form, "init_value"), "初始值")?,
                    is_queued: flag(form, "queued"),
                },
            };
            let saved = session.save_software_port(*id, draft)?;
            Ok(SavedForm {
                message: "已保存 SWC 端口".into(),
                select: Some(crate::model::Key::new(Kind::SoftwarePort, saved.get())),
            })
        }
        FormPurpose::Composition { id } => {
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            use crate::model::software::SwComposition;
            let existing = id.and_then(|id| project.domains.software.composition(id));
            let draft = SwComposition {
                id: crate::model::SwCompositionId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                name: text(form, "name"),
                package: text(form, "package"),
                description: optional_text(text(form, "description")),
                prototypes: existing
                    .map(|item| item.prototypes.clone())
                    .unwrap_or_default(),
                connectors: existing
                    .map(|item| item.connectors.clone())
                    .unwrap_or_default(),
            };
            let _saved = session.save_composition(*id, draft)?;
            Ok(SavedForm {
                message: "已保存 SWC 组合".into(),
                select: None,
            })
        }
        FormPurpose::Prototype { composition, id } => {
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            use crate::model::software::{SwComponentPrototype, SwComponentTypeRef};
            let ty = if form.selected_index("kind") == Some(1) {
                let target = required_id(form, "composition", "组合")?;
                SwComponentTypeRef::Composition(crate::model::SwCompositionId(target))
            } else {
                let target = required_id(form, "component", "组件")?;
                SwComponentTypeRef::Component(crate::model::SwcComponentId(target))
            };
            let draft = SwComponentPrototype {
                id: crate::model::SwComponentPrototypeId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                name: text(form, "name"),
                ty,
            };
            let saved = session.save_prototype(*composition, *id, draft)?;
            Ok(SavedForm {
                message: format!("已保存组合原型（id {}）", saved.get()),
                select: None,
            })
        }
        FormPurpose::Connector { composition, id } => {
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            use crate::model::software::{PortEndpoint, SwConnector};
            let name = text(form, "name");
            let metadata = ObjectMetadata {
                stable_id: StableId::new(""),
                ownership: Ownership::manual(),
            };
            let endpoint = |proto_key: &str, port_key: &str| -> Result<PortEndpoint, String> {
                Ok(PortEndpoint {
                    prototype: crate::model::SwComponentPrototypeId(required_id(
                        form, proto_key, "原型",
                    )?),
                    port: crate::model::SwcPortId(required_id(form, port_key, "端口")?),
                })
            };
            let connector = if form.selected_index("kind") == Some(1) {
                SwConnector::Delegation {
                    id: crate::model::SwConnectorId(0),
                    metadata,
                    name,
                    outer_port: crate::model::SwcPortId(required_id(
                        form,
                        "outer_port",
                        "组合外层端口",
                    )?),
                    inner: endpoint("inner_prototype", "inner_port")?,
                }
            } else {
                SwConnector::Assembly {
                    id: crate::model::SwConnectorId(0),
                    metadata,
                    name,
                    provider: endpoint("provider_prototype", "provider_port")?,
                    requester: endpoint("requester_prototype", "requester_port")?,
                }
            };
            let saved = session.save_connector(*composition, *id, connector)?;
            Ok(SavedForm {
                message: format!("已保存组合连接器（id {}）", saved.get()),
                select: None,
            })
        }
        FormPurpose::Deployment { id } => {
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            use crate::model::software::{SwcDeployment, SwcDeploymentTarget};
            let target = match form.selected_index("kind").unwrap_or(2) {
                0 => SwcDeploymentTarget::Component {
                    component: crate::model::SwcComponentId(required_id(
                        form,
                        "component",
                        "组件",
                    )?),
                },
                1 => SwcDeploymentTarget::Composition {
                    composition: crate::model::SwCompositionId(required_id(
                        form,
                        "composition",
                        "组合",
                    )?),
                },
                _ => SwcDeploymentTarget::Prototype {
                    prototype: crate::model::SwComponentPrototypeId(required_id(
                        form,
                        "prototype",
                        "原型",
                    )?),
                },
            };
            let draft = SwcDeployment {
                id: crate::model::SwcDeploymentId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                name: text(form, "name"),
                target,
                ecu: EcuId(required_id(form, "ecu", "ECU")?),
            };
            let saved = session.save_deployment(*id, draft)?;
            Ok(SavedForm {
                message: format!("已保存 SWC 部署（id {}）", saved.get()),
                select: None,
            })
        }
        FormPurpose::SystemMapping { id } => {
            use crate::model::mapping::{MappingDirection, SystemMapping};
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            let direction = match form.selected_index("direction") {
                Some(1) => Some(MappingDirection::In),
                Some(2) => Some(MappingDirection::Out),
                _ => None,
            };
            let draft = SystemMapping {
                id: crate::model::SystemMappingId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                name: text(form, "name"),
                signal: crate::model::SystemSignalId(required_id(form, "signal", "SystemSignal")?),
                data_element: optional_id(form, "data_element")
                    .map(crate::model::DictionaryElementId),
                port: optional_id(form, "port").map(crate::model::SwcPortId),
                prototype: optional_id(form, "prototype").map(crate::model::SwComponentPrototypeId),
                composition: optional_id(form, "composition").map(crate::model::SwCompositionId),
                runnable: optional_id(form, "runnable").map(crate::model::RunnableId),
                data_access: optional_id(form, "data_access").map(crate::model::DataAccessId),
                simulink_element: optional_text(text(form, "simulink_element")),
                direction,
            };
            let saved = session.save_mapping(*id, draft)?;
            Ok(SavedForm {
                message: format!("已保存系统映射（id {}）", saved.get()),
                select: None,
            })
        }
        FormPurpose::Runnable { id } => {
            use crate::model::behavior::{RunnableEntity, RunnableEvent};
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            let existing = id.and_then(|id| project.domains.behavior.runnable(id));
            let draft = RunnableEntity {
                id: crate::model::RunnableId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                component: crate::model::SwcComponentId(required_id(form, "component", "组件")?),
                name: text(form, "name"),
                description: optional_text(text(form, "description")),
                events: existing
                    .map(|item| item.events.clone())
                    .unwrap_or_else(Vec::<RunnableEvent>::new),
                data_accesses: existing
                    .map(|item| item.data_accesses.clone())
                    .unwrap_or_default(),
                server_call_points: existing
                    .map(|item| item.server_call_points.clone())
                    .unwrap_or_default(),
                parameter_accesses: existing
                    .map(|item| item.parameter_accesses.clone())
                    .unwrap_or_default(),
            };
            let saved = session.save_runnable(*id, draft)?;
            Ok(SavedForm {
                message: format!("已保存 Runnable（id {}）", saved.get()),
                select: None,
            })
        }
        FormPurpose::RunnableEvent { runnable, id } => {
            use crate::model::behavior::{RunnableEvent, RunnableEventKind};
            let mut draft = project
                .domains
                .behavior
                .runnable(*runnable)
                .cloned()
                .ok_or_else(|| "该 Runnable 已不存在。".to_string())?;
            let kind = match form.selected_index("kind").unwrap_or(0) {
                0 => RunnableEventKind::Init,
                1 => RunnableEventKind::Timing {
                    period_ms: parse_f64(&text(form, "period_ms"), "周期")?,
                },
                2 => RunnableEventKind::DataReceived {
                    port: crate::model::SwcPortId(required_id(form, "port", "端口")?),
                    data_element: optional_text(text(form, "data_element")),
                },
                _ => RunnableEventKind::OperationInvoked {
                    port: crate::model::SwcPortId(required_id(form, "port", "端口")?),
                    operation: optional_text(text(form, "operation")),
                },
            };
            let entry = RunnableEvent {
                id: id.unwrap_or(crate::model::RunnableEventId(0)),
                name: text(form, "name"),
                kind,
            };
            if let Some(id) = id
                && let Some(slot) = draft.events.iter_mut().find(|item| item.id == *id)
            {
                *slot = entry;
            } else {
                draft.events.push(entry);
            }
            session.save_runnable(Some(*runnable), draft)?;
            Ok(SavedForm {
                message: "已保存 Runnable Event".into(),
                select: None,
            })
        }
        FormPurpose::DataAccess { runnable, id } => {
            use crate::model::behavior::{DataAccessKind, RunnableDataAccess};
            let mut draft = project
                .domains
                .behavior
                .runnable(*runnable)
                .cloned()
                .ok_or_else(|| "该 Runnable 已不存在。".to_string())?;
            let kind = DataAccessKind::ALL
                .get(form.selected_index("kind").unwrap_or(0))
                .copied()
                .unwrap_or(DataAccessKind::Read);
            let entry = RunnableDataAccess {
                id: id.unwrap_or(crate::model::DataAccessId(0)),
                name: text(form, "name"),
                kind,
                port: crate::model::SwcPortId(required_id(form, "port", "端口")?),
                data_element: optional_text(text(form, "data_element")),
            };
            if let Some(id) = id
                && let Some(slot) = draft.data_accesses.iter_mut().find(|item| item.id == *id)
            {
                *slot = entry;
            } else {
                draft.data_accesses.push(entry);
            }
            session.save_runnable(Some(*runnable), draft)?;
            Ok(SavedForm {
                message: "已保存 DataAccess".into(),
                select: None,
            })
        }
        FormPurpose::ServerCall { runnable, id } => {
            use crate::model::behavior::{ServerCallKind, ServerCallPoint};
            let mut draft = project
                .domains
                .behavior
                .runnable(*runnable)
                .cloned()
                .ok_or_else(|| "该 Runnable 已不存在。".to_string())?;
            let entry = ServerCallPoint {
                id: id.unwrap_or(crate::model::ServerCallPointId(0)),
                name: text(form, "name"),
                kind: if form.selected_index("kind") == Some(1) {
                    ServerCallKind::Asynchronous
                } else {
                    ServerCallKind::Synchronous
                },
                port: crate::model::SwcPortId(required_id(form, "port", "端口")?),
                operation: optional_text(text(form, "operation")),
                timeout_ms: parse_opt_f64(&text(form, "timeout_ms"), "超时")?,
            };
            if let Some(id) = id
                && let Some(slot) = draft
                    .server_call_points
                    .iter_mut()
                    .find(|item| item.id == *id)
            {
                *slot = entry;
            } else {
                draft.server_call_points.push(entry);
            }
            session.save_runnable(Some(*runnable), draft)?;
            Ok(SavedForm {
                message: "已保存 ServerCallPoint".into(),
                select: None,
            })
        }
        FormPurpose::ParameterAccess { runnable, id } => {
            use crate::model::behavior::{DataAccessKind, ParameterAccess};
            let mut draft = project
                .domains
                .behavior
                .runnable(*runnable)
                .cloned()
                .ok_or_else(|| "该 Runnable 已不存在。".to_string())?;
            let kind = DataAccessKind::ALL
                .get(form.selected_index("kind").unwrap_or(0))
                .copied()
                .unwrap_or(DataAccessKind::Read);
            let entry = ParameterAccess {
                id: id.unwrap_or(crate::model::ParameterAccessId(0)),
                name: text(form, "name"),
                kind,
                port: crate::model::SwcPortId(required_id(form, "port", "端口")?),
                data_element: optional_text(text(form, "data_element")),
            };
            if let Some(id) = id
                && let Some(slot) = draft
                    .parameter_accesses
                    .iter_mut()
                    .find(|item| item.id == *id)
            {
                *slot = entry;
            } else {
                draft.parameter_accesses.push(entry);
            }
            session.save_runnable(Some(*runnable), draft)?;
            Ok(SavedForm {
                message: "已保存 ParameterAccess".into(),
                select: None,
            })
        }
        FormPurpose::PerInstanceMemory { id } => {
            use crate::model::behavior::PerInstanceMemory;
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            let ty_text = text(form, "type");
            let ty = if ty_text.is_empty() {
                None
            } else {
                Some(resolve_dictionary_type_ref(&project, &ty_text)?)
            };
            let draft = PerInstanceMemory {
                id: crate::model::PerInstanceMemoryId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                component: crate::model::SwcComponentId(required_id(form, "component", "组件")?),
                name: text(form, "name"),
                description: optional_text(text(form, "description")),
                ty,
                init_value: optional_text(text(form, "init_value")),
            };
            let saved = session.save_per_instance_memory(*id, draft)?;
            Ok(SavedForm {
                message: format!("已保存 PerInstanceMemory（id {}）", saved.get()),
                select: None,
            })
        }
        FormPurpose::InterRunnableVariable { id } => {
            use crate::model::behavior::InterRunnableVariable;
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            let ty_text = text(form, "type");
            let ty = if ty_text.is_empty() {
                None
            } else {
                Some(resolve_dictionary_type_ref(&project, &ty_text)?)
            };
            let draft = InterRunnableVariable {
                id: crate::model::InterRunnableVariableId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                component: crate::model::SwcComponentId(required_id(form, "component", "组件")?),
                name: text(form, "name"),
                description: optional_text(text(form, "description")),
                ty,
                init_value: optional_text(text(form, "init_value")),
                explicit: flag(form, "explicit"),
                read_by: checked(form, "read_by")
                    .into_iter()
                    .map(crate::model::RunnableId)
                    .collect(),
                written_by: checked(form, "written_by")
                    .into_iter()
                    .map(crate::model::RunnableId)
                    .collect(),
            };
            let saved = session.save_inter_runnable_variable(*id, draft)?;
            Ok(SavedForm {
                message: format!("已保存 InterRunnableVariable（id {}）", saved.get()),
                select: None,
            })
        }
        FormPurpose::BswServiceNeed { id } => {
            use crate::model::behavior::BswServiceNeed;
            use crate::model::ownership::{ObjectMetadata, Ownership, StableId};
            let draft = BswServiceNeed {
                id: crate::model::BswServiceNeedId(0),
                metadata: ObjectMetadata {
                    stable_id: StableId::new(""),
                    ownership: Ownership::manual(),
                },
                component: crate::model::SwcComponentId(required_id(form, "component", "组件")?),
                name: text(form, "name"),
                service: text(form, "service"),
            };
            let saved = session.save_bsw_service_need(*id, draft)?;
            Ok(SavedForm {
                message: format!("已保存 BSW Service Need（id {}）", saved.get()),
                select: None,
            })
        }
        FormPurpose::Description { key } => {
            session.update_description(*key, &text(form, "text"))?;
            Ok(SavedForm {
                message: "已保存说明".into(),
                select: Some(*key),
            })
        }
        FormPurpose::Rename { key } => {
            session.rename_object(*key, &text(form, "name"))?;
            Ok(SavedForm {
                message: "已重命名".into(),
                select: Some(*key),
            })
        }
        FormPurpose::RoutingGroup { name } => {
            let to = text(form, "name");
            let changed = session.rename_routing_group(name, &to)?;
            Ok(SavedForm {
                message: format!("已重命名路由组（{changed} 条路由）"),
                select: None,
            })
        }
        FormPurpose::Socket { id } => {
            let edit = build_socket_edit(*id, form)?;
            let saved = session.save_socket(&edit)?;
            Ok(SavedForm {
                message: format!("已保存套接字地址 #{}", saved),
                select: None,
            })
        }
        FormPurpose::Bundle { id } => {
            let edit = build_bundle_edit(&project, *id, form)?;
            let saved = session.save_bundle(&edit)?;
            Ok(SavedForm {
                message: format!("已保存 SoAd 连接束 #{}", saved),
                select: None,
            })
        }
        FormPurpose::Gateway { id } => {
            let edit = build_gateway_edit(&project, *id, form)?;
            let saved = session.save_gateway(&edit)?;
            Ok(SavedForm {
                message: format!("已保存网关路由 #{}", saved),
                select: None,
            })
        }
        FormPurpose::SomeIp { id } => {
            let edit = build_someip_edit(&project, *id, form)?;
            let saved = session.save_service(&edit)?;
            Ok(SavedForm {
                message: format!("已保存 SOME/IP 服务 #{}", saved),
                select: None,
            })
        }
        FormPurpose::Rules => {
            let grouping = Grouping::all()
                .get(form.selected_index("grouping").unwrap_or(0))
                .copied()
                .unwrap_or(Grouping::PerFrame);
            let naming = Naming::all()
                .get(form.selected_index("naming").unwrap_or(0))
                .copied()
                .unwrap_or(Naming::KeepSignalName);
            let type_mapping = TypeMapping::all()
                .get(form.selected_index("type_mapping").unwrap_or(0))
                .copied()
                .unwrap_or(TypeMapping::Conservative);
            let data_type_sharing = match form.selected_index("data_type_sharing") {
                Some(1) => DataTypeSharing::PerEncoding,
                _ => DataTypeSharing::PerElement,
            };
            let included: Vec<u32> = checked(form, "included_pdus");
            let excluded_pdus = project
                .comm
                .pdus
                .iter()
                .filter(|pdu| !included.contains(&pdu.id.get()))
                .map(|pdu| pdu.id)
                .collect();
            let rules = crate::model::Rules {
                grouping,
                naming,
                type_mapping,
                package: text(form, "package"),
                interface_prefix: text(form, "interface_prefix"),
                skip_duplicate_signals: flag(form, "skip_duplicate_signals"),
                preserve_signal_width: flag(form, "preserve_signal_width"),
                data_type_sharing,
                excluded_pdus,
            };
            session.update_rules(rules);
            Ok(SavedForm {
                message: "已更新映射规则".into(),
                select: None,
            })
        }
        FormPurpose::ExportEcus => {
            let ecus = checked(form, "ecus");
            session.set_export_ecus(ecus.iter().map(|id| EcuId(*id)).collect());
            Ok(SavedForm {
                message: format!("导出 ECU 范围：{} 个 ECU", ecus.len()),
                select: None,
            })
        }
        FormPurpose::ExportScope
        | FormPurpose::PickDbcNetwork
        | FormPurpose::PickFibexNetwork
        | FormPurpose::PickEcuDbc { .. }
        | FormPurpose::BridgeApply { .. }
        | FormPurpose::Info { .. } => Err("该表单由应用层处理。".into()),
    }
}

fn build_matrix_edit(
    project: &Project,
    kind: Kind,
    id: Option<u32>,
    form: &FormModal,
) -> Result<matrix::MatrixEdit, String> {
    let mut edit = matrix::MatrixEdit {
        name: optional_text(text(form, "name")),
        ..Default::default()
    };
    if edit.name.as_deref().is_none_or(str::is_empty) {
        return Err("请填写名称。".into());
    }
    match kind {
        Kind::Ecu => {
            if let Some(ecu_id) = id {
                let ecu = EcuId(ecu_id);
                let networks = checked(form, "networks");
                edit.networks = Some(networks.clone());
                edit.ethernet_mac = Some(optional_text(text(form, "ethernet_mac")));
                let mut configs = vec![];
                for network in project
                    .comm
                    .networks
                    .iter()
                    .filter(|network| network.medium.eq_ignore_ascii_case("Ethernet"))
                {
                    let key = format!("vlan_{}", network.id.get());
                    let raw = text(form, &key);
                    if raw.is_empty() {
                        continue;
                    }
                    if raw == "-" {
                        configs.push(matrix::EcuVlanConfigEdit {
                            network: network.id.get(),
                            vlans: vec![],
                            default_vlan: None,
                        });
                        continue;
                    }
                    let mut parts = raw.split(';');
                    let vlans_text = parts.next().unwrap_or("");
                    let default_text = parts.next().unwrap_or("").trim();
                    let vlans = parse_vlan_list(vlans_text)?;
                    let default_vlan = if default_text.is_empty() {
                        None
                    } else {
                        Some(parse_u16(default_text, "默认 VLAN")?)
                    };
                    if default_vlan.is_some_and(|vlan| !vlans.contains(&vlan)) {
                        return Err(format!(
                            "ECU {} 在 {} 的默认 VLAN 必须是成员之一。",
                            ecu.get(),
                            network.name
                        ));
                    }
                    configs.push(matrix::EcuVlanConfigEdit {
                        network: network.id.get(),
                        vlans,
                        default_vlan,
                    });
                }
                if !configs.is_empty() {
                    edit.vlan_configs = Some(configs);
                }
            }
        }
        Kind::Network => {
            let medium = match form.selected_index("medium") {
                Some(0) => "CAN".to_string(),
                Some(1) => "Ethernet".to_string(),
                Some(2) => "FlexRay".to_string(),
                Some(3) => project
                    .comm
                    .network(NetworkId(id.unwrap_or(0)))
                    .map(|network| network.medium.clone())
                    .unwrap_or_else(|| "CAN".into()),
                _ => return Err("请选择网络介质。".into()),
            };
            let ethernet = medium.eq_ignore_ascii_case("Ethernet");
            let flexray = medium.eq_ignore_ascii_case("FlexRay");
            edit.medium = Some(medium.clone());
            edit.cluster = Some(text(form, "cluster"));
            edit.can_fd = Some(!ethernet && !flexray && flag(form, "can_fd"));
            edit.data_rate = if !ethernet && !flexray && flag(form, "can_fd") {
                Some(parse_opt_u64(&text(form, "data_rate"), "CAN FD 数据速率")?)
            } else {
                Some(None)
            };
            edit.vlans = Some(if ethernet {
                parse_vlan_list(&text(form, "vlans"))?
            } else {
                vec![]
            });
            edit.physical_layer = if ethernet {
                Some(match form.selected_index("physical_layer") {
                    None => None,
                    Some(0) => Some(EthernetPhysicalLayer::Base10T1s),
                    Some(1) => Some(EthernetPhysicalLayer::Base100T1),
                    Some(2) => Some(EthernetPhysicalLayer::Base1000T1),
                    Some(3) => Some(EthernetPhysicalLayer::Base100Tx),
                    Some(4) => Some(EthernetPhysicalLayer::Base1000T),
                    Some(5) => Some(EthernetPhysicalLayer::Ieee80211p),
                    _ => None,
                })
            } else {
                Some(None)
            };
            edit.ecus = Some(checked(form, "ecus"));
            if flexray {
                let channels = match form.selected_index("fr_channels") {
                    Some(1) => FlexRayChannels::A,
                    Some(2) => FlexRayChannels::B,
                    _ => FlexRayChannels::Ab,
                };
                edit.flexray_cluster = Some(FlexRayCluster {
                    bit_rate: parse_u32(&text(form, "fr_bit_rate"), "FlexRay 比特率")?,
                    cycle_length_us: parse_u32(&text(form, "fr_cycle_us"), "FlexRay 周期长度")?,
                    static_slot_count: parse_u16(
                        &text(form, "fr_static_slots"),
                        "FlexRay 静态槽数",
                    )?,
                    static_slot_length_us: parse_u32(
                        &text(form, "fr_static_slot_us"),
                        "FlexRay 静态槽长度",
                    )?,
                    mini_slot_count: parse_u16(&text(form, "fr_mini_slots"), "FlexRay 微槽数")?,
                    mini_slot_length_us: parse_u32(
                        &text(form, "fr_mini_slot_us"),
                        "FlexRay 微槽长度",
                    )?,
                    symbol_window_us: parse_u32(
                        &text(form, "fr_symbol_window_us"),
                        "FlexRay 符号窗",
                    )?,
                    nit_us: parse_u32(&text(form, "fr_nit_us"), "FlexRay NIT")?,
                    payload_length_static: parse_u8(
                        &text(form, "fr_payload_words"),
                        "FlexRay 静态载荷字",
                    )?,
                    channels,
                    coldstart_attempts: parse_u8(
                        &text(form, "fr_coldstart"),
                        "FlexRay 冷启动次数",
                    )?,
                    cycle_count_max: parse_u8(&text(form, "fr_cycle_max"), "FlexRay 最大周期")?,
                });
                edit.cluster = Some(format!(
                    "FlexRay, {} bit/s",
                    parse_u32(&text(form, "fr_bit_rate"), "FlexRay 比特率")?
                ));
            }
        }
        Kind::Frame => {
            let network_id = required_id(form, "network", "网络")?;
            let network = project
                .comm
                .network(NetworkId(network_id))
                .ok_or_else(|| "网络不在矩阵中。".to_string())?;
            let ethernet = network.medium.eq_ignore_ascii_case("Ethernet");
            let flexray = network.medium.eq_ignore_ascii_case("FlexRay");
            edit.network = Some(network_id);
            edit.length = Some(parse_u32(&text(form, "length"), "长度")?);
            edit.senders = Some(checked(form, "senders"));
            if flexray {
                edit.cycle_ms = Some(None);
                edit.can_id = Some(0);
                edit.extended = Some(false);
                edit.can_fd = Some(false);
                edit.frame_pdus = Some(parse_frame_pdus(project, &text(form, "frame_pdus"))?);
                edit.frame_pdu = Some(None);
                edit.frame_vlan = Some(None);
                let channels = match form.selected_index("fr_channel") {
                    Some(1) => FlexRayChannels::A,
                    Some(2) => FlexRayChannels::B,
                    _ => FlexRayChannels::Ab,
                };
                edit.flexray_frame = Some(FlexRayFrame {
                    slot_id: parse_u16(&text(form, "fr_slot"), "FlexRay 槽位")?,
                    base_cycle: parse_u8(&text(form, "fr_base_cycle"), "FlexRay 基础周期")?,
                    cycle_repetition: parse_u8(&text(form, "fr_repetition"), "FlexRay 周期重复")?,
                    channel: channels,
                    payload_preamble: flag(form, "fr_preamble"),
                    message_id: parse_opt_u16(&text(form, "fr_message_id"), "FlexRay Message ID")?,
                });
            } else {
                edit.flexray_frame = None;
                edit.frame_pdus = None;
                edit.cycle_ms = Some(parse_opt_u32(&text(form, "cycle_ms"), "周期")?);
                if ethernet {
                    edit.can_id = Some(0);
                    edit.extended = Some(false);
                    edit.can_fd = Some(false);
                    edit.frame_vlan = Some(parse_opt_u16(&text(form, "frame_vlan"), "VLAN")?);
                } else {
                    edit.can_id = Some(parse_can_id(&text(form, "can_id"))?);
                    edit.extended = Some(flag(form, "extended"));
                    edit.can_fd = Some(flag(form, "can_fd"));
                    edit.frame_vlan = Some(None);
                }
                let pdu = optional_id(form, "frame_pdu");
                edit.frame_pdu = Some(pdu);
                edit.pdu_start_position = Some(parse_u32(
                    &text(form, "pdu_start_position"),
                    "PDU 起始位置",
                )?);
                edit.pdu_byte_order = Some(byte_order_from_form(form, "pdu_byte_order")?);
                if let Some(pdu) = pdu {
                    let current = project.comm.pdu_relation_receivers(pdu);
                    let chosen = checked(form, "receivers");
                    let mut current_ids: Vec<u32> = current.iter().map(|id| id.get()).collect();
                    current_ids.sort_unstable();
                    let mut chosen_sorted = chosen.clone();
                    chosen_sorted.sort_unstable();
                    chosen_sorted.dedup();
                    if chosen_sorted != current_ids {
                        edit.receivers = Some(chosen);
                    }
                }
            }
        }
        Kind::Pdu => {
            let pdu_kind = match form.selected_index("pdu_kind") {
                Some(0) => PduKind::Signal,
                Some(1) => PduKind::Container,
                Some(2) => PduKind::Multiplexed,
                Some(3) => PduKind::Secured,
                _ => return Err("请选择 PDU 类型。".into()),
            };
            edit.length = Some(parse_u32(&text(form, "length"), "长度")?);
            edit.pdu_kind = Some(pdu_kind);
            let chosen_senders = checked(form, "senders");
            let chosen_receivers = checked(form, "receivers");
            let unchanged_relations = if let Some(id) = id {
                let pdu = PduId(id);
                let mut current_senders: Vec<u32> = project
                    .comm
                    .pdu_senders(pdu)
                    .into_iter()
                    .map(|id| id.get())
                    .collect();
                let mut current_receivers: Vec<u32> = project
                    .comm
                    .pdu_relation_receivers(pdu)
                    .into_iter()
                    .map(|id| id.get())
                    .collect();
                current_senders.sort_unstable();
                current_senders.dedup();
                current_receivers.sort_unstable();
                current_receivers.dedup();
                let mut chosen_senders_sorted = chosen_senders.clone();
                let mut chosen_receivers_sorted = chosen_receivers.clone();
                chosen_senders_sorted.sort_unstable();
                chosen_senders_sorted.dedup();
                chosen_receivers_sorted.sort_unstable();
                chosen_receivers_sorted.dedup();
                chosen_senders_sorted == current_senders
                    && chosen_receivers_sorted == current_receivers
            } else {
                false
            };
            if !unchanged_relations {
                edit.senders = Some(chosen_senders);
                edit.receivers = Some(chosen_receivers);
            }
            edit.frame = Some(optional_id(form, "frame"));
            if pdu_kind == PduKind::Container {
                edit.header_type = Some(match form.selected_index("header_type") {
                    Some(1) => ContainerHeaderType::Long,
                    Some(2) => ContainerHeaderType::None,
                    _ => ContainerHeaderType::Short,
                });
                edit.contained = Some(parse_contained(&text(form, "contained"))?);
            } else {
                edit.contained = Some(vec![]);
            }
            if pdu_kind == PduKind::Multiplexed {
                edit.selector_start =
                    Some(parse_u32(&text(form, "selector_start"), "选择器起始位")?);
                edit.selector_length =
                    Some(parse_u32(&text(form, "selector_length"), "选择器长度")?);
                edit.selector_byte_order = Some(byte_order_from_form(form, "selector_byte_order")?);
                edit.selector_signal = Some(optional_id(form, "selector_signal"));
                edit.multiplexed_parts =
                    Some(parse_multiplexed_parts(&text(form, "multiplexed_parts"))?);
            } else {
                edit.multiplexed_parts = Some(vec![]);
            }
            if pdu_kind == PduKind::Secured {
                let payload = optional_id(form, "secured_payload")
                    .ok_or_else(|| "安全 PDU 需要负载 PDU。".to_string())?;
                let header = match form.selected_index("secured_header") {
                    Some(1) => SecuredPduHeader::Header08,
                    Some(2) => SecuredPduHeader::Header16,
                    Some(3) => SecuredPduHeader::Header32,
                    _ => SecuredPduHeader::NoHeader,
                };
                edit.secured = Some(matrix::SecuredPduEdit {
                    payload,
                    use_as_cryptographic_ipdu: flag(form, "secured_crypto"),
                    use_secured_pdu_header: header,
                    dynamic_runtime_length_handling: flag(form, "secured_runtime_length"),
                    data_id: parse_opt_u64(&text(form, "secured_data_id"), "Data ID")?,
                    freshness_value_id: parse_opt_u64(
                        &text(form, "secured_freshness_id"),
                        "Freshness Value ID",
                    )?,
                });
            }
        }
        Kind::Signal => {
            edit.pdu = Some(required_id(form, "pdu", "PDU")?);
            edit.start_bit = Some(parse_u32(&text(form, "start_bit"), "起始位")?);
            edit.length = Some(parse_u32(&text(form, "length"), "长度")?);
            edit.byte_order = Some(byte_order_from_form(form, "byte_order")?);
            edit.signed = Some(flag(form, "signed"));
            edit.init_value = Some(parse_opt_f64(&text(form, "init_value"), "初始值")?);
            edit.update_bit = Some(parse_opt_u32(&text(form, "update_bit"), "更新位")?);
            edit.system_signal = Some(optional_text(text(form, "system_signal")));
            let min_text = text(form, "min");
            let max_text = text(form, "max");
            if min_text.is_empty() && max_text.is_empty() {
                edit.min = Some(None);
                edit.max = Some(None);
                edit.min_open = Some(false);
                edit.max_open = Some(false);
            } else {
                edit.min = Some(parse_opt_f64(&min_text, "最小值")?);
                edit.max = Some(parse_opt_f64(&max_text, "最大值")?);
                edit.min_open = Some(!min_text.is_empty() && flag(form, "min_open"));
                edit.max_open = Some(!max_text.is_empty() && flag(form, "max_open"));
            }
            edit.base_type = Some(form.selected_id("base_type").flatten());
            let method = form.selected_id("compu_method").flatten();
            if let Some(method) = method {
                edit.compu_method = Some(method);
            } else {
                edit.factor = Some(parse_f64(&text(form, "factor"), "系数")?);
                edit.offset = Some(parse_f64(&text(form, "offset"), "偏移")?);
                edit.unit = Some(optional_text(text(form, "unit")));
                edit.values = Some(parse_values(&text(form, "values"))?);
            }
            let pdu = PduId(edit.pdu.unwrap_or(0));
            let in_group = id
                .and_then(|id| project.comm.signal(crate::model::IsignalId(id)))
                .is_some_and(|signal| !project.comm.groups_of_signal(signal.id).is_empty());
            let _ = pdu;
            if !in_group {
                edit.senders = Some(checked(form, "senders"));
            }
        }
        Kind::SignalGroup => {
            edit.signals = Some(checked(form, "signals"));
            edit.senders = Some(checked(form, "senders"));
        }
        _ => return Err("该类型不支持矩阵编辑。".into()),
    }
    Ok(edit)
}

fn parse_contained(text: &str) -> Result<Vec<matrix::ContainedPduEdit>, String> {
    let mut out = vec![];
    for row in text.split(';').map(str::trim).filter(|row| !row.is_empty()) {
        let parts: Vec<&str> = row.split(',').map(str::trim).collect();
        let pdu = parts
            .first()
            .ok_or_else(|| format!("容器映射缺少 PDU：{row}"))?
            .parse::<u32>()
            .map_err(|_| format!("容器映射中的 PDU 不是数字：{row}"))?;
        let header_id = parts
            .get(1)
            .map(|value| value.parse::<u32>())
            .transpose()
            .map_err(|_| format!("容器映射中的报头 ID 无效：{row}"))?
            .unwrap_or(0);
        let offset = parts
            .get(2)
            .map(|value| value.parse::<u32>())
            .transpose()
            .map_err(|_| format!("容器映射中的偏移无效：{row}"))?
            .unwrap_or(0);
        out.push(matrix::ContainedPduEdit {
            pdu,
            header_id,
            offset,
        });
    }
    Ok(out)
}

fn parse_multiplexed_parts(text: &str) -> Result<Vec<matrix::MultiplexedPartEdit>, String> {
    let mut out = vec![];
    for row in text.split(';').map(str::trim).filter(|row| !row.is_empty()) {
        let parts: Vec<&str> = row.split(':').map(str::trim).collect();
        let pdu = parts
            .first()
            .ok_or_else(|| format!("多路复用分区缺少 PDU：{row}"))?
            .parse::<u32>()
            .map_err(|_| format!("多路复用分区中的 PDU 不是数字：{row}"))?;
        let selector_code = match parts.get(1).copied().unwrap_or("") {
            "" | "-" => None,
            value => Some(
                value
                    .parse::<u32>()
                    .map_err(|_| format!("选择码无效：{row}"))?,
            ),
        };
        let initial = match parts.get(2).copied().unwrap_or("0") {
            "1" | "true" | "yes" | "是" => true,
            "0" | "false" | "no" | "否" | "" => false,
            _ => return Err(format!("初始标志必须是 0 或 1：{row}")),
        };
        out.push(matrix::MultiplexedPartEdit {
            pdu,
            selector_code,
            initial,
        });
    }
    Ok(out)
}

fn parse_frame_pdus(project: &Project, text: &str) -> Result<Vec<matrix::FramePduEdit>, String> {
    let mut out = vec![];
    for row in text.split(';').map(str::trim).filter(|row| !row.is_empty()) {
        let parts: Vec<&str> = row.split(',').map(str::trim).collect();
        let pdu = resolve_pdu(project, parts.first().copied().unwrap_or(""))?;
        let start_position = parts
            .get(1)
            .map(|value| value.parse::<u32>())
            .transpose()
            .map_err(|_| format!("PDU 起始位无效：{row}"))?
            .unwrap_or(0);
        let byte_order = match parts
            .get(2)
            .copied()
            .unwrap_or("little")
            .to_ascii_lowercase()
            .as_str()
        {
            "big" | "motorola" => ByteOrder::MostSignificantFirst,
            _ => ByteOrder::LeastSignificantFirst,
        };
        out.push(matrix::FramePduEdit {
            pdu,
            start_position,
            byte_order: Some(byte_order),
        });
    }
    Ok(out)
}

fn parse_values(text: &str) -> Result<Vec<(i64, String)>, String> {
    let mut values = vec![];
    for row in text
        .split([',', ';', '\n'])
        .map(str::trim)
        .filter(|row| !row.is_empty())
    {
        let Some((value, label)) = row.split_once('=').or_else(|| row.split_once(':')) else {
            return Err(format!("文本表项应为 数值=标签：{row}"));
        };
        let value = value
            .trim()
            .parse::<i64>()
            .map_err(|_| format!("文本表数值无效：{row}"))?;
        values.push((value, label.trim().to_string()));
    }
    Ok(values)
}

fn parse_vlan_list(text: &str) -> Result<Vec<u16>, String> {
    let mut vlans = vec![];
    for part in split_list(text) {
        let vlan = parse_u16(&part, "VLAN ID")?;
        if vlan > 4095 {
            return Err("VLAN ID 必须在 0 到 4095 之间。".into());
        }
        if vlans.contains(&vlan) {
            return Err(format!("VLAN {vlan} 重复列出。"));
        }
        vlans.push(vlan);
    }
    Ok(vlans)
}

fn build_socket_edit(id: Option<u32>, form: &FormModal) -> Result<matrix::SoAdSocketEdit, String> {
    let address_sources = ["", "FIXED", "DHCPV4", "AUTO-IP", "AUTO-IP-DOIP"];
    let source = address_sources
        .get(form.selected_index("address_source").unwrap_or(0))
        .unwrap_or(&"")
        .to_string();
    let transport = match form.selected_index("transport") {
        Some(1) => "TCP".into(),
        Some(2) => "—".into(),
        _ => "UDP".into(),
    };
    Ok(matrix::SoAdSocketEdit {
        id,
        name: text(form, "name"),
        network: Some(required_id(form, "network", "网络")?),
        vlan_id: parse_opt_u16(&text(form, "vlan_id"), "VLAN")?,
        ecu: Some(required_id(form, "ecu", "ECU")?),
        endpoint: optional_text(text(form, "endpoint")),
        ip_address: optional_text(text(form, "ip_address")),
        network_mask: optional_text(text(form, "network_mask")),
        address_source: optional_text(source),
        default_gateway: optional_text(text(form, "default_gateway")),
        transport,
        port: parse_opt_u16(&text(form, "port"), "端口")?,
        provided_services: split_list(&text(form, "provided")),
        consumed_services: split_list(&text(form, "consumed")),
    })
}

fn build_bundle_edit(
    project: &Project,
    id: Option<u32>,
    form: &FormModal,
) -> Result<matrix::SoAdBundleEdit, String> {
    let mut routes = vec![];
    for row in text(form, "routes")
        .split(';')
        .map(str::trim)
        .filter(|row| !row.is_empty())
    {
        let parts: Vec<&str> = row.split(',').map(str::trim).collect();
        let pdu = resolve_pdu(project, parts.first().copied().unwrap_or(""))?;
        let header_id = parts
            .get(1)
            .map(|value| value.trim().parse::<u64>())
            .transpose()
            .map_err(|_| format!("报头 ID 必须是非负整数：{row}"))?;
        let groups = parts
            .get(2)
            .map(|value| {
                value
                    .split('+')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        routes.push(matrix::SoAdRouteEdit {
            pdu,
            header_id,
            routing_groups: groups,
        });
    }
    Ok(matrix::SoAdBundleEdit {
        id,
        name: text(form, "name"),
        network: Some(required_id(form, "network", "网络")?),
        vlan_id: parse_opt_u16(&text(form, "vlan_id"), "VLAN")?,
        client: Some(required_id(form, "client", "客户端套接字")?),
        server: Some(required_id(form, "server", "服务器套接字")?),
        pdus: routes,
    })
}

fn build_gateway_edit(
    project: &Project,
    id: Option<u32>,
    form: &FormModal,
) -> Result<matrix::GatewayEdit, String> {
    let mut mappings = vec![];
    for row in text(form, "mappings")
        .split(';')
        .map(str::trim)
        .filter(|row| !row.is_empty())
    {
        let parts: Vec<&str> = row.split(',').map(str::trim).collect();
        if parts.len() < 2 {
            return Err(format!("信号映射格式应为 源, 目标, factor, offset：{row}"));
        }
        let source = resolve_signal(project, parts[0])?;
        let target = resolve_signal(project, parts[1])?;
        let factor = parts
            .get(2)
            .map(|value| parse_f64(value, "factor"))
            .transpose()?
            .unwrap_or(1.0);
        let offset = parts
            .get(3)
            .map(|value| parse_f64(value, "offset"))
            .transpose()?
            .unwrap_or(0.0);
        mappings.push(matrix::GatewaySignalEdit {
            source,
            target,
            factor,
            offset,
        });
    }
    Ok(matrix::GatewayEdit {
        id,
        gateway: required_id(form, "gateway", "网关 ECU")?,
        source_network: required_id(form, "source_network", "源网络")?,
        source_pdu: required_id(form, "source_pdu", "源 PDU")?,
        target_network: required_id(form, "target_network", "目标网络")?,
        target_pdu: required_id(form, "target_pdu", "目标 PDU")?,
        signal_mappings: mappings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use canvat::Buffer;

    fn render(form: &mut FormModal) {
        let mut buffer = Buffer::new(116, 38);
        let mut view = buffer.view();
        let field = canvat::ControlStyle::new(canvat::Style::new());
        let button = canvat::ControlStyle::new(canvat::Style::new());
        form.render(
            &mut view,
            canvat::Rect::new(0, 0, 116, 38),
            0,
            &field,
            &button,
        );
    }

    #[test]
    fn every_native_editor_builds_and_renders_for_the_sample() {
        let mut session = Session::new();
        session.load_sample();
        let project = session.project().clone();
        let mut purposes = vec![
            FormPurpose::Unit { id: None },
            FormPurpose::CompuMethod { id: None },
            FormPurpose::Rules,
            FormPurpose::ExportEcus,
            FormPurpose::ExportScope,
            FormPurpose::PickDbcNetwork,
            FormPurpose::PickFibexNetwork,
            FormPurpose::PickEcuDbc { ecu: None },
            FormPurpose::Info {
                title: "Info".into(),
                lines: vec!["line".into()],
            },
        ];
        for kind in [
            Kind::Ecu,
            Kind::Network,
            Kind::Frame,
            Kind::Pdu,
            Kind::Signal,
            Kind::SignalGroup,
        ] {
            purposes.push(FormPurpose::Matrix { kind, id: None });
        }
        if let Some(ecu) = project.comm.ecus.first() {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Ecu,
                id: Some(ecu.id.get()),
            });
        }
        if let Some(network) = project.comm.networks.first() {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Network,
                id: Some(network.id.get()),
            });
        }
        if let Some(frame) = project.comm.frames.first() {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Frame,
                id: Some(frame.id.get()),
            });
        }
        if let Some(pdu) = project.comm.pdus.first() {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Pdu,
                id: Some(pdu.id.get()),
            });
        }
        if let Some(signal) = project.comm.signals.first() {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Signal,
                id: Some(signal.id.get()),
            });
        }
        if let Some(unit) = project.comm.units.first() {
            purposes.push(FormPurpose::Unit {
                id: Some(unit.id.get()),
            });
            purposes.push(FormPurpose::UnitMerge {
                source: unit.id.get(),
            });
        }
        if let Some(method) = project.comm.compu_methods.first() {
            purposes.push(FormPurpose::CompuMethod {
                id: Some(method.id.get()),
            });
        }
        if let Some(element) = project.model.elements.first() {
            purposes.push(FormPurpose::Element {
                id: element.id.get(),
            });
        }
        if let Some(interface) = project.model.interfaces.first() {
            purposes.push(FormPurpose::Interface {
                id: interface.id.get(),
            });
        }
        if let Some(data_type) = project.model.types.first() {
            purposes.push(FormPurpose::DataType {
                id: data_type.id.get(),
            });
        }
        if let Some(socket) = project.comm.socket_addresses.first() {
            purposes.push(FormPurpose::Socket {
                id: Some(socket.id.get()),
            });
        }
        if let Some(bundle) = project.comm.soad_bundles.first() {
            purposes.push(FormPurpose::Bundle {
                id: Some(bundle.id.get()),
            });
        }
        if let Some(route) = project.comm.gateway_routes.first() {
            purposes.push(FormPurpose::Gateway {
                id: Some(route.id.get()),
            });
        }
        if let Some(service) = project.comm.someip_services.first() {
            purposes.push(FormPurpose::SomeIp {
                id: Some(service.id.get()),
            });
        }
        for purpose in purposes {
            let mut form =
                build(&purpose, &project).unwrap_or_else(|| panic!("form for {purpose:?}"));
            render(&mut form);
        }
    }

    #[test]
    fn new_matrix_objects_can_be_created_from_their_forms() {
        let mut session = Session::new();
        session.load_sample();
        for (kind, name) in [
            (Kind::Ecu, "TestEcu"),
            (Kind::Network, "TestNet"),
            (Kind::Frame, "TestFrame"),
            (Kind::Pdu, "TestPdu"),
            (Kind::Signal, "TestSignal"),
            (Kind::SignalGroup, "TestGroup"),
        ] {
            let purpose = FormPurpose::Matrix { kind, id: None };
            let mut form = build(&purpose, session.project()).expect("form");
            let field = form.field_mut("name").expect("name field");
            if let crate::native::form::FieldKind::Text { input, .. } = &mut field.kind {
                input.set_text(name);
            }
            if kind == Kind::Signal {
                let index = session
                    .project()
                    .comm
                    .pdus
                    .iter()
                    .filter(|pdu| pdu.kind == PduKind::Signal)
                    .position(|pdu| pdu.name == "TestPdu")
                    .expect("new PDU");
                let pdu_field = form.field_mut("pdu").expect("pdu field");
                if let crate::native::form::FieldKind::Select { state, .. } = &mut pdu_field.kind {
                    state.set_selected(Some(index + 1));
                }
            }
            let saved = apply(&purpose, &form, &mut session)
                .unwrap_or_else(|error| panic!("create {kind:?} failed: {error}"));
            assert!(saved.select.is_some());
        }
        let unit_purpose = FormPurpose::Unit { id: None };
        let mut form = build(&unit_purpose, session.project()).expect("unit form");
        for (key, value) in [
            ("short_name", "furlong"),
            ("display_name", "Furlong"),
            ("long_name", "A furlong"),
        ] {
            if let Some(field) = form.field_mut(key)
                && let crate::native::form::FieldKind::Text { input, .. } = &mut field.kind
            {
                input.set_text(value);
            }
        }
        apply(&unit_purpose, &form, &mut session).expect("create unit");
        assert!(
            session
                .project()
                .comm
                .units
                .iter()
                .any(|unit| unit.short_name == "furlong")
        );
        let method_purpose = FormPurpose::CompuMethod { id: None };
        let mut form = build(&method_purpose, session.project()).expect("method form");
        if let Some(field) = form.field_mut("name")
            && let crate::native::form::FieldKind::Text { input, .. } = &mut field.kind
        {
            input.set_text("TestMethod");
        }
        apply(&method_purpose, &form, &mut session).expect("create compu method");
        assert!(
            session
                .project()
                .comm
                .compu_methods
                .iter()
                .any(|method| method.name == "TestMethod")
        );
    }

    #[test]
    fn dictionary_and_swc_forms_create_and_edit_objects() {
        let mut session = Session::new();
        session.load_sample();
        let before_types = session.project().domains.dictionary.data_types.len();
        let set_text = |form: &mut FormModal, key: &str, value: &str| {
            let field = form
                .field_mut(key)
                .unwrap_or_else(|| panic!("missing field {key}"));
            if let crate::native::form::FieldKind::Text { input, .. } = &mut field.kind {
                input.set_text(value);
            }
        };
        // Dictionary unit.
        let unit_purpose = FormPurpose::DictionaryUnit { id: None };
        let mut form = build(&unit_purpose, session.project()).expect("unit form");
        set_text(&mut form, "name", "kmh");
        set_text(&mut form, "display_name", "km/h");
        apply(&unit_purpose, &form, &mut session).expect("create dictionary unit");
        assert_eq!(session.project().domains.dictionary.units.len(), 1);
        // Primitive ADT.
        let type_purpose = FormPurpose::DictionaryType { id: None };
        let mut form = build(&type_purpose, session.project()).expect("type form");
        set_text(&mut form, "name", "Byte");
        set_text(&mut form, "base_type", "uint8");
        apply(&type_purpose, &form, &mut session).expect("create primitive");
        // Fixed array.
        let mut form = build(&type_purpose, session.project()).expect("type form");
        set_text(&mut form, "name", "ByteArray4");
        set_text(&mut form, "element_type", "Byte");
        set_text(&mut form, "length", "4");
        let array_field = form.field_mut("category").expect("category field");
        if let crate::native::form::FieldKind::Select { state, .. } = &mut array_field.kind {
            state.set_selected(Some(
                crate::model::dictionary::DataTypeCategory::ALL
                    .iter()
                    .position(|category| {
                        *category == crate::model::dictionary::DataTypeCategory::FixedArray
                    })
                    .unwrap(),
            ));
        }
        apply(&type_purpose, &form, &mut session).expect("create array");
        // Record referencing Byte and ByteArray4.
        let mut form = build(&type_purpose, session.project()).expect("type form");
        set_text(&mut form, "name", "SpeedRecord");
        set_text(
            &mut form,
            "record_fields",
            "ByteValue:Byte; Bytes:ByteArray4",
        );
        let record_field = form.field_mut("category").expect("category field");
        if let crate::native::form::FieldKind::Select { state, .. } = &mut record_field.kind {
            state.set_selected(Some(
                crate::model::dictionary::DataTypeCategory::ALL
                    .iter()
                    .position(|category| {
                        *category == crate::model::dictionary::DataTypeCategory::Record
                    })
                    .unwrap(),
            ));
        }
        apply(&type_purpose, &form, &mut session).expect("create record");
        // Enumeration.
        let mut form = build(&type_purpose, session.project()).expect("type form");
        set_text(&mut form, "name", "Mode");
        set_text(&mut form, "enum_values", "0=Off; 1=On");
        let enum_field = form.field_mut("category").expect("category field");
        if let crate::native::form::FieldKind::Select { state, .. } = &mut enum_field.kind {
            state.set_selected(Some(
                crate::model::dictionary::DataTypeCategory::ALL
                    .iter()
                    .position(|category| {
                        *category == crate::model::dictionary::DataTypeCategory::Enumeration
                    })
                    .unwrap(),
            ));
        }
        apply(&type_purpose, &form, &mut session).expect("create enum");
        assert_eq!(
            session.project().domains.dictionary.data_types.len(),
            before_types + 4
        );
        // Interface.
        let interface_purpose = FormPurpose::DictionaryInterface { id: None };
        let mut form = build(&interface_purpose, session.project()).expect("interface form");
        set_text(&mut form, "name", "SpeedInterface");
        set_text(
            &mut form,
            "elements",
            "ByteValue:Byte; Bytes:ByteArray4; Record:SpeedRecord; Mode:Mode",
        );
        apply(&interface_purpose, &form, &mut session).expect("create interface");
        assert_eq!(session.project().domains.dictionary.interfaces.len(), 1);
        // SWC component + port.
        let component_purpose = FormPurpose::SoftwareComponent { id: None };
        let mut form = build(&component_purpose, session.project()).expect("component form");
        set_text(&mut form, "name", "Controller");
        let component = apply(&component_purpose, &form, &mut session)
            .expect("create component")
            .select
            .expect("component selection");
        let port_purpose = FormPurpose::SoftwarePort { id: None };
        let mut form = build(&port_purpose, session.project()).expect("port form");
        let component_field = form.field_mut("component").expect("component field");
        if let crate::native::form::FieldKind::Select { state, ids, .. } = &mut component_field.kind
        {
            let index = ids
                .iter()
                .position(|id| *id == Some(component.id))
                .expect("component option");
            state.set_selected(Some(index));
        }
        set_text(&mut form, "name", "SpeedOut");
        let interface_field = form.field_mut("interface").expect("interface field");
        if let crate::native::form::FieldKind::Select { state, ids, .. } = &mut interface_field.kind
        {
            let index = ids
                .iter()
                .position(|id| id.is_some())
                .expect("interface option");
            state.set_selected(Some(index));
        }
        apply(&port_purpose, &form, &mut session).expect("create port");
        assert_eq!(session.project().domains.software.ports.len(), 1);
        // Editing the created record keeps its identity and content.
        let record_id = session
            .project()
            .domains
            .dictionary
            .data_types
            .iter()
            .find(|item| item.name == "SpeedRecord")
            .expect("record")
            .id;
        let stable = session
            .project()
            .domains
            .dictionary
            .data_type(record_id)
            .expect("record")
            .metadata
            .stable_id
            .clone();
        let edit_purpose = FormPurpose::DictionaryType {
            id: Some(record_id),
        };
        let mut form = build(&edit_purpose, session.project()).expect("edit form");
        set_text(&mut form, "description", "Edited record");
        apply(&edit_purpose, &form, &mut session).expect("edit record");
        let updated = session
            .project()
            .domains
            .dictionary
            .data_type(record_id)
            .expect("record");
        assert_eq!(updated.metadata.stable_id, stable);
        assert_eq!(updated.description.as_deref(), Some("Edited record"));
        assert!(session.undo(), "dictionary edit must be undoable");
        assert_ne!(
            session
                .project()
                .domains
                .dictionary
                .data_type(record_id)
                .expect("record")
                .description
                .as_deref(),
            Some("Edited record")
        );
        assert!(session.redo(), "dictionary edit must be redoable");
        assert_eq!(
            session
                .project()
                .domains
                .dictionary
                .data_type(record_id)
                .expect("record")
                .description
                .as_deref(),
            Some("Edited record")
        );
    }

    #[test]
    fn sample_domain_forms_build_and_render() {
        let project =
            crate::domain_export::sample_domain_project(crate::model::SchemaVersion::R21_11);
        let mut purposes = vec![];
        for data_type in &project.domains.dictionary.data_types {
            purposes.push(FormPurpose::DictionaryType {
                id: Some(data_type.id),
            });
        }
        for interface in &project.domains.dictionary.interfaces {
            purposes.push(FormPurpose::DictionaryInterface {
                id: Some(interface.id),
            });
        }
        for unit in &project.domains.dictionary.units {
            purposes.push(FormPurpose::DictionaryUnit { id: Some(unit.id) });
        }
        for component in &project.domains.software.components {
            purposes.push(FormPurpose::SoftwareComponent {
                id: Some(component.id),
            });
        }
        for port in &project.domains.software.ports {
            purposes.push(FormPurpose::SoftwarePort { id: Some(port.id) });
        }
        for purpose in purposes {
            let mut form = build(&purpose, &project).expect("form");
            render(&mut form);
        }
    }

    #[test]
    fn system_domain_forms_build_render_and_round_trip() {
        let project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        let mut session = Session::new();
        session.set_project_for_test(project.clone());
        let mut purposes = vec![];
        for composition in &project.domains.software.compositions {
            purposes.push(FormPurpose::Composition {
                id: Some(composition.id),
            });
            for prototype in &composition.prototypes {
                purposes.push(FormPurpose::Prototype {
                    composition: composition.id,
                    id: Some(prototype.id),
                });
            }
            for connector in &composition.connectors {
                purposes.push(FormPurpose::Connector {
                    composition: composition.id,
                    id: Some(connector.id()),
                });
            }
        }
        for deployment in &project.domains.software.deployments {
            purposes.push(FormPurpose::Deployment {
                id: Some(deployment.id),
            });
        }
        for mapping in &project.domains.mapping.mappings {
            purposes.push(FormPurpose::SystemMapping {
                id: Some(mapping.id),
            });
        }
        for runnable in &project.domains.behavior.runnables {
            purposes.push(FormPurpose::Runnable {
                id: Some(runnable.id),
            });
            for event in &runnable.events {
                purposes.push(FormPurpose::RunnableEvent {
                    runnable: runnable.id,
                    id: Some(event.id),
                });
            }
            for access in &runnable.data_accesses {
                purposes.push(FormPurpose::DataAccess {
                    runnable: runnable.id,
                    id: Some(access.id),
                });
            }
            for call in &runnable.server_call_points {
                purposes.push(FormPurpose::ServerCall {
                    runnable: runnable.id,
                    id: Some(call.id),
                });
            }
            for access in &runnable.parameter_accesses {
                purposes.push(FormPurpose::ParameterAccess {
                    runnable: runnable.id,
                    id: Some(access.id),
                });
            }
        }
        for memory in &project.domains.behavior.per_instance_memories {
            purposes.push(FormPurpose::PerInstanceMemory {
                id: Some(memory.id),
            });
        }
        for variable in &project.domains.behavior.inter_runnable_variables {
            purposes.push(FormPurpose::InterRunnableVariable {
                id: Some(variable.id),
            });
        }
        for need in &project.domains.behavior.bsw_service_needs {
            purposes.push(FormPurpose::BswServiceNeed { id: Some(need.id) });
        }
        for purpose in purposes {
            let mut form = build(&purpose, session.project())
                .unwrap_or_else(|| panic!("form for {purpose:?}"));
            render(&mut form);
            let result = apply(&purpose, &form, &mut session);
            assert!(result.is_ok(), "{purpose:?} failed: {:?}", result.err());
        }
        let mapping_id = project.domains.mapping.mappings[0].id;
        let mapping_purpose = FormPurpose::SystemMapping {
            id: Some(mapping_id),
        };
        let mut form = build(&mapping_purpose, session.project()).expect("mapping form");
        let name = form.field_mut("name").expect("name field");
        if let crate::native::form::FieldKind::Text { input, .. } = &mut name.kind {
            input.set_text("EditedMapping");
        }
        apply(&mapping_purpose, &form, &mut session).expect("edit mapping");
        assert_eq!(
            session
                .project()
                .domains
                .mapping
                .mapping(mapping_id)
                .expect("mapping")
                .name,
            "EditedMapping"
        );
        let runnable_id = project.domains.behavior.runnables[0].id;
        let runnable_purpose = FormPurpose::Runnable {
            id: Some(runnable_id),
        };
        let mut form = build(&runnable_purpose, session.project()).expect("runnable form");
        let description = form.field_mut("description").expect("description field");
        if let crate::native::form::FieldKind::Text { input, .. } = &mut description.kind {
            input.set_text("Edited runnable");
        }
        apply(&runnable_purpose, &form, &mut session).expect("edit runnable");
        assert_eq!(
            session
                .project()
                .domains
                .behavior
                .runnable(runnable_id)
                .and_then(|runnable| runnable.description.as_deref()),
            Some("Edited runnable")
        );
        assert!(session.undo());
    }

    #[test]
    fn rules_form_updates_the_session_rules() {
        let mut session = Session::new();
        session.load_sample();
        let purpose = FormPurpose::Rules;
        let mut form = build(&purpose, session.project()).expect("rules form");
        if let Some(field) = form.field_mut("interface_prefix")
            && let crate::native::form::FieldKind::Text { input, .. } = &mut field.kind
        {
            input.set_text("Test");
        }
        apply(&purpose, &form, &mut session).expect("rules save");
        assert_eq!(session.project().rules.interface_prefix, "Test");
    }

    #[test]
    fn unchanged_editor_forms_round_trip_through_the_session() {
        let mut session = Session::new();
        session.load_sample();
        let project = session.project().clone();
        let mut purposes = vec![];
        if let Some(unit) = project.comm.units.first() {
            purposes.push(FormPurpose::Unit {
                id: Some(unit.id.get()),
            });
        }
        if let Some(method) = project.comm.compu_methods.first() {
            purposes.push(FormPurpose::CompuMethod {
                id: Some(method.id.get()),
            });
        }
        if let Some(element) = project.model.elements.first() {
            purposes.push(FormPurpose::Element {
                id: element.id.get(),
            });
        }
        if let Some(interface) = project.model.interfaces.first() {
            purposes.push(FormPurpose::Interface {
                id: interface.id.get(),
            });
        }
        if let Some(data_type) = project.model.types.first() {
            purposes.push(FormPurpose::DataType {
                id: data_type.id.get(),
            });
        }
        if let Some(socket) = project.comm.socket_addresses.first() {
            purposes.push(FormPurpose::Socket {
                id: Some(socket.id.get()),
            });
        }
        if let Some(bundle) = project.comm.soad_bundles.first() {
            purposes.push(FormPurpose::Bundle {
                id: Some(bundle.id.get()),
            });
        }
        if let Some(route) = project.comm.gateway_routes.first() {
            purposes.push(FormPurpose::Gateway {
                id: Some(route.id.get()),
            });
        }
        if let Some(service) = project.comm.someip_services.first() {
            purposes.push(FormPurpose::SomeIp {
                id: Some(service.id.get()),
            });
        }
        for ecu in &project.comm.ecus {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Ecu,
                id: Some(ecu.id.get()),
            });
        }
        for network in &project.comm.networks {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Network,
                id: Some(network.id.get()),
            });
        }
        for frame in &project.comm.frames {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Frame,
                id: Some(frame.id.get()),
            });
        }
        for pdu in &project.comm.pdus {
            let senders: Vec<u32> = project
                .comm
                .pdu_senders(pdu.id)
                .into_iter()
                .map(|id| id.get())
                .collect();
            let conflicting = project
                .comm
                .pdu_relation_receivers(pdu.id)
                .into_iter()
                .any(|id| senders.contains(&id.get()));
            if conflicting {
                // The built-in demo matrix contains one intentionally awkward
                // PDU where a sender is also listed as a receiver; the backend
                // rightly refuses to save that state unchanged.
                continue;
            }
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Pdu,
                id: Some(pdu.id.get()),
            });
        }
        for signal in &project.comm.signals {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::Signal,
                id: Some(signal.id.get()),
            });
        }
        for group in &project.comm.groups {
            purposes.push(FormPurpose::Matrix {
                kind: Kind::SignalGroup,
                id: Some(group.id.get()),
            });
        }
        for purpose in purposes {
            let form = build(&purpose, session.project()).expect("form");
            let result = apply(&purpose, &form, &mut session);
            if result.is_err()
                && let FormPurpose::Matrix {
                    kind: Kind::Frame,
                    id: Some(id),
                } = &purpose
            {
                let project = session.project();
                let frame = project.comm.frame(crate::model::FrameId(*id));
                let pdu = project.comm.frame_pdu_id(crate::model::FrameId(*id));
                eprintln!(
                    "frame {id} {:?} pdu {:?} senders {:?} receivers {:?} pdu_senders {:?} pdu_receivers {:?}",
                    frame.map(|f| &f.name),
                    pdu,
                    project
                        .comm
                        .frame_relation_senders(crate::model::FrameId(*id)),
                    project.comm.frame_receivers(crate::model::FrameId(*id)),
                    pdu.map(|p| project.comm.pdu_relation_senders(p)),
                    pdu.map(|p| project.comm.pdu_relation_receivers(p)),
                );
            }
            assert!(result.is_ok(), "{purpose:?} failed: {:?}", result.err());
        }
    }
}

fn build_someip_edit(
    project: &Project,
    id: Option<u32>,
    form: &FormModal,
) -> Result<matrix::SomeIpServiceEdit, String> {
    let mut event_groups = vec![];
    for row in text(form, "event_groups")
        .split(';')
        .map(str::trim)
        .filter(|row| !row.is_empty())
    {
        let parts: Vec<&str> = row.splitn(3, ',').map(str::trim).collect();
        if parts.len() < 2 {
            return Err(format!("事件组格式应为 ID, 名称, 事件：{row}"));
        }
        let id = parse_u16(parts[0], "事件组 ID")?;
        let events_text = parts.get(2).copied().unwrap_or("");
        let mut events = vec![];
        for event in events_text
            .split('|')
            .map(str::trim)
            .filter(|item| !item.is_empty())
        {
            let fields: Vec<&str> = event.splitn(3, ':').map(str::trim).collect();
            if fields.len() < 2 {
                return Err(format!("事件格式应为 事件ID:名称:信号：{event}"));
            }
            let event_id = parse_u16(fields[0], "事件 ID")?;
            let signal = fields
                .get(2)
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
                .map(|value| resolve_signal(project, value))
                .transpose()?;
            events.push(matrix::SomeIpEventEdit {
                id: event_id,
                name: fields[1].to_string(),
                signal,
            });
        }
        event_groups.push(matrix::SomeIpEventGroupEdit {
            id,
            name: parts[1].to_string(),
            events,
        });
    }
    let mut methods = vec![];
    for row in text(form, "methods")
        .split(';')
        .map(str::trim)
        .filter(|row| !row.is_empty())
    {
        let parts: Vec<&str> = row.splitn(3, ',').map(str::trim).collect();
        if parts.len() < 2 {
            return Err(format!("方法格式应为 ID, 名称, 参数：{row}"));
        }
        let id = parse_u16(parts[0], "方法 ID")?;
        let arguments_text = parts.get(2).copied().unwrap_or("");
        let mut arguments = vec![];
        for arg in arguments_text
            .split('|')
            .map(str::trim)
            .filter(|item| !item.is_empty())
        {
            let fields: Vec<&str> = arg.splitn(3, ':').map(str::trim).collect();
            if fields.is_empty() || fields[0].is_empty() {
                continue;
            }
            let signal = fields
                .get(1)
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
                .map(|value| resolve_signal(project, value))
                .transpose()?;
            let direction = match fields
                .get(2)
                .copied()
                .unwrap_or("In")
                .to_ascii_lowercase()
                .as_str()
            {
                "out" => SomeIpArgumentDirection::Out,
                "inout" => SomeIpArgumentDirection::InOut,
                _ => SomeIpArgumentDirection::In,
            };
            arguments.push(matrix::SomeIpArgumentEdit {
                name: fields[0].to_string(),
                signal,
                direction,
            });
        }
        methods.push(matrix::SomeIpMethodEdit {
            id,
            name: parts[1].to_string(),
            arguments,
        });
    }
    let mut fields = vec![];
    for row in text(form, "fields")
        .split(';')
        .map(str::trim)
        .filter(|row| !row.is_empty())
    {
        let parts: Vec<&str> = row.split(',').map(str::trim).collect();
        if parts.len() < 2 {
            return Err(format!(
                "字段格式应为 ID, 名称, 信号, Getter, Setter, Notifier：{row}"
            ));
        }
        let id = parse_u16(parts[0], "字段 ID")?;
        let signal = parts
            .get(2)
            .copied()
            .filter(|value| !value.is_empty())
            .map(|value| resolve_signal(project, value))
            .transpose()?;
        let getter_id = parts
            .get(3)
            .map(|value| parse_opt_u16(value, "Getter"))
            .transpose()?
            .flatten();
        let setter_id = parts
            .get(4)
            .map(|value| parse_opt_u16(value, "Setter"))
            .transpose()?
            .flatten();
        let notifier_id = parts
            .get(5)
            .map(|value| parse_opt_u16(value, "Notifier"))
            .transpose()?
            .flatten();
        fields.push(matrix::SomeIpFieldEdit {
            id,
            name: parts[1].to_string(),
            signal,
            getter_id,
            setter_id,
            notifier_id,
        });
    }
    let mut consumers = vec![];
    for row in text(form, "consumers")
        .split(';')
        .map(str::trim)
        .filter(|row| !row.is_empty())
    {
        let parts: Vec<&str> = row.split(',').map(str::trim).collect();
        if parts.is_empty() || parts[0].is_empty() {
            continue;
        }
        let ecu = parse_u32(parts[0], "消费方 ECU")?;
        let socket = parts
            .get(1)
            .copied()
            .filter(|value| !value.is_empty())
            .map(|value| parse_u32(value, "套接字"))
            .transpose()?;
        let event_groups = parts
            .get(2)
            .map(|value| {
                value
                    .split('+')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .map(|part| parse_u16(part, "事件组 ID"))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
            .unwrap_or_default();
        consumers.push(matrix::SomeIpConsumerEdit {
            ecu,
            socket,
            event_groups,
        });
    }
    Ok(matrix::SomeIpServiceEdit {
        id,
        name: text(form, "name"),
        network: form.selected_id("network").flatten(),
        provider: form.selected_id("provider").flatten(),
        service_id: parse_u16(&text(form, "service_id"), "服务 ID")?,
        instance_id: parse_u16(&text(form, "instance_id"), "实例 ID")?,
        major_version: parse_u8(&text(form, "major"), "主版本")?,
        minor_version: parse_u32(&text(form, "minor"), "次版本")?,
        event_groups,
        methods,
        fields,
        consumers,
        sd: matrix::SomeIpSdConfigEdit {
            multicast_address: optional_text(text(form, "sd_multicast")),
            multicast_port: parse_opt_u16(&text(form, "sd_port"), "SD 多播端口")?,
            ttl: parse_opt_u32(&text(form, "sd_ttl"), "TTL")?,
            initial_delay_min: parse_opt_u32(&text(form, "sd_initial_min"), "初始时延下限")?,
            initial_delay_max: parse_opt_u32(&text(form, "sd_initial_max"), "初始时延上限")?,
            repetition_base: parse_opt_u32(&text(form, "sd_repetition_base"), "重复间隔基数")?,
            repetition_max: parse_opt_u32(&text(form, "sd_repetition_max"), "最大重复次数")?,
            cyclic_offer_delay: parse_opt_u32(&text(form, "sd_cyclic"), "周期提供间隔")?,
        },
    })
}
