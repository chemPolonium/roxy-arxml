import { useState } from "preact/hooks";
import type {
  ByteOrder,
  ContainedPdu,
  ContainerHeaderType,
  EcuVlanConfig,
  EthernetPhysicalLayer,
  FlexRayChannels,
  FlexRayCluster,
  FlexRayFrame,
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
const FLEXRAY_RATES = [10_000_000, 5_000_000, 2_500_000];
const FLEXRAY_CHANNELS: { value: FlexRayChannels; label: string }[] = [
  { value: "Ab", label: "A + B" },
  { value: "A", label: "A" },
  { value: "B", label: "B" },
];
const DEFAULT_FLEXRAY_CLUSTER: FlexRayCluster = {
  bit_rate: 10_000_000,
  cycle_length_us: 5000,
  static_slot_count: 32,
  static_slot_length_us: 105,
  mini_slot_count: 100,
  mini_slot_length_us: 15,
  symbol_window_us: 40,
  nit_us: 100,
  payload_length_static: 32,
  channels: "Ab",
  coldstart_attempts: 2,
  cycle_count_max: 63,
};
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
  Network: "网络",
  Frame: "帧",
  Pdu: "PDU",
  Signal: "信号",
  SignalGroup: "信号组",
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
  const [framePdus, setFramePdus] = useState<
    { pdu: number; start_position: number; byte_order: ByteOrder }[]
  >(() => {
    const existing = frame?.pdus ?? [];
    if (existing.length > 0) {
      return existing.map((mapping) => ({
        pdu: mapping.pdu,
        start_position: mapping.start_position,
        byte_order: mapping.byte_order,
      }));
    }
    if (frame?.pdu != null && frame.pdu !== NO_ECU) {
      return [
        {
          pdu: frame.pdu,
          start_position: frame.pdu_start_position,
          byte_order: frame.pdu_byte_order,
        },
      ];
    }
    return [];
  });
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
  const [clusterMode, setClusterMode] = useState<ClusterMode>(
    network?.medium.toLowerCase() === "flexray" ? "baud" : initialCluster.mode,
  );
  const [baud, setBaud] = useState(
    network?.flexray != null
      ? String(network.flexray.bit_rate)
      : initialCluster.baud,
  );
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
  const initialFlexRay = network?.flexray ?? DEFAULT_FLEXRAY_CLUSTER;
  const [frCycleUs, setFrCycleUs] = useState(
    String(initialFlexRay.cycle_length_us),
  );
  const [frStaticSlots, setFrStaticSlots] = useState(
    String(initialFlexRay.static_slot_count),
  );
  const [frStaticSlotUs, setFrStaticSlotUs] = useState(
    String(initialFlexRay.static_slot_length_us),
  );
  const [frMiniSlots, setFrMiniSlots] = useState(
    String(initialFlexRay.mini_slot_count),
  );
  const [frMiniSlotUs, setFrMiniSlotUs] = useState(
    String(initialFlexRay.mini_slot_length_us),
  );
  const [frSymbolWindowUs, setFrSymbolWindowUs] = useState(
    String(initialFlexRay.symbol_window_us),
  );
  const [frNitUs, setFrNitUs] = useState(String(initialFlexRay.nit_us));
  const [frPayloadWords, setFrPayloadWords] = useState(
    String(initialFlexRay.payload_length_static),
  );
  const [frChannels, setFrChannels] = useState<FlexRayChannels>(
    initialFlexRay.channels,
  );
  const [frColdstart, setFrColdstart] = useState(
    String(initialFlexRay.coldstart_attempts),
  );
  const [frCycleMax, setFrCycleMax] = useState(
    String(initialFlexRay.cycle_count_max),
  );
  const initialFrameFlexRay: FlexRayFrame = frame?.flexray ?? {
    slot_id: 1,
    base_cycle: 0,
    cycle_repetition: 1,
    channel: initialFlexRay.channels,
    payload_preamble: false,
    message_id: null,
  };
  const [frSlotId, setFrSlotId] = useState(
    String(initialFrameFlexRay.slot_id),
  );
  const [frBaseCycle, setFrBaseCycle] = useState(
    String(initialFrameFlexRay.base_cycle),
  );
  const [frRepetition, setFrRepetition] = useState(
    String(initialFrameFlexRay.cycle_repetition),
  );
  const [frChannel, setFrChannel] = useState<FlexRayChannels>(
    initialFrameFlexRay.channel,
  );
  const [frPreamble, setFrPreamble] = useState(
    initialFrameFlexRay.payload_preamble,
  );
  const [frMessageId, setFrMessageId] = useState(
    initialFrameFlexRay.message_id?.toString() ?? "",
  );
  const addFramePdu = () => {
    const pdu = snapshot.comm.pdus.find(
      (item) =>
        item.kind === "Signal" &&
        !framePdus.some((mapping) => mapping.pdu === item.id),
    );
    if (!pdu) {
      setError("没有可再添加的信号 PDU。");
      return;
    }
    setFramePdus((current) => [
      ...current,
      {
        pdu: pdu.id,
        start_position: 0,
        byte_order: "LeastSignificantFirst",
      },
    ]);
  };
  const updateFramePdu = (
    index: number,
    patch: Partial<{ pdu: number; start_position: number; byte_order: ByteOrder }>,
  ) =>
    setFramePdus((current) =>
      current.map((mapping, at) =>
        at === index ? { ...mapping, ...patch } : mapping,
      ),
    );
  const removeFramePdu = (index: number) =>
    setFramePdus((current) => current.filter((_, at) => at !== index));
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const label = LABELS[kind] ?? kind;
  const selectedNetwork = snapshot.comm.networks.find(
    (item) => item.id === idOf(networkId),
  );
  const ethernetNetwork = selectedNetwork?.medium.toLowerCase() === "ethernet";
  const flexrayNetwork = selectedNetwork?.medium.toLowerCase() === "flexray";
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
  const flexrayMedium = medium.trim().toLowerCase() === "flexray";
  const rates = ethernetMedium
    ? ETHERNET_RATES
    : flexrayMedium
      ? FLEXRAY_RATES
      : CAN_RATES;
  const clusterPrefix = ethernetMedium
    ? "Ethernet"
    : flexrayMedium
      ? "FlexRay"
      : "CAN";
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
  const mediums = ["CAN", "Ethernet", "FlexRay"];
  if (!mediums.includes(medium)) mediums.push(medium);

  const submit = async (event: Event) => {
    event.preventDefault();
    let problem: string | null = null;
    const num = (raw: string, field: string): number | undefined => {
      if (raw.trim() === "") {
        problem = `请填写${field}。`;
        return undefined;
      }
      const value = Number(raw);
      if (!Number.isFinite(value)) {
        problem = `${field}必须是数字。`;
        return undefined;
      }
      return value;
    };
    const edit: MatrixEdit = { name: name.trim() };
    if (name.trim() === "") problem = `请填写${label}的名称。`;

    if (kind === "Signal") {
      edit.pdu = num(pduId, "PDU");
      edit.start_bit = num(startBit, "起始位");
      edit.length = num(length, "长度");
      edit.init_value = initValue.trim() === "" ? null : num(initValue, "初始值");
      edit.update_bit =
        updateBit.trim() === "" ? null : num(updateBit, "更新位");
      edit.system_signal = systemSignal.trim() === "" ? null : systemSignal.trim();
      const minText = min.trim();
      const maxText = max.trim();
      if (minText === "" && maxText === "") {
        edit.min = null;
        edit.max = null;
        edit.min_open = false;
        edit.max_open = false;
      } else {
        edit.min = minText === "" ? null : num(minText, "最小值");
        edit.max = maxText === "" ? null : num(maxText, "最大值");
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
      edit.length = num(length, "长度");
      edit.senders = pduSenders;
      edit.receivers = receivers;
      edit.frame = frameId === "" ? null : Number(frameId);
      edit.pdu_kind = pduKind;
      edit.header_type = headerType;
      edit.contained = pduKind === "Container" ? contained : [];
      if (pduKind === "Multiplexed") {
        edit.selector_start = num(selectorStart, "选择器起始位置");
        edit.selector_length = num(selectorLength, "选择器长度");
        edit.selector_byte_order = selectorByteOrder;
        edit.selector_signal =
          selectorSignal === "" ? null : Number(selectorSignal);
        edit.multiplexed_parts = multiplexedParts;
      } else {
        edit.multiplexed_parts = [];
      }
      if (pduKind === "Secured") {
        if (securedPayload === "") {
          problem = "安全 PDU 需要负载 PDU。";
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
      edit.network = num(networkId, "网络");
      const selectedNetwork = snapshot.comm.networks.find(
        (item) => item.id === Number(networkId),
      );
      const ethernet = selectedNetwork?.medium.toLowerCase() === "ethernet";
      const flexray = selectedNetwork?.medium.toLowerCase() === "flexray";
      if (flexray) {
        edit.length = num(length, "长度");
        edit.cycle_ms = null;
        edit.can_id = 0;
        edit.extended = false;
        edit.can_fd = false;
        edit.flexray_frame = {
          slot_id: num(frSlotId, "槽位") ?? 1,
          base_cycle: num(frBaseCycle, "基础周期") ?? 0,
          cycle_repetition: num(frRepetition, "周期重复") ?? 1,
          channel: frChannel,
          payload_preamble: frPreamble,
          message_id:
            frMessageId.trim() === ""
              ? null
              : (num(frMessageId, "Message ID") ?? null),
        };
        edit.frame_pdus = framePdus;
        edit.frame_pdu = null;
      } else if (ethernet) {
        edit.length = num(length, "长度");
        edit.cycle_ms = cycle.trim() === "" ? null : num(cycle, "周期");
      } else {
        const rawId = canId.trim().toLowerCase();
        const parsed = rawId.startsWith("0x")
          ? Number.parseInt(rawId.slice(2), 16)
          : Number(rawId);
        if (!Number.isFinite(parsed)) problem = "CAN ID 必须是数字或 0x… 十六进制值。";
        edit.can_id = parsed;
        edit.length = num(length, "长度");
        edit.cycle_ms = cycle.trim() === "" ? null : num(cycle, "周期");
        edit.extended = extended === "EXTENDED";
        edit.can_fd = frameCanFd;
      }
      if (ethernet) {
        if (frameVlanId === "") {
          edit.frame_vlan = null;
        } else {
          const vlan = Number(frameVlanId);
          if (!selectedNetwork?.vlans.includes(vlan)) {
            problem = `VLAN ${vlan} 未在此网络配置。`;
          }
          edit.frame_vlan = vlan;
        }
      } else {
        edit.frame_vlan = null;
      }
      if (!flexray) {
        edit.frame_pdu = framePduId === "" ? null : Number(framePduId);
        edit.pdu_start_position = num(pduStart, "PDU 起始位置");
        edit.pdu_byte_order = pduByteOrder;
      }
      edit.senders = frameSenders;
      if (!flexray && framePduId !== "") {
        edit.receivers = receivers;
      }
    } else if (kind === "Network") {
      if (clusterMode === "baud") {
        const rate = num(baud, "比特率");
        if (rate != null) {
          if (rate <= 0) problem = "比特率必须大于零。";
          else edit.cluster = `${clusterPrefix}, ${Math.trunc(rate)} bit/s`;
        }
      } else if (clusterMode === "none") {
        edit.cluster = medium.trim() || "CAN";
      } else {
        edit.cluster = rawCluster;
        if (rawCluster.trim() === "") problem = "高级模式下簇文本不能为空。";
      }
      edit.medium = ethernetMedium
        ? "Ethernet"
        : flexrayMedium
          ? "FlexRay"
          : "CAN";
      if (flexrayMedium) {
        edit.flexray_cluster = {
          bit_rate: Number(baud),
          cycle_length_us: Number(frCycleUs),
          static_slot_count: Number(frStaticSlots),
          static_slot_length_us: Number(frStaticSlotUs),
          mini_slot_count: Number(frMiniSlots),
          mini_slot_length_us: Number(frMiniSlotUs),
          symbol_window_us: Number(frSymbolWindowUs),
          nit_us: Number(frNitUs),
          payload_length_static: Number(frPayloadWords),
          channels: frChannels,
          coldstart_attempts: Number(frColdstart),
          cycle_count_max: Number(frCycleMax),
        };
        edit.cluster = `FlexRay, ${baud} bit/s`;
        edit.can_fd = false;
        edit.data_rate = null;
        edit.vlans = [];
        edit.physical_layer = null;
      } else {
        edit.can_fd = !ethernetMedium && canFd;
        edit.data_rate = !ethernetMedium && canFd ? Number(dataRate) : null;
      }
      if (ethernetMedium) {
        const ids: number[] = [];
        for (const part of vlanIds.split(",")) {
          const text = part.trim();
          if (text === "") continue;
          const id = Number(text);
          if (!Number.isInteger(id) || id < 0 || id > 4095) {
            problem = "VLAN ID 必须是 0 到 4095 之间的整数。";
            break;
          }
          if (ids.includes(id)) {
            problem = `VLAN ${id} 重复列出。`;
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
          problem = "CAN FD 网络需要数据段比特率。";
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
            {editKey == null ? "新建" : "编辑"}{label}
          </h2>
          <button type="button" className="link" onClick={onClose}>
            关闭
          </button>
        </div>

        <div className="form-grid">
          <label className="field span-2">
            <span>名称</span>
            <input
              autoFocus
              value={name}
              onInput={(event) => setName((event.currentTarget as HTMLInputElement).value)}
            />
          </label>

          {kind === "Ecu" && (
            <>
              <div className="field span-2">
                <span>网络</span>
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
                  placeholder="选择网络…"
                  empty="矩阵中没有网络。"
                />
              </div>
              {ecuEthernetNetworks.length > 0 && (
                <div className="field span-2">
                  <span>以太网 VLAN</span>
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
                                ? "该网络没有 VLAN，请在网络编辑器中添加。"
                                : "选择该 ECU 耦合端口可使用的 VLAN。"}
                            </span>
                          </div>
                          <Checklist
                            options={item.vlans.map((vlan) => ({
                              id: vlan,
                              label: `VLAN ${vlan}`,
                            }))}
                            selected={config.vlans}
                            onChange={(ids) => updateVlanMembership(item.id, ids)}
                            placeholder="未加入 VLAN"
                            empty="该网络未配置 VLAN。"
                            summary={(selected, options) =>
                              selected.length === 0
                                ? "未加入 VLAN"
                                : selected.length === options.length
                                  ? `全部 ${options.length} 个 VLAN`
                                  : `已选 ${selected.length}/${options.length} 个 VLAN`
                            }
                          />
                          <label className="field vlan-default">
                            <span>默认 VLAN</span>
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
                              <option value="">（无）</option>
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
                    新 VLAN 会加入现有成员。默认 VLAN 写为耦合端口的
                    DEFAULT-VLAN-REF，且必须是成员之一。
                  </span>
                </div>
              )}
              <label className="field span-2">
                <span>以太网 MAC</span>
                <input
                  value={ethernetMac}
                  placeholder="02:00:00:00:00:01"
                  onInput={(event) =>
                    setEthernetMac((event.currentTarget as HTMLInputElement).value)
                  }
                />
                <span className="inline-note">
                  可选；必须是单播 EUI-48 地址。写入 ECU 的以太网通信控制器。
                </span>
              </label>
            </>
          )}

          {kind === "Signal" && (
            <>
              <h3 className="frame-section-title span-2">位置</h3>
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
                  placeholder="选择 PDU…"
                  options={snapshot.comm.pdus
                    .filter(
                      (item) =>
                        item.kind !== "Container" && item.kind !== "Multiplexed",
                    )
                    .map((item) => ({ value: String(item.id), label: item.name }))}
                />
              </label>
              <label className="field">
                <span>字节序</span>
                <select
                  value={byteOrder}
                  onChange={(event) =>
                    setByteOrder(
                      (event.currentTarget as HTMLSelectElement).value as ByteOrder,
                    )
                  }
                >
                  <option value="LeastSignificantFirst">Intel / 小端</option>
                  <option value="MostSignificantFirst">Motorola / 大端</option>
                </select>
              </label>
              <label className="field">
                <span>起始位</span>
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
                <span>长度（位）</span>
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
                <span>初始值（原始）</span>
                <input
                  type="number"
                  step="any"
                  value={initValue}
                  placeholder="（无）"
                  onInput={(event) =>
                    setInitValue((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>更新位</span>
                <input
                  type="number"
                  min="0"
                  value={updateBit}
                  placeholder="（无）"
                  onInput={(event) =>
                    setUpdateBit((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <h3 className="frame-section-title span-2">编码</h3>
              <label className="field span-2">
                <span>基础类型</span>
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
                  <option value="">未声明（按位宽选择）</option>
                  {snapshot.comm.base_types.map((base) => (
                    <option value={base.id} key={base.id}>
                      {base.name} · {base.size} 位 · {base.encoding}
                    </option>
                  ))}
                </select>
                {baseTypeId !== "" && (
                  <span className="inline-note">
                    符号性来自所选基础类型；清除后可编辑“有符号”。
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
                有符号
              </label>
              <div className="field span-2">
                <span>计算方法</span>
                <SearchSelect
                  value={compuMethodId}
                  onChange={setCompuMethodId}
                  placeholder="原始（系数 1，偏移 0）"
                  options={[
                    { value: "", label: "原始（系数 1，偏移 0）" },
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
                        ? "文本表"
                        : chosenMethod.category === "ScaleLinearAndTextTable"
                          ? "线性 + 文本表"
                          : "线性"}
                    </span>
                    <span>系数 {chosenMethod.factor}</span>
                    <span>偏移 {chosenMethod.offset}</span>
                    {chosenUnit && <span>单位 {chosenUnit}</span>}
                    {chosenMethod.values.length > 0 && (
                      <span>{chosenMethod.values.length} 个取值</span>
                    )}
                  </div>
                ) : (
                  <span className="inline-note">
                    原始编码：系数 1，偏移 0，无单位、无文本表。
                  </span>
                )}
                <p className="hint">
                  编码属于所选计算方法。请在“计算方法”页面编辑；信号只引用它。
                </p>
              </div>
              <h3 className="frame-section-title span-2">逻辑信号</h3>
              <label className="field span-2">
                <span>系统信号</span>
                <input
                  list="system-signal-options"
                  value={systemSignal}
                  placeholder="默认使用该 I-Signal 的名称"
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
                  每个 I-Signal 仍只属于一个 PDU。让多个 I-Signal 使用同一系统信号会形成
                  AUTOSAR 扇出：一个逻辑信号，每个 PDU 一个实例。
                </span>
              </label>
              <h3 className="frame-section-title span-2">数据约束</h3>
              <label className="field">
                <span>最小值 [物理]</span>
                <input
                  type="number"
                  step="any"
                  value={min}
                  placeholder="无界"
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
                  开区间
                </span>
              </label>
              <label className="field">
                <span>最大值 [物理]</span>
                <input
                  type="number"
                  step="any"
                  value={max}
                  placeholder="无界"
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
                  开区间
                </span>
              </label>
              <p className="hint span-2">
                矩阵未给出物理范围时两者都留空；-INF 或 INF 时留空一侧。开区间不包含边界值。
                给出的范围写入类型的 DATA-CONSTR，而不是计算方法。
              </p>
              <h3 className="frame-section-title span-2">关系</h3>
              {signalGroup ? (
                <div className="field span-2">
                  <span>发送方（继承）</span>
                  <div className="sender-inherited">
                    继承自信号组 <strong>{signalGroup.name}</strong>
                    {inheritedGroupSenders.length > 0
                      ? `：${inheritedGroupSenders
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
                  <span>发送方</span>
                  <Checklist
                    options={snapshot.comm.ecus
                      .filter((ecu) => signalPduSenders.includes(ecu.id))
                      .map((ecu) => ({ id: ecu.id, label: ecu.name }))}
                    selected={signalSenders}
                    onChange={setSignalSenders}
                    placeholder="选择 ECU…"
                    empty="请先在信号所属的 PDU 上选择发送方。"
                  />
                </div>
              )}
              <div className="field span-2">
                <span>接收方</span>
                <div className="sender-inherited">
                  {pduForSignal && pduForSignal.receivers.length > 0
                    ? pduForSignal.receivers
                        .map(
                          (id) =>
                            snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ??
                            `ECU ${id}`,
                        )
                        .join(", ")
                    : "该 PDU 没有接收方。"}
                </div>
                <span className="inline-note">
                  信号是 ISignal，其接收方来自所属 PDU。请在 PDU 页面编辑。
                </span>
              </div>
            </>
          )}

          {kind === "Pdu" && (
            <>
              <div className="frame-columns span-2">
                <div className="frame-column">
                  <label className="field">
                    <span>长度（字节）</span>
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
                      <span>类型</span>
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
                          信号 PDU
                        </option>
                        <option
                          value="Container"
                          disabled={(pdu?.signals.length ?? 0) > 0}
                        >
                          容器 PDU
                        </option>
                        <option
                          value="Multiplexed"
                          disabled={
                            (pdu?.signals.length ?? 0) > 0 || contained.length > 0
                          }
                        >
                          多路复用 PDU
                        </option>
                        <option
                          value="Secured"
                          disabled={
                            (pdu?.signals.length ?? 0) > 0 ||
                            contained.length > 0 ||
                            multiplexedParts.length > 0
                          }
                        >
                          安全 PDU
                        </option>
                      </select>
                    </label>
                  )}
                  {pdu?.kind === "Secured" && (
                    <div className="field">
                      <span>类型</span>
                      <div className="sender-inherited">安全 PDU</div>
                    </div>
                  )}
                  {pdu?.secured_parent != null && (
                    <div className="field span-2">
                      <span>所属安全 PDU</span>
                      <div className="sender-inherited">
                        {snapshot.comm.pdus.find(
                          (item) => item.id === pdu.secured_parent,
                        )?.name ?? `PDU ${pdu.secured_parent}`}
                      </div>
                    </div>
                  )}
                  {pdu?.container != null && (
                    <div className="field span-2">
                      <span>包含于</span>
                      <div className="sender-inherited">
                        {snapshot.comm.pdus.find((item) => item.id === pdu.container)
                          ?.name ?? `PDU ${pdu.container}`}
                      </div>
                    </div>
                  )}
                  {pdu?.multiplexed_parent != null && (
                    <div className="field span-2">
                      <span>所属多路复用 PDU</span>
                      <div className="sender-inherited">
                        {snapshot.comm.pdus.find(
                          (item) => item.id === pdu.multiplexed_parent,
                        )?.name ?? `PDU ${pdu.multiplexed_parent}`}
                      </div>
                    </div>
                  )}
                  {pdu?.container == null && pdu?.multiplexed_parent == null && (
                  <label className="field">
                    <span>帧</span>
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
                      placeholder="选择帧…"
                      options={[
                        { value: "", label: "（无）" },
                        ...snapshot.comm.frames
                          .filter((item) => pduKind !== "Container" || item.can_fd)
                          .map((item) => ({ value: String(item.id), label: item.name })),
                      ]}
                    />
                    {pduKind === "Container" && (
                      <span className="inline-note">
                        ContainerIPdu 需要 CAN FD 帧。
                      </span>
                    )}
                    {securedOwner != null && (
                      <span className="inline-note">
                        {securedOwnerCrypto
                          ? `${securedOwner.name} 单独发送认证码，因此该负载需要独立的帧。`
                          : `该负载在 ${securedOwner.name} 内部传输，不能有独立的帧。`}
                      </span>
                    )}
                  </label>
                  )}
                  {pduKind === "Container" && pdu?.container == null && (
                    <>
                      <label className="field">
                        <span>头类型</span>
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
                          <option value="Short">短头</option>
                          <option value="Long">长头</option>
                          <option value="None">无头</option>
                        </select>
                      </label>
                      <div className="field span-2">
                        <span>包含的 PDU</span>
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
                          placeholder="添加信号 PDU…"
                          empty="没有可用的未映射帧的信号 PDU。"
                        />
                        <span className="inline-note">
                          包含的 PDU 必须是不映射到帧的信号 PDU。请先把帧设为（无）再创建。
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
                                  ? "容器内字节偏移"
                                  : "头 ID"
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
                              title="从容器中移除"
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
                        <span>选择器起始位置（位）</span>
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
                        <span>选择器长度（位）</span>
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
                        <span>选择器字节序</span>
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
                        <span>选择器信号</span>
                        <SearchSelect
                          value={selectorSignal}
                          onChange={setSelectorSignal}
                          placeholder="选择选择器信号…"
                          options={[
                            { value: "", label: "（无）" },
                            ...selectorCandidates.map((signal) => ({
                              value: String(signal.id),
                              label: signal.name,
                            })),
                          ]}
                        />
                      </label>
                      <div className="field span-2">
                        <span>部件</span>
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
                          placeholder="添加信号 PDU…"
                          empty="没有可用的未映射帧的信号 PDU。"
                        />
                        <span className="inline-note">
                          每个部件是一个 I-SIGNAL-I-PDU。填写数字编码即为动态部件；清空编码则为静态部件。
                          选择器信号必须占据动态部件中的选择器位。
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
                              placeholder="静态"
                              title="选择器编码；留空表示静态部件"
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
                            <label className="check" title="初始动态部件">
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
                              初始
                            </label>
                            <button
                              type="button"
                              title="从多路复用 PDU 中移除"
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
                        <span>负载 PDU</span>
                        <SearchSelect
                          value={securedPayload}
                          onChange={setSecuredPayload}
                          placeholder="选择被保护的 PDU…"
                          options={[
                            { value: "", label: "（无）" },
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
                          负载承载应用信号。安全 PDU 不能保护另一个安全 PDU。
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
                        认证码单独成报文
                      </label>
                      <label className="field">
                        <span>安全头</span>
                        <select
                          value={securedHeader}
                          onChange={(event) =>
                            setSecuredHeader(
                              (event.currentTarget as HTMLSelectElement)
                                .value as SecuredPduHeader,
                            )
                          }
                        >
                          <option value="NoHeader">无头</option>
                          <option value="Header08">8 位头</option>
                          <option value="Header16">16 位头</option>
                          <option value="Header32">32 位头</option>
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
                        动态运行时长度
                      </label>
                      <label className="field">
                        <span>数据 ID</span>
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
                        <span>新鲜度值 ID</span>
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
                        <span>安全通信</span>
                        <div className="mapping-summary">
                          <span>认证属性</span>
                          <strong>{secureAuthentication?.name ?? "—"}</strong>
                          <span>新鲜度属性</span>
                          <strong>{secureFreshness?.name ?? "—"}</strong>
                          <span>负载</span>
                          <strong>
                            {securedPayloadPdu
                              ? `${securedPayloadPdu.name} · ${securedPayloadPdu.length} B`
                              : "—"}
                          </strong>
                        </div>
                        <span className="inline-note">
                          {securedCrypto
                            ? "负载必须映射到独立的帧；安全 PDU 在单独的报文中承载认证码。"
                            : "负载不能有独立的帧；它在安全 PDU 内部传输。"}
                        </span>
                      </div>
                    </>
                  )}
                </div>
                <div className="frame-column frame-relations">
                  {pdu?.kind === "Secured" ? (
                    <>
                      <div className="field">
                        <span>发送方</span>
                        <div className="sender-inherited">
                          {ecuNames(securedDirectionSenders)}
                        </div>
                      </div>
                      <div className="field">
                        <span>接收方</span>
                        <div className="sender-inherited">
                          {ecuNames(securedDirectionReceivers)}
                        </div>
                      </div>
                      <span className="inline-note">
                        安全 PDU 的方向来自负载 PDU 和帧。请在负载或帧上编辑。
                      </span>
                    </>
                  ) : (
                    <>
                  <div className="field sender-field">
                    <span>发送方</span>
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
                      placeholder="选择 ECU…"
                      empty="请先在父帧上选择发送方。"
                    />
                  </div>
                  <div className="field span-2 sender-relations">
                    <span>发送方/接收方关系</span>
                    <div className="relation-grid">
                      <div className="relation-list">
                        <span className="relation-label">ECU</span>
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
                          title="添加接收方"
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
                          title="移除接收方"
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
                        <span className="relation-label">接收方</span>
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
              <h3 className="frame-section-title">位置</h3>
              <label className="field">
                <span>网络</span>
                <select
                  value={networkId}
                  onChange={(event) => {
                    const value = (event.currentTarget as HTMLSelectElement).value;
                    setNetworkId(value);
                    const next = snapshot.comm.networks.find(
                      (item) => item.id === idOf(value),
                    );
                    if (next?.medium.toLowerCase() === "flexray") {
                      setFrameCanFd(false);
                      setLength(
                        String(
                          (next.flexray?.payload_length_static ?? 32) * 2,
                        ),
                      );
                      setFrChannel(
                        next.flexray?.channels ?? "Ab",
                      );
                    } else if (
                      next?.medium.toLowerCase() !== "ethernet" &&
                      !next?.can_fd
                    ) {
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
              {!ethernetNetwork && !flexrayNetwork && selectedNetwork?.can_fd && (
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
                  CAN FD 帧
                </label>
              )}
              {!ethernetNetwork && !flexrayNetwork && (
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
              {!ethernetNetwork && !flexrayNetwork && (
                <label className="field">
                  <span>寻址方式</span>
                  <select
                    value={extended}
                    onChange={(event) =>
                      setExtended((event.currentTarget as HTMLSelectElement).value)
                    }
                  >
                    <option value="STANDARD">标准（11 位）</option>
                    <option value="EXTENDED">扩展（29 位）</option>
                  </select>
                </label>
              )}
              <label className="field">
                <span>长度（字节）</span>
                <input
                  type="number"
                  min="1"
                  max={
                    ethernetNetwork
                      ? 9000
                      : flexrayNetwork
                        ? 254
                        : frameCanFd
                          ? 64
                          : 8
                  }
                  value={length}
                  onInput={(event) =>
                    setLength((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              {!flexrayNetwork && (
                <label className="field">
                  <span>周期（ms）</span>
                  <input
                    type="number"
                    min="1"
                    value={cycle}
                    placeholder="（无）"
                    onInput={(event) =>
                      setCycle((event.currentTarget as HTMLInputElement).value)
                    }
                  />
                </label>
              )}
              {flexrayNetwork && (
                <>
                  <label className="field">
                    <span>Slot ID</span>
                    <input
                      type="number"
                      min="1"
                      max="2047"
                      value={frSlotId}
                      onInput={(event) =>
                        setFrSlotId(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>基础周期</span>
                    <input
                      type="number"
                      min="0"
                      max="63"
                      value={frBaseCycle}
                      onInput={(event) =>
                        setFrBaseCycle(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>周期重复</span>
                    <select
                      value={frRepetition}
                      onChange={(event) =>
                        setFrRepetition(
                          (event.currentTarget as HTMLSelectElement).value,
                        )
                      }
                    >
                      {[1, 2, 4, 8, 16, 32, 64].map((value) => (
                        <option value={value} key={value}>
                          {value}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="field">
                    <span>通道</span>
                    <select
                      value={frChannel}
                      onChange={(event) =>
                        setFrChannel(
                          (event.currentTarget as HTMLSelectElement)
                            .value as FlexRayChannels,
                        )
                      }
                    >
                      {FLEXRAY_CHANNELS.map((channel) => (
                        <option value={channel.value} key={channel.value}>
                          {channel.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="field">
                    <span>Message ID</span>
                    <input
                      value={frMessageId}
                      placeholder="（动态段可选）"
                      onInput={(event) =>
                        setFrMessageId(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="check span-2">
                    <input
                      type="checkbox"
                      checked={frPreamble}
                      onChange={(event) =>
                        setFrPreamble(
                          (event.currentTarget as HTMLInputElement).checked,
                        )
                      }
                    />
                    Payload preamble
                  </label>
                </>
              )}
              {ethernetNetwork && (
                <label className="field">
                  <span>VLAN</span>
                  <select
                    value={frameVlanId}
                    onChange={(event) =>
                      setFrameVlanId(event.currentTarget.value)
                    }
                  >
                    <option value="">不打标签</option>
                    {selectedNetwork?.vlans.map((vlan) => (
                      <option value={vlan} key={vlan}>
                        {vlan}
                      </option>
                    ))}
                  </select>
                  {selectedNetwork && selectedNetwork.vlans.length === 0 && (
                    <span className="inline-note">
                      请先在网络上配置 VLAN ID。
                    </span>
                  )}
                </label>
              )}
              {ethernetNetwork && (
                <div className="field span-2">
                  <span className="inline-note">
                    本工具中以太网帧只承载一个 PDU，且没有 CAN ID。AUTOSAR 未在
                    ETHERNET-FRAME 上定义帧类型；目的 MAC 和套接字属于连接器，VLAN
                    决定帧的物理通道。
                  </span>
                </div>
              )}
              <h3 className="frame-section-title">内容</h3>
              {flexrayNetwork && (
                <div className="field span-2">
                  <span>PDU/帧映射</span>
                  <div className="panel-head">
                    <span className="inline-note">
                      FlexRay 帧可承载多个信号 PDU；起始位置按字节对齐。
                    </span>
                    <button type="button" className="link" onClick={addFramePdu}>
                      + 添加 PDU
                    </button>
                  </div>
                  {framePdus.length === 0 ? (
                    <span className="inline-note">尚未映射 PDU。</span>
                  ) : (
                    <div className="table-wrap compact">
                      <table>
                        <thead>
                          <tr>
                            <th>PDU</th>
                            <th>起始位</th>
                            <th>字节序</th>
                            <th />
                          </tr>
                        </thead>
                        <tbody>
                          {framePdus.map((mapping, index) => (
                            <tr key={`${mapping.pdu}-${index}`}>
                              <td>
                                <SearchSelect
                                  value={String(mapping.pdu)}
                                  onChange={(value) =>
                                    updateFramePdu(index, {
                                      pdu: Number(value),
                                    })
                                  }
                                  placeholder="选择 PDU…"
                                  options={snapshot.comm.pdus
                                    .filter((item) => item.kind === "Signal")
                                    .map((item) => ({
                                      value: String(item.id),
                                      label: item.name,
                                    }))}
                                />
                              </td>
                              <td>
                                <input
                                  type="number"
                                  min="0"
                                  step="8"
                                  value={mapping.start_position}
                                  onInput={(event) =>
                                    updateFramePdu(index, {
                                      start_position: Number(
                                        (event.currentTarget as HTMLInputElement)
                                          .value,
                                      ),
                                    })
                                  }
                                />
                              </td>
                              <td>
                                <select
                                  value={mapping.byte_order}
                                  onChange={(event) =>
                                    updateFramePdu(index, {
                                      byte_order: (event.currentTarget as HTMLSelectElement)
                                        .value as ByteOrder,
                                    })
                                  }
                                >
                                  <option value="LeastSignificantFirst">
                                    Intel / 小端
                                  </option>
                                  <option value="MostSignificantFirst">
                                    Motorola / 大端
                                  </option>
                                </select>
                              </td>
                              <td>
                                <button
                                  type="button"
                                  className="link"
                                  onClick={() => removeFramePdu(index)}
                                >
                                  移除
                                </button>
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                </div>
              )}
              {!flexrayNetwork && (
                <>
              <div className="field span-2">
                <span>PDU/帧映射</span>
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
                  placeholder="选择 PDU…"
                  options={[
                    { value: "", label: "（无 PDU）" },
                    ...snapshot.comm.pdus
                      .filter(
                        (item) =>
                          item.container == null && item.multiplexed_parent == null,
                      )
                      .map((item) => ({
                        value: String(item.id),
                        label: `${item.name}${
                          item.kind === "Container"
                            ? "（容器）"
                            : item.kind === "Multiplexed"
                              ? "（多路复用）"
                              : ""
                        }`,
                      })),
                  ]}
                />
                {selectedPdu ? (
                  <div className="mapping-summary">
                    <strong>{selectedPdu.name}</strong>
                    <span>{selectedPdu.length} 字节</span>
                    <span>
                      {selectedPduSenders.length === 0
                        ? "无发送方"
                        : selectedPduSenders
                            .map(
                              (id) =>
                                snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ??
                                "发送方缺失",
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
                          )} 个信号`
                        : `${selectedPdu.signals.length} 个信号`}
                    </span>
                  </div>
                ) : (
                  <span className="inline-note">
                    一个 CAN 帧承载一个 PDU。在 CAN FD 上，ContainerIPdu 可在该帧中汇集
                    多个信号 PDU。
                  </span>
                )}
              </div>
              {framePduId !== "" && (
                <>
                  <label className="field">
                    <span>PDU 起始位置（位）</span>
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
                    <span>PDU 字节序</span>
                    <select
                      value={pduByteOrder}
                      onChange={(event) =>
                        setPduByteOrder(
                          (event.currentTarget as HTMLSelectElement).value as ByteOrder,
                        )
                      }
                    >
                      <option value="LeastSignificantFirst">
                        Intel / 小端
                      </option>
                      <option value="MostSignificantFirst">
                        Motorola / 大端
                      </option>
                    </select>
                  </label>
                  <p className="hint span-2">
                    PDU-TO-FRAME-MAPPING 把 PDU 放在按字节对齐的位位置上，并声明其打包
                    字节序。
                  </p>
                </>
              )}
                </>
              )}
              </div>
              <div className="frame-column frame-relations">
                <h3 className="frame-section-title">发送方/接收方</h3>
              <div className="field sender-field">
                <span>帧发送方</span>
                <Checklist
                  options={snapshot.comm.ecus.map((ecu) => ({ id: ecu.id, label: ecu.name }))}
                  selected={frameSenders}
                  onChange={(ids) => {
                    setFrameSenders(ids);
                    setReceivers((current) => current.filter((id) => !ids.includes(id)));
                  }}
                  placeholder="选择 ECU…"
                  empty="请先向矩阵添加 ECU。"
                />
              </div>
              {framePduId !== "" && (
                <>
                  <div className="field span-2 sender-relations">
                    <span>发送方/接收方关系</span>
                    <div className="relation-grid">
                      <div className="relation-list">
                        <span className="relation-label">ECU</span>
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
                          title="添加接收方"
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
                          title="移除接收方"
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
                        <span className="relation-label">接收方</span>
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
                  在左侧选择一个 PDU 以编辑其发送方和接收方。
                </p>
              )}
              </div>
              </div>
            </>
          )}

          {kind === "Network" && (
            <>
              <label className="field span-2">
                <span>介质</span>
                <select
                  value={medium}
                  onChange={(event) => {
                    const next = (event.currentTarget as HTMLSelectElement).value;
                    setMedium(next);
                    const ethernet = next.trim().toLowerCase() === "ethernet";
                    const flexray = next.trim().toLowerCase() === "flexray";
                    setCanFd(false);
                    const nextRates = ethernet
                      ? ETHERNET_RATES
                      : flexray
                        ? FLEXRAY_RATES
                        : CAN_RATES;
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
                <span>{ethernetMedium ? "链路速率" : "标称比特率"}</span>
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
                  <option value="none">未指定</option>
                  {rates.map((rate) => (
                    <option value={rate} key={rate}>
                      {formatBitRate(rate)}
                    </option>
                  ))}
                  <option value="custom-rate">自定义比特率…</option>
                  <option value="raw">高级：原始簇文本</option>
                </select>
              </label>
              {clusterMode === "baud" && !rates.includes(Number(baud)) && (
                <label className="field span-2">
                  <span>自定义比特率（bit/s）</span>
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
                  <span>原始簇文本</span>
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
                  <span>物理层</span>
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
                    <option value="">按链路速率自动</option>
                    {ETHERNET_PHYSICAL_LAYERS.map((layer) => (
                      <option value={layer.value} key={layer.value}>
                        {layer.label}
                      </option>
                    ))}
                  </select>
                  <span className="inline-note">
                    写为 CouplingPort.physicalLayerType；它决定每个以太网 ECU 的链路速率。
                  </span>
                </label>
              )}
              {ethernetMedium && (
                <label className="field span-2">
                  <span>VLAN ID</span>
                  <input
                    value={vlanIds}
                    placeholder="100, 200（留空为不打标签）"
                    onInput={(event) =>
                      setVlanIds((event.currentTarget as HTMLInputElement).value)
                    }
                  />
                  <span className="inline-note">
                    以逗号分隔的 IEEE 802.1Q VLAN 标识；每个配置的 VLAN 写为独立的以太网
                    物理通道。成员关系和默认 VLAN 在 ECU 编辑器中按 ECU 选择；新 VLAN
                    会加入现有成员。留空表示不打标签的通道。
                  </span>
                </label>
              )}
              {flexrayMedium && (
                <>
                  <label className="field">
                    <span>Cycle（µs）</span>
                    <input
                      type="number"
                      min="1000"
                      max="16000"
                      value={frCycleUs}
                      onInput={(event) =>
                        setFrCycleUs(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>静态槽数</span>
                    <input
                      type="number"
                      min="1"
                      max="1023"
                      value={frStaticSlots}
                      onInput={(event) =>
                        setFrStaticSlots(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>静态槽长（µs）</span>
                    <input
                      type="number"
                      min="1"
                      value={frStaticSlotUs}
                      onInput={(event) =>
                        setFrStaticSlotUs(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>静态 payload（word）</span>
                    <input
                      type="number"
                      min="1"
                      max="127"
                      value={frPayloadWords}
                      onInput={(event) =>
                        setFrPayloadWords(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>Mini slot 数</span>
                    <input
                      type="number"
                      min="0"
                      max="7986"
                      value={frMiniSlots}
                      onInput={(event) =>
                        setFrMiniSlots(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>Mini slot 长（µs）</span>
                    <input
                      type="number"
                      min="0"
                      value={frMiniSlotUs}
                      onInput={(event) =>
                        setFrMiniSlotUs(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>Symbol window（µs）</span>
                    <input
                      type="number"
                      min="0"
                      value={frSymbolWindowUs}
                      onInput={(event) =>
                        setFrSymbolWindowUs(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>NIT（µs）</span>
                    <input
                      type="number"
                      min="0"
                      value={frNitUs}
                      onInput={(event) =>
                        setFrNitUs(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>通道</span>
                    <select
                      value={frChannels}
                      onChange={(event) =>
                        setFrChannels(
                          (event.currentTarget as HTMLSelectElement)
                            .value as FlexRayChannels,
                        )
                      }
                    >
                      {FLEXRAY_CHANNELS.map((channel) => (
                        <option value={channel.value} key={channel.value}>
                          {channel.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="field">
                    <span>Coldstart attempts</span>
                    <input
                      type="number"
                      min="0"
                      max="31"
                      value={frColdstart}
                      onInput={(event) =>
                        setFrColdstart(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                  <label className="field">
                    <span>Cycle counter max</span>
                    <input
                      type="number"
                      min="0"
                      max="63"
                      value={frCycleMax}
                      onInput={(event) =>
                        setFrCycleMax(
                          (event.currentTarget as HTMLInputElement).value,
                        )
                      }
                    />
                  </label>
                </>
              )}
              {!ethernetMedium && !flexrayMedium && (
                <label className="check span-2">
                  <input
                    type="checkbox"
                    checked={canFd}
                    onChange={(event) =>
                      setCanFd((event.currentTarget as HTMLInputElement).checked)
                    }
                  />
                  支持 CAN FD
                </label>
              )}
              {!ethernetMedium && !flexrayMedium && canFd && (
                <label className="field span-2">
                  <span>CAN FD 数据段比特率</span>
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
                <span>比特率</span>
                <div className="preview-line">{clusterReadable || "—"}</div>
                <span className="inline-note">
                  {ethernetMedium
                    ? "写入器期望格式为 Ethernet, <link speed> bit/s。"
                    : canFd
                      ? "CAN FD 保留标称比特率，并增加独立的数据段比特率。"
                      : "写入器期望格式为 CAN, <nominal bit rate> bit/s。"}
                </span>
              </div>
              <div className="field span-2">
                <span>ECU</span>
                <Checklist
                  options={snapshot.comm.ecus.map((ecu) => ({
                    id: ecu.id,
                    label: ecu.name,
                  }))}
                  selected={networkEcus}
                  onChange={setNetworkEcus}
                  placeholder="选择 ECU…"
                  empty="矩阵中没有 ECU。"
                  summary={(selected, options) =>
                    selected.length === 0
                      ? "未选择 ECU"
                      : selected.length === options.length
                        ? `全部 ${options.length} 个 ECU`
                        : `已选 ${selected.length}/${options.length} 个 ECU`
                  }
                />
              </div>
            </>
          )}

          {kind === "SignalGroup" && (
            <>
              <div className="field span-2">
                <span>成员</span>
                <Checklist
                  options={snapshot.comm.signals.map((item) => ({
                    id: item.id,
                    label: item.name,
                  }))}
                  selected={members}
                  onChange={setMembers}
                  placeholder="选择信号…"
                  empty="矩阵中没有信号。"
                  summary={(selected, options) =>
                    selected.length === 0
                      ? "选择信号…"
                      : `已选 ${selected.length}/${options.length} 个信号`
                  }
                />
              </div>
              <div className="field span-2">
                <span>发送方</span>
                <Checklist
                  options={snapshot.comm.ecus
                    .filter((ecu) => groupAllowedSenderIds.has(ecu.id))
                    .map((ecu) => ({ id: ecu.id, label: ecu.name }))}
                  selected={groupSenders}
                  onChange={setGroupSenders}
                  placeholder="选择 ECU…"
                  empty="请先选择其 PDU 已有发送方的成员。"
                />
              </div>
            </>
          )}
        </div>

        {error && <div className="form-error">{error}</div>}

        <div className="modal-actions">
          <button type="button" onClick={onClose}>
            取消
          </button>
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "保存中…" : editKey == null ? `新建${label}` : "保存修改"}
          </button>
        </div>
      </form>
    </div>
  );
}
