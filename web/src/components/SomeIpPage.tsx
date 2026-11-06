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
        <h3>SOME/IP 服务实例</h3>
        <p className="hint">
          服务实例部署包含服务 ID 与实例 ID、版本、提供方 ECU、事件组和方法。方法在接口导出中生成
          客户端-服务器操作；事件组保留在矩阵中。服务发现时序不在本工具中建模。
        </p>
        <div className="traffic-metrics">
          <Metric label="服务" value={`${services.length}`} />
          <Metric label="消费方" value={`${consumers}`} />
          <Metric label="事件 / 字段" value={`${events} / ${fields}`} />
          <Metric label="方法 / 参数" value={`${methods} / ${argumentsCount}`} />
        </div>
      </section>

      <section className="panel">
        <div className="panel-head">
          <h3>部署</h3>
          <div>
            <button
              className="link"
              onClick={exportCsv}
              disabled={services.length === 0}
            >
              导出 CSV
            </button>{" "}
            <button className="link" onClick={() => onEdit(null)}>
              + 新建服务
            </button>
          </div>
        </div>
        {services.length === 0 ? (
          <div className="empty">矩阵中没有 SOME/IP 服务实例。</div>
        ) : (
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>服务</th>
                  <th>ID / 实例</th>
                  <th>提供方</th>
                  <th>消费方</th>
                  <th>契约</th>
                  <th>网络</th>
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
                            : ` · 事件组 ${consumer.event_groups.join(", ")}`}
                        </div>
                      ))}
                      {service.consumers.length === 0 && (
                        <span className="muted">—</span>
                      )}
                    </td>
                    <td>
                      <div>
                        事件{" "}
                        {service.event_groups.reduce(
                          (sum, group) => sum + group.events.length,
                          0,
                        )}
                      </div>
                      <div>字段 {service.fields.length}</div>
                      <div>方法 {service.methods.length}</div>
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
          <h3>服务矩阵</h3>
          <p className="hint">
            每个服务实例的提供方、消费方、套接字端点与服务发现多播。事件组和字段构成服务契约；
            单播传输仍由 SocketAddress 决定。
          </p>
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>服务</th>
                  <th>提供方</th>
                  <th>消费方</th>
                  <th>端点</th>
                  <th>服务发现</th>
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
