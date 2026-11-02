import type { Key, Snapshot, SocketAddress } from "../types";

export function EthernetPage({
  snapshot,
  onSelect,
  onEditSocket,
  onEditBundle,
  onRenameRoutingGroup,
  onDeleteRoutingGroup,
}: {
  snapshot: Snapshot;
  onSelect: (key: Key) => void;
  onEditSocket: (id: number | null) => void;
  onEditBundle: (id: number | null) => void;
  onRenameRoutingGroup: (name: string) => void;
  onDeleteRoutingGroup: (name: string) => void;
}) {
  const sockets = snapshot.comm.socket_addresses ?? [];
  const bundles = snapshot.comm.soad_bundles ?? [];
  const ecuName = (id: number | null) =>
    id == null
      ? "—"
      : snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ?? "—";
  const networkName = (id: number | null) =>
    id == null
      ? "—"
      : snapshot.comm.networks.find((network) => network.id === id)?.name ?? "—";
  const socketName = (id: number | null) =>
    id == null
      ? "—"
      : sockets.find((socket) => socket.id === id)?.name ?? "—";
  const pduName = (id: number) =>
    snapshot.comm.pdus.find((pdu) => pdu.id === id)?.name ?? `PDU #${id}`;
  const services = sockets.reduce(
    (sum, socket) =>
      sum + socket.provided_services.length + socket.consumed_services.length,
    0,
  );
  const issues = snapshot.diagnostics.filter(
    (diagnostic) => diagnostic.code === "RXA-1153" || diagnostic.code === "RXA-1154",
  ).length;
  const groupMap = new Map<
    string,
    { name: string; references: Set<string>; routes: number }
  >();
  for (const bundle of bundles) {
    for (const route of bundle.pdus) {
      for (const reference of route.routing_groups) {
        const name = reference.split("/").filter(Boolean).pop() ?? reference;
        const key = name.toLowerCase();
        const entry = groupMap.get(key) ?? {
          name,
          references: new Set<string>(),
          routes: 0,
        };
        entry.references.add(reference);
        entry.routes += 1;
        groupMap.set(key, entry);
      }
    }
  }
  const routingGroups = [...groupMap.values()].sort((left, right) =>
    left.name.localeCompare(right.name),
  );
  const ipHint = (socket: SocketAddress) =>
    [
      socket.network_mask == null ? null : `mask ${socket.network_mask}`,
      socket.default_gateway == null ? null : `gateway ${socket.default_gateway}`,
    ]
      .filter(Boolean)
      .join(" · ");

  return (
    <div className="traffic">
      <section className="panel">
        <h3>Ethernet SoAd / SocketAddress</h3>
        <p className="hint">
          SocketAddress, IPv4, UDP/TCP ports, SOME/IP services and SoAd PDU
          routes. Click a row to edit it; Save Matrix writes the supported subset
          into the owning Ethernet physical channel. SOME/IP service instances
          and service-discovery timing are not carried.
        </p>
        <div className="traffic-metrics">
          <Metric label="SocketAddress" value={`${sockets.length}`} />
          <Metric label="SoAd bundles" value={`${bundles.length}`} />
          <Metric label="SOME/IP endpoints" value={`${services}`} />
          <Metric label="SoAd issues" value={`${issues}`} />
        </div>
        {issues > 0 && (
          <p className="hint">See Problems for the SocketAddress/SoAd consistency findings.</p>
        )}
      </section>

      {sockets.length === 0 && bundles.length === 0 ? (
        <div className="empty">
          No SocketAddress or SoAd objects in the imported files.
        </div>
      ) : (
        <>
          <section className="panel">
            <div className="panel-head">
              <h3>Socket addresses</h3>
              <button className="link" onClick={() => onEditSocket(null)}>
                + New socket
              </button>
            </div>
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>Name</th>
                    <th>ECU</th>
                    <th>Network</th>
                    <th>IPv4</th>
                    <th>Transport</th>
                    <th>Services</th>
                  </tr>
                </thead>
                <tbody>
                  {sockets.map((socket) => (
                    <tr
                      key={socket.id}
                      style={{ cursor: "pointer" }}
                      onClick={() => onEditSocket(socket.id)}
                    >
                      <td>{socket.name}</td>
                      <td>{ecuName(socket.ecu)}</td>
                      <td className="muted">
                        {networkName(socket.network)}
                        {socket.vlan_id == null ? "" : ` · VLAN ${socket.vlan_id}`}
                      </td>
                      <td title={ipHint(socket) || undefined}>
                        <div>{socket.ip_address ?? "—"}</div>
                        {socket.address_source != null && (
                          <div className="muted">{socket.address_source}</div>
                        )}
                      </td>
                      <td>
                        {socket.transport}
                        {socket.port == null ? "" : ` · ${socket.port}`}
                      </td>
                      <td>
                        <div className="diff-list">
                          {socket.provided_services.map((service) => (
                            <div key={`p-${service}`}>P {service}</div>
                          ))}
                          {socket.consumed_services.map((service) => (
                            <div key={`c-${service}`}>C {service}</div>
                          ))}
                          {socket.provided_services.length === 0 &&
                            socket.consumed_services.length === 0 && (
                              <span className="muted">—</span>
                            )}
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>

          <section className="panel">
            <div className="panel-head">
              <h3>SoAd connections</h3>
              <button className="link" onClick={() => onEditBundle(null)}>
                + New bundle
              </button>
            </div>
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>Bundle</th>
                    <th>Client</th>
                    <th>Server</th>
                    <th>PDU routes</th>
                  </tr>
                </thead>
                <tbody>
                  {bundles.map((bundle) => (
                    <tr
                      key={bundle.id}
                      style={{ cursor: "pointer" }}
                      onClick={() => onEditBundle(bundle.id)}
                    >
                      <td
                        style={{
                          whiteSpace: "normal",
                          overflowWrap: "anywhere",
                          maxWidth: "150px",
                        }}
                      >
                        {bundle.name}
                        <span className="muted">
                          {bundle.vlan_id == null ? "" : ` · VLAN ${bundle.vlan_id}`}
                        </span>
                      </td>
                      <td>{socketName(bundle.client)}</td>
                      <td>{socketName(bundle.server)}</td>
                      <td>
                        <div className="diff-list">
                          {bundle.pdus.map((route) => (
                            <div key={`${route.pdu}-${route.header_id ?? ""}`}>
                              <button
                                className="link"
                                onClick={(event) => {
                                  event.stopPropagation();
                                  onSelect({ kind: "Pdu", id: route.pdu });
                                }}
                              >
                                {pduName(route.pdu)}
                              </button>
                              {route.header_id == null
                                ? ""
                                : ` · header ${route.header_id}`}
                              {route.routing_groups.length > 0
                                ? ` · ${route.routing_groups.join(", ")}`
                                : ""}
                            </div>
                          ))}
                          {bundle.pdus.length === 0 && (
                            <span className="muted">—</span>
                          )}
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>

          {routingGroups.length > 0 && (
            <section className="panel">
              <h3>Routing groups</h3>
              <p className="hint">
                Renaming updates every SoAd route that references the group; the
                writer defines the group in /Matrix/RoutingGroups.
              </p>
              <div className="table-wrap compact">
                <table>
                  <thead>
                    <tr>
                      <th>Name</th>
                      <th>References</th>
                      <th>Routes</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {routingGroups.map((group) => (
                      <tr key={group.name.toLowerCase()}>
                        <td>{group.name}</td>
                        <td className="muted">
                          {[...group.references].join(", ")}
                        </td>
                        <td>{group.routes}</td>
                        <td>
                          <button
                            className="link"
                            onClick={() => onRenameRoutingGroup(group.name)}
                          >
                            Rename
                          </button>{" "}
                          <button
                            className="link"
                            onClick={() => onDeleteRoutingGroup(group.name)}
                          >
                            Delete
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </section>
          )}
        </>
      )}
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
