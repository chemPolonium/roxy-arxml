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
  if (!report) return <div className="empty">正在加载网络流量…</div>;
  if (report.networks.length === 0) {
    return <div className="empty">此矩阵中没有网络。</div>;
  }
  return (
    <div className="traffic">
      <section className="panel">
        <div className="panel-head">
          <h3>估算前提</h3>
          <button type="button" onClick={() => downloadTraffic(report)}>
            下载 CSV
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
          <h3>候选网关</h3>
          <p className="hint">
            连接一个以上网络的 ECU。这只是拓扑视图，不是显式转发规则：网关路由仍需单独设计和验证。
          </p>
          <div className="table-wrap compact traffic-table">
            <table>
              <thead>
                <tr>
                  <th>ECU</th>
                  <th>网络</th>
                  <th className="right">发送帧</th>
                  <th className="right">接收帧</th>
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
        <Metric label="载荷" value={bytes(network.payload_bytes_per_second)} />
        <Metric label="容量" value={
          network.capacity_bytes_per_second == null
            ? "—"
            : bytes(network.capacity_bytes_per_second)
        } />
        <Metric
          label="载荷负载"
          value={percent(network.utilization_percent)}
        />
        <Metric
          label="总线负载"
          value={percent(network.estimated_bus_load_percent)}
          tone={status.tone}
        />
        <Metric
          label="周期 / 事件"
          value={`${network.cyclic_frames} / ${network.event_frames}`}
        />
        <Metric
          label="CAN ID"
          value={
            network.medium.toUpperCase() === "CAN"
              ? `${network.standard_ids} 标准 / ${network.extended_ids} 扩展`
              : "—"
          }
        />
        <Metric
          label={
            network.longest_frame == null
              ? "最长帧"
              : `最长 · ${network.longest_frame}`
          }
          value={
            network.longest_frame_ms == null
              ? "—"
              : `${network.longest_frame_ms.toFixed(3)} ms`
          }
        />
      </div>
      <div className="table-wrap compact traffic-table">
        <table>
          <thead>
            <tr>
              <th>帧</th>
              <th>ID</th>
              <th className="right">长度</th>
              <th className="right">周期</th>
              <th className="right">帧/秒</th>
              <th className="right">载荷</th>
              <th className="right" title="载荷占比 / 总线占比">
                占比 P/B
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
              frame.extended ? " 扩展" : ""
            }`}
      </td>
      <td
        className="right"
        title={
          frame.bus_time_ms == null
            ? undefined
            : `${frame.bus_time_ms.toFixed(3)} ms 总线时间`
        }
      >
        {frame.length} B
      </td>
      <td className="right">
        {frame.periodic ? `${frame.cycle_ms} ms` : "事件"}
      </td>
      <td className="right">{frame.periodic ? frame.frames_per_second.toFixed(1) : "—"}</td>
      <td className="right">
        {frame.periodic ? bytes(frame.bytes_per_second) : "—"}
      </td>
      <td
        className={`right ${shareTone(frame.bus_share_percent)}`}
        title={`载荷占比 ${percent(frame.share_percent)} / 总线占比 ${percent(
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
      return { label: "超出容量", tone: "danger" };
    case "High":
      return { label: "高负载", tone: "warning" };
    case "Unknown":
      return { label: "未知", tone: "muted" };
    default:
      return { label: "正常", tone: "success" };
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
