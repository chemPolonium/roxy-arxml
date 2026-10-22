import { useState } from "preact/hooks";
import type {
  ByteOrder,
  ContainedPdu,
  ContainerHeaderType,
  EcuVlanConfig,
  EthernetPhysicalLayer,
  Key,
  Kind,
  MatrixEdit,
  MultiplexedPart,
  PduKind,
  SecuredPduHeader,
  Snapshot,
} from "../types";
import { Checklist } from "./Checklist";
import { SearchSelect } from "./SearchSelect";
import { formatBitRate } from "../pages";

interface Props {
  kind: Kind;
  editKey: Key | null;
  snapshot: Snapshot;
  onClose: () => void;
  onSave: (edit: MatrixEdit) => Promise<string | null>;
}

const NO_ECU = 0xffffffff;
const CAN_RATES = [125000, 250000, 500000, 1000000];
const CAN_FD_DATA_RATES = [1000000, 2000000, 4000000, 5000000, 8000000];
const ETHERNET_RATES = [100_000_000, 1_000_000_000, 10_000_000];
const ETHERNET_PHYSICAL_LAYERS: {
  value: EthernetPhysicalLayer;
  label: string;
  speed: number | null;
}[] = [
  { value: "Base10T1s", label: "10BASE-T1S", speed: 10_000_000 },
  { value: "Base100T1", label: "100BASE-T1", speed: 100_000_000 },
  { value: "Base1000T1", label: "1000BASE-T1", speed: 1_000_000_000 },
  { value: "Base100Tx", label: "100BASE-TX", speed: 100_000_000 },
  { value: "Base1000T", label: "1000BASE-T", speed: 1_000_000_000 },
  { value: "Ieee80211p", label: "IEEE 802.11p", speed: null },
];

type ClusterMode = "baud" | "none" | "custom";

function parseCluster(cluster: string, medium: string): {
  mode: ClusterMode;
  baud: string;
  raw: string;
} {
  const match = /^(?:CAN|Ethernet),\s*(\d+)\s*bit\/s$/i.exec(cluster.trim());
  if (match) return { mode: "baud", baud: match[1], raw: cluster };
  if (
    cluster.trim() === "" ||
    cluster === medium ||
    cluster === "CAN" ||
    cluster === "CAN FD" ||
    cluster === "Ethernet"
  ) {
    return { mode: "none", baud: "", raw: cluster };
  }
  return { mode: "custom", baud: "", raw: cluster };
}

const LABELS: Partial<Record<Kind, string>> = {
  Ecu: "ECU",
  Network: "Network",
  Frame: "Frame",
  Pdu: "PDU",
  Signal: "Signal",
  SignalGroup: "Signal Group",
};

function sendersOf(senders: number[] | undefined, primary: number): number[] {
  if (senders != null && senders.length > 0) return senders;
  return primary === NO_ECU ? [] : [primary];
}

function idOf(value: string): number | null {
  return value === "" ? null : Number(value);
}

export function MatrixEditor({ kind, editKey, snapshot, onClose, onSave }: Props) {
  const signal =
    kind === "Signal"
      ? snapshot.comm.signals.find((item) => item.id === editKey?.id)
      : undefined;
  const pdu =
    kind === "Pdu" ? snapshot.comm.pdus.find((item) => item.id === editKey?.id) : undefined;
  const frame =
    kind === "Frame"
      ? snapshot.comm.frames.find((item) => item.id === editKey?.id)
      : undefined;
  const linkedPdu =
    kind === "Frame" && frame?.pdu != null
      ? snapshot.comm.pdus.find((item) => item.id === frame.pdu)
      : undefined;
  const relationPdu = pdu ?? linkedPdu;
  const network =
    kind === "Network"
      ? snapshot.comm.networks.find((item) => item.id === editKey?.id)
      : undefined;
  const group =
    kind === "SignalGroup"
      ? snapshot.comm.groups.find((item) => item.id === editKey?.id)
      : undefined;
  const ecu =
    kind === "Ecu" ? snapshot.comm.ecus.find((item) => item.id === editKey?.id) : undefined;

  const [name, setName] = useState(
    signal?.name ??
      pdu?.name ??
      frame?.name ??
      network?.name ??
      group?.name ??
      ecu?.name ??
      "",
  );
  const [pduId, setPduId] = useState(
    signal?.pdu != null ? String(signal.pdu) : snapshot.comm.pdus[0]?.id?.toString() ?? "",
  );
  const [startBit, setStartBit] = useState(String(signal?.start_bit ?? 0));
  const [initValue, setInitValue] = useState(
    signal?.init_value != null ? String(signal.init_value) : "",
  );
  const [updateBit, setUpdateBit] = useState(
    signal?.update_bit != null ? String(signal.update_bit) : "",
  );
  const [systemSignal, setSystemSignal] = useState(() => {
    if (signal?.system_signal == null) return "";
    return (
      snapshot.comm.system_signals.find(
        (system) => system.id === signal.system_signal,
      )?.name ?? ""
    );
  });
  const [length, setLength] = useState(
    String(signal?.length ?? pdu?.length ?? frame?.length ?? 8),
  );
  const [pduKind, setPduKind] = useState<PduKind>(pdu?.kind ?? "Signal");
  const [headerType, setHeaderType] = useState<ContainerHeaderType>(
    pdu?.header_type ?? "Short",
  );
  const [contained, setContained] = useState<ContainedPdu[]>(pdu?.contained ?? []);
  const [selectorStart, setSelectorStart] = useState(
    String(pdu?.selector?.start_bit ?? 0),
  );
  const [selectorLength, setSelectorLength] = useState(
    String(pdu?.selector?.length ?? 4),
  );
  const [selectorByteOrder, setSelectorByteOrder] = useState<ByteOrder>(
    pdu?.selector?.byte_order ?? "LeastSignificantFirst",
  );
  const [selectorSignal, setSelectorSignal] = useState(
    pdu?.selector?.signal != null ? String(pdu.selector.signal) : "",
  );
  const [multiplexedParts, setMultiplexedParts] = useState<MultiplexedPart[]>(
    pdu?.multiplexed_parts ?? [],
  );
  const [securedPayload, setSecuredPayload] = useState(
    pdu?.secured_payload != null ? String(pdu.secured_payload) : "",
  );
  const [securedCrypto, setSecuredCrypto] = useState(
    pdu?.secured?.use_as_cryptographic_ipdu ?? false,
  );
  const [securedHeader, setSecuredHeader] = useState<SecuredPduHeader>(
    pdu?.secured?.use_secured_pdu_header ?? "NoHeader",
  );
  const [securedRuntimeLength, setSecuredRuntimeLength] = useState(
    pdu?.secured?.dynamic_runtime_length_handling ?? false,
  );
  const [securedDataId, setSecuredDataId] = useState(
    pdu?.secured?.data_id != null ? String(pdu.secured.data_id) : "",
  );
  const [securedFreshnessId, setSecuredFreshnessId] = useState(
    pdu?.secured?.freshness_value_id != null
      ? String(pdu.secured.freshness_value_id)
      : "",
  );
  const securedPayloadPdu =
    securedPayload === ""
      ? undefined
      : snapshot.comm.pdus.find((item) => item.id === Number(securedPayload));
  const secureAuthentication =
    pdu?.secured?.authentication_props != null
      ? snapshot.comm.secure_authentication_props?.find(
          (item) => item.id === pdu.secured?.authentication_props,
        )
      : undefined;
  const secureFreshness =
    pdu?.secured?.freshness_props != null
      ? snapshot.comm.secure_freshness_props?.find(
          (item) => item.id === pdu.secured?.freshness_props,
        )
      : undefined;
  const securedOwner =
    pdu?.secured_parent != null
      ? snapshot.comm.pdus.find((item) => item.id === pdu.secured_parent)
      : undefined;
  const securedOwnerCrypto =
    securedOwner?.secured?.use_as_cryptographic_ipdu ?? false;
  const securedDirectionSenders = [
    ...new Set([...(pdu?.senders ?? []), ...(securedPayloadPdu?.senders ?? [])]),
  ];
  const securedDirectionReceivers = [
    ...new Set([
      ...(pdu?.receivers ?? []),
      ...(securedPayloadPdu?.receivers ?? []),
    ]),
  ];
  const ecuNames = (ids: number[]) =>
    ids
      .map(
        (id) => snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ?? `ECU ${id}`,
      )
      .join(", ") || "—";
  const [signed, setSigned] = useState(signal?.signed ?? false);
  const [byteOrder, setByteOrder] = useState<ByteOrder>(
    signal?.byte_order ?? "LeastSignificantFirst",
  );
  const [min, setMin] = useState(
    signal?.min != null ? String(signal.min) : "",
  );
  const [max, setMax] = useState(
    signal?.max != null ? String(signal.max) : "",
  );
  const [minOpen, setMinOpen] = useState(signal?.min_open ?? false);
  const [maxOpen, setMaxOpen] = useState(signal?.max_open ?? false);
  const [compuMethodId, setCompuMethodId] = useState(
    signal?.compu_method != null ? String(signal.compu_method) : "",
  );
  const [baseTypeId, setBaseTypeId] = useState(() =>
    signal?.base_type != null
      ? String(
          snapshot.comm.base_types.find((base) => base.name === signal.base_type)?.id ??
            "",
        )
      : "",
  );
  const [networkId, setNetworkId] = useState(
    frame?.network != null
      ? String(frame.network)
      : snapshot.comm.networks[0]?.id?.toString() ?? "",
  );
  const [canId, setCanId] = useState(
    frame ? `0x${frame.can_id.toString(16).toUpperCase()}` : "0x100",
  );
  const [extended, setExtended] = useState(frame?.extended ? "EXTENDED" : "STANDARD");
  const [frameCanFd, setFrameCanFd] = useState(frame?.can_fd ?? false);
  const [framePduId, setFramePduId] = useState(
    frame?.pdu != null && frame.pdu !== NO_ECU ? String(frame.pdu) : "",
  );
  const [cycle, setCycle] = useState(frame?.cycle_ms?.toString() ?? "");
  const [pduStart, setPduStart] = useState(
    String(frame?.pdu_start_position ?? 0),
  );
  const [pduByteOrder, setPduByteOrder] = useState<ByteOrder>(
    frame?.pdu_byte_order ?? "LeastSignificantFirst",
  );
  const initialCluster = parseCluster(
    network?.cluster ?? "CAN, 500000 bit/s",
    network?.medium ?? "CAN",
  );
  const [clusterMode, setClusterMode] = useState<ClusterMode>(initialCluster.mode);
  const [baud, setBaud] = useState(initialCluster.baud);
  const [rawCluster, setRawCluster] = useState(initialCluster.raw);
  const [medium, setMedium] = useState(
    network?.medium === "CAN FD" ? "CAN" : network?.medium ?? "CAN",
  );
  const [canFd, setCanFd] = useState(
    network?.can_fd ?? network?.medium === "CAN FD",
  );
  const [dataRate, setDataRate] = useState(
    String(network?.data_rate ?? 2_000_000),
  );
  const [frameSenders, setFrameSenders] = useState<number[]>(() => {
    const own = frame ? sendersOf(frame.senders, NO_ECU) : [];
    if (own.length > 0) return own;
    return linkedPdu ? sendersOf(linkedPdu.senders, linkedPdu.sender) : [];
  });
  const [pduSenders, setPduSenders] = useState<number[]>(() =>
    pdu ? sendersOf(pdu.senders, pdu.sender) : [],
  );
  const [groupSenders, setGroupSenders] = useState<number[]>(group?.senders ?? []);
  const [signalSenders, setSignalSenders] = useState<number[]>(signal?.senders ?? []);
  const [receivers, setReceivers] = useState<number[]>(relationPdu?.receivers ?? []);
  const [leftPick, setLeftPick] = useState("");
  const [rightPick, setRightPick] = useState("");
  const [frameId, setFrameId] = useState(pdu?.frame != null ? String(pdu.frame) : "");
  const [members, setMembers] = useState<number[]>(group?.signals ?? []);
  const [ecuNetworks, setEcuNetworks] = useState<number[]>(ecu?.networks ?? []);
  const [ethernetMac, setEthernetMac] = useState(ecu?.ethernet_mac ?? "");
  const [vlanConfigs, setVlanConfigs] = useState<EcuVlanConfig[]>(() =>
    (ecu?.networks ?? []).flatMap((networkId) => {
      const item = snapshot.comm.networks.find((network) => network.id === networkId);
      if (!item || item.medium.toLowerCase() !== "ethernet") return [];
      const existing = (ecu?.vlan_configs ?? []).find(
        (config) => config.network === networkId,
      );
      const vlans = (existing?.vlans ?? item.vlans).filter((vlan) =>
        item.vlans.includes(vlan),
      );
      const defaultVlan =
        existing?.default_vlan != null && vlans.includes(existing.default_vlan)
          ? existing.default_vlan
          : vlans[0] ?? null;
      return [{ network: networkId, vlans, default_vlan: defaultVlan }];
    }),
  );
  const syncVlanConfigs = (networkIds: number[], current: EcuVlanConfig[]) =>
    networkIds.flatMap((networkId) => {
      const item = snapshot.comm.networks.find((network) => network.id === networkId);
      if (!item || item.medium.toLowerCase() !== "ethernet") return [];
      const existing = current.find((config) => config.network === networkId);
      const vlans = (existing?.vlans ?? item.vlans).filter((vlan) =>
        item.vlans.includes(vlan),
      );
      const defaultVlan =
        existing?.default_vlan != null && vlans.includes(existing.default_vlan)
          ? existing.default_vlan
          : vlans[0] ?? null;
      return [{ network: networkId, vlans, default_vlan: defaultVlan }];
    });
  const updateVlanMembership = (networkId: number, selected: number[]) => {
    setVlanConfigs((current) =>
      current.map((config) => {
        if (config.network !== networkId) return config;
        const vlans = [...selected].sort((left, right) => left - right);
        const defaultVlan =
          config.default_vlan != null && vlans.includes(config.default_vlan)
            ? config.default_vlan
            : vlans[0] ?? null;
        return { ...config, vlans, default_vlan: defaultVlan };
      }),
    );
  };
  const ecuEthernetNetworks = snapshot.comm.networks.filter(
    (item) =>
      ecuNetworks.includes(item.id) && item.medium.toLowerCase() === "ethernet",
  );
  const [networkEcus, setNetworkEcus] = useState<number[]>(network?.ecus ?? []);
  const [vlanIds, setVlanIds] = useState(
    (network?.vlans.length
      ? network.vlans
      : network?.vlan_id != null
        ? [network.vlan_id]
        : []
    ).join(", "),
  );
  const [frameVlanId, setFrameVlanId] = useState(
    frame?.vlan_id != null ? String(frame.vlan_id) : "",
  );
  const [physicalLayer, setPhysicalLayer] = useState<EthernetPhysicalLayer | "">(
    network?.physical_layer ?? "",
  );
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const label = LABELS[kind] ?? kind;
  const selectedNetwork = snapshot.comm.networks.find(
    (item) => item.id === idOf(networkId),
  );
  const ethernetNetwork = selectedNetwork?.medium.toLowerCase() === "ethernet";
  const selectedPdu = snapshot.comm.pdus.find(
    (item) => item.id === idOf(framePduId),
  );
  const selectedPduSenders = selectedPdu
    ? sendersOf(selectedPdu.senders, selectedPdu.sender)
    : [];
  const containedIds = contained.map((mapping) => mapping.pdu);
  const containedOptions = snapshot.comm.pdus.filter(
    (item) =>
      item.kind === "Signal" &&
      item.id !== pdu?.id &&
      item.multiplexed_parent == null &&
      (item.frame == null || containedIds.includes(item.id)) &&
      (item.container == null ||
        item.container === pdu?.id ||
        containedIds.includes(item.id)),
  );
  const multiplexedIds = multiplexedParts.map((part) => part.pdu);
  const routedPdu = (item: (typeof snapshot.comm.pdus)[number]) =>
    snapshot.comm.pdus.find((pduItem) => pduItem.id === item.container) ??
    snapshot.comm.pdus.find((pduItem) => pduItem.id === item.multiplexed_parent) ??
    item;
  const dynamicIds = multiplexedParts
    .filter((part) => part.selector_code != null)
    .map((part) => part.pdu);
  const multiplexedOptions = snapshot.comm.pdus.filter(
    (item) =>
      item.kind === "Signal" &&
      item.id !== pdu?.id &&
      item.frame == null &&
      item.container == null &&
      (item.multiplexed_parent == null ||
        item.multiplexed_parent === pdu?.id ||
        multiplexedIds.includes(item.id)) &&
      !containedIds.includes(item.id),
  );
  const selectorCandidates = snapshot.comm.signals.filter(
    (signal) =>
      dynamicIds.includes(signal.pdu) &&
      signal.start_bit === Number(selectorStart) &&
      signal.length === Number(selectorLength),
  );
  const chosenMethod = snapshot.comm.compu_methods.find(
    (item) => item.id === idOf(compuMethodId),
  );
  const chosenUnit =
    chosenMethod?.unit != null
      ? snapshot.comm.units.find((unit) => unit.id === chosenMethod.unit)?.display_name
      : undefined;
  const receiverSet = new Set(receivers);
  const relationSenders = relationPdu
    ? sendersOf(relationPdu.senders, relationPdu.sender)
    : [];
  const activeSenders =
    kind === "Pdu"
      ? new Set(pduSenders)
      : kind === "Frame"
        ? new Set(relationSenders)
        : new Set<number>();
  const availableEcus = snapshot.comm.ecus.filter(
    (item) => !activeSenders.has(item.id) && !receiverSet.has(item.id),
  );
  const signalGroup =
    kind === "Signal"
      ? snapshot.comm.groups.find((item) => item.signals.includes(signal?.id ?? -1))
      : undefined;
  const inheritedGroupSenders = signalGroup
    ? sendersOf(signalGroup.senders, NO_ECU)
    : [];
  const pduForSignal = snapshot.comm.pdus.find((item) => item.id === idOf(pduId));
  const signalPduSenders = pduForSignal
    ? sendersOf(pduForSignal.senders, pduForSignal.sender)
    : [];
  const pduParentFrame = snapshot.comm.frames.find(
    (item) => item.id === idOf(frameId),
  );
  const pduSenderOptions =
    pduParentFrame && pduParentFrame.senders.length > 0
      ? pduParentFrame.senders
      : snapshot.comm.ecus.map((item) => item.id);
  const groupAllowedSenderIds = new Set<number>();
  for (const id of members) {
    const member = snapshot.comm.signals.find((item) => item.id === id);
    const carried = member
      ? snapshot.comm.pdus.find((item) => item.id === member.pdu)
      : undefined;
    if (carried) {
      for (const senderId of sendersOf(carried.senders, carried.sender)) {
        groupAllowedSenderIds.add(senderId);
      }
    }
  }
  const ethernetMedium = medium.trim().toLowerCase() === "ethernet";
  const rates = ethernetMedium ? ETHERNET_RATES : CAN_RATES;
  const clusterPrefix = ethernetMedium ? "Ethernet" : "CAN";
  const rateValue =
    clusterMode === "custom"
      ? "raw"
      : clusterMode === "none"
        ? "none"
        : rates.includes(Number(baud))
          ? baud
          : "custom-rate";
  const clusterPreview =
    clusterMode === "custom"
      ? rawCluster
      : clusterMode === "none"
        ? medium.trim() || clusterPrefix
        : `${clusterPrefix}, ${baud || "?"} bit/s`;
  const dataRatePreview = canFd ? formatBitRate(Number(dataRate) || 0) : "";
  const nominalPreview = formatBitRate(Number(baud) || 0);
  const clusterReadable =
    clusterMode === "custom"
      ? rawCluster
      : clusterMode === "none"
        ? "—"
        : ethernetMedium
          ? nominalPreview
          : canFd
            ? `${nominalPreview} nominal / ${dataRatePreview} data`
            : nominalPreview;
  const mediums = ["CAN", "Ethernet"];
  if (!mediums.includes(medium)) mediums.push(medium);

  const submit = async (event: Event) => {
    event.preventDefault();
    let problem: string | null = null;
    const num = (raw: string, field: string): number | undefined => {
      if (raw.trim() === "") {
        problem = `${field} is required.`;
        return undefined;
      }
      const value = Number(raw);
      if (!Number.isFinite(value)) {
        problem = `${field} must be a number.`;
        return undefined;
      }
      return value;
    };
    const edit: MatrixEdit = { name: name.trim() };
    if (name.trim() === "") problem = `A ${label} needs a name.`;

    if (kind === "Signal") {
      edit.pdu = num(pduId, "PDU");
      edit.start_bit = num(startBit, "Start bit");
      edit.length = num(length, "Length");
      edit.init_value = initValue.trim() === "" ? null : num(initValue, "Initial value");
      edit.update_bit =
        updateBit.trim() === "" ? null : num(updateBit, "Update bit");
      edit.system_signal = systemSignal.trim() === "" ? null : systemSignal.trim();
      const minText = min.trim();
      const maxText = max.trim();
      if (minText === "" && maxText === "") {
        edit.min = null;
        edit.max = null;
        edit.min_open = false;
        edit.max_open = false;
      } else {
        edit.min = minText === "" ? null : num(minText, "Minimum");
        edit.max = maxText === "" ? null : num(maxText, "Maximum");
        edit.min_open = minText !== "" && minOpen;
        edit.max_open = maxText !== "" && maxOpen;
      }
      edit.signed = signed;
      edit.byte_order = byteOrder;
      edit.base_type = baseTypeId === "" ? null : Number(baseTypeId);
      if (compuMethodId === "") {
        // Raw encoding: reset the cache explicitly. Sync then links a raw method.
        edit.factor = 1;
        edit.offset = 0;
        edit.unit = null;
        edit.values = [];
      } else {
        edit.compu_method = Number(compuMethodId);
      }
      if (!signalGroup) edit.senders = signalSenders;
    } else if (kind === "Pdu") {
      edit.length = num(length, "Length");
      edit.senders = pduSenders;
      edit.receivers = receivers;
      edit.frame = frameId === "" ? null : Number(frameId);
      edit.pdu_kind = pduKind;
      edit.header_type = headerType;
      edit.contained = pduKind === "Container" ? contained : [];
      if (pduKind === "Multiplexed") {
        edit.selector_start = num(selectorStart, "Selector start");
        edit.selector_length = num(selectorLength, "Selector length");
        edit.selector_byte_order = selectorByteOrder;
        edit.selector_signal =
          selectorSignal === "" ? null : Number(selectorSignal);
        edit.multiplexed_parts = multiplexedParts;
      } else {
        edit.multiplexed_parts = [];
      }
      if (pduKind === "Secured") {
        if (securedPayload === "") {
          problem = "A Secured PDU needs a payload PDU.";
        } else {
          edit.secured = {
            payload: Number(securedPayload),
            use_as_cryptographic_ipdu: securedCrypto,
            use_secured_pdu_header: securedHeader,
            dynamic_runtime_length_handling: securedRuntimeLength,
            data_id:
              securedDataId.trim() === "" ? null : Number(securedDataId),
            freshness_value_id:
              securedFreshnessId.trim() === ""
                ? null
                : Number(securedFreshnessId),
          };
        }
      }
    } else if (kind === "Frame") {
      edit.network = num(networkId, "Network");
      const selectedNetwork = snapshot.comm.networks.find(
        (item) => item.id === Number(networkId),
      );
      const ethernet = selectedNetwork?.medium.toLowerCase() === "ethernet";
      if (ethernet) {
        edit.length = num(length, "Length");
        edit.cycle_ms = cycle.trim() === "" ? null : num(cycle, "Cycle time");
      } else {
        const rawId = canId.trim().toLowerCase();
        const parsed = rawId.startsWith("0x")
          ? Number.parseInt(rawId.slice(2), 16)
          : Number(rawId);
        if (!Number.isFinite(parsed)) problem = "CAN ID must be a number or 0x… hex value.";
        edit.can_id = parsed;
        edit.length = num(length, "Length");
        edit.cycle_ms = cycle.trim() === "" ? null : num(cycle, "Cycle time");
        edit.extended = extended === "EXTENDED";
        edit.can_fd = frameCanFd;
      }
      if (ethernet) {
        if (frameVlanId === "") {
          edit.frame_vlan = null;
        } else {
          const vlan = Number(frameVlanId);
          if (!selectedNetwork?.vlans.includes(vlan)) {
            problem = `VLAN ${vlan} is not configured on this network.`;
          }
          edit.frame_vlan = vlan;
        }
      } else {
        edit.frame_vlan = null;
      }
      edit.frame_pdu = framePduId === "" ? null : Number(framePduId);
      edit.pdu_start_position = num(pduStart, "PDU start");
      edit.pdu_byte_order = pduByteOrder;
      edit.senders = frameSenders;
      if (framePduId !== "") {
        edit.receivers = receivers;
      }
    } else if (kind === "Network") {
      if (clusterMode === "baud") {
        const rate = num(baud, "Bit rate");
        if (rate != null) {
          if (rate <= 0) problem = "Bit rate must be greater than zero.";
          else edit.cluster = `${clusterPrefix}, ${Math.trunc(rate)} bit/s`;
        }
      } else if (clusterMode === "none") {
        edit.cluster = medium.trim() || "CAN";
      } else {
        edit.cluster = rawCluster;
        if (rawCluster.trim() === "") problem = "Cluster text cannot be empty in advanced mode.";
      }
      edit.medium = ethernetMedium ? "Ethernet" : "CAN";
      edit.can_fd = !ethernetMedium && canFd;
      edit.data_rate = !ethernetMedium && canFd ? Number(dataRate) : null;
      if (ethernetMedium) {
        const ids: number[] = [];
        for (const part of vlanIds.split(",")) {
          const text = part.trim();
          if (text === "") continue;
          const id = Number(text);
          if (!Number.isInteger(id) || id < 0 || id > 4095) {
            problem = "VLAN IDs must be integers between 0 and 4095.";
            break;
          }
          if (ids.includes(id)) {
            problem = `VLAN ${id} is listed more than once.`;
            break;
          }
          ids.push(id);
        }
        edit.vlans = ids;
      } else {
        edit.vlans = [];
      }
      edit.physical_layer =
        ethernetMedium && physicalLayer !== "" ? physicalLayer : null;
      edit.ecus = networkEcus;
      if (!ethernetMedium && canFd) {
        const rate = Number(dataRate);
        if (!Number.isFinite(rate) || rate <= 0) {
          problem = "A CAN FD network needs a data-phase bit rate.";
        }
      }
    } else if (kind === "Ecu") {
      edit.networks = ecuNetworks;
      edit.ethernet_mac = ethernetMac.trim() === "" ? null : ethernetMac.trim();
      edit.vlan_configs = vlanConfigs;
    } else if (kind === "SignalGroup") {
      edit.signals = members;
      edit.senders = groupSenders;
    }

    if (problem) {
      setError(problem);
      return;
    }
    setError(null);
    setSaving(true);
    try {
      const message = await onSave(edit);
      if (message) setError(message);
      else onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <form
        className={
          kind === "Frame"
            ? "modal frame-modal"
            : kind === "Pdu"
              ? "modal frame-modal pdu-modal"
              : "modal"
        }
        onSubmit={(event) => void submit(event)}
      >
        <div className="modal-head">
          <h2>
            {editKey == null ? "New" : "Edit"} {label}
          </h2>
          <button type="button" className="link" onClick={onClose}>
            close
          </button>
        </div>

        <div className="form-grid">
          <label className="field span-2">
            <span>Name</span>
            <input
              autoFocus
              value={name}
              onInput={(event) => setName((event.currentTarget as HTMLInputElement).value)}
            />
          </label>

          {kind === "Ecu" && (
            <>
              <div className="field span-2">
                <span>Networks</span>
                <Checklist
                  options={snapshot.comm.networks.map((network) => ({
                    id: network.id,
                    label: network.name,
                  }))}
                  selected={ecuNetworks}
                  onChange={(ids) => {
                    setEcuNetworks(ids);
                    setVlanConfigs((current) => syncVlanConfigs(ids, current));
                  }}
                  placeholder="Select networks…"
                  empty="No networks in the matrix."
                />
              </div>
              {ecuEthernetNetworks.length > 0 && (
                <div className="field span-2">
                  <span>Ethernet VLANs</span>
                  <div className="vlan-configs">
                    {ecuEthernetNetworks.map((item) => {
                      const config = vlanConfigs.find(
                        (config) => config.network === item.id,
                      ) ?? { network: item.id, vlans: [], default_vlan: null };
                      return (
                        <div className="vlan-config" key={item.id}>
                          <div className="vlan-config-head">
                            <strong>{item.name}</strong>
                            <span className="inline-note">
                              {item.vlans.length === 0
                                ? "This network has no VLANs; add them in the Network editor."
                                : "Choose the VLANs this ECU's coupling port can use."}
                            </span>
                          </div>
                          <Checklist
                            options={item.vlans.map((vlan) => ({
                              id: vlan,
                              label: `VLAN ${vlan}`,
                            }))}
                            selected={config.vlans}
                            onChange={(ids) => updateVlanMembership(item.id, ids)}
                            placeholder="No VLAN memberships"
                            empty="No VLANs configured on this network."
                            summary={(selected, options) =>
                              selected.length === 0
                                ? "No VLAN memberships"
                                : selected.length === options.length
                                  ? `All ${options.length} VLANs`
                                  : `${selected.length} of ${options.length} VLANs`
                            }
                          />
                          <label className="field vlan-default">
                            <span>Default VLAN</span>
                            <select
                              value={config.default_vlan ?? ""}
                              onChange={(event) => {
                                const value = event.currentTarget.value;
                                setVlanConfigs((current) =>
                                  current.map((entry) =>
                                    entry.network === item.id
                                      ? {
                                          ...entry,
                                          default_vlan:
                                            value === "" ? null : Number(value),
                                        }
                                      : entry,
                                  ),
                                );
                              }}
                            >
                              <option value="">(none)</option>
                              {config.vlans.map((vlan) => (
                                <option value={vlan} key={vlan}>
                                  VLAN {vlan}
                                </option>
                              ))}
                            </select>
                          </label>
                        </div>
                      );
                    })}
                  </div>
                  <span className="inline-note">
                    New VLANs are added to existing members. The default VLAN is
                    written as the coupling port's DEFAULT-VLAN-REF and must be one
                    of the memberships.
                  </span>
                </div>
              )}
              <label className="field span-2">
                <span>Ethernet MAC</span>
                <input
                  value={ethernetMac}
                  placeholder="02:00:00:00:00:01"
                  onInput={(event) =>
                    setEthernetMac((event.currentTarget as HTMLInputElement).value)
                  }
                />
                <span className="inline-note">
                  Optional; must be a unicast EUI-48 address. It is written on the
                  ECU's Ethernet communication controller.
                </span>
              </label>
            </>
          )}

          {kind === "Signal" && (
            <>
              <h3 className="frame-section-title span-2">Placement</h3>
              <label className="field">
                <span>PDU</span>
                <SearchSelect
                  value={pduId}
                  onChange={(value) => {
                    setPduId(value);
                    const nextPdu = snapshot.comm.pdus.find(
                      (item) => item.id === idOf(value),
                    );
                    const allowed = nextPdu
                      ? sendersOf(routedPdu(nextPdu).senders, routedPdu(nextPdu).sender)
                      : [];
                    setSignalSenders((current) =>
                      current.filter((id) => allowed.includes(id)),
                    );
                  }}
                  placeholder="Select PDU…"
                  options={snapshot.comm.pdus
                    .filter(
                      (item) =>
                        item.kind !== "Container" && item.kind !== "Multiplexed",
                    )
                    .map((item) => ({ value: String(item.id), label: item.name }))}
                />
              </label>
              <label className="field">
                <span>Byte order</span>
                <select
                  value={byteOrder}
                  onChange={(event) =>
                    setByteOrder(
                      (event.currentTarget as HTMLSelectElement).value as ByteOrder,
                    )
                  }
                >
                  <option value="LeastSignificantFirst">Intel / little endian</option>
                  <option value="MostSignificantFirst">Motorola / big endian</option>
                </select>
              </label>
              <label className="field">
                <span>Start bit</span>
                <input
                  type="number"
                  min="0"
                  value={startBit}
                  onInput={(event) =>
                    setStartBit((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>Length (bit)</span>
                <input
                  type="number"
                  min="1"
                  max="64"
                  value={length}
                  onInput={(event) =>
                    setLength((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>Initial value (raw)</span>
                <input
                  type="number"
                  step="any"
                  value={initValue}
                  placeholder="(none)"
                  onInput={(event) =>
                    setInitValue((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>Update bit</span>
                <input
                  type="number"
                  min="0"
                  value={updateBit}
                  placeholder="(none)"
                  onInput={(event) =>
                    setUpdateBit((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <h3 className="frame-section-title span-2">Encoding</h3>
              <label className="field span-2">
                <span>Base type</span>
                <select
                  value={baseTypeId}
                  onChange={(event) => {
                    const value = event.currentTarget.value;
                    setBaseTypeId(value);
                    const base = snapshot.comm.base_types.find(
                      (item) => String(item.id) === value,
                    );
                    if (base) setSigned(base.encoding === "2C");
                  }}
                >
                  <option value="">Not declared (chosen from width)</option>
                  {snapshot.comm.base_types.map((base) => (
                    <option value={base.id} key={base.id}>
                      {base.name} · {base.size} bit · {base.encoding}
                    </option>
                  ))}
                </select>
                {baseTypeId !== "" && (
                  <span className="inline-note">
                    Signedness comes from the selected base type; clear it to edit
                    Signed.
                  </span>
                )}
              </label>
              <label className="check">
                <input
                  type="checkbox"
                  checked={signed}
                  disabled={baseTypeId !== ""}
                  onChange={(event) =>
                    setSigned((event.currentTarget as HTMLInputElement).checked)
                  }
                />
                Signed
              </label>
              <div className="field span-2">
                <span>Compu method</span>
                <SearchSelect
                  value={compuMethodId}
                  onChange={setCompuMethodId}
                  placeholder="Raw (factor 1, offset 0)"
                  options={[
                    { value: "", label: "Raw (factor 1, offset 0)" },
                    ...snapshot.comm.compu_methods.map((method) => ({
                      value: String(method.id),
                      label: `${method.name} · ${method.category}`,
                    })),
                  ]}
                />
                {chosenMethod ? (
                  <div className="mapping-summary">
                    <strong>{chosenMethod.name}</strong>
                    <span>
                      {chosenMethod.category === "TextTable"
                        ? "Text Table"
                        : chosenMethod.category === "ScaleLinearAndTextTable"
                          ? "Linear + Text Table"
                          : "Linear"}
                    </span>
                    <span>factor {chosenMethod.factor}</span>
                    <span>offset {chosenMethod.offset}</span>
                    {chosenUnit && <span>unit {chosenUnit}</span>}
                    {chosenMethod.values.length > 0 && (
                      <span>{chosenMethod.values.length} values</span>
                    )}
                  </div>
                ) : (
                  <span className="inline-note">
                    Raw encoding: factor 1, offset 0, no unit and no text table.
                  </span>
                )}
                <p className="hint">
                  The encoding belongs to the selected Compu Method. Edit it on the
                  Compu Methods page; the signal only references it.
                </p>
              </div>
              <h3 className="frame-section-title span-2">Logical signal</h3>
              <label className="field span-2">
                <span>System signal</span>
                <input
                  list="system-signal-options"
                  value={systemSignal}
                  placeholder="Defaults to this I-Signal's name"
                  onInput={(event) =>
                    setSystemSignal((event.currentTarget as HTMLInputElement).value)
                  }
                />
                <datalist id="system-signal-options">
                  {snapshot.comm.system_signals.map((system) => (
                    <option value={system.name} key={system.id} />
                  ))}
                </datalist>
                <span className="inline-note">
                  Every I-Signal still belongs to exactly one PDU. Giving several
                  I-Signals the same System signal creates AUTOSAR fan-out: one
                  logical signal, one instance per PDU.
                </span>
              </label>
              <h3 className="frame-section-title span-2">Data constraint</h3>
              <label className="field">
                <span>Minimum [physical]</span>
                <input
                  type="number"
                  step="any"
                  value={min}
                  placeholder="Unbounded"
                  onInput={(event) => {
                    const value = (event.currentTarget as HTMLInputElement).value;
                    setMin(value);
                    if (value.trim() === "") setMinOpen(false);
                  }}
                />
                <span className="check bound-open">
                  <input
                    type="checkbox"
                    checked={minOpen && min.trim() !== ""}
                    disabled={min.trim() === ""}
                    onChange={(event) =>
                      setMinOpen((event.currentTarget as HTMLInputElement).checked)
                    }
                  />
                  Open bound
                </span>
              </label>
              <label className="field">
                <span>Maximum [physical]</span>
                <input
                  type="number"
                  step="any"
                  value={max}
                  placeholder="Unbounded"
                  onInput={(event) => {
                    const value = (event.currentTarget as HTMLInputElement).value;
                    setMax(value);
                    if (value.trim() === "") setMaxOpen(false);
                  }}
                />
                <span className="check bound-open">
                  <input
                    type="checkbox"
                    checked={maxOpen && max.trim() !== ""}
                    disabled={max.trim() === ""}
                    onChange={(event) =>
                      setMaxOpen((event.currentTarget as HTMLInputElement).checked)
                    }
                  />
                  Open bound
                </span>
              </label>
              <p className="hint span-2">
                Leave both empty when the matrix states no physical range; leave one
                side empty for -INF or INF. An open bound excludes its value. A stated
                range is written as the type's DATA-CONSTR, not into the Compu Method.
              </p>
              <h3 className="frame-section-title span-2">Relations</h3>
              {signalGroup ? (
                <div className="field span-2">
                  <span>Sender (inherited)</span>
                  <div className="sender-inherited">
                    Inherited from signal group <strong>{signalGroup.name}</strong>
                    {inheritedGroupSenders.length > 0
                      ? `: ${inheritedGroupSenders
                          .map(
                            (id) =>
                              snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ??
                              `ECU ${id}`,
                          )
                          .join(", ")}`
                      : ""}
                  </div>
                </div>
              ) : (
                <div className="field span-2">
                  <span>Senders</span>
                  <Checklist
                    options={snapshot.comm.ecus
                      .filter((ecu) => signalPduSenders.includes(ecu.id))
                      .map((ecu) => ({ id: ecu.id, label: ecu.name }))}
                    selected={signalSenders}
                    onChange={setSignalSenders}
                    placeholder="Select ECUs…"
                    empty="Select senders on the signal's PDU first."
                  />
                </div>
              )}
              <div className="field span-2">
                <span>Receivers</span>
                <div className="sender-inherited">
                  {pduForSignal && pduForSignal.receivers.length > 0
                    ? pduForSignal.receivers
                        .map(
                          (id) =>
                            snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ??
                            `ECU ${id}`,
                        )
                        .join(", ")
                    : "No receivers on the PDU."}
                </div>
                <span className="inline-note">
                  A Signal is an ISignal; its receivers come from its PDU. Edit them
                  on the PDU page.
                </span>
              </div>
            </>
          )}

          {kind === "Pdu" && (
            <>
              <div className="frame-columns span-2">
                <div className="frame-column">
                  <label className="field">
                    <span>Length (byte)</span>
                    <input
                      type="number"
                      min="1"
                      max="1500"
                      value={length}
                      onInput={(event) =>
                        setLength((event.currentTarget as HTMLInputElement).value)
                      }
                    />
                  </label>
                  {pdu?.kind !== "Secured" &&
                    pdu?.secured_parent == null &&
                    pdu?.container == null &&
                    pdu?.multiplexed_parent == null && (
                    <label className="field">
                      <span>Kind</span>
                      <select
                        value={pduKind}
                        onChange={(event) => {
                          const next = (event.currentTarget as HTMLSelectElement)
                            .value as PduKind;
                          setPduKind(next);
                          if (next === "Container") {
                            const current = snapshot.comm.frames.find(
                              (item) => item.id === idOf(frameId),
                            );
                            if (current != null && !current.can_fd) setFrameId("");
                            setMultiplexedParts([]);
                          } else if (next === "Multiplexed") {
                            setContained([]);
                          } else {
                            setContained([]);
                            setMultiplexedParts([]);
                          }
                        }}
                      >
                        <option
                          value="Signal"
                          disabled={
                            (pduKind === "Container" && contained.length > 0) ||
                            (pduKind === "Multiplexed" && multiplexedParts.length > 0)
                          }
                        >
                          Signal PDU
                        </option>
                        <option
                          value="Container"
                          disabled={(pdu?.signals.length ?? 0) > 0}
                        >
                          Container PDU
                        </option>
                        <option
                          value="Multiplexed"
                          disabled={
                            (pdu?.signals.length ?? 0) > 0 || contained.length > 0
                          }
                        >
                          Multiplexed PDU
                        </option>
                        <option
                          value="Secured"
                          disabled={
                            (pdu?.signals.length ?? 0) > 0 ||
                            contained.length > 0 ||
                            multiplexedParts.length > 0
                          }
                        >
                          Secured PDU
                        </option>
                      </select>
                    </label>
                  )}
                  {pdu?.kind === "Secured" && (
                    <div className="field">
                      <span>Kind</span>
                      <div className="sender-inherited">Secured PDU</div>
                    </div>
                  )}
                  {pdu?.secured_parent != null && (
                    <div className="field span-2">
                      <span>Secured payload of</span>
                      <div className="sender-inherited">
                        {snapshot.comm.pdus.find(
                          (item) => item.id === pdu.secured_parent,
                        )?.name ?? `PDU ${pdu.secured_parent}`}
                      </div>
                    </div>
                  )}
                  {pdu?.container != null && (
                    <div className="field span-2">
                      <span>Contained in</span>
                      <div className="sender-inherited">
                        {snapshot.comm.pdus.find((item) => item.id === pdu.container)
                          ?.name ?? `PDU ${pdu.container}`}
                      </div>
                    </div>
                  )}
                  {pdu?.multiplexed_parent != null && (
                    <div className="field span-2">
                      <span>Multiplexed part of</span>
                      <div className="sender-inherited">
                        {snapshot.comm.pdus.find(
                          (item) => item.id === pdu.multiplexed_parent,
                        )?.name ?? `PDU ${pdu.multiplexed_parent}`}
                      </div>
                    </div>
                  )}
                  {pdu?.container == null && pdu?.multiplexed_parent == null && (
                  <label className="field">
                    <span>Frame</span>
                    <SearchSelect
                      value={frameId}
                      disabled={securedOwner != null && !securedOwnerCrypto}
                      onChange={(value) => {
                        setFrameId(value);
                        const parent = snapshot.comm.frames.find(
                          (item) => item.id === idOf(value),
                        );
                        const allowed = parent?.senders ?? [];
                        setPduSenders((current) =>
                          current.filter((id) => allowed.includes(id)),
                        );
                      }}
                      placeholder="Select frame…"
                      options={[
                        { value: "", label: "(none)" },
                        ...snapshot.comm.frames
                          .filter((item) => pduKind !== "Container" || item.can_fd)
                          .map((item) => ({ value: String(item.id), label: item.name })),
                      ]}
                    />
                    {pduKind === "Container" && (
                      <span className="inline-note">
                        A ContainerIPdu needs a CAN FD frame.
                      </span>
                    )}
                    {securedOwner != null && (
                      <span className="inline-note">
                        {securedOwnerCrypto
                          ? `${securedOwner.name} sends the authenticator separately, so this payload needs its own frame.`
                          : `This payload travels inside ${securedOwner.name} and must not have its own frame.`}
                      </span>
                    )}
                  </label>
                  )}
                  {pduKind === "Container" && pdu?.container == null && (
                    <>
                      <label className="field">
                        <span>Header type</span>
                        <select
                          value={headerType}
                          onChange={(event) => {
                            const next = (event.currentTarget as HTMLSelectElement)
                              .value as ContainerHeaderType;
                            setHeaderType(next);
                            if (next === "None") {
                              let offset = 0;
                              setContained((current) =>
                                current.map((mapping) => {
                                  const child = snapshot.comm.pdus.find(
                                    (item) => item.id === mapping.pdu,
                                  );
                                  const row = { ...mapping, offset };
                                  offset += child?.length ?? 0;
                                  return row;
                                }),
                              );
                            } else {
                              setContained((current) =>
                                current.map((mapping, index) =>
                                  mapping.header_id > 0
                                    ? mapping
                                    : { ...mapping, header_id: index + 1 },
                                ),
                              );
                            }
                          }}
                        >
                          <option value="Short">Short header</option>
                          <option value="Long">Long header</option>
                          <option value="None">No header</option>
                        </select>
                      </label>
                      <div className="field span-2">
                        <span>Contained PDUs</span>
                        <Checklist
                          options={containedOptions.map((item) => ({
                            id: item.id,
                            label: item.name,
                          }))}
                          selected={containedIds}
                          onChange={(ids) => {
                            setContained((current) => {
                              return ids.map((id) => {
                                const existing = current.find(
                                  (mapping) => mapping.pdu === id,
                                );
                                if (existing) return existing;
                                const headerId =
                                  current.reduce(
                                    (max, mapping) =>
                                      Math.max(max, mapping.header_id),
                                    0,
                                  ) + 1;
                                const offset = current.reduce((max, mapping) => {
                                  const carried = snapshot.comm.pdus.find(
                                    (item) => item.id === mapping.pdu,
                                  );
                                  return Math.max(
                                    max,
                                    mapping.offset + (carried?.length ?? 0),
                                  );
                                }, 0);
                                return {
                                  pdu: id,
                                  header_id:
                                    headerType === "None" ? 0 : headerId,
                                  offset: headerType === "None" ? offset : 0,
                                };
                              });
                            });
                          }}
                          placeholder="Add signal PDUs…"
                          empty="No unframed signal PDU is available."
                        />
                        <span className="inline-note">
                          Contained PDUs must be signal PDUs that are not mapped to a
                          frame. Create them with Frame = (none) first.
                        </span>
                      </div>
                      {contained.map((mapping) => {
                        const child = snapshot.comm.pdus.find(
                          (item) => item.id === mapping.pdu,
                        );
                        return (
                          <div className="contained-row span-2" key={mapping.pdu}>
                            <span>{child?.name ?? `PDU ${mapping.pdu}`}</span>
                            <input
                              type="number"
                              min={headerType === "None" ? 0 : 1}
                              max={headerType === "Short" ? 0xFFFFFF : undefined}
                              value={
                                headerType === "None"
                                  ? mapping.offset
                                  : mapping.header_id
                              }
                              title={
                                headerType === "None"
                                  ? "Byte offset in the container"
                                  : "Header ID"
                              }
                              onInput={(event) => {
                                const value = Number(
                                  (event.currentTarget as HTMLInputElement).value,
                                );
                                setContained((current) =>
                                  current.map((item) =>
                                    item.pdu === mapping.pdu
                                      ? headerType === "None"
                                        ? { ...item, offset: value }
                                        : { ...item, header_id: value }
                                      : item,
                                  ),
                                );
                              }}
                            />
                            <button
                              type="button"
                              title="Remove from the container"
                              onClick={() =>
                                setContained((current) =>
                                  current.filter(
                                    (item) => item.pdu !== mapping.pdu,
                                  ),
                                )
                              }
                            >
                              ×
                            </button>
                          </div>
                        );
                      })}
                    </>
                  )}
                  {pduKind === "Multiplexed" && pdu?.container == null && (
                    <>
                      <label className="field">
                        <span>Selector start (bit)</span>
                        <input
                          type="number"
                          min="0"
                          value={selectorStart}
                          onInput={(event) => {
                            setSelectorStart(
                              (event.currentTarget as HTMLInputElement).value,
                            );
                            setSelectorSignal("");
                          }}
                        />
                      </label>
                      <label className="field">
                        <span>Selector length (bit)</span>
                        <input
                          type="number"
                          min="1"
                          max="16"
                          value={selectorLength}
                          onInput={(event) => {
                            setSelectorLength(
                              (event.currentTarget as HTMLInputElement).value,
                            );
                            setSelectorSignal("");
                          }}
                        />
                      </label>
                      <label className="field">
                        <span>Selector byte order</span>
                        <select
                          value={selectorByteOrder}
                          onChange={(event) =>
                            setSelectorByteOrder(
                              (event.currentTarget as HTMLSelectElement)
                                .value as ByteOrder,
                            )
                          }
                        >
                          <option value="LeastSignificantFirst">Intel</option>
                          <option value="MostSignificantFirst">Motorola</option>
                        </select>
                      </label>
                      <label className="field">
                        <span>Selector signal</span>
                        <SearchSelect
                          value={selectorSignal}
                          onChange={setSelectorSignal}
                          placeholder="Select selector signal…"
                          options={[
                            { value: "", label: "(none)" },
                            ...selectorCandidates.map((signal) => ({
                              value: String(signal.id),
                              label: signal.name,
                            })),
                          ]}
                        />
                      </label>
                      <div className="field span-2">
                        <span>Parts</span>
                        <Checklist
                          options={multiplexedOptions.map((item) => ({
                            id: item.id,
                            label: item.name,
                          }))}
                          selected={multiplexedIds}
                          onChange={(ids) => {
                            setMultiplexedParts((current) =>
                              ids.map((id) => {
                                const existing = current.find(
                                  (part) => part.pdu === id,
                                );
                                if (existing) return existing;
                                const code =
                                  current.reduce(
                                    (max, part) =>
                                      Math.max(max, part.selector_code ?? -1),
                                    -1,
                                  ) + 1;
                                return { pdu: id, selector_code: code, initial: false };
                              }),
                            );
                          }}
                          placeholder="Add signal PDUs…"
                          empty="No unframed signal PDU is available."
                        />
                        <span className="inline-note">
                          Each part is an I-SIGNAL-I-PDU. A numeric code makes it a
                          dynamic part; clear the code to make it static. The selector
                          signal must occupy the selector bits in a dynamic part.
                        </span>
                      </div>
                      {multiplexedParts.map((part) => {
                        const child = snapshot.comm.pdus.find(
                          (item) => item.id === part.pdu,
                        );
                        return (
                          <div
                            className="contained-row multiplexed-row"
                            key={part.pdu}
                          >
                            <span>{child?.name ?? `PDU ${part.pdu}`}</span>
                            <input
                              type="number"
                              min="0"
                              value={part.selector_code ?? ""}
                              placeholder="static"
                              title="Selector code; empty means static part"
                              onInput={(event) => {
                                const raw = (
                                  event.currentTarget as HTMLInputElement
                                ).value;
                                const code = raw === "" ? null : Number(raw);
                                setMultiplexedParts((current) =>
                                  current.map((item) =>
                                    item.pdu === part.pdu
                                      ? { ...item, selector_code: code }
                                      : item,
                                  ),
                                );
                              }}
                            />
                            <label className="check" title="Initial dynamic part">
                              <input
                                type="checkbox"
                                checked={part.initial}
                                disabled={part.selector_code == null}
                                onChange={(event) => {
                                  const initial = (
                                    event.currentTarget as HTMLInputElement
                                  ).checked;
                                  setMultiplexedParts((current) =>
                                    current.map((item) =>
                                      item.pdu === part.pdu
                                        ? { ...item, initial }
                                        : item,
                                    ),
                                  );
                                }}
                              />
                              initial
                            </label>
                            <button
                              type="button"
                              title="Remove from the multiplexed PDU"
                              onClick={() =>
                                setMultiplexedParts((current) =>
                                  current.filter(
                                    (item) => item.pdu !== part.pdu,
                                  ),
                                )
                              }
                            >
                              ×
                            </button>
                          </div>
                        );
                      })}
                    </>
                  )}
                  {pduKind === "Secured" && pdu?.container == null && (
                    <>
                      <label className="field span-2">
                        <span>Payload PDU</span>
                        <SearchSelect
                          value={securedPayload}
                          onChange={setSecuredPayload}
                          placeholder="Select the protected PDU…"
                          options={[
                            { value: "", label: "(none)" },
                            ...snapshot.comm.pdus
                              .filter(
                                (item) =>
                                  item.kind !== "Secured" && item.id !== pdu?.id,
                              )
                              .map((item) => ({
                                value: String(item.id),
                                label: `${item.name} (${item.kind} PDU)`,
                              })),
                          ]}
                        />
                        <span className="inline-note">
                          The payload holds the application signals. A Secured PDU
                          cannot protect another Secured PDU.
                        </span>
                      </label>
                      <label className="check field">
                        <input
                          type="checkbox"
                          checked={securedCrypto}
                          onChange={(event) =>
                            setSecuredCrypto(
                              (event.currentTarget as HTMLInputElement).checked,
                            )
                          }
                        />
                        Separate authenticator message
                      </label>
                      <label className="field">
                        <span>Secured header</span>
                        <select
                          value={securedHeader}
                          onChange={(event) =>
                            setSecuredHeader(
                              (event.currentTarget as HTMLSelectElement)
                                .value as SecuredPduHeader,
                            )
                          }
                        >
                          <option value="NoHeader">No header</option>
                          <option value="Header08">8-bit header</option>
                          <option value="Header16">16-bit header</option>
                          <option value="Header32">32-bit header</option>
                        </select>
                      </label>
                      <label className="check field">
                        <input
                          type="checkbox"
                          checked={securedRuntimeLength}
                          onChange={(event) =>
                            setSecuredRuntimeLength(
                              (event.currentTarget as HTMLInputElement).checked,
                            )
                          }
                        />
                        Dynamic runtime length
                      </label>
                      <label className="field">
                        <span>Data ID</span>
                        <input
                          type="number"
                          min="0"
                          value={securedDataId}
                          onInput={(event) =>
                            setSecuredDataId(
                              (event.currentTarget as HTMLInputElement).value,
                            )
                          }
                        />
                      </label>
                      <label className="field">
                        <span>Freshness value ID</span>
                        <input
                          type="number"
                          min="0"
                          value={securedFreshnessId}
                          onInput={(event) =>
                            setSecuredFreshnessId(
                              (event.currentTarget as HTMLInputElement).value,
                            )
                          }
                        />
                      </label>
                      <div className="field span-2">
                        <span>Secure communication</span>
                        <div className="mapping-summary">
                          <span>Authentication props</span>
                          <strong>{secureAuthentication?.name ?? "—"}</strong>
                          <span>Freshness props</span>
                          <strong>{secureFreshness?.name ?? "—"}</strong>
                          <span>Payload</span>
                          <strong>
                            {securedPayloadPdu
                              ? `${securedPayloadPdu.name} · ${securedPayloadPdu.length} B`
                              : "—"}
                          </strong>
                        </div>
                        <span className="inline-note">
                          {securedCrypto
                            ? "The payload must be mapped to its own frame; the secured PDU carries the authenticator in a separate message."
                            : "The payload must not have its own frame; it travels inside this secured PDU."}
                        </span>
                      </div>
                    </>
                  )}
                </div>
                <div className="frame-column frame-relations">
                  {pdu?.kind === "Secured" ? (
                    <>
                      <div className="field">
                        <span>Senders</span>
                        <div className="sender-inherited">
                          {ecuNames(securedDirectionSenders)}
                        </div>
                      </div>
                      <div className="field">
                        <span>Receivers</span>
                        <div className="sender-inherited">
                          {ecuNames(securedDirectionReceivers)}
                        </div>
                      </div>
                      <span className="inline-note">
                        A Secured PDU takes its directions from the payload PDU and the
                        frame. Edit them on the payload or frame.
                      </span>
                    </>
                  ) : (
                    <>
                  <div className="field sender-field">
                    <span>Senders</span>
                    <Checklist
                      options={snapshot.comm.ecus
                        .filter((ecu) => pduSenderOptions.includes(ecu.id))
                        .map((ecu) => ({ id: ecu.id, label: ecu.name }))}
                      selected={pduSenders}
                      onChange={(ids) => {
                        setPduSenders(ids);
                        setReceivers((current) =>
                          current.filter((id) => !ids.includes(id)),
                        );
                      }}
                      placeholder="Select ECUs…"
                      empty="Select senders on the parent frame first."
                    />
                  </div>
                  <div className="field span-2 sender-relations">
                    <span>Sender / Receiver Relations</span>
                    <div className="relation-grid">
                      <div className="relation-list">
                        <span className="relation-label">ECUs</span>
                        <select
                          multiple
                          size={4}
                          value={leftPick}
                          onChange={(event) =>
                            setLeftPick(
                              (event.currentTarget as HTMLSelectElement).value,
                            )
                          }
                        >
                          {availableEcus.map((item) => (
                            <option value={item.id} key={item.id}>
                              {item.name}
                            </option>
                          ))}
                        </select>
                      </div>
                      <div className="relation-arrows">
                        <button
                          type="button"
                          disabled={leftPick === ""}
                          title="Add receiver"
                          onClick={() => {
                            if (leftPick === "") return;
                            const id = Number(leftPick);
                            setReceivers((current) =>
                              current.includes(id) ? current : [...current, id],
                            );
                            setLeftPick("");
                          }}
                        >
                          →
                        </button>
                        <button
                          type="button"
                          disabled={rightPick === ""}
                          title="Remove receiver"
                          onClick={() => {
                            if (rightPick === "") return;
                            const id = Number(rightPick);
                            setReceivers((current) =>
                              current.filter((value) => value !== id),
                            );
                            setRightPick("");
                          }}
                        >
                          ←
                        </button>
                      </div>
                      <div className="relation-list">
                        <span className="relation-label">Receiver(s)</span>
                        <select
                          multiple
                          size={4}
                          value={rightPick}
                          onChange={(event) =>
                            setRightPick(
                              (event.currentTarget as HTMLSelectElement).value,
                            )
                          }
                        >
                          {receivers.map((id) => (
                            <option value={id} key={id}>
                              {snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ??
                                `ECU ${id}`}
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>
                  </div>
                    </>
                  )}
                </div>
              </div>
            </>
          )}

          {kind === "Frame" && (
            <>
              <div className="frame-columns span-2">
                <div className="frame-column">
              <h3 className="frame-section-title">Placement</h3>
              <label className="field">
                <span>Network</span>
                <select
                  value={networkId}
                  onChange={(event) => {
                    const value = (event.currentTarget as HTMLSelectElement).value;
                    setNetworkId(value);
                    const next = snapshot.comm.networks.find(
                      (item) => item.id === idOf(value),
                    );
                    if (next?.medium.toLowerCase() !== "ethernet" && !next?.can_fd) {
                      setFrameCanFd(false);
                      if (Number(length) > 8) setLength("8");
                    }
                    if (
                      next?.medium.toLowerCase() !== "ethernet" ||
                      (frameVlanId !== "" && !next.vlans.includes(Number(frameVlanId)))
                    ) {
                      setFrameVlanId("");
                    }
                  }}
                >
                  {snapshot.comm.networks.map((item) => (
                    <option value={item.id} key={item.id}>
                      {item.name}
                    </option>
                  ))}
                </select>
              </label>
              {!ethernetNetwork && selectedNetwork?.can_fd && (
                <label className="check span-2">
                  <input
                    type="checkbox"
                    checked={frameCanFd}
                    onChange={(event) => {
                      const checked = (event.currentTarget as HTMLInputElement).checked;
                      setFrameCanFd(checked);
                      if (!checked && Number(length) > 8) setLength("8");
                    }}
                  />
                  CAN FD frame
                </label>
              )}
              {!ethernetNetwork && (
                <label className="field">
                  <span>CAN ID</span>
                  <input
                    value={canId}
                    placeholder="0x100"
                    onInput={(event) =>
                      setCanId((event.currentTarget as HTMLInputElement).value)
                    }
                  />
                </label>
              )}
              {!ethernetNetwork && (
                <label className="field">
                  <span>Addressing mode</span>
                  <select
                    value={extended}
                    onChange={(event) =>
                      setExtended((event.currentTarget as HTMLSelectElement).value)
                    }
                  >
                    <option value="STANDARD">Standard (11-bit)</option>
                    <option value="EXTENDED">Extended (29-bit)</option>
                  </select>
                </label>
              )}
              <label className="field">
                <span>Length (byte)</span>
                <input
                  type="number"
                  min="1"
                  max={ethernetNetwork ? 9000 : frameCanFd ? 64 : 8}
                  value={length}
                  onInput={(event) =>
                    setLength((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>Cycle (ms)</span>
                <input
                  type="number"
                  min="1"
                  value={cycle}
                  placeholder="(none)"
                  onInput={(event) =>
                    setCycle((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              {ethernetNetwork && (
                <label className="field">
                  <span>VLAN</span>
                  <select
                    value={frameVlanId}
                    onChange={(event) =>
                      setFrameVlanId(event.currentTarget.value)
                    }
                  >
                    <option value="">Untagged</option>
                    {selectedNetwork?.vlans.map((vlan) => (
                      <option value={vlan} key={vlan}>
                        {vlan}
                      </option>
                    ))}
                  </select>
                  {selectedNetwork && selectedNetwork.vlans.length === 0 && (
                    <span className="inline-note">
                      Configure VLAN IDs on the network first.
                    </span>
                  )}
                </label>
              )}
              {ethernetNetwork && (
                <div className="field span-2">
                  <span className="inline-note">
                    Ethernet frames carry one PDU in this tool and have no CAN ID.
                    AUTOSAR does not define a frame type on ETHERNET-FRAME; destination
                    MAC and sockets belong to the connector, and the VLAN selects the
                    frame's physical channel.
                  </span>
                </div>
              )}
              <h3 className="frame-section-title">Content</h3>
              <div className="field span-2">
                <span>PDU / Frame Mapping</span>
                <SearchSelect
                  value={framePduId}
                  onChange={(value) => {
                    setFramePduId(value);
                    const next = snapshot.comm.pdus.find(
                      (item) => item.id === idOf(value),
                    );
                    setReceivers(next?.receivers ?? []);
                    setLeftPick("");
                    setRightPick("");
                  }}
                  placeholder="Select PDU…"
                  options={[
                    { value: "", label: "(no PDU)" },
                    ...snapshot.comm.pdus
                      .filter(
                        (item) =>
                          item.container == null && item.multiplexed_parent == null,
                      )
                      .map((item) => ({
                        value: String(item.id),
                        label: `${item.name}${
                          item.kind === "Container"
                            ? " (container)"
                            : item.kind === "Multiplexed"
                              ? " (multiplexed)"
                              : ""
                        }`,
                      })),
                  ]}
                />
                {selectedPdu ? (
                  <div className="mapping-summary">
                    <strong>{selectedPdu.name}</strong>
                    <span>{selectedPdu.length} bytes</span>
                    <span>
                      {selectedPduSenders.length === 0
                        ? "no sender"
                        : selectedPduSenders
                            .map(
                              (id) =>
                                snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ??
                                "sender missing",
                            )
                            .join(", ")}
                    </span>
                    <span>
                      {selectedPdu.kind === "Container"
                        ? `${selectedPdu.contained.reduce(
                            (sum, mapping) =>
                              sum +
                              (snapshot.comm.pdus.find(
                                (item) => item.id === mapping.pdu,
                              )?.signals.length ?? 0),
                            0,
                          )} signals`
                        : `${selectedPdu.signals.length} signals`}
                    </span>
                  </div>
                ) : (
                  <span className="inline-note">
                    A CAN frame carries one PDU. On CAN FD, a ContainerIPdu can gather
                    several signal PDUs in that frame.
                  </span>
                )}
              </div>
              {framePduId !== "" && (
                <>
                  <label className="field">
                    <span>PDU start (bit)</span>
                    <input
                      type="number"
                      min="0"
                      step="8"
                      value={pduStart}
                      onInput={(event) =>
                        setPduStart((event.currentTarget as HTMLInputElement).value)
                      }
                    />
                  </label>
                  <label className="field">
                    <span>PDU byte order</span>
                    <select
                      value={pduByteOrder}
                      onChange={(event) =>
                        setPduByteOrder(
                          (event.currentTarget as HTMLSelectElement).value as ByteOrder,
                        )
                      }
                    >
                      <option value="LeastSignificantFirst">
                        Intel / little endian
                      </option>
                      <option value="MostSignificantFirst">
                        Motorola / big endian
                      </option>
                    </select>
                  </label>
                  <p className="hint span-2">
                    PDU-TO-FRAME-MAPPING places the PDU at a byte-aligned bit
                    position and states its packing byte order.
                  </p>
                </>
              )}
              </div>
              <div className="frame-column frame-relations">
                <h3 className="frame-section-title">Sender / Receiver</h3>
              <div className="field sender-field">
                <span>Frame senders</span>
                <Checklist
                  options={snapshot.comm.ecus.map((ecu) => ({ id: ecu.id, label: ecu.name }))}
                  selected={frameSenders}
                  onChange={(ids) => {
                    setFrameSenders(ids);
                    setReceivers((current) => current.filter((id) => !ids.includes(id)));
                  }}
                  placeholder="Select ECUs…"
                  empty="Add ECUs to the matrix first."
                />
              </div>
              {framePduId !== "" && (
                <>
                  <div className="field span-2 sender-relations">
                    <span>Sender / Receiver Relations</span>
                    <div className="relation-grid">
                      <div className="relation-list">
                        <span className="relation-label">ECUs</span>
                        <select
                          multiple
                          size={4}
                          value={leftPick}
                          onChange={(event) =>
                            setLeftPick(
                              (event.currentTarget as HTMLSelectElement).value,
                            )
                          }
                        >
                          {availableEcus.map((item) => (
                            <option value={item.id} key={item.id}>
                              {item.name}
                            </option>
                          ))}
                        </select>
                      </div>
                      <div className="relation-arrows">
                        <button
                          type="button"
                          disabled={leftPick === ""}
                          title="Add receiver"
                          onClick={() => {
                            if (leftPick === "") return;
                            const id = Number(leftPick);
                            setReceivers((current) =>
                              current.includes(id) ? current : [...current, id],
                            );
                            setLeftPick("");
                          }}
                        >
                          →
                        </button>
                        <button
                          type="button"
                          disabled={rightPick === ""}
                          title="Remove receiver"
                          onClick={() => {
                            if (rightPick === "") return;
                            const id = Number(rightPick);
                            setReceivers((current) =>
                              current.filter((value) => value !== id),
                            );
                            setRightPick("");
                          }}
                        >
                          ←
                        </button>
                      </div>
                      <div className="relation-list">
                        <span className="relation-label">Receiver(s)</span>
                        <select
                          multiple
                          size={4}
                          value={rightPick}
                          onChange={(event) =>
                            setRightPick(
                              (event.currentTarget as HTMLSelectElement).value,
                            )
                          }
                        >
                          {receivers.map((id) => (
                            <option value={id} key={id}>
                              {snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ??
                                `ECU ${id}`}
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>
                  </div>
                </>
              )}
              {framePduId === "" && (
                <p className="hint">
                  Choose a PDU on the left to edit its sender and receivers.
                </p>
              )}
              </div>
              </div>
            </>
          )}

          {kind === "Network" && (
            <>
              <label className="field span-2">
                <span>Medium</span>
                <select
                  value={medium}
                  onChange={(event) => {
                    const next = (event.currentTarget as HTMLSelectElement).value;
                    setMedium(next);
                    const ethernet = next.trim().toLowerCase() === "ethernet";
                    setCanFd(false);
                    const nextRates = ethernet ? ETHERNET_RATES : CAN_RATES;
                    if (!nextRates.includes(Number(baud))) {
                      setBaud(String(nextRates[0]));
                      setClusterMode("baud");
                    }
                  }}
                >
                  {mediums.map((item) => (
                    <option value={item} key={item}>
                      {item}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field span-2">
                <span>{ethernetMedium ? "Link speed" : "Nominal bit rate"}</span>
                <select
                  value={rateValue}
                  onChange={(event) => {
                    const value = (event.currentTarget as HTMLSelectElement).value;
                    if (value === "none") {
                      setClusterMode("none");
                    } else if (value === "raw") {
                      setClusterMode("custom");
                      if (rawCluster === "") setRawCluster(clusterPreview || `${clusterPrefix}, 500000 bit/s`);
                    } else if (value === "custom-rate") {
                      setClusterMode("baud");
                      if (rates.includes(Number(baud))) setBaud("");
                    } else {
                      setClusterMode("baud");
                      setBaud(value);
                    }
                    if (physicalLayer !== "") {
                      const layer = ETHERNET_PHYSICAL_LAYERS.find(
                        (item) => item.value === physicalLayer,
                      );
                      const rate =
                        value === "none" ||
                        value === "raw" ||
                        value === "custom-rate"
                          ? null
                          : Number(value);
                      if (rate == null || layer?.speed !== rate) {
                        setPhysicalLayer("");
                      }
                    }
                  }}
                >
                  <option value="none">Not specified</option>
                  {rates.map((rate) => (
                    <option value={rate} key={rate}>
                      {formatBitRate(rate)}
                    </option>
                  ))}
                  <option value="custom-rate">Custom bit rate…</option>
                  <option value="raw">Advanced: raw cluster text</option>
                </select>
              </label>
              {clusterMode === "baud" && !rates.includes(Number(baud)) && (
                <label className="field span-2">
                  <span>Custom bit rate (bit/s)</span>
                  <input
                    type="number"
                    min="1"
                    placeholder={ethernetMedium ? "100000000" : "500000"}
                    value={baud}
                    onInput={(event) =>
                      setBaud((event.currentTarget as HTMLInputElement).value)
                    }
                  />
                </label>
              )}
              {clusterMode === "custom" && (
                <label className="field span-2">
                  <span>Raw cluster text</span>
                  <input
                    value={rawCluster}
                    placeholder={ethernetMedium ? "Ethernet, 100000000 bit/s" : "CAN, 500000 bit/s"}
                    onInput={(event) =>
                      setRawCluster((event.currentTarget as HTMLInputElement).value)
                    }
                  />
                </label>
              )}
              {ethernetMedium && (
                <label className="field span-2">
                  <span>Physical layer</span>
                  <select
                    value={physicalLayer}
                    onChange={(event) => {
                      const next = (event.currentTarget as HTMLSelectElement)
                        .value as EthernetPhysicalLayer | "";
                      setPhysicalLayer(next);
                      if (next === "") return;
                      const layer = ETHERNET_PHYSICAL_LAYERS.find(
                        (item) => item.value === next,
                      );
                      if (layer?.speed == null) {
                        setClusterMode("none");
                      } else {
                        setBaud(String(layer.speed));
                        setClusterMode("baud");
                      }
                    }}
                  >
                    <option value="">Auto from link speed</option>
                    {ETHERNET_PHYSICAL_LAYERS.map((layer) => (
                      <option value={layer.value} key={layer.value}>
                        {layer.label}
                      </option>
                    ))}
                  </select>
                  <span className="inline-note">
                    Written as CouplingPort.physicalLayerType; it determines the
                    link speed on each Ethernet ECU.
                  </span>
                </label>
              )}
              {ethernetMedium && (
                <label className="field span-2">
                  <span>VLAN IDs</span>
                  <input
                    value={vlanIds}
                    placeholder="100, 200 (empty = untagged)"
                    onInput={(event) =>
                      setVlanIds((event.currentTarget as HTMLInputElement).value)
                    }
                  />
                  <span className="inline-note">
                    Comma-separated IEEE 802.1Q VLAN identifiers; each configured
                    VLAN is written as its own Ethernet physical channel. Membership
                    and default VLAN are chosen per ECU in the ECU editor; new VLANs
                    are added to existing members. Leave empty for an untagged channel.
                  </span>
                </label>
              )}
              {!ethernetMedium && (
                <label className="check span-2">
                  <input
                    type="checkbox"
                    checked={canFd}
                    onChange={(event) =>
                      setCanFd((event.currentTarget as HTMLInputElement).checked)
                    }
                  />
                  Supports CAN FD
                </label>
              )}
              {!ethernetMedium && canFd && (
                <label className="field span-2">
                  <span>CAN FD data bit rate</span>
                  <select
                    value={dataRate}
                    onChange={(event) =>
                      setDataRate((event.currentTarget as HTMLSelectElement).value)
                    }
                  >
                    {CAN_FD_DATA_RATES.map((rate) => (
                      <option value={rate} key={rate}>
                        {formatBitRate(rate)}
                      </option>
                    ))}
                    {!CAN_FD_DATA_RATES.includes(Number(dataRate)) && (
                      <option value={dataRate}>{formatBitRate(Number(dataRate) || 0)}</option>
                    )}
                  </select>
                </label>
              )}
              <div className="field span-2">
                <span>Bit rates</span>
                <div className="preview-line">{clusterReadable || "—"}</div>
                <span className="inline-note">
                  {ethernetMedium
                    ? "The writer expects Ethernet, <link speed> bit/s."
                    : canFd
                      ? "CAN FD keeps the nominal bit rate and adds a separate data-phase bit rate."
                      : "The writer expects CAN, <nominal bit rate> bit/s."}
                </span>
              </div>
              <div className="field span-2">
                <span>ECUs</span>
                <Checklist
                  options={snapshot.comm.ecus.map((ecu) => ({
                    id: ecu.id,
                    label: ecu.name,
                  }))}
                  selected={networkEcus}
                  onChange={setNetworkEcus}
                  placeholder="Select ECUs…"
                  empty="No ECUs in the matrix."
                  summary={(selected, options) =>
                    selected.length === 0
                      ? "No ECUs"
                      : selected.length === options.length
                        ? `All ${options.length} ECUs`
                        : `${selected.length} of ${options.length} ECUs`
                  }
                />
              </div>
            </>
          )}

          {kind === "SignalGroup" && (
            <>
              <div className="field span-2">
                <span>Members</span>
                <Checklist
                  options={snapshot.comm.signals.map((item) => ({
                    id: item.id,
                    label: item.name,
                  }))}
                  selected={members}
                  onChange={setMembers}
                  placeholder="Select signals…"
                  empty="No signals in the matrix."
                  summary={(selected, options) =>
                    selected.length === 0
                      ? "Select signals…"
                      : `${selected.length} of ${options.length} signals`
                  }
                />
              </div>
              <div className="field span-2">
                <span>Senders</span>
                <Checklist
                  options={snapshot.comm.ecus
                    .filter((ecu) => groupAllowedSenderIds.has(ecu.id))
                    .map((ecu) => ({ id: ecu.id, label: ecu.name }))}
                  selected={groupSenders}
                  onChange={setGroupSenders}
                  placeholder="Select ECUs…"
                  empty="Select members whose PDUs have senders first."
                />
              </div>
            </>
          )}
        </div>

        {error && <div className="form-error">{error}</div>}

        <div className="modal-actions">
          <button type="button" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "Saving…" : editKey == null ? `Create ${label}` : "Save changes"}
          </button>
        </div>
      </form>
    </div>
  );
}
