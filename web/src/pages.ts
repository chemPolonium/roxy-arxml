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
  | "ecus"
  | "networks"
  | "frames"
  | "pdus"
  | "signals"
  | "groups"
  | "interfaces"
  | "elements"
  | "types"
  | "units"
  | "compumethods"
  | "export"
  | "rules"
  | "help";

export const PAGES: { id: PageId; label: string; kind?: Kind }[] = [
  { id: "overview", label: "Overview" },
  { id: "communication", label: "Communication Matrix" },
  { id: "networks", label: "Networks", kind: "Network" },
  { id: "ecus", label: "ECUs", kind: "Ecu" },
  { id: "frames", label: "Frames", kind: "Frame" },
  { id: "pdus", label: "PDUs", kind: "Pdu" },
  { id: "groups", label: "Signal Groups", kind: "SignalGroup" },
  { id: "signals", label: "Signals", kind: "Signal" },
  { id: "compumethods", label: "Compu Methods", kind: "CompuMethod" },
  { id: "units", label: "Units", kind: "Unit" },
  { id: "interfaces", label: "Interfaces", kind: "Interface" },
  { id: "elements", label: "Data Elements", kind: "DataElement" },
  { id: "types", label: "Data Types", kind: "DataType" },
  { id: "export", label: "Export Preview" },
  { id: "rules", label: "Mapping Rules" },
  { id: "help", label: "Help" },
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

export function kindLabel(kind: Kind): string {
  switch (kind) {
    case "Ecu":
      return "ECU";
    case "Pdu":
      return "PDU";
    case "Unit":
      return "Unit";
    case "CompuMethod":
      return "Compu Method";
    case "SignalGroup":
      return "Signal Group";
    default:
      return kind;
  }
}

export type Tone = "danger" | "warning" | "success" | "muted" | "accent";

export interface Cell {
  text: string;
  tone?: Tone;
  ref?: Key;
  usedBy?: Key;
  count?: number;
  mono?: boolean;
  right?: boolean;
  title?: string;
}

export interface Column {
  label: string;
  width?: number;
}

export interface TableModel {
  columns: Column[];
  rows: { key: Key; cells: Cell[] }[];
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
    case "compumethods":
      return snapshot.comm.compu_methods.length;
    case "overview":
      return counts.signals + counts.pdus + counts.frames + counts.ecus;
    case "communication":
      return snapshot.communication_matrix.links.length;
    default:
      return 0;
  }
}

export function tableFor(snapshot: Snapshot, page: PageId): TableModel {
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
  const elementForSignal = (id: number) =>
    model.elements.find((element) => element.source_signal === id);
  const typeName = (id: number | null) =>
    id == null ? "—" : model.types.find((type) => type.id === id)?.name ?? "—";
  const interfaceName = (id: number) =>
    model.interfaces.find((item) => item.id === id)?.name ?? "—";
  const names = (ids: number[], lookup: (id: number) => string) =>
    ids.length === 0 ? "—" : ids.map(lookup).join(", ");
  const pduSenderCell = (pdu: Pdu): Cell => {
    const ids = pdu.senders.length > 0 ? pdu.senders : pdu.sender === 0xffffffff ? [] : [pdu.sender];
    const labels = ids.map(ecuName).filter((name) => name !== "—");
    if (labels.length === 0) return { text: "—", tone: "muted" };
    if (labels.length === 1) return { text: labels[0] };
    return {
      text: `${labels[0]} +${labels.length - 1}`,
      title: labels.join(", "),
    };
  };

  switch (page) {
    case "ecus":
      return {
        columns: [{ label: "Name" }, { label: "Networks" }],
        rows: comm.ecus.map((ecu) => ({
          key: { kind: "Ecu", id: ecu.id },
          cells: [
            { text: ecu.name },
            { text: names(ecu.networks, networkName), tone: "muted" },
          ],
        })),
      };
    case "networks":
      return {
        columns: [
          { label: "Name" },
          { label: "Cluster" },
          { label: "Medium" },
          { label: "ECUs" },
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
            { text: names(network.ecus, ecuName), tone: "muted" },
          ],
        })),
      };
    case "frames":
      return {
        columns: [
          { label: "Name" },
          { label: "Network" },
          { label: "PDU" },
          { label: "Address" },
          { label: "Length" },
          { label: "Cycle" },
        ],
        rows: comm.frames.map((frame) => {
          const frameNetwork = comm.networks.find((network) => network.id === frame.network);
          const ethernet =
            frame.ethernet != null ||
            frameNetwork?.medium.toLowerCase() === "ethernet";
          return {
            key: { kind: "Frame", id: frame.id },
            cells: [
              { text: frame.name },
              { text: networkName(frame.network), tone: "muted" },
              { text: pduName(frame.pdu), tone: "muted" },
              {
                text: ethernet
                  ? `${frame.ethernet?.frame_type || "IEEE802.3"} · Ethernet`
                  : `0x${frame.can_id.toString(16).toUpperCase()}${frame.extended ? " ext" : ""}${frame.can_fd ? " · FD" : ""}`,
                mono: true,
                tone: ethernet ? "accent" : undefined,
              },
              { text: `${frame.length} B`, right: true },
              { text: frame.cycle_ms == null ? "—" : `${frame.cycle_ms} ms`, right: true },
            ],
          };
        }),
      };
    case "pdus":
      return {
        columns: [
          { label: "Name" },
          { label: "Kind" },
          { label: "Frame / Container" },
          { label: "Senders" },
          { label: "Receivers" },
          { label: "Signals" },
          { label: "Length" },
        ],
        rows: comm.pdus.map((pdu) => {
          const carriedBy =
            pdu.container == null
              ? null
              : comm.pdus.find((item) => item.id === pdu.container) ?? null;
          const route = carriedBy ?? pdu;
          const senderIds = Array.from(
            new Set([
              ...route.senders,
              ...(route.sender === 0xffffffff ? [] : [route.sender]),
              ...pdu.senders,
              ...(pdu.sender === 0xffffffff ? [] : [pdu.sender]),
            ]),
          );
          const receiverIds = Array.from(
            new Set([...route.receivers, ...pdu.receivers]),
          );
          const signalCount =
            pdu.kind === "Container"
              ? pdu.contained.reduce(
                  (sum, mapping) =>
                    sum +
                    (comm.pdus.find((item) => item.id === mapping.pdu)?.signals.length ?? 0),
                  0,
                )
              : pdu.signals.length;
          return {
            key: { kind: "Pdu", id: pdu.id },
            cells: [
              { text: pdu.name },
              {
                text: pdu.kind === "Container" ? "Container" : "Signal",
                tone: pdu.kind === "Container" ? "accent" : "muted",
              },
              carriedBy
                ? {
                    text: `in ${carriedBy.name}`,
                    ref: { kind: "Pdu", id: carriedBy.id },
                    tone: "muted",
                  }
                : { text: frameName(pdu.frame), tone: "muted" },
              pduSenderCell({ ...pdu, senders: senderIds, sender: 0xffffffff }),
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
          { label: "Name" },
          { label: "PDU" },
          { label: "Start", width: 68 },
          { label: "Length", width: 72 },
          { label: "Encoding" },
          { label: "Factor / Offset" },
          { label: "Unit" },
          { label: "Storage" },
          { label: "Data element" },
        ],
        rows: comm.signals.map((signal) => {
          const element = elementForSignal(signal.id);
          const status = element ? statusFor(element, model) : null;
          return {
            key: { kind: "Signal", id: signal.id },
            cells: [
              { text: signal.name },
              { text: pduName(signal.pdu), tone: "muted" },
              { text: `${signal.start_bit}`, right: true },
              { text: `${signal.length}`, right: true },
              {
                text: `${signal.signed ? "signed" : "unsigned"} · ${signal.byte_order === "MostSignificantFirst" ? "Motorola" : "Intel"}`,
                tone: "muted",
              },
              { text: `${fmt(signal.factor)} / ${fmt(signal.offset)}`, mono: true },
              { text: signal.unit ?? "—" },
              { text: signal.base_type ?? "—", mono: true },
              element
                ? {
                    text: element.name,
                    ref: { kind: "DataElement", id: element.id },
                    tone: status ?? undefined,
                  }
                : { text: signal.duplicate_of != null ? "skipped duplicate" : "unmapped", tone: "warning" },
            ],
          };
        }),
      };
    case "groups":
      return {
        columns: [{ label: "Name" }, { label: "Members" }],
        rows: comm.groups.map((group) => ({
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
          { label: "Name" },
          { label: "Package" },
          { label: "Elements", width: 90 },
          { label: "Validation" },
          { label: "Source" },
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
              { text: item.package, mono: true },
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
          { label: "Name" },
          { label: "Interface" },
          { label: "Data type" },
          { label: "Source signal" },
          { label: "Status" },
          { label: "Note" },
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
                    mono: true,
                  },
              source == null
                ? { text: "manual", tone: "muted" }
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
          { label: "Name" },
          { label: "Category" },
          { label: "Implementation" },
          { label: "Size", width: 72 },
          { label: "Scaling" },
          { label: "Unit" },
          { label: "Validation" },
          { label: "Used by", width: 100 },
        ],
        rows: model.types.map((type) => {
          const used = model.elements.filter((element) => element.data_type === type.id).length;
          return {
            key: { kind: "DataType", id: type.id },
            cells: [
              { text: type.name, mono: true },
              { text: type.category },
              { text: type.impl_type, mono: true },
              { text: `${type.size_bits}`, right: true },
              { text: scalingOf(type), tone: "muted" },
              { text: type.unit ?? "—" },
              {
                text: type.needs_review ? "Needs Review" : "Valid",
                tone: type.needs_review ? "warning" : "success",
              },
              { text: `${used}`, count: used, usedBy: { kind: "DataType", id: type.id } },
            ],
          };
        }),
      };
    case "units":
      return {
        columns: [
          { label: "Short Name" },
          { label: "Display Name" },
          { label: "Long Name" },
          { label: "Factor SI" },
          { label: "Offset SI" },
          { label: "Used by" },
        ],
        rows: comm.units.map((unit) => {
          const used = comm.compu_methods.filter((method) => method.unit === unit.id).length;
          return {
            key: { kind: "Unit", id: unit.id },
            cells: [
              { text: unit.short_name, mono: true },
              { text: unit.display_name },
              { text: unit.long_name, tone: "muted" },
              { text: fmt(unit.factor_si_to_unit), right: true, mono: true },
              { text: fmt(unit.offset_si_to_unit), right: true, mono: true },
              { text: `${used}`, right: true },
            ],
          };
        }),
      };
    case "compumethods":
      return {
        columns: [
          { label: "Name" },
          { label: "Category" },
          { label: "Unit" },
          { label: "Factor" },
          { label: "Offset" },
          { label: "Values" },
          { label: "Used by" },
        ],
        rows: comm.compu_methods.map((method) => {
          const unit = comm.units.find((item) => item.id === method.unit);
          const used = comm.signals.filter((signal) => signal.compu_method === method.id).length;
          return {
            key: { kind: "CompuMethod", id: method.id },
            cells: [
              { text: method.name, mono: true },
              { text: method.category === "TextTable" ? "Text Table" : method.category },
              unit
                ? {
                    text: unit.display_name,
                    ref: { kind: "Unit", id: unit.id },
                  }
                : { text: "—", tone: "muted" },
              { text: fmt(method.factor), right: true, mono: true },
              { text: fmt(method.offset), right: true, mono: true },
              {
                text:
                  method.values.length > 0
                    ? `text table, ${method.values.length} values`
                    : "no table",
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
  if (type.values.length > 0) parts.push(`text table, ${type.values.length} values`);
  if (type.factor != null) parts.push(`factor ${fmt(type.factor)}`);
  if (type.offset != null) parts.push(`offset ${fmt(type.offset)}`);
  if (type.unit != null) parts.push(`unit ${type.unit}`);
  return parts.join(", ") || "no scaling";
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
      return "Invalid";
    case "warning":
      return "Needs Review";
    case "success":
      return "Valid";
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
    const nominalLabel = nominal == null ? "nominal rate" : formatBitRate(nominal);
    const dataLabel =
      network.data_rate == null ? "data rate" : formatBitRate(network.data_rate);
    return `${nominalLabel} nominal / ${dataLabel} data`;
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
  return "";
}
