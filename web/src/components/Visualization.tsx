import { useMemo, useState } from "preact/hooks";
import type { ByteOrder, Frame, Key, Pdu, Signal, Snapshot } from "../types";

const SIGNAL_COLORS = [
  "#2563eb",
  "#0891b2",
  "#059669",
  "#65a30d",
  "#ca8a04",
  "#ea580c",
  "#dc2626",
  "#be185d",
  "#7c3aed",
  "#4f46e5",
  "#0f766e",
  "#b45309",
];

type BitCell = {
  bit: number;
  start: number;
  signal: Signal | null;
  pdu: Pdu | null;
  color: string;
};

export function Visualization({
  snapshot,
  onSelect,
  initialFrameId = null,
}: {
  snapshot: Snapshot;
  onSelect: (key: Key) => void;
  initialFrameId?: number | null;
}) {
  const [mode, setMode] = useState<"bits" | "schedule">("bits");
  const frames = snapshot.comm.frames;
  const [frameId, setFrameId] = useState<number | null>(
    initialFrameId ?? frames[0]?.id ?? null,
  );
  const frame = frames.find((item) => item.id === frameId) ?? frames[0] ?? null;

  return (
    <section className="visualization">
      <div className="panel visualization-toolbar">
        <div>
          <h2>信号 / 槽位可视化</h2>
          <p className="hint">
            按帧查看信号位布局；FlexRay 按 slot × cycle 查看调度。
          </p>
        </div>
        <div className="segmented">
          <button
            type="button"
            className={mode === "bits" ? "active" : ""}
            onClick={() => setMode("bits")}
          >
            信号位布局
          </button>
          <button
            type="button"
            className={mode === "schedule" ? "active" : ""}
            onClick={() => setMode("schedule")}
          >
            FlexRay 槽位
          </button>
        </div>
      </div>
      {mode === "bits" ? (
        <BitLayout
          snapshot={snapshot}
          frame={frame}
          onFrame={setFrameId}
          onSelect={onSelect}
        />
      ) : (
        <FlexRaySchedule snapshot={snapshot} onSelect={onSelect} />
      )}
    </section>
  );
}

function BitLayout({
  snapshot,
  frame,
  onFrame,
  onSelect,
}: {
  snapshot: Snapshot;
  frame: Frame | null;
  onFrame: (id: number) => void;
  onSelect: (key: Key) => void;
}) {
  const comm = snapshot.comm;
  const mappings = useMemo<
    { pdu: number; start_position: number; byte_order: ByteOrder }[]
  >(() => {
    if (!frame) return [];
    if (frame.pdus.length > 0) return frame.pdus;
    if (frame.pdu === 0xffffffff) return [];
    return [
      {
        pdu: frame.pdu,
        start_position: frame.pdu_start_position,
        byte_order: frame.pdu_byte_order,
      },
    ];
  }, [frame]);

  const cells = useMemo(() => {
    const result: BitCell[] = Array.from(
      { length: Math.max(0, (frame?.length ?? 0) * 8) },
      (_, bit) => ({
        bit,
        start: bit,
        signal: null,
        pdu: null,
        color: "transparent",
      }),
    );
    mappings.forEach((mapping) => {
      const pdu = comm.pdus.find((item) => item.id === mapping.pdu);
      if (!pdu) return;
      for (const signalId of pdu.signals) {
        const signal = comm.signals.find((item) => item.id === signalId);
        if (!signal || signal.length === 0) continue;
        const start = mapping.start_position + signal.start_bit;
        const color = SIGNAL_COLORS[signal.id % SIGNAL_COLORS.length];
        for (
          let bit = start;
          bit < start + signal.length && bit < result.length;
          bit += 1
        ) {
          if (bit >= 0) result[bit] = { bit, start, signal, pdu, color };
        }
      }
    });
    return result;
  }, [comm, frame, mappings]);

  const legend = useMemo(() => {
    const rows: {
      pdu: Pdu;
      signal: Signal;
      start: number;
      color: string;
    }[] = [];
    mappings.forEach((mapping) => {
      const pdu = comm.pdus.find((item) => item.id === mapping.pdu);
      if (!pdu) return;
      pdu.signals.forEach((signalId) => {
        const signal = comm.signals.find((item) => item.id === signalId);
        if (!signal) return;
        rows.push({
          pdu,
          signal,
          start: mapping.start_position + signal.start_bit,
          color: SIGNAL_COLORS[signal.id % SIGNAL_COLORS.length],
        });
      });
    });
    return rows.sort((a, b) => a.start - b.start || a.signal.length - b.signal.length);
  }, [comm, mappings]);

  if (framesEmpty(snapshot)) {
    return <div className="panel hint">矩阵里还没有 Frame。</div>;
  }
  if (!frame) return <div className="panel hint">请选择一个 Frame。</div>;

  return (
    <>
      <div className="panel visualization-controls">
        <label className="field">
          <span>Frame</span>
          <select
            value={frame.id}
            onChange={(event) => onFrame(Number(event.currentTarget.value))}
          >
            {snapshot.comm.frames.map((item) => (
              <option value={item.id} key={item.id}>
                {item.name} · {item.length} B
              </option>
            ))}
          </select>
        </label>
        <div className="layout-meta">
          <span>{frame.length} 字节</span>
          <span>{legend.length} 个信号</span>
          <span>{mappings.length} 个 PDU</span>
          {frame.flexray && (
            <span>
              slot {frame.flexray.slot_id} · {frame.flexray.channel} · base{" "}
              {frame.flexray.base_cycle} / rep {frame.flexray.cycle_repetition}
            </span>
          )}
        </div>
      </div>

      <div className="panel bit-layout-panel">
        <div className="bit-grid" style={{ gridTemplateColumns: "52px repeat(8, 34px)" }}>
          <div className="bit-corner">Byte</div>
          {[7, 6, 5, 4, 3, 2, 1, 0].map((bit) => (
            <div className="bit-head" key={bit}>
              b{bit}
            </div>
          ))}
          {Array.from({ length: frame.length }, (_, byte) => (
            <ByteRow
              key={byte}
              byte={byte}
              cells={cells.slice(byte * 8, byte * 8 + 8).reverse()}
            />
          ))}
        </div>
      </div>

      <div className="panel">
        <h3>信号位置</h3>
        {legend.length === 0 ? (
          <p className="hint">该帧还没有映射信号。</p>
        ) : (
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>信号</th>
                  <th>PDU</th>
                  <th>起始位</th>
                  <th>长度</th>
                  <th>字节序</th>
                  <th>Factor / Offset</th>
                  <th>范围</th>
                  <th>单位</th>
                </tr>
              </thead>
              <tbody>
                {legend.map(({ pdu, signal, start, color }) => (
                  <tr
                    key={`${pdu.id}-${signal.id}`}
                    className="clickable"
                    onClick={() => onSelect({ kind: "Signal", id: signal.id })}
                  >
                    <td>
                      <span className="color-dot" style={{ background: color }} />
                      {signal.name}
                    </td>
                    <td>{pdu.name}</td>
                    <td>{start}</td>
                    <td>{signal.length}</td>
                    <td>{signal.byte_order === "MostSignificantFirst" ? "Motorola" : "Intel"}</td>
                    <td>
                      {signal.factor} / {signal.offset}
                    </td>
                    <td>
                      {signal.min ?? "—"} … {signal.max ?? "—"}
                    </td>
                    <td>{signal.unit ?? "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </>
  );
}

function ByteRow({ byte, cells }: { byte: number; cells: BitCell[] }) {
  return (
    <>
      <div className="byte-label">B{byte}</div>
      {cells.map((cell) => (
        <div
          className={cell.signal ? "bit-cell used" : "bit-cell"}
          key={cell.bit}
          style={
            cell.signal
              ? {
                  background: `${cell.color}22`,
                  borderColor: cell.color,
                  color: cell.color,
                }
              : undefined
          }
          title={
            cell.signal
              ? `${cell.signal.name} · bit ${cell.bit} · ${cell.signal.length} bit`
              : `bit ${cell.bit}`
          }
        >
          {cell.signal && cell.bit === cell.start
            ? cell.signal.name.slice(0, 4)
            : ""}
        </div>
      ))}
    </>
  );
}

function FlexRaySchedule({
  snapshot,
  onSelect,
}: {
  snapshot: Snapshot;
  onSelect: (key: Key) => void;
}) {
  const networks = snapshot.comm.networks.filter(
    (network) => network.flexray != null,
  );
  const [networkId, setNetworkId] = useState<number | null>(
    networks[0]?.id ?? null,
  );
  const [channel, setChannel] = useState<"A" | "B">("A");
  const [cycleLimit, setCycleLimit] = useState(16);
  const network =
    networks.find((item) => item.id === networkId) ?? networks[0] ?? null;

  if (networks.length === 0 || !network || !network.flexray) {
    return (
      <div className="panel hint">
        当前矩阵没有 FlexRay 网络，无法显示槽位调度。
      </div>
    );
  }

  const cluster = network.flexray;
  const frames = snapshot.comm.frames.filter(
    (frame) =>
      frame.network === network.id &&
      frame.flexray != null &&
      (frame.flexray.channel === "Ab" ||
        frame.flexray.channel === channel),
  );
  const staticFrames = frames.filter(
    (frame) => (frame.flexray?.slot_id ?? 0) <= cluster.static_slot_count,
  );
  const dynamicFrames = frames.filter(
    (frame) => (frame.flexray?.slot_id ?? 0) > cluster.static_slot_count,
  );
  const cycles = Array.from({
    length: Math.max(1, Math.min(cycleLimit, cluster.cycle_count_max + 1)),
  }).map((_, index) => index);
  const slots = Array.from(
    { length: cluster.static_slot_count },
    (_, index) => index + 1,
  );

  const frameAt = (slot: number, cycle: number): Frame | null => {
    for (const frame of staticFrames) {
      const schedule = frame.flexray;
      if (!schedule || schedule.slot_id !== slot) continue;
      const repetition = Math.max(1, schedule.cycle_repetition);
      if (cycle < schedule.base_cycle) continue;
      if (cycle % repetition !== schedule.base_cycle % repetition) continue;
      return frame;
    }
    return null;
  };

  return (
    <>
      <div className="panel visualization-controls">
        <label className="field">
          <span>FlexRay 网络</span>
          <select
            value={network.id}
            onChange={(event) => setNetworkId(Number(event.currentTarget.value))}
          >
            {networks.map((item) => (
              <option value={item.id} key={item.id}>
                {item.name}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          <span>通道</span>
          <select
            value={channel}
            onChange={(event) => setChannel(event.currentTarget.value as "A" | "B")}
          >
            <option value="A">A</option>
            <option value="B">B</option>
          </select>
        </label>
        <label className="field">
          <span>显示周期数</span>
          <select
            value={cycleLimit}
            onChange={(event) => setCycleLimit(Number(event.currentTarget.value))}
          >
            {[8, 16, 32, 64].map((value) => (
              <option value={value} key={value}>
                0–{value - 1}
              </option>
            ))}
          </select>
        </label>
        <div className="layout-meta">
          <span>{cluster.static_slot_count} 静态 slot</span>
          <span>{cluster.mini_slot_count} minislot</span>
          <span>cycle {cluster.cycle_length_us} µs</span>
          <span>{cluster.bit_rate / 1_000_000} Mbit/s</span>
        </div>
      </div>

      <div className="panel schedule-panel">
        <h3>FlexRay 静态段调度</h3>
        <div className="schedule-scroll">
          <table className="schedule-table">
            <thead>
              <tr>
                <th className="sticky-col">Slot</th>
                {cycles.map((cycle) => (
                  <th key={cycle}>C{cycle}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {slots.map((slot) => (
                <tr key={slot}>
                  <th className="sticky-col">{slot}</th>
                  {cycles.map((cycle) => {
                    const frame = frameAt(slot, cycle);
                    return (
                      <td
                        className={frame ? "schedule-cell used" : "schedule-cell"}
                        key={cycle}
                        onClick={() =>
                          frame && onSelect({ kind: "Frame", id: frame.id })
                        }
                        title={frame?.name}
                      >
                        {frame ? frame.name : ""}
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>

      {dynamicFrames.length > 0 && (
        <div className="panel">
          <h3>动态段帧</h3>
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>Frame</th>
                  <th>Slot/Priority</th>
                  <th>Base cycle</th>
                  <th>Repetition</th>
                  <th>Channel</th>
                  <th>Length</th>
                </tr>
              </thead>
              <tbody>
                {dynamicFrames.map((frame) => (
                  <tr
                    key={frame.id}
                    className="clickable"
                    onClick={() => onSelect({ kind: "Frame", id: frame.id })}
                  >
                    <td>{frame.name}</td>
                    <td>{frame.flexray?.slot_id}</td>
                    <td>{frame.flexray?.base_cycle}</td>
                    <td>{frame.flexray?.cycle_repetition}</td>
                    <td>{frame.flexray?.channel}</td>
                    <td>{frame.length} B</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </>
  );
}

function framesEmpty(snapshot: Snapshot): boolean {
  return snapshot.comm.frames.length === 0;
}
