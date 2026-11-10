import type {
  Comm,
  DataElement,
  DataType,
  IfModel,
  Key,
  Kind,
  Network,
  Pdu,
  Snapshot,
} from "./types";

export type PageId =
  | "overview"
  | "communication"
  | "visualization"
  | "traffic"
  | "ecus"
  | "networks"
  | "ethernet"
  | "someip"
  | "gateways"
  | "frames"
  | "pdus"
  | "signals"
  | "groups"
  | "interfaces"
  | "elements"
  | "types"
  | "units"
  | "compumethods"
  | "basetypes"
  | "export"
  | "rules"
  | "help";

export const PAGES: { id: PageId; label: string; kind?: Kind }[] = [
  { id: "overview", label: "概览" },
  { id: "communication", label: "通信矩阵" },
  { id: "visualization", label: "信号 / 槽位布局" },
  { id: "traffic", label: "网络流量" },
  { id: "networks", label: "网络", kind: "Network" },
  { id: "ethernet", label: "以太网" },
  { id: "someip", label: "SOME/IP 服务" },
  { id: "gateways", label: "网关" },
  { id: "ecus", label: "ECU", kind: "Ecu" },
  { id: "frames", label: "帧", kind: "Frame" },
  { id: "pdus", label: "PDU", kind: "Pdu" },
  { id: "groups", label: "信号组", kind: "SignalGroup" },
  { id: "signals", label: "信号", kind: "Signal" },
  { id: "compumethods", label: "计算方法", kind: "CompuMethod" },
  { id: "basetypes", label: "基础类型", kind: "BaseType" },
  { id: "units", label: "单位", kind: "Unit" },
  { id: "interfaces", label: "接口", kind: "Interface" },
  { id: "elements", label: "数据元素", kind: "DataElement" },
  { id: "types", label: "数据类型", kind: "DataType" },
  { id: "export", label: "导出预览" },
  { id: "rules", label: "映射规则" },
  { id: "help", label: "帮助" },
];

export const MATRIX_KINDS: Kind[] = [
  "Ecu",
  "Network",
  "Frame",
  "Pdu",
  "Signal",
  "SignalGroup",
];

export function isMatrixKind(kind: Kind): boolean {
  return MATRIX_KINDS.includes(kind);
}

export function isCatalogKind(kind: Kind): boolean {
  return kind === "Unit" || kind === "CompuMethod";
}

export function isGeneratedKind(kind: Kind): boolean {
  return kind === "Interface" || kind === "DataElement" || kind === "DataType";
}

export function kindLabel(kind: Kind): string {
  switch (kind) {
    case "Ecu":
      return "ECU";
    case "Network":
      return "网络";
    case "Frame":
      return "帧";
    case "Pdu":
      return "PDU";
    case "Signal":
      return "信号";
    case "SignalGroup":
      return "信号组";
    case "Interface":
      return "接口";
    case "DataElement":
      return "数据元素";
    case "DataType":
      return "数据类型";
    case "Unit":
      return "单位";
    case "BaseType":
      return "基础类型";
    case "CompuMethod":
      return "计算方法";
    case "Rule":
      return "规则";
    default:
      return kind;
  }
}

export type Tone = "danger" | "warning" | "success" | "muted" | "accent";

export interface Cell {
  text: string;
  tone?: Tone;
  ref?: Key;
  right?: boolean;
  title?: string;
  /// A muted second line for an optional value that should not take a column.
  detail?: string;
}

export interface Column {
  label: string;
  width?: number;
  right?: boolean;
}

export interface TableModel {
  columns: Column[];
  rows: { key: Key; cells: Cell[] }[];
}

export type ScopeDirection = "either" | "sent" | "received";

export interface TableScope {
  network: number | null;
  ecu: number | null;
  direction: ScopeDirection;
}

export const EMPTY_SCOPE: TableScope = {
  network: null,
  ecu: null,
  direction: "either",
};

const SCOPED_PAGES: PageId[] = ["frames", "pdus", "groups", "signals"];

export function scopedPage(page: PageId): boolean {
  return SCOPED_PAGES.includes(page);
}

export function countFor(snapshot: Snapshot, page: PageId): number {
  const { counts } = snapshot;
  switch (page) {
    case "ecus":
      return counts.ecus;
    case "networks":
      return counts.networks;
    case "frames":
      return counts.frames;
    case "pdus":
      return counts.pdus;
    case "signals":
      return counts.signals;
    case "groups":
      return counts.groups;
    case "interfaces":
      return counts.interfaces;
    case "elements":
      return counts.elements;
    case "types":
      return counts.types;
    case "units":
      return snapshot.comm.units.length;
    case "basetypes":
      return snapshot.comm.base_types.length;
    case "compumethods":
      return snapshot.comm.compu_methods.length;
    case "overview":
      // A sum of unrelated object types reads like a count of one thing.
      // Overview is a dashboard, not an object list, so it has no badge.
      return 0;
    case "communication":
      return snapshot.communication_matrix.links.length;
    case "traffic":
      return snapshot.comm.networks.length;
    case "ethernet":
      return snapshot.comm.socket_addresses?.length ?? 0;
    case "gateways":
      return snapshot.comm.gateway_routes?.length ?? 0;
    case "someip":
      return snapshot.comm.someip_services?.length ?? 0;
    default:
      return 0;
  }
}

export function tableFor(
  snapshot: Snapshot,
  page: PageId,
  scope: TableScope = EMPTY_SCOPE,
): TableModel {
  const { comm, model } = snapshot;
  const pduName = (id: number) => comm.pdus.find((pdu) => pdu.id === id)?.name ?? "—";
  const frameName = (id: number | null) =>
    id == null ? "—" : comm.frames.find((frame) => frame.id === id)?.name ?? "—";
  const ecuName = (id: number) =>
    id === 0xffffffff ? "—" : comm.ecus.find((ecu) => ecu.id === id)?.name ?? "—";
  const networkName = (id: number) =>
    comm.networks.find((network) => network.id === id)?.name ?? "—";
  const signalName = (id: number | null) =>
    id == null ? "—" : comm.signals.find((signal) => signal.id === id)?.name ?? "—";
  const systemSignalName = (id: number | null) =>
    id == null
      ? null
      : comm.system_signals.find((system) => system.id === id)?.name ?? null;
  const elementForSignal = (id: number) =>
    model.elements.find((element) => element.source_signal === id);
  const typeName = (id: number | null) =>
    id == null ? "—" : model.types.find((type) => type.id === id)?.name ?? "—";
  const interfaceName = (id: number) =>
    model.interfaces.find((item) => item.id === id)?.name ?? "—";
  const names = (ids: number[], lookup: (id: number) => string) =>
    ids.length === 0 ? "—" : ids.map(lookup).join(", ");
  const senderCell = (ids: number[]): Cell => {
    const labels = ids.map(ecuName).filter((name) => name !== "—");
    if (labels.length === 0) return { text: "—", tone: "muted" };
    if (labels.length === 1) return { text: labels[0] };
    return {
      text: `${labels[0]} 等 ${labels.length} 个`,
      title: labels.join(", "),
    };
  };
  const pduById = (id: number | null) =>
    id == null ? undefined : comm.pdus.find((item) => item.id === id);
  const pduRoute = (pdu: Pdu): Pdu =>
    pduById(pdu.container) ??
    pduById(pdu.multiplexed_parent) ??
    pduById(pdu.secured_parent) ??
    pdu;
  const addPduSenders = (ids: Set<number>, pdu: Pdu) => {
    pdu.senders.forEach((id) => ids.add(id));
    if (pdu.sender !== 0xffffffff) ids.add(pdu.sender);
  };
  const pduSenderIds = (pdu: Pdu): number[] => {
    const route = pduRoute(pdu);
    const ids = new Set<number>();
    addPduSenders(ids, route);
    addPduSenders(ids, pdu);
    if (pdu.kind === "Container") {
      pdu.contained.forEach((mapping) => {
        const child = pduById(mapping.pdu);
        if (child) addPduSenders(ids, child);
      });
    } else if (pdu.kind === "Multiplexed") {
      pdu.multiplexed_parts.forEach((part) => {
        const child = pduById(part.pdu);
        if (child) addPduSenders(ids, child);
      });
    } else if (pdu.kind === "Secured" && pdu.secured_payload != null) {
      const payload = pduById(pdu.secured_payload);
      if (payload) addPduSenders(ids, payload);
    }
    return [...ids];
  };
  const pduReceiverIds = (pdu: Pdu): number[] => {
    const route = pduRoute(pdu);
    const ids = new Set([...route.receivers, ...pdu.receivers]);
    if (pdu.kind === "Container") {
      pdu.contained.forEach((mapping) => {
        const child = pduById(mapping.pdu);
        child?.receivers.forEach((id) => ids.add(id));
      });
    } else if (pdu.kind === "Multiplexed") {
      pdu.multiplexed_parts.forEach((part) => {
        const child = pduById(part.pdu);
        child?.receivers.forEach((id) => ids.add(id));
      });
    } else if (pdu.kind === "Secured" && pdu.secured_payload != null) {
      pduById(pdu.secured_payload)?.receivers.forEach((id) => ids.add(id));
    }
    return [...ids];
  };
  const pduNetwork = (pdu: Pdu): number | null => {
    const frame = pduRoute(pdu).frame;
    return frame == null
      ? null
      : comm.frames.find((item) => item.id === frame)?.network ?? null;
  };
  const frameSenderIds = (frame: (typeof comm.frames)[number]): number[] => {
    if (frame.senders.length > 0) return frame.senders;
    const linked = pduById(frame.pdu);
    return linked ? pduSenderIds(linked) : [];
  };
  const frameReceiverIds = (frame: (typeof comm.frames)[number]): number[] => {
    const linked = pduById(frame.pdu);
    return linked ? pduReceiverIds(linked) : [];
  };
  const signalSenderIds = (signal: (typeof comm.signals)[number]): number[] => {
    if (signal.senders.length > 0) return signal.senders;
    const pdu = pduById(signal.pdu);
    return pdu ? pduSenderIds(pdu) : [];
  };
  const signalReceiverIds = (signal: (typeof comm.signals)[number]): number[] => {
    const pdu = pduById(signal.pdu);
    return pdu ? pduReceiverIds(pdu) : [];
  };
  const groupSenderIds = (group: (typeof comm.groups)[number]): number[] =>
    Array.from(
      new Set(
        group.signals.flatMap((id) => {
          const signal = comm.signals.find((item) => item.id === id);
          return signal ? signalSenderIds(signal) : [];
        }),
      ),
    );
  const groupReceiverIds = (group: (typeof comm.groups)[number]): number[] =>
    Array.from(
      new Set(
        group.signals.flatMap((id) => {
          const signal = comm.signals.find((item) => item.id === id);
          return signal ? signalReceiverIds(signal) : [];
        }),
      ),
    );
  const groupNetworks = (group: (typeof comm.groups)[number]): number[] =>
    Array.from(
      new Set(
        group.signals.flatMap((id) => {
          const signal = comm.signals.find((item) => item.id === id);
          if (!signal) return [];
          const pdu = pduById(signal.pdu);
          const network = pdu ? pduNetwork(pdu) : null;
          return network == null ? [] : [network];
        }),
      ),
    );
  const withinScope = (
    networks: number[],
    senders: number[],
    receivers: number[],
  ): boolean => {
    if (scope.network != null && !networks.includes(scope.network)) return false;
    if (scope.ecu != null) {
      const sent = senders.includes(scope.ecu);
      const received = receivers.includes(scope.ecu);
      if (scope.direction === "sent" && !sent) return false;
      if (scope.direction === "received" && !received) return false;
      if (scope.direction === "either" && !sent && !received) return false;
    }
    return true;
  };
  const pduSenderCell = (pdu: Pdu): Cell => senderCell(pduSenderIds(pdu));

  switch (page) {
    case "ecus":
      return {
        columns: [
          { label: "名称" },
          { label: "网络" },
          { label: "以太网 MAC" },
        ],
        rows: comm.ecus.map((ecu) => ({
          key: { kind: "Ecu", id: ecu.id },
          cells: [
            { text: ecu.name },
            { text: names(ecu.networks, networkName), tone: "muted" },
            {
              text: ecu.ethernet_mac ?? "—",
              tone: "muted",
            },
          ],
        })),
      };
    case "networks":
      return {
        columns: [
          { label: "名称" },
          { label: "通信簇" },
          { label: "介质" },
          { label: "VLAN" },
          { label: "ECU" },
        ],
        rows: comm.networks.map((network) => ({
          key: { kind: "Network", id: network.id },
          cells: [
            { text: network.name },
            { text: clusterLabel(network) },
            {
              text:
                network.medium === "CAN" && network.can_fd
                  ? "CAN FD"
                  : network.medium,
            },
            {
              text:
                network.medium.toLowerCase() === "ethernet"
                  ? network.vlans.length > 0
                    ? network.vlans.join(", ")
                    : "Untagged"
                  : "—",
              tone: "muted",
            },
            { text: names(network.ecus, ecuName), tone: "muted" },
          ],
        })),
      };
    case "frames":
      return {
        columns: [
          { label: "名称" },
          { label: "网络" },
          { label: "PDU" },
          { label: "PDU 映射" },
          { label: "发送方" },
          { label: "地址" },
          { label: "长度", right: true },
          { label: "周期", right: true },
        ],
        rows: comm.frames
          .filter((frame) =>
            withinScope(
              [frame.network],
              frameSenderIds(frame),
              frameReceiverIds(frame),
            ),
          )
          .map((frame) => {
          const frameNetwork = comm.networks.find((network) => network.id === frame.network);
          const ethernet =
            frame.ethernet != null ||
            frameNetwork?.medium.toLowerCase() === "ethernet";
          const flexray =
            frame.flexray != null ||
            frameNetwork?.medium.toLowerCase() === "flexray";
          const senderIds = frameSenderIds(frame);
          return {
            key: { kind: "Frame", id: frame.id },
            cells: [
              { text: frame.name },
              {
                text: networkName(frame.network),
                tone: "muted",
                detail: ethernet
                  ? frame.vlan_id != null
                    ? `VLAN ${frame.vlan_id}`
                    : "VLAN untagged"
                  : undefined,
              },
              { text: pduName(frame.pdu), tone: "muted" },
              {
                text:
                  frame.pdu !== 0xffffffff
                    ? `${frame.pdu_start_position} bit · ${
                        frame.pdu_byte_order === "MostSignificantFirst"
                          ? "Motorola"
                          : "Intel"
                      }`
                    : "—",
                tone: "muted",
                title: "PDU 到帧映射的起始位置与打包字节序",
              },
              senderCell(senderIds),
              {
                text: flexray
                  ? `Slot ${frame.flexray?.slot_id ?? "—"} · ${frame.flexray?.base_cycle ?? 0}+${frame.flexray?.cycle_repetition ?? 1} · ${
                      frame.flexray?.channel ?? "Ab"
                    }`
                  : ethernet
                    ? "—"
                    : `0x${frame.can_id.toString(16).toUpperCase()}${frame.extended ? " 扩展" : ""}${frame.can_fd ? " · FD" : ""}`,
                title: flexray
                  ? "FlexRay slot / base cycle+repetition / channel"
                  : ethernet
                    ? "以太网帧没有 CAN ID"
                    : undefined,
                tone: flexray || ethernet ? "muted" : undefined,
              },
              { text: `${frame.length} B`, right: true },
              {
                text: flexray
                  ? frameNetwork?.flexray == null
                    ? "—"
                    : `${((frameNetwork.flexray.cycle_length_us * (frame.flexray?.cycle_repetition ?? 1)) / 1000).toFixed(3)} ms`
                  : frame.cycle_ms == null
                    ? "—"
                    : `${frame.cycle_ms} ms`,
                right: true,
              },
            ],
          };
        }),
      };
    case "pdus":
      return {
        columns: [
          { label: "名称" },
          { label: "类型" },
          { label: "帧 / 父对象" },
          { label: "发送方" },
          { label: "接收方" },
          { label: "信号", right: true },
          { label: "长度", right: true },
        ],
        rows: comm.pdus
          .filter((pdu) => {
            const network = pduNetwork(pdu);
            return withinScope(
              network == null ? [] : [network],
              pduSenderIds(pdu),
              pduReceiverIds(pdu),
            );
          })
          .map((pdu) => {
          const carriedBy =
            pdu.container != null
              ? comm.pdus.find((item) => item.id === pdu.container) ?? null
              : pdu.multiplexed_parent != null
                ? comm.pdus.find((item) => item.id === pdu.multiplexed_parent) ?? null
                : pdu.secured_parent != null
                  ? comm.pdus.find((item) => item.id === pdu.secured_parent) ?? null
                  : null;
          const receiverIds = pduReceiverIds(pdu);
          const signalCount =
            pdu.kind === "Container"
              ? pdu.contained.reduce(
                  (sum, mapping) =>
                    sum +
                    (comm.pdus.find((item) => item.id === mapping.pdu)?.signals.length ?? 0),
                  0,
                )
              : pdu.kind === "Multiplexed"
                ? pdu.multiplexed_parts.reduce(
                    (sum, part) =>
                      sum +
                      (comm.pdus.find((item) => item.id === part.pdu)?.signals.length ?? 0),
                    0,
                  )
                : pdu.kind === "Secured"
                  ? pdu.secured?.use_as_cryptographic_ipdu
                    ? 0
                    : (comm.pdus.find((item) => item.id === pdu.secured_payload)?.signals
                        .length ?? 0)
                  : pdu.signals.length;
          return {
            key: { kind: "Pdu", id: pdu.id },
            cells: [
              { text: pdu.name },
              {
                text:
                  pdu.kind === "Container"
                    ? "容器"
                    : pdu.kind === "Multiplexed"
                      ? "多路复用"
                      : pdu.kind === "Secured"
                        ? "安全"
                        : "信号",
                tone: pdu.kind === "Signal" ? "muted" : "accent",
              },
              carriedBy
                ? {
                    text: `属于 ${carriedBy.name}`,
                    ref: { kind: "Pdu", id: carriedBy.id },
                    tone: "muted",
                  }
                : { text: frameName(pdu.frame), tone: "muted" },
              pduSenderCell(pdu),
              { text: names(receiverIds, ecuName), tone: "muted" },
              { text: `${signalCount}`, right: true },
              { text: `${pdu.length} B`, right: true },
            ],
          };
        }),
      };
    case "signals":
      return {
        columns: [
          { label: "名称" },
          { label: "数据元素" },
          { label: "PDU" },
          { label: "起始 (bit)", width: 78, right: true },
          { label: "长度 (bit)", width: 70, right: true },
          { label: "符号 · 字节序" },
          { label: "系数 / 偏移" },
          { label: "单位" },
          { label: "存储" },
        ],
        rows: comm.signals
          .filter((signal) => {
            const pdu = pduById(signal.pdu);
            const network = pdu ? pduNetwork(pdu) : null;
            return withinScope(
              network == null ? [] : [network],
              signalSenderIds(signal),
              signalReceiverIds(signal),
            );
          })
          .map((signal) => {
          const element = elementForSignal(signal.id);
          const status = element ? statusFor(element, model) : null;
          return {
            key: { kind: "Signal", id: signal.id },
            cells: [
              {
                text: signal.name,
                detail: systemSignalName(signal.system_signal) ?? undefined,
                title: systemSignalName(signal.system_signal) ?? undefined,
              },
              element
                ? {
                    text: element.name,
                    ref: { kind: "DataElement", id: element.id },
                    tone: status ?? undefined,
                  }
                : { text: signal.duplicate_of != null ? "重复，已跳过" : "未映射", tone: "warning" },
              { text: pduName(signal.pdu), tone: "muted" },
              { text: `${signal.start_bit}`, right: true },
              { text: `${signal.length}`, right: true },
              {
                text: `${signal.signed ? "有符号" : "无符号"} · ${signal.byte_order === "MostSignificantFirst" ? "Motorola" : "Intel"}`,
                tone: "muted",
              },
              {
                text: `${fmt(signal.factor)} / ${fmt(signal.offset)}`,
                title: `系数 ${fmt(signal.factor)} · 偏移 ${fmt(signal.offset)}`,
              },
              { text: signal.unit ?? "—" },
              { text: signal.base_type ?? "—" },
            ],
          };
        }),
      };
    case "groups":
      return {
        columns: [{ label: "名称" }, { label: "成员" }],
        rows: comm.groups
          .filter((group) =>
            withinScope(
              groupNetworks(group),
              groupSenderIds(group),
              groupReceiverIds(group),
            ),
          )
          .map((group) => ({
            key: { kind: "SignalGroup", id: group.id },
            cells: [
              { text: group.name },
              { text: names(group.signals, signalName), tone: "muted" },
            ],
          })),
      };
    case "interfaces":
      return {
        columns: [
          { label: "名称" },
          { label: "包" },
          { label: "元素", width: 90, right: true },
          { label: "状态" },
          { label: "来源" },
        ],
        rows: model.interfaces.map((item) => {
          const elements = item.elements
            .map((id) => model.elements.find((element) => element.id === id))
            .filter((element): element is DataElement => element != null);
          const issue = worst(elements.map((element) => statusFor(element, model)));
          return {
            key: { kind: "Interface", id: item.id },
            cells: [
              { text: item.name },
              { text: item.package },
              { text: `${item.elements.length}`, right: true },
              { text: labelForIssue(issue), tone: issue },
              { text: item.source, tone: "muted" },
            ],
          };
        }),
      };
    case "elements":
      return {
        columns: [
          { label: "名称" },
          { label: "接口" },
          { label: "数据类型" },
          { label: "源信号" },
          { label: "状态" },
          { label: "备注" },
        ],
        rows: model.elements.map((element) => {
          const issue = statusFor(element, model);
          const source = element.source_signal;
          return {
            key: { kind: "DataElement", id: element.id },
            cells: [
              { text: element.name },
              {
                text: interfaceName(element.interface_id),
                ref: { kind: "Interface", id: element.interface_id },
                tone: "muted",
              },
              element.data_type == null
                ? { text: "—", tone: "danger" }
                : {
                    text: typeName(element.data_type),
                    ref: { kind: "DataType", id: element.data_type },
                  },
              source == null
                ? { text: "手动", tone: "muted" }
                : {
                    text: signalName(source),
                    ref: { kind: "Signal", id: source },
                  },
              { text: labelForIssue(issue), tone: issue },
              { text: element.note ?? "—", tone: "muted" },
            ],
          };
        }),
      };
    case "types":
      return {
        columns: [
          { label: "名称" },
          { label: "类别" },
          { label: "实现" },
          { label: "大小", width: 72, right: true },
          { label: "缩放" },
          { label: "单位" },
          { label: "状态" },
          { label: "被引用次数", width: 110 },
        ],
        rows: model.types.map((type) => {
          const used = model.elements.filter((element) => element.data_type === type.id).length;
          return {
            key: { kind: "DataType", id: type.id },
            cells: [
              { text: type.name },
              { text: type.category },
              { text: type.impl_type },
              { text: `${type.size_bits}`, right: true },
              { text: scalingOf(type), tone: "muted" },
              { text: type.unit ?? "—" },
              {
                text: type.needs_review ? "需复核" : "有效",
                tone: type.needs_review ? "warning" : "success",
              },
              { text: `${used}` },
            ],
          };
        }),
      };
    case "basetypes":
      return {
        columns: [
          { label: "名称" },
          { label: "位宽", right: true },
          { label: "编码" },
          { label: "平台类型" },
          { label: "被引用次数" },
        ],
        rows: comm.base_types.map((base) => {
          const width = [8, 16, 32, 64].find((size) => size >= base.size) ?? 64;
          const platform =
            base.encoding === "BOOLEAN"
              ? "boolean"
              : base.encoding === "2C"
                ? `sint${width}`
                : base.encoding === "NONE"
                  ? `uint${width}`
                  : base.encoding === "IEEE754" || base.encoding === "IEE754"
                    ? base.size === 32
                      ? "float32"
                      : base.size === 64
                        ? "float64"
                        : "—"
                    : "—";
          const used = comm.signals.filter((signal) => signal.base_type === base.name).length;
          return {
            key: { kind: "BaseType", id: base.id },
            cells: [
              { text: base.name },
              { text: `${base.size} bit`, right: true },
              { text: base.encoding },
              { text: platform },
              { text: `${used}` },
            ],
          };
        }),
      };
    case "units":
      return {
        columns: [
          { label: "短名" },
          { label: "显示名" },
          { label: "长名" },
          { label: "SI 系数", right: true },
          { label: "SI 偏移", right: true },
          { label: "被引用次数" },
        ],
        rows: comm.units.map((unit) => {
          const used = comm.compu_methods.filter((method) => method.unit === unit.id).length;
          return {
            key: { kind: "Unit", id: unit.id },
            cells: [
              { text: unit.short_name },
              { text: unit.display_name },
              { text: unit.long_name, tone: "muted" },
              { text: fmt(unit.factor_si_to_unit), right: true },
              { text: fmt(unit.offset_si_to_unit), right: true },
              { text: `${used}`, right: true },
            ],
          };
        }),
      };
    case "compumethods":
      return {
        columns: [
          { label: "名称" },
          { label: "类别" },
          { label: "单位" },
          { label: "系数", right: true },
          { label: "偏移", right: true },
          { label: "值" },
          { label: "被引用次数" },
        ],
        rows: comm.compu_methods.map((method) => {
          const unit = comm.units.find((item) => item.id === method.unit);
          const used = comm.signals.filter((signal) => signal.compu_method === method.id).length;
          return {
            key: { kind: "CompuMethod", id: method.id },
            cells: [
              { text: method.name },
              {
                text:
                  method.category === "TextTable"
                    ? "Text Table"
                    : method.category === "ScaleLinearAndTextTable"
                      ? "Linear + Text Table"
                      : method.category,
              },
              unit
                ? {
                    text: unit.display_name,
                    ref: { kind: "Unit", id: unit.id },
                  }
                : { text: "—", tone: "muted" },
              { text: fmt(method.factor), right: true },
              { text: fmt(method.offset), right: true },
              {
                text:
                  method.values.length > 0
                    ? `文本表，${method.values.length} 个值`
                    : "无文本表",
                tone: "muted",
              },
              { text: `${used}`, right: true },
            ],
          };
        }),
      };
    default:
      return { columns: [], rows: [] };
  }
}

export function scalingOf(type: DataType): string {
  const parts: string[] = [];
  if (type.values.length > 0) parts.push(`文本表，${type.values.length} 个值`);
  if (type.factor != null) parts.push(`系数 ${fmt(type.factor)}`);
  if (type.offset != null) parts.push(`偏移 ${fmt(type.offset)}`);
  if (type.unit != null) parts.push(`单位 ${type.unit}`);
  return parts.join(", ") || "无缩放";
}

export function statusFor(element: DataElement, model: IfModel): Tone {
  const type = element.data_type == null ? null : model.types.find((item) => item.id === element.data_type);
  if (element.status === "Conflict" || element.status === "Orphaned") return "danger";
  if (element.data_type == null) return "danger";
  if (element.status === "Modified" || type?.needs_review) return "warning";
  return "success";
}

export function labelForIssue(issue: Tone): string {
  switch (issue) {
    case "danger":
      return "无效";
    case "warning":
      return "需复核";
    case "success":
      return "有效";
    default:
      return "—";
  }
}

function worst(issues: Tone[]): Tone {
  if (issues.includes("danger")) return "danger";
  if (issues.includes("warning")) return "warning";
  return "success";
}

function fmt(value: number): string {
  return Number.isInteger(value) ? String(value) : String(Number(value.toFixed(6)));
}

export function formatBitRate(rate: number): string {
  if (rate >= 1_000_000) return `${fmt(rate / 1_000_000)} Mbit/s`;
  if (rate >= 1_000) return `${fmt(rate / 1_000)} kbit/s`;
  return `${fmt(rate)} bit/s`;
}

export function clusterNominalRate(cluster: string): number | null {
  const match = /(\d+(?:\.\d+)?)\s*bit\/s/i.exec(cluster);
  if (!match) return null;
  const rate = Number(match[1]);
  return Number.isFinite(rate) ? rate : null;
}

export function clusterLabel(network: Network): string {
  const nominal = clusterNominalRate(network.cluster);
  if (network.medium === "Ethernet") {
    return nominal == null ? "Ethernet" : formatBitRate(nominal);
  }
  if (network.can_fd) {
    const nominalLabel = nominal == null ? "标称速率" : formatBitRate(nominal);
    const dataLabel =
      network.data_rate == null ? "数据速率" : formatBitRate(network.data_rate);
    return `${nominalLabel} 标称 / ${dataLabel} 数据`;
  }
  return nominal == null ? network.cluster : formatBitRate(nominal);
}

export function findKey(comm: Comm, kind: Kind, id: number): string | null {
  switch (kind) {
    case "Ecu":
      return comm.ecus.find((item) => item.id === id)?.name ?? null;
    case "Network":
      return comm.networks.find((item) => item.id === id)?.name ?? null;
    case "Frame":
      return comm.frames.find((item) => item.id === id)?.name ?? null;
    case "Pdu":
      return comm.pdus.find((item) => item.id === id)?.name ?? null;
    case "Signal":
      return comm.signals.find((item) => item.id === id)?.name ?? null;
    case "SignalGroup":
      return comm.groups.find((item) => item.id === id)?.name ?? null;
    default:
      return null;
  }
}

export function nameOf(snapshot: Snapshot, key: Key): string {
  const matrix = findKey(snapshot.comm, key.kind, key.id);
  if (matrix != null) return matrix;
  if (key.kind === "Interface") {
    return snapshot.model.interfaces.find((item) => item.id === key.id)?.name ?? "";
  }
  if (key.kind === "DataElement") {
    return snapshot.model.elements.find((item) => item.id === key.id)?.name ?? "";
  }
  if (key.kind === "DataType") {
    return snapshot.model.types.find((item) => item.id === key.id)?.name ?? "";
  }
  if (key.kind === "Unit") {
    return snapshot.comm.units.find((item) => item.id === key.id)?.display_name ?? "";
  }
  if (key.kind === "CompuMethod") {
    return snapshot.comm.compu_methods.find((item) => item.id === key.id)?.name ?? "";
  }
  if (key.kind === "BaseType") {
    return snapshot.comm.base_types.find((item) => item.id === key.id)?.name ?? "";
  }
  return "";
}
