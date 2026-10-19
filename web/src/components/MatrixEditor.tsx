import { useEffect, useRef, useState } from "preact/hooks";
import type { ByteOrder, Ecu, Key, Kind, MatrixEdit, Snapshot } from "../types";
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
const ETHERNET_RATES = [100000000, 1000000000];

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

function SenderChecks({
  options,
  selected,
  disabled,
  onChange,
  empty,
}: {
  options: Ecu[];
  selected: number[];
  disabled?: boolean;
  onChange: (ids: number[]) => void;
  empty: string;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (event: MouseEvent) => {
      if (root.current && !root.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [open]);

  if (options.length === 0) return <span className="inline-note">{empty}</span>;
  const selectedNames = options
    .filter((ecu) => selected.includes(ecu.id))
    .map((ecu) => ecu.name);

  return (
    <div className="sender-multiselect" ref={root}>
      <button
        type="button"
        className="sender-select"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen((current) => !current)}
      >
        <span className={selectedNames.length === 0 ? "placeholder" : ""}>
          {selectedNames.length === 0 ? "Select ECUs…" : selectedNames.join(", ")}
        </span>
        <span className="sender-caret">▾</span>
      </button>
      {open && (
        <div className="sender-menu" role="listbox" aria-multiselectable="true">
          {options.map((ecu) => (
            <label className="sender-option" key={ecu.id}>
              <input
                type="checkbox"
                checked={selected.includes(ecu.id)}
                onChange={(event) => {
                  const checked = (event.currentTarget as HTMLInputElement).checked;
                  onChange(
                    checked
                      ? [...selected, ecu.id]
                      : selected.filter((id) => id !== ecu.id),
                  );
                }}
              />
              {ecu.name}
            </label>
          ))}
        </div>
      )}
    </div>
  );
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
  const [length, setLength] = useState(
    String(signal?.length ?? pdu?.length ?? frame?.length ?? 8),
  );
  const [signed, setSigned] = useState(signal?.signed ?? false);
  const [byteOrder, setByteOrder] = useState<ByteOrder>(
    signal?.byte_order ?? "LeastSignificantFirst",
  );
  const [factor, setFactor] = useState(String(signal?.factor ?? 1));
  const [offset, setOffset] = useState(String(signal?.offset ?? 0));
  const [min, setMin] = useState(String(signal?.min ?? 0));
  const [max, setMax] = useState(String(signal?.max ?? 0));
  const [unit, setUnit] = useState(signal?.unit ?? "");
  const [valueRows, setValueRows] = useState<{ value: string; label: string }[]>(
    signal?.values.map(([value, label]) => ({
      value: String(value),
      label,
    })) ?? [],
  );
  const [encodingTab, setEncodingTab] = useState<"linear" | "table" | "scale" | "units">(
    signal?.values.length ? "table" : "linear",
  );
  const [compuMethodId, setCompuMethodId] = useState(
    signal?.compu_method != null ? String(signal.compu_method) : "",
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
  const [framePduId, setFramePduId] = useState(
    frame?.pdu != null && frame.pdu !== NO_ECU ? String(frame.pdu) : "",
  );
  const [cycle, setCycle] = useState(frame?.cycle_ms?.toString() ?? "");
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
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const label = LABELS[kind] ?? kind;
  const selectedNetwork = snapshot.comm.networks.find(
    (item) => item.id === Number(networkId),
  );
  const ethernetNetwork = selectedNetwork?.medium.toLowerCase() === "ethernet";
  const selectedPdu = snapshot.comm.pdus.find((item) => item.id === Number(framePduId));
  const chosenMethod = snapshot.comm.compu_methods.find(
    (item) => item.id === Number(compuMethodId),
  );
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
  const pduForSignal = snapshot.comm.pdus.find((item) => item.id === Number(pduId));
  const signalPduSenders = pduForSignal
    ? sendersOf(pduForSignal.senders, pduForSignal.sender)
    : [];
  const pduParentFrame = snapshot.comm.frames.find(
    (item) => item.id === Number(frameId),
  );
  const pduSenderOptions =
    pduParentFrame && pduParentFrame.senders.length > 0
      ? pduParentFrame.senders
      : pdu
        ? sendersOf(pdu.senders, pdu.sender)
        : [];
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
      edit.factor = num(factor, "Factor");
      edit.offset = num(offset, "Offset");
      edit.min = num(min, "Minimum");
      edit.max = num(max, "Maximum");
      edit.signed = signed;
      edit.byte_order = byteOrder;
      edit.unit = unit.trim() === "" ? null : unit.trim();
      const table: [number, string][] = [];
      const seenValues = new Set<number>();
      for (const row of valueRows) {
        const value = Number(row.value);
        const label = row.label.trim();
        if (row.label.trim() === "" && row.value.trim() === "") continue;
        if (row.value.trim() === "") {
          problem = "Every enumeration row needs a value.";
          break;
        }
        if (!Number.isInteger(value)) {
          problem = "Every enumeration value must be an integer.";
          break;
        }
        if (label === "") {
          problem = `Enumeration value ${row.value} needs a label.`;
          break;
        }
        if (seenValues.has(value)) {
          problem = `Enumeration value ${value} is used more than once.`;
          break;
        }
        seenValues.add(value);
        table.push([value, label]);
      }
      edit.values = table;
      edit.compu_method = compuMethodId === "" ? null : Number(compuMethodId);
      if (!signalGroup) edit.senders = signalSenders;
    } else if (kind === "Pdu") {
      edit.length = num(length, "Length");
      edit.senders = pduSenders;
      edit.receivers = receivers;
      edit.frame = frameId === "" ? null : Number(frameId);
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
      }
      edit.frame_pdu = framePduId === "" ? null : Number(framePduId);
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
      if (!ethernetMedium && canFd) {
        const rate = Number(dataRate);
        if (!Number.isFinite(rate) || rate <= 0) {
          problem = "A CAN FD network needs a data-phase bit rate.";
        }
      }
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

  const addValue = () => {
    const used = new Set(valueRows.map((row) => Number(row.value)).filter(Number.isInteger));
    let next = 0;
    while (used.has(next)) next += 1;
    setValueRows((rows) => [...rows, { value: String(next), label: "" }]);
  };

  const chooseCompuMethod = (value: string) => {
    setCompuMethodId(value);
    const method = snapshot.comm.compu_methods.find((item) => item.id === Number(value));
    if (!method) return;
    setFactor(String(method.factor));
    setOffset(String(method.offset));
    setValueRows(method.values.map(([code, label]) => ({ value: String(code), label })));
    setEncodingTab(method.values.length > 0 ? "table" : "linear");
    const unit = snapshot.comm.units.find((item) => item.id === method.unit);
    setUnit(unit?.display_name ?? "");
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

          {kind === "Signal" && (
            <>
              <label className="field">
                <span>PDU</span>
                <select
                  value={pduId}
                  onChange={(event) => {
                    const value = (event.currentTarget as HTMLSelectElement).value;
                    setPduId(value);
                    const nextPdu = snapshot.comm.pdus.find(
                      (item) => item.id === Number(value),
                    );
                    const allowed = nextPdu
                      ? sendersOf(nextPdu.senders, nextPdu.sender)
                      : [];
                    setSignalSenders((current) =>
                      current.filter((id) => allowed.includes(id)),
                    );
                  }}
                >
                  {snapshot.comm.pdus.map((item) => (
                    <option value={item.id} key={item.id}>
                      {item.name}
                    </option>
                  ))}
                </select>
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
              <label className="check">
                <input
                  type="checkbox"
                  checked={signed}
                  onChange={(event) =>
                    setSigned((event.currentTarget as HTMLInputElement).checked)
                  }
                />
                Signed
              </label>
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
                  <SenderChecks
                    options={snapshot.comm.ecus.filter((ecu) =>
                      signalPduSenders.includes(ecu.id),
                    )}
                    selected={signalSenders}
                    onChange={setSignalSenders}
                    empty="Select senders on the signal's PDU first."
                  />
                </div>
              )}
              <div className="field span-2 computation">
                <div className="computation-head">
                  <div className="computation-method">
                    <span className="relation-label">Computation Method</span>
                    <select
                      value={compuMethodId}
                      onChange={(event) =>
                        chooseCompuMethod((event.currentTarget as HTMLSelectElement).value)
                      }
                    >
                      <option value="">(implicit / new)</option>
                      {snapshot.comm.compu_methods.map((method) => (
                        <option value={method.id} key={method.id}>
                          {method.name}
                        </option>
                      ))}
                    </select>
                  </div>
                  <span className="inline-note">
                    Category:{" "}
                    {chosenMethod?.category === "TextTable"
                      ? "Text Table"
                      : chosenMethod?.category ?? "None"}
                  </span>
                </div>
                <div className="encoding-tabs">
                  {(
                    [
                      ["linear", "Linear"],
                      ["table", "Text Table"],
                      ["scale", "Scale-Linear"],
                      ["units", "Units"],
                    ] as const
                  ).map(([id, title]) => (
                    <button
                      type="button"
                      key={id}
                      className={encodingTab === id ? "tab active" : "tab"}
                      onClick={() => setEncodingTab(id)}
                    >
                      {title}
                    </button>
                  ))}
                </div>
                {encodingTab === "linear" && (
                  <div className="encoding-grid">
                    <label className="field">
                      <span>Minimum [raw]</span>
                      <input
                        type="number"
                        step="any"
                        value={min}
                        onInput={(event) =>
                          setMin((event.currentTarget as HTMLInputElement).value)
                        }
                      />
                    </label>
                    <label className="field">
                      <span>Maximum [raw]</span>
                      <input
                        type="number"
                        step="any"
                        value={max}
                        onInput={(event) =>
                          setMax((event.currentTarget as HTMLInputElement).value)
                        }
                      />
                    </label>
                    <label className="field">
                      <span>Factor</span>
                      <input
                        type="number"
                        step="any"
                        value={factor}
                        onInput={(event) =>
                          setFactor((event.currentTarget as HTMLInputElement).value)
                        }
                      />
                    </label>
                    <label className="field">
                      <span>Offset</span>
                      <input
                        type="number"
                        step="any"
                        value={offset}
                        onInput={(event) =>
                          setOffset((event.currentTarget as HTMLInputElement).value)
                        }
                      />
                    </label>
                    <label className="field">
                      <span>Denominator</span>
                      <input value="1" disabled />
                    </label>
                  </div>
                )}
                {encodingTab === "table" && (
                  <div>
                    <div className="value-rows">
                      {valueRows.map((row, index) => (
                        <div className="value-row" key={index}>
                          <input
                            className="value-code"
                            type="number"
                            step="1"
                            placeholder="0"
                            value={row.value}
                            onInput={(event) => {
                              const value = (event.currentTarget as HTMLInputElement).value;
                              setValueRows((rows) =>
                                rows.map((item, at) =>
                                  at === index ? { ...item, value } : item,
                                ),
                              );
                            }}
                          />
                          <input
                            className="value-label"
                            placeholder="Park, Drive, Fault…"
                            value={row.label}
                            onInput={(event) => {
                              const label = (event.currentTarget as HTMLInputElement).value;
                              setValueRows((rows) =>
                                rows.map((item, at) =>
                                  at === index ? { ...item, label } : item,
                                ),
                              );
                            }}
                          />
                          <button
                            type="button"
                            className="row-button"
                            title="Remove this value"
                            onClick={() =>
                              setValueRows((rows) => rows.filter((_, at) => at !== index))
                            }
                          >
                            ×
                          </button>
                        </div>
                      ))}
                    </div>
                    <div className="value-actions">
                      <button type="button" onClick={addValue}>
                        Add value
                      </button>
                      {valueRows.length > 0 && (
                        <button
                          type="button"
                          className="link"
                          onClick={() => setValueRows([])}
                        >
                          Clear table
                        </button>
                      )}
                    </div>
                    <span className="inline-note">
                      A non-empty table makes this signal a TEXTTABLE enumeration. Values
                      are raw integers; labels are the enumeration names. A TEXTTABLE
                      cannot carry factor/offset, so the export reports RXA-3209 if they
                      are not 1/0.
                    </span>
                  </div>
                )}
                {encodingTab === "scale" && (
                  <span className="inline-note">
                    Scale-linear is represented by the same Factor and Offset fields as
                    Linear; Roxy stores one physical mapping per signal. Edit those values
                    in the Linear tab.
                  </span>
                )}
                {encodingTab === "units" && (
                  <label className="field">
                    <span>Unit</span>
                    <select
                      value={unit}
                      onChange={(event) =>
                        setUnit((event.currentTarget as HTMLSelectElement).value)
                      }
                    >
                      <option value="">(none)</option>
                      {snapshot.comm.units.map((item) => (
                        <option value={item.display_name} key={item.id}>
                          {item.display_name} ({item.short_name})
                        </option>
                      ))}
                      {unit !== "" &&
                        !snapshot.comm.units.some((item) => item.display_name === unit) && (
                          <option value={unit}>{unit}</option>
                        )}
                    </select>
                  </label>
                )}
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
                  <label className="field">
                    <span>Frame</span>
                    <select
                      value={frameId}
                      onChange={(event) => {
                        const value = (event.currentTarget as HTMLSelectElement).value;
                        setFrameId(value);
                        const parent = snapshot.comm.frames.find(
                          (item) => item.id === Number(value),
                        );
                        const allowed = parent?.senders ?? [];
                        setPduSenders((current) =>
                          current.filter((id) => allowed.includes(id)),
                        );
                      }}
                    >
                      <option value="">(none)</option>
                      {snapshot.comm.frames.map((item) => (
                        <option value={item.id} key={item.id}>
                          {item.name}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
                <div className="frame-column frame-relations">
                  <div className="field sender-field">
                    <span>Senders</span>
                    <SenderChecks
                      options={snapshot.comm.ecus.filter((ecu) =>
                        pduSenderOptions.includes(ecu.id),
                      )}
                      selected={pduSenders}
                      onChange={(ids) => {
                        setPduSenders(ids);
                        setReceivers((current) =>
                          current.filter((id) => !ids.includes(id)),
                        );
                      }}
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
                </div>
              </div>
            </>
          )}

          {kind === "Frame" && (
            <>
              <div className="frame-columns span-2">
                <div className="frame-column">
              <label className="field">
                <span>Network</span>
                <select
                  value={networkId}
                  onChange={(event) =>
                    setNetworkId((event.currentTarget as HTMLSelectElement).value)
                  }
                >
                  {snapshot.comm.networks.map((item) => (
                    <option value={item.id} key={item.id}>
                      {item.name}
                    </option>
                  ))}
                </select>
              </label>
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
                  max={ethernetNetwork ? 9000 : selectedNetwork?.can_fd ? 64 : 8}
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
              {!ethernetNetwork && (
                <label className="check span-2">
                  <input
                    type="checkbox"
                    checked={selectedNetwork?.can_fd ?? false}
                    disabled
                  />
                  CAN FD supported by the network
                </label>
              )}
              {ethernetNetwork && (
                <div className="field span-2">
                  <span className="inline-note">
                    Ethernet frames carry one I-SIGNAL-I-PDU and use a frame type
                    (IEEE802.3) instead of a CAN ID. Destination MAC/VLAN are part of
                    the physical channel configuration, not the frame.
                  </span>
                </div>
              )}
              <div className="field span-2">
                <span>PDU / Frame Mapping</span>
                <select
                  value={framePduId}
                  onChange={(event) => {
                    const value = (event.currentTarget as HTMLSelectElement).value;
                    setFramePduId(value);
                    const next = snapshot.comm.pdus.find(
                      (item) => item.id === Number(value),
                    );
                    setReceivers(next?.receivers ?? []);
                    setLeftPick("");
                    setRightPick("");
                  }}
                >
                  <option value="">(no PDU)</option>
                  {snapshot.comm.pdus.map((item) => (
                    <option value={item.id} key={item.id}>
                      {item.name}
                    </option>
                  ))}
                </select>
                {selectedPdu ? (
                  <div className="mapping-summary">
                    <strong>{selectedPdu.name}</strong>
                    <span>{selectedPdu.length} bytes</span>
                    <span>
                      {selectedPdu.sender === NO_ECU
                        ? "no sender"
                        : snapshot.comm.ecus.find((ecu) => ecu.id === selectedPdu.sender)
                            ?.name ?? "sender missing"}
                    </span>
                    <span>{selectedPdu.signals.length} signals</span>
                  </div>
                ) : (
                  <span className="inline-note">
                    Frames carry at most one I-SIGNAL-I-PDU in this model.
                  </span>
                )}
              </div>
              </div>
              <div className="frame-column frame-relations">
                <h3 className="frame-section-title">Sender / Receiver</h3>
              <div className="field sender-field">
                <span>Frame senders</span>
                <SenderChecks
                  options={snapshot.comm.ecus}
                  selected={frameSenders}
                  onChange={(ids) => {
                    setFrameSenders(ids);
                    setReceivers((current) => current.filter((id) => !ids.includes(id)));
                  }}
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
                <div className="preview-line mono">{clusterReadable || "—"}</div>
                <span className="inline-note">
                  {ethernetMedium
                    ? "The writer expects Ethernet, <link speed> bit/s."
                    : canFd
                      ? "CAN FD keeps the nominal bit rate and adds a separate data-phase bit rate."
                      : "The writer expects CAN, <nominal bit rate> bit/s."}
                </span>
              </div>
            </>
          )}

          {kind === "SignalGroup" && (
            <>
              <div className="field span-2">
                <span>Senders</span>
                <SenderChecks
                  options={snapshot.comm.ecus.filter((ecu) =>
                    groupAllowedSenderIds.has(ecu.id),
                  )}
                  selected={groupSenders}
                  onChange={setGroupSenders}
                  empty="Select group members whose PDUs have senders first."
                />
              </div>
              <div className="field span-2">
                <span>Members</span>
                <div className="checks scroll">
                  {snapshot.comm.signals.map((item) => (
                    <label className="check" key={item.id}>
                      <input
                        type="checkbox"
                        checked={members.includes(item.id)}
                        onChange={(event) => {
                          const checked = (event.currentTarget as HTMLInputElement).checked;
                          setMembers((current) =>
                            checked
                              ? [...current, item.id]
                              : current.filter((id) => id !== item.id),
                          );
                        }}
                      />
                      {item.name}
                    </label>
                  ))}
                </div>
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
