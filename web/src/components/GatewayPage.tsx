import { download } from "../api";
import { toCsv } from "../csv";
import type { Snapshot } from "../types";

function rootPdu(snapshot: Snapshot, pduId: number): number | null {
  const byId = (id: number | null) =>
    id == null ? undefined : snapshot.comm.pdus.find((pdu) => pdu.id === id);
  let pdu = byId(pduId);
  let guard = 0;
  while (pdu && guard < snapshot.comm.pdus.length) {
    const parent = byId(pdu.container) ?? byId(pdu.multiplexed_parent) ?? byId(pdu.secured_parent);
    if (!parent) break;
    pdu = parent;
    guard += 1;
  }
  return pdu?.id ?? null;
}

function cycleOn(snapshot: Snapshot, pduId: number, networkId: number): number | null {
  const root = rootPdu(snapshot, pduId);
  if (root == null) return null;
  return (
    snapshot.comm.frames.find(
      (frame) => frame.pdu === root && frame.network === networkId,
    )?.cycle_ms ?? null
  );
}

export function GatewayPage({
  snapshot,
  onEdit,
}: {
  snapshot: Snapshot;
  onEdit: (id: number | null) => void;
}) {
  const routes = snapshot.comm.gateway_routes ?? [];
  const ecuName = (id: number) =>
    snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ?? "—";
  const networkName = (id: number) =>
    snapshot.comm.networks.find((network) => network.id === id)?.name ?? "—";
  const pduName = (id: number) =>
    snapshot.comm.pdus.find((pdu) => pdu.id === id)?.name ?? "—";
  const signalName = (id: number) =>
    snapshot.comm.signals.find((signal) => signal.id === id)?.name ?? "—";
  const mappingCount = routes.reduce(
    (total, route) => total + route.signal_mappings.length,
    0,
  );
  const gateways = new Set(routes.map((route) => route.gateway));
  const media = new Set(
    routes.map((route) => {
      const source = snapshot.comm.networks.find(
        (network) => network.id === route.source_network,
      );
      const target = snapshot.comm.networks.find(
        (network) => network.id === route.target_network,
      );
      return `${source?.medium ?? "?"} → ${target?.medium ?? "?"}`;
    }),
  );
  const issues = snapshot.diagnostics.filter(
    (diagnostic) => diagnostic.code === "RXA-1155",
  ).length;
  const cycleLabel = (route: (typeof routes)[number]) => {
    const source = cycleOn(snapshot, route.source_pdu, route.source_network);
    const target = cycleOn(snapshot, route.target_pdu, route.target_network);
    if (source == null && target == null) return "—";
    return `${source ?? "—"} → ${target ?? "—"} ms`;
  };
  const slow = routes.filter((route) => {
    const source = cycleOn(snapshot, route.source_pdu, route.source_network);
    const target = cycleOn(snapshot, route.target_pdu, route.target_network);
    return source != null && target != null && target > source;
  }).length;
  const exportCsv = () => {
    const rows = [
      [
        "Gateway",
        "Source network",
        "Source PDU",
        "Target network",
        "Target PDU",
        "Signal mappings",
      ],
      ...routes.map((route) => [
        ecuName(route.gateway),
        networkName(route.source_network),
        pduName(route.source_pdu),
        networkName(route.target_network),
        pduName(route.target_pdu),
        route.signal_mappings
          .map(
            (mapping) =>
              `${signalName(mapping.source)} -> ${signalName(mapping.target)} (x${mapping.factor}+${mapping.offset})`,
          )
          .join("; "),
      ]),
    ];
    download("gateway-routes.csv", toCsv(rows), "text/csv;charset=utf-8");
  };

  return (
    <div className="traffic">
      <section className="panel">
        <h3>网关路由</h3>
        <p className="hint">
          一条路由由所选网关 ECU 把源网络上接收的 PDU 转发为目标网络上发送的 PDU。网关必须连接到
          两个网络，且每个 PDU 必须实际到达其所在的一侧。
        </p>
        <div className="traffic-metrics">
          <Metric label="路由" value={`${routes.length}`} />
          <Metric label="网关" value={`${gateways.size}`} />
          <Metric label="介质转换" value={`${media.size}`} />
          <Metric label="信号映射" value={`${mappingCount}`} />
          <Metric label="目标帧较慢" value={`${slow}`} />
          <Metric label="网关问题" value={`${issues}`} />
        </div>
        {slow > 0 && (
          <p className="hint">
            目标帧周期较慢时，会比其周期更快到达的消息将被丢弃；受影响的路由请见“问题”页面。
          </p>
        )}
        {issues > 0 && (
          <p className="hint">
            无法承载的网关路由请见“问题”页面。
          </p>
        )}
      </section>

      <section className="panel">
        <div className="panel-head">
          <h3>PDU 路由</h3>
          <div>
            <button
              className="link"
              onClick={exportCsv}
              disabled={routes.length === 0}
            >
              导出 CSV
            </button>{" "}
            <button className="link" onClick={() => onEdit(null)}>
              + 新建路由
            </button>
          </div>
        </div>
        {routes.length === 0 ? (
          <div className="empty">矩阵中没有网关路由。</div>
        ) : (
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>网关</th>
                  <th>源网络</th>
                  <th>源 PDU</th>
                  <th>周期</th>
                  <th>目标网络</th>
                  <th>目标 PDU</th>
                  <th>信号映射</th>
                </tr>
              </thead>
              <tbody>
                {routes.map((route) => (
                  <tr
                    key={route.id}
                    style={{ cursor: "pointer" }}
                    onClick={() => onEdit(route.id)}
                  >
                    <td>{ecuName(route.gateway)}</td>
                    <td className="muted">{networkName(route.source_network)}</td>
                    <td>{pduName(route.source_pdu)}</td>
                    <td
                      className="muted"
                      title="源帧周期 → 目标帧周期"
                    >
                      {cycleLabel(route)}
                    </td>
                    <td className="muted">{networkName(route.target_network)}</td>
                    <td>{pduName(route.target_pdu)}</td>
                    <td className="muted">{route.signal_mappings.length}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}

function Metric({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}
