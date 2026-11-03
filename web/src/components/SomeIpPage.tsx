import { download } from "../api";
import { toCsv } from "../csv";
import type { Snapshot } from "../types";

export function SomeIpPage({
  snapshot,
  onEdit,
}: {
  snapshot: Snapshot;
  onEdit: (id: number | null) => void;
}) {
  const services = snapshot.comm.someip_services ?? [];
  const ecuName = (id: number | null) =>
    id == null
      ? "—"
      : snapshot.comm.ecus.find((ecu) => ecu.id === id)?.name ?? "—";
  const networkName = (id: number | null) =>
    id == null
      ? "—"
      : snapshot.comm.networks.find((network) => network.id === id)?.name ?? "—";
  const signalName = (id: number | null) =>
    id == null
      ? "—"
      : snapshot.comm.signals.find((signal) => signal.id === id)?.name ?? "—";
  const events = services.reduce(
    (sum, service) =>
      sum +
      service.event_groups.reduce((count, group) => count + group.events.length, 0),
    0,
  );
  const methods = services.reduce((sum, service) => sum + service.methods.length, 0);
  const argumentsCount = services.reduce(
    (sum, service) =>
      sum +
      service.methods.reduce((count, method) => count + method.arguments.length, 0),
    0,
  );
  const fields = services.reduce((sum, service) => sum + service.fields.length, 0);
  const consumers = services.reduce((sum, service) => sum + service.consumers.length, 0);
  const socketName = (id: number | null) =>
    id == null
      ? null
      : (snapshot.comm.socket_addresses ?? []).find((socket) => socket.id === id)?.name ??
        `Socket ${id}`;
  const exportCsv = () => {
    const rows = [
      [
        "Service",
        "Service ID",
        "Instance ID",
        "Major",
        "Minor",
        "Provider",
        "Network",
        "Event group",
        "Event",
        "Event ID",
        "Signal",
        "Method",
        "Method ID",
        "Argument",
        "Direction",
        "Argument signal",
      ],
    ];
    for (const service of services) {
      if (service.event_groups.length === 0 && service.methods.length === 0) {
        rows.push([
          service.name,
          String(service.service_id),
          String(service.instance_id),
          String(service.major_version),
          String(service.minor_version),
          ecuName(service.provider),
          networkName(service.network),
          "",
          "",
          "",
          "",
          "",
          "",
          "",
          "",
          "",
        ]);
        continue;
      }
      for (const group of service.event_groups) {
        for (const event of group.events.length > 0 ? group.events : [null]) {
          rows.push([
            service.name,
            String(service.service_id),
            String(service.instance_id),
            String(service.major_version),
            String(service.minor_version),
            ecuName(service.provider),
            networkName(service.network),
            group.name,
            event?.name ?? "",
            event == null ? "" : String(event.id),
            event == null ? "" : signalName(event.signal),
            "",
            "",
            "",
            "",
            "",
          ]);
        }
      }
      for (const method of service.methods) {
        for (const argument of method.arguments.length > 0 ? method.arguments : [null]) {
          rows.push([
            service.name,
            String(service.service_id),
            String(service.instance_id),
            String(service.major_version),
            String(service.minor_version),
            ecuName(service.provider),
            networkName(service.network),
            "",
            "",
            "",
            "",
            method.name,
            String(method.id),
            argument?.name ?? "",
            argument?.direction ?? "",
            argument == null ? "" : signalName(argument.signal),
          ]);
        }
      }
    }
    download("someip-services.csv", toCsv(rows), "text/csv;charset=utf-8");
  };

  return (
    <div className="traffic">
      <section className="panel">
        <h3>SOME/IP service instances</h3>
        <p className="hint">
          A service instance deployment carries its service and instance IDs,
          version, provider ECU, event groups and methods. Methods become
          Client-Server operations in the interface export; event groups stay in
          the matrix. Service discovery timing is not modeled.
        </p>
        <div className="traffic-metrics">
          <Metric label="Services" value={`${services.length}`} />
          <Metric label="Consumers" value={`${consumers}`} />
          <Metric label="Events / fields" value={`${events} / ${fields}`} />
          <Metric label="Methods / args" value={`${methods} / ${argumentsCount}`} />
        </div>
      </section>

      <section className="panel">
        <div className="panel-head">
          <h3>Deployments</h3>
          <div>
            <button
              className="link"
              onClick={exportCsv}
              disabled={services.length === 0}
            >
              Export CSV
            </button>{" "}
            <button className="link" onClick={() => onEdit(null)}>
              + New service
            </button>
          </div>
        </div>
        {services.length === 0 ? (
          <div className="empty">No SOME/IP service instance in the matrix.</div>
        ) : (
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>Service</th>
                  <th>ID / instance</th>
                  <th>Provider</th>
                  <th>Consumers</th>
                  <th>Contract</th>
                  <th>Network</th>
                </tr>
              </thead>
              <tbody>
                {services.map((service) => (
                  <tr
                    key={service.id}
                    style={{ cursor: "pointer" }}
                    onClick={() => onEdit(service.id)}
                  >
                    <td>{service.name}</td>
                    <td className="muted">
                      {`0x${service.service_id.toString(16).toUpperCase()}`} · #
                      {service.instance_id} · v{service.major_version}.
                      {service.minor_version}
                    </td>
                    <td>{ecuName(service.provider)}</td>
                    <td>
                      {service.consumers.map((consumer, index) => (
                        <div key={`${consumer.ecu}-${index}`}>
                          {ecuName(consumer.ecu)}
                          {socketName(consumer.socket) == null
                            ? ""
                            : ` · ${socketName(consumer.socket)}`}
                          {consumer.event_groups.length === 0
                            ? ""
                            : ` · groups ${consumer.event_groups.join(", ")}`}
                        </div>
                      ))}
                      {service.consumers.length === 0 && (
                        <span className="muted">—</span>
                      )}
                    </td>
                    <td>
                      <div>
                        Events{" "}
                        {service.event_groups.reduce(
                          (sum, group) => sum + group.events.length,
                          0,
                        )}
                      </div>
                      <div>Fields {service.fields.length}</div>
                      <div>Methods {service.methods.length}</div>
                    </td>
                    <td className="muted">{networkName(service.network)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {services.length > 0 && (
        <section className="panel">
          <h3>Service matrix</h3>
          <p className="hint">
            Provider, consumers, socket endpoints and SD multicast for each
            service instance. Event groups and fields are the service contract;
            unicast transport stays on the SocketAddress.
          </p>
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>Service</th>
                  <th>Provider</th>
                  <th>Consumers</th>
                  <th>Endpoints</th>
                  <th>Service discovery</th>
                </tr>
              </thead>
              <tbody>
                {services.map((service) => (
                  <tr key={`matrix-${service.id}`}>
                    <td>{service.name}</td>
                    <td>{ecuName(service.provider)}</td>
                    <td>
                      {service.consumers.map((consumer, index) => (
                        <div key={`${consumer.ecu}-${index}`}>
                          {ecuName(consumer.ecu)}
                          {socketName(consumer.socket) == null
                            ? ""
                            : ` · ${socketName(consumer.socket)}`}
                        </div>
                      ))}
                      {service.consumers.length === 0 && (
                        <span className="muted">—</span>
                      )}
                    </td>
                    <td className="muted">
                      {service.consumers
                        .map((consumer) => socketName(consumer.socket))
                        .filter((name): name is string => name != null)
                        .join(", ") || "—"}
                    </td>
                    <td className="muted">
                      {service.sd.multicast_address == null
                        ? "—"
                        : `${service.sd.multicast_address}:${
                            service.sd.multicast_port ?? "—"
                          } · TTL ${service.sd.ttl ?? "—"} s`}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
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
