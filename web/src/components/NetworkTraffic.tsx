import { download } from "../api";
import { toCsv } from "../csv";
import type {
  FrameTraffic,
  Key,
  NetworkTraffic as NetworkTrafficReport,
  TrafficReport,
  TrafficStatus,
} from "../types";

export function NetworkTraffic({
  report,
  onSelect,
}: {
  report: TrafficReport | null;
  onSelect: (key: Key) => void;
}) {
  if (!report) return <div className="empty">Loading network traffic…</div>;
  if (report.networks.length === 0) {
    return <div className="empty">No networks in this matrix.</div>;
  }
  return (
    <div className="traffic">
      <section className="panel">
        <div className="panel-head">
          <h3>Estimate assumptions</h3>
          <button type="button" onClick={() => downloadTraffic(report)}>
            Download CSV
          </button>
        </div>
        {report.notes.map((note) => (
          <p className="hint" key={note}>
            {note}
          </p>
        ))}
      </section>
      {report.gateways.length > 0 && (
        <section className="panel">
          <h3>Gateway candidates</h3>
          <p className="hint">
            ECUs attached to more than one network. This is a topology view, not
            an explicit forwarding rule: gateway routing still has to be designed
            and verified separately.
          </p>
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>ECU</th>
                  <th>Networks</th>
                  <th className="right">Tx frames</th>
                  <th className="right">Rx frames</th>
                </tr>
              </thead>
              <tbody>
                {report.gateways.map((gateway) => (
                  <tr key={gateway.name}>
                    <td>{gateway.name}</td>
                    <td className="muted">{gateway.networks.join(", ")}</td>
                    <td className="right">{gateway.sent_frames}</td>
                    <td className="right">{gateway.received_frames}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
      {report.networks.map((network) => (
        <NetworkPanel network={network} onSelect={onSelect} key={network.key.id} />
      ))}
    </div>
  );
}

function downloadTraffic(report: TrafficReport) {
  const rows: string[][] = [
    [
      "Network",
      "Status",
      "NominalRate",
      "DataRate",
      "LoadBasis",
      "Frame",
      "CanId",
      "Extended",
      "Length",
      "CycleMs",
      "FramesPerSecond",
      "PayloadBytesPerSecond",
      "PayloadSharePercent",
      "BusBits",
      "BusSharePercent",
      "BusTimeMs",
    ],
  ];
  for (const network of report.networks) {
    for (const frame of network.frames) {
      rows.push([
        network.name,
        network.status,
        String(network.nominal_rate ?? ""),
        String(network.data_rate ?? ""),
        network.load_basis,
        frame.name,
        frame.can_id == null ? "" : String(frame.can_id),
        frame.extended ? "yes" : "no",
        String(frame.length),
        String(frame.cycle_ms ?? ""),
        frame.periodic ? frame.frames_per_second.toFixed(3) : "",
        frame.periodic ? frame.bytes_per_second.toFixed(3) : "",
        frame.share_percent == null ? "" : frame.share_percent.toFixed(3),
        frame.bus_bits == null ? "" : String(frame.bus_bits),
        frame.bus_share_percent == null ? "" : frame.bus_share_percent.toFixed(3),
        frame.bus_time_ms == null ? "" : frame.bus_time_ms.toFixed(3),
      ]);
    }
  }
  download(
    "network-traffic.csv",
    `\uFEFF${toCsv(rows)}`,
    "text/csv;charset=utf-8",
  );
}

function NetworkPanel({
  network,
  onSelect,
}: {
  network: NetworkTrafficReport;
  onSelect: (key: Key) => void;
}) {
  const status = trafficStatus(network.status);
  return (
    <section className="panel">
      <div className="panel-head">
        <div>
          <h3>{network.name}</h3>
          <span className="subtle">
            {network.medium}
            {network.can_fd ? " · CAN FD" : ""} · {network.load_basis}
          </span>
        </div>
        <span className={`traffic-status tone-${status.tone}`}>{status.label}</span>
      </div>
      <div className="traffic-metrics">
        <Metric label="Payload" value={bytes(network.payload_bytes_per_second)} />
        <Metric label="Capacity" value={
          network.capacity_bytes_per_second == null
            ? "—"
            : bytes(network.capacity_bytes_per_second)
        } />
        <Metric
          label="Payload load"
          value={percent(network.utilization_percent)}
        />
        <Metric
          label="Bus load"
          value={percent(network.estimated_bus_load_percent)}
          tone={status.tone}
        />
        <Metric
          label="Cyclic / event"
          value={`${network.cyclic_frames} / ${network.event_frames}`}
        />
        <Metric
          label="CAN IDs"
          value={
            network.medium.toUpperCase() === "CAN"
              ? `${network.standard_ids} std / ${network.extended_ids} ext`
              : "—"
          }
        />
        <Metric
          label={
            network.longest_frame == null
              ? "Longest frame"
              : `Longest · ${network.longest_frame}`
          }
          value={
            network.longest_frame_ms == null
              ? "—"
              : `${network.longest_frame_ms.toFixed(3)} ms`
          }
        />
      </div>
      <div className="table-wrap compact">
        <table>
          <thead>
            <tr>
              <th>Frame</th>
              <th>ID</th>
              <th className="right">Length</th>
              <th className="right">Cycle</th>
              <th className="right">Frames/s</th>
              <th className="right">Payload</th>
              <th className="right" title="Payload share / bus share">
                Share P/B
              </th>
            </tr>
          </thead>
          <tbody>
            {network.frames.map((frame) => (
              <FrameRow frame={frame} onSelect={onSelect} key={frame.key.id} />
            ))}
          </tbody>
        </table>
      </div>
      {network.notes.map((note) => (
        <p className="hint" key={note}>
          {note}
        </p>
      ))}
    </section>
  );
}

function FrameRow({
  frame,
  onSelect,
}: {
  frame: FrameTraffic;
  onSelect: (key: Key) => void;
}) {
  return (
    <tr>
      <td>
        <button className="link" onClick={() => onSelect(frame.key)}>
          {frame.name}
        </button>
      </td>
      <td>
        {frame.can_id == null
          ? "—"
          : `0x${frame.can_id.toString(16).toUpperCase()}${
              frame.extended ? " ext" : ""
            }`}
      </td>
      <td
        className="right"
        title={
          frame.bus_time_ms == null
            ? undefined
            : `${frame.bus_time_ms.toFixed(3)} ms on the wire`
        }
      >
        {frame.length} B
      </td>
      <td className="right">
        {frame.periodic ? `${frame.cycle_ms} ms` : "event"}
      </td>
      <td className="right">{frame.periodic ? frame.frames_per_second.toFixed(1) : "—"}</td>
      <td className="right">
        {frame.periodic ? bytes(frame.bytes_per_second) : "—"}
      </td>
      <td
        className={`right ${shareTone(frame.bus_share_percent)}`}
        title={`Payload ${percent(frame.share_percent)} / bus ${percent(
          frame.bus_share_percent,
        )}`}
      >
        {percent(frame.share_percent)} / {percent(frame.bus_share_percent)}
      </td>
    </tr>
  );
}

function Metric({
  label,
  value,
  tone,
}: {
  label: string;
  value: string;
  tone?: string;
}) {
  return (
    <div>
      <span>{label}</span>
      <strong className={tone ? `tone-${tone}` : undefined}>{value}</strong>
    </div>
  );
}

function trafficStatus(status: TrafficStatus): { label: string; tone: string } {
  switch (status) {
    case "Over":
      return { label: "Over capacity", tone: "danger" };
    case "High":
      return { label: "High load", tone: "warning" };
    case "Unknown":
      return { label: "Unknown", tone: "muted" };
    default:
      return { label: "OK", tone: "success" };
  }
}

function shareTone(share: number | null): string {
  if (share == null) return "tone-muted";
  if (share > 100) return "tone-danger";
  if (share >= 80) return "tone-warning";
  return "";
}

function percent(value: number | null): string {
  return value == null ? "—" : `${value.toFixed(1)}%`;
}

function bytes(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)} MB/s`;
  if (value >= 1_000) return `${(value / 1_000).toFixed(1)} kB/s`;
  return `${value.toFixed(0)} B/s`;
}
