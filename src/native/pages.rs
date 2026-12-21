//! Native page list, matching the browser workbench's navigation.

use crate::model::Kind;
use crate::server::Snapshot;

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
}

pub const ALL_PAGES: [Page; 22] = [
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
            Page::Overview | Page::Visualization | Page::Export | Page::Rules | Page::Help => {
                return None;
            }
        })
    }

    pub fn pending_migration(self) -> bool {
        matches!(
            self,
            Page::Visualization | Page::Traffic | Page::Ethernet | Page::SomeIp | Page::Gateways
        )
    }
}
