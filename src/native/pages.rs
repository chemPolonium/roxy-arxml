//! Native workbench page list.

use crate::model::Kind;
use crate::snapshot::Snapshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Communication,
    Visualization,
    Traffic,
    Networks,
    Ethernet,
    SomeIp,
    Gateways,
    Ecus,
    Frames,
    Pdus,
    Groups,
    Signals,
    CompuMethods,
    BaseTypes,
    Units,
    Interfaces,
    Elements,
    Types,
    Export,
    Rules,
    Help,
    DictionaryTypes,
    DictionaryInterfaces,
    DictionaryUnits,
    SoftwareComponents,
    SoftwarePorts,
    Compositions,
    SystemMappings,
    InternalBehavior,
    SystemTrace,
    TraceGraph,
    DiffView,
    PreBuild,
    Integration,
}

pub const ALL_PAGES: [Page; 35] = [
    Page::Overview,
    Page::Communication,
    Page::Visualization,
    Page::Traffic,
    Page::Networks,
    Page::Ethernet,
    Page::SomeIp,
    Page::Gateways,
    Page::Ecus,
    Page::Frames,
    Page::Pdus,
    Page::Groups,
    Page::Signals,
    Page::CompuMethods,
    Page::BaseTypes,
    Page::Units,
    Page::Interfaces,
    Page::Elements,
    Page::Types,
    Page::DictionaryTypes,
    Page::DictionaryInterfaces,
    Page::DictionaryUnits,
    Page::SoftwareComponents,
    Page::SoftwarePorts,
    Page::Compositions,
    Page::SystemMappings,
    Page::InternalBehavior,
    Page::SystemTrace,
    Page::TraceGraph,
    Page::DiffView,
    Page::PreBuild,
    Page::Integration,
    Page::Export,
    Page::Rules,
    Page::Help,
];

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Overview => "概览",
            Page::Communication => "通信矩阵",
            Page::Visualization => "信号 / 槽位布局",
            Page::Traffic => "网络流量",
            Page::Networks => "网络",
            Page::Ethernet => "以太网",
            Page::SomeIp => "SOME/IP 服务",
            Page::Gateways => "网关",
            Page::Ecus => "ECU",
            Page::Frames => "帧",
            Page::Pdus => "PDU",
            Page::Groups => "信号组",
            Page::Signals => "信号",
            Page::CompuMethods => "计算方法",
            Page::BaseTypes => "基础类型",
            Page::Units => "单位",
            Page::Interfaces => "接口",
            Page::Elements => "数据元素",
            Page::Types => "数据类型",
            Page::Export => "导出预览",
            Page::Rules => "映射规则",
            Page::Help => "帮助",
            Page::DictionaryTypes => "数据字典类型",
            Page::DictionaryInterfaces => "数据字典接口",
            Page::DictionaryUnits => "数据字典单位",
            Page::SoftwareComponents => "SWC 组件",
            Page::SoftwarePorts => "SWC 端口",
            Page::Compositions => "SWC 组合",
            Page::SystemMappings => "系统映射 / 部署",
            Page::InternalBehavior => "SWC 内部行为",
            Page::SystemTrace => "跨层追溯",
            Page::TraceGraph => "图形追溯",
            Page::DiffView => "差异视图",
            Page::PreBuild => "Pre-Build 校验",
            Page::Integration => "MATLAB 集成",
        }
    }

    pub fn kind(self) -> Option<Kind> {
        match self {
            Page::Networks => Some(Kind::Network),
            Page::Ecus => Some(Kind::Ecu),
            Page::Frames => Some(Kind::Frame),
            Page::Pdus => Some(Kind::Pdu),
            Page::Groups => Some(Kind::SignalGroup),
            Page::Signals => Some(Kind::Signal),
            Page::Interfaces => Some(Kind::Interface),
            Page::Elements => Some(Kind::DataElement),
            Page::Types => Some(Kind::DataType),
            Page::CompuMethods => Some(Kind::CompuMethod),
            Page::BaseTypes => Some(Kind::BaseType),
            Page::Units => Some(Kind::Unit),
            Page::Rules => Some(Kind::Rule),
            Page::DictionaryTypes => Some(Kind::DictionaryType),
            Page::DictionaryInterfaces => Some(Kind::DictionaryInterface),
            Page::DictionaryUnits => Some(Kind::DictionaryUnit),
            Page::SoftwareComponents => Some(Kind::SoftwareComponent),
            Page::SoftwarePorts => Some(Kind::SoftwarePort),
            _ => None,
        }
    }

    pub fn scoped(self) -> bool {
        matches!(
            self,
            Page::Frames | Page::Pdus | Page::Groups | Page::Signals
        )
    }

    pub fn badge(self, snapshot: &Snapshot) -> Option<usize> {
        let counts = &snapshot.counts;
        Some(match self {
            Page::Ecus => counts.ecus,
            Page::Networks => counts.networks,
            Page::Frames => counts.frames,
            Page::Pdus => counts.pdus,
            Page::Signals => counts.signals,
            Page::Groups => counts.groups,
            Page::Interfaces => counts.interfaces,
            Page::Elements => counts.elements,
            Page::Types => counts.types,
            Page::Units => snapshot.comm.units.len(),
            Page::BaseTypes => snapshot.comm.base_types.len(),
            Page::CompuMethods => snapshot.comm.compu_methods.len(),
            Page::Communication => snapshot.communication_matrix.links.len(),
            Page::Traffic => snapshot.comm.networks.len(),
            Page::Ethernet => snapshot.comm.socket_addresses.len(),
            Page::Gateways => snapshot.comm.gateway_routes.len(),
            Page::SomeIp => snapshot.comm.someip_services.len(),
            Page::DictionaryTypes => snapshot.domains.dictionary.data_types.len(),
            Page::DictionaryInterfaces => snapshot.domains.dictionary.interfaces.len(),
            Page::DictionaryUnits => snapshot.domains.dictionary.units.len(),
            Page::SoftwareComponents => snapshot.domains.software.components.len(),
            Page::SoftwarePorts => snapshot.domains.software.ports.len(),
            Page::Compositions => snapshot.domains.software.compositions.len(),
            Page::SystemMappings => {
                snapshot.domains.software.deployments.len()
                    + snapshot.domains.mapping.mappings.len()
            }
            Page::InternalBehavior => {
                snapshot.domains.behavior.runnables.len()
                    + snapshot.domains.behavior.per_instance_memories.len()
                    + snapshot.domains.behavior.inter_runnable_variables.len()
                    + snapshot.domains.behavior.bsw_service_needs.len()
            }
            Page::Overview
            | Page::Visualization
            | Page::SystemTrace
            | Page::TraceGraph
            | Page::DiffView
            | Page::PreBuild
            | Page::Integration
            | Page::Export
            | Page::Rules
            | Page::Help => {
                return None;
            }
        })
    }
}
