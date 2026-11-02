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
      ["Gateway", "Source network", "Source PDU", "Target network", "Target PDU"],
      ...routes.map((route) => [
        ecuName(route.gateway),
        networkName(route.source_network),
        pduName(route.source_pdu),
        networkName(route.target_network),
        pduName(route.target_pdu),
      ]),
    ];
    download("gateway-routes.csv", toCsv(rows), "text/csv;charset=utf-8");
  };

  return (
    <div className="traffic">
      <section className="panel">
        <h3>Gateway routes</h3>
        <p className="hint">
          One route forwards a PDU received on the source network to a PDU sent
          on the target network by the selected gateway ECU. The gateway must be
          attached to both networks and each PDU must actually reach its side.
        </p>
        <div className="traffic-metrics">
          <Metric label="Routes" value={`${routes.length}`} />
          <Metric label="Gateways" value={`${gateways.size}`} />
          <Metric label="Transitions" value={`${media.size}`} />
          <Metric label="Slow targets" value={`${slow}`} />
          <Metric label="Gateway issues" value={`${issues}`} />
        </div>
        {slow > 0 && (
          <p className="hint">
            A slower target frame drops messages that arrive faster than its cycle;
            see Problems for the affected routes.
          </p>
        )}
        {issues > 0 && (
          <p className="hint">
            See Problems for the gateway routes that cannot be carried.
          </p>
        )}
      </section>

      <section className="panel">
        <div className="panel-head">
          <h3>PDU routes</h3>
          <div>
            <button
              className="link"
              onClick={exportCsv}
              disabled={routes.length === 0}
            >
              Export CSV
            </button>{" "}
            <button className="link" onClick={() => onEdit(null)}>
              + New route
            </button>
          </div>
        </div>
        {routes.length === 0 ? (
          <div className="empty">No gateway route in the matrix.</div>
        ) : (
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>Gateway</th>
                  <th>Source network</th>
                  <th>Source PDU</th>
                  <th>Cycle</th>
                  <th>Target network</th>
                  <th>Target PDU</th>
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
                      title="Source frame cycle → target frame cycle"
                    >
                      {cycleLabel(route)}
                    </td>
                    <td className="muted">{networkName(route.target_network)}</td>
                    <td>{pduName(route.target_pdu)}</td>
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
