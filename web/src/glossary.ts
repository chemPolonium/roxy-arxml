export interface GlossaryEntry {
  en: string;
  zh: string;
  note?: string;
}

export interface GlossaryGroup {
  title: string;
  entries: GlossaryEntry[];
}

/// AUTOSAR/System Composer terminology used by the UI and the Help glossary.
/// The Chinese names follow MathWorks 中文文档 and IBM 中文文档 where those
/// documents translate the term; otherwise the common automotive usage is
/// noted instead of inventing a different word.
export const GLOSSARY: GlossaryGroup[] = [
  {
    title: "通信与网络",
    entries: [
      { en: "ECU (Electronic Control Unit)", zh: "电子控制单元（ECU）" },
      {
        en: "CommunicationCluster",
        zh: "通信簇",
        note: "中国专利 CN102611741A 将 CommunicationCluster 译为“通信簇”；工程中也常称“通信集群”。",
      },
      { en: "Network", zh: "网络" },
      { en: "PhysicalChannel", zh: "物理通道" },
      { en: "Frame", zh: "帧", note: "MathWorks 中文文档《ARXML 文件快速入门》使用“帧”。" },
      { en: "FrameTriggering", zh: "帧触发" },
      { en: "PDU (Protocol Data Unit)", zh: "协议数据单元（PDU）" },
      { en: "PDUTriggering", zh: "PDU 触发" },
      { en: "Signal", zh: "信号" },
      { en: "I-Signal", zh: "交互层信号（I-Signal）" },
      { en: "SystemSignal", zh: "系统信号" },
      { en: "SignalGroup", zh: "信号组" },
      { en: "PDU-to-FrameMapping", zh: "PDU 到帧映射" },
      { en: "Gateway", zh: "网关" },
      { en: "VLAN", zh: "虚拟局域网（VLAN）" },
    ],
  },
  {
    title: "可视化与调度",
    entries: [
      { en: "Signal / Slot Layout", zh: "信号 / 槽位布局" },
      { en: "Signal layout", zh: "信号位布局" },
      { en: "PDU band", zh: "PDU 色带" },
      { en: "Bit position", zh: "位位置" },
      { en: "Byte order", zh: "字节序" },
      { en: "Frame slot", zh: "帧槽位" },
      { en: "Slot ID", zh: "槽位 ID" },
      { en: "Static segment", zh: "静态段" },
      { en: "Dynamic segment", zh: "动态段" },
      { en: "Base cycle", zh: "基础周期" },
      { en: "Cycle repetition", zh: "周期重复" },
      { en: "Cycle multiplexing", zh: "周期复用" },
      { en: "Minislot", zh: "最小槽（minislot）" },
      { en: "Schedule table", zh: "调度表" },
    ],
  },
  {
    title: "PDU 类型与安全",
    entries: [
      { en: "I-Signal-I-PDU", zh: "信号 I-PDU" },
      { en: "Container-I-PDU", zh: "容器 I-PDU" },
      { en: "Multiplexed-I-PDU", zh: "多路复用 I-PDU" },
      { en: "Secured-I-PDU", zh: "安全 I-PDU" },
      {
        en: "SecOC (Secure Onboard Communication)",
        zh: "安全车载通信（SecOC）",
      },
      { en: "E2E (End-to-End Protection)", zh: "端到端保护（E2E）" },
      { en: "NM (Network Management)", zh: "网络管理（NM）" },
      { en: "PNC (Partial Network Cluster)", zh: "部分网络集群（PNC）" },
      { en: "TSN (Time-Sensitive Networking)", zh: "时间敏感网络（TSN）" },
    ],
  },
  {
    title: "接口与数据类型",
    entries: [
      { en: "Interface", zh: "接口" },
      {
        en: "SenderReceiverInterface",
        zh: "发送方-接收方接口",
        note: "MathWorks 中文文档《以编程方式配置 AUTOSAR 发送方-接收方通信》。",
      },
      { en: "ClientServerInterface", zh: "客户端-服务器接口" },
      {
        en: "DataElement",
        zh: "数据元素",
        note: "MathWorks System Composer 中文文档使用“数据元素”。",
      },
      { en: "DataType", zh: "数据类型" },
      {
        en: "ApplicationDataType",
        zh: "应用数据类型",
        note: "MathWorks 中文文档《配置 AUTOSAR 代码生成》使用“应用程序数据类型”。",
      },
      { en: "ImplementationDataType", zh: "实现数据类型" },
      {
        en: "BaseType / SW-BASE-TYPE",
        zh: "基础类型 / 软件基类型",
        note: "MathWorks 中文文档将 SW-BASE-TYPE 译为“软件基类型”。",
      },
      {
        en: "CompuMethod",
        zh: "计算方法",
        note: "MathWorks 中文文档《AUTOSAR 数据类型》使用“计算方法”。",
      },
      {
        en: "DataConstraint",
        zh: "数据约束",
        note: "MathWorks 中文文档使用“物理数据约束”。",
      },
      { en: "Unit", zh: "单位" },
      { en: "ValueType", zh: "值类型" },
      { en: "DataTypeMap", zh: "数据类型映射" },
      { en: "DataDictionary", zh: "数据字典" },
    ],
  },
  {
    title: "以太网与 SOME/IP",
    entries: [
      { en: "SocketAddress", zh: "套接字地址" },
      { en: "SoAd (Socket Adaptor)", zh: "套接字适配器（SoAd）" },
      { en: "ConnectionBundle", zh: "连接束（Connection Bundle）" },
      { en: "RoutingGroup", zh: "路由组" },
      { en: "NetworkEndpoint", zh: "网络端点" },
      { en: "CouplingPort", zh: "耦合端口" },
      { en: "CommunicationConnector", zh: "通信连接器" },
      { en: "MAC address", zh: "MAC 地址" },
      {
        en: "SOME/IP",
        zh: "基于 IP 的可扩展面向服务中间件（SOME/IP）",
        note: "全称 Scalable service-Oriented MiddlewarE over IP。",
      },
      { en: "ServiceInstance", zh: "服务实例" },
      { en: "ServiceInterface", zh: "服务接口" },
      { en: "EventGroup", zh: "事件组" },
      { en: "Event", zh: "事件" },
      { en: "Method", zh: "方法" },
      { en: "Field", zh: "字段" },
      { en: "ServiceDiscovery", zh: "服务发现" },
      { en: "Provider / Consumer", zh: "提供方 / 消费方" },
    ],
  },
  {
    title: "流程与交付",
    entries: [
      {
        en: "ECU Extract",
        zh: "ECU 抽取（ECU Extract）",
        note: "IBM 中文文档使用“ECU 抽取”；MathWorks 中文文档也使用“ECU 提取信息”。",
      },
      { en: "System Description", zh: "系统描述（System Description）" },
      { en: "Baseline", zh: "基线" },
      { en: "Drift", zh: "差异（Drift）" },
      { en: "Traceability", zh: "可追溯性" },
      { en: "Supplier", zh: "供应商" },
      { en: "Mapping Rules", zh: "映射规则" },
      { en: "Export Preview", zh: "导出预览" },
    ],
  },
];

export interface GlossarySource {
  label: string;
  href: string;
}

export const GLOSSARY_SOURCES: GlossarySource[] = [
  {
    label: "MathWorks System Composer 中文文档（数据接口、数据元素、值类型）",
    href: "https://ww2.mathworks.cn/help/systemcomposer/ug/define-interfaces-1.html",
  },
  {
    label: "MathWorks AUTOSAR 中文文档（数据类型、计算方法）",
    href: "https://ww2.mathworks.cn/help/autosar/autosar-data-types.html",
  },
  {
    label: "MathWorks 中文文档（帧、PDU、FrameTriggering）",
    href: "https://www.mathworks.com/help/releases/r2025a/vnt/ug/get-started-with-arxml-files.html",
  },
  {
    label: "IBM 中文文档（ECU 抽取）",
    href: "https://m.ibm.com/docs/zh/SSB2MU_9.0.1/com.ibm.rhp.autosar.doc/topics/r_usingecu.html",
  },
  {
    label: "中国专利 CN102611741A（CommunicationCluster 通信簇、ECUInstance 电控单元）",
    href: "https://patents.google.com/patent/CN102611741A/zh",
  },
];
