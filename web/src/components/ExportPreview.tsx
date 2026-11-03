import { useRef, useState } from "preact/hooks";
import { api, download } from "../api";
import { toCsv } from "../csv";
import type {
  BaselineDiff,
  BaselineEntry,
  BaselineMatrixChange,
  BaselinePortChange,
  ElementDiff,
  ExportEcuPorts,
  ExportMissing,
  ExportPlan,
  ExportPort,
  ExportSignal,
  InterfaceDiff,
  InterfaceDiffEntry,
  Key,
} from "../types";

interface Props {
  plan: ExportPlan | null;
  summary: string;
  baseline: BaselineDiff | null;
  busy: boolean;
  onExport: () => void;
  onSetBaseline: () => void;
  onTraceability: () => void;
  onSelect: (key: Key) => void;
}

export function ExportPreview({
  plan,
  summary,
  baseline,
  busy,
  onExport,
  onSetBaseline,
  onTraceability,
  onSelect,
}: Props) {
  if (plan == null) return <div className="empty">Generate interfaces first.</div>;
  const blocked = plan.blockers.some((blocker) => blocker.severity === "Error");
  const nothing = plan.elements.length === 0;
  const disabled = busy || blocked || nothing;
  const title = blocked
    ? "Fix the blocking problems first"
    : nothing
      ? "Generate interfaces first"
      : undefined;
  return (
    <div className="export-preview">
      <div className="main-head inside">
        <div>
          <h3>What will be written</h3>
          <span className="subtle">{summary}</span>
        </div>
        <div className="actions">
          <button
            type="button"
            disabled={busy}
            title="Signal → PDU → Frame → ECUs → Interface → Data element → Type"
            onClick={onTraceability}
          >
            Traceability CSV
          </button>
          <button
            className="primary"
            disabled={disabled}
            title={title}
            onClick={onExport}
          >
            Export ARXML
          </button>
        </div>
      </div>
      {nothing ? (
        <p className="hint">
          There is nothing to export yet. Import a matrix and generate interfaces;
          this page will list exactly what the file will contain.
        </p>
      ) : (
        <p className="hint">
          Only the interface binding material is written: interfaces, data types and
          the data type mapping set. The application component is built in System
          Composer
          {plan.mappings > 0
            ? `; point its data type mapping reference at <package>/DataTypeMappings/RoxyDataTypeMappings for the ${plan.mappings} application data type(s).`
            : "; no data type mapping is needed while every type is an implementation type."}
        </p>
      )}
      {plan.blockers.length > 0 && (
        <div className="panel">
          <h3>Blockers</h3>
          {plan.blockers.map((blocker) => (
            <div className="note tone-error" key={blocker.code + blocker.message}>
              <strong>{blocker.code}</strong> {blocker.message}
              {blocker.suggested_action && (
                <span className="muted"> — {blocker.suggested_action}</span>
              )}
            </div>
          ))}
        </div>
      )}
      <PortMap ecus={plan.ecus} onSelect={onSelect} />
      <GatewayMapping routes={plan.gateway_routes ?? []} />
      <ServiceMapping services={plan.services ?? []} />
      <BaselineChanges
        baseline={baseline}
        busy={busy}
        onSetBaseline={onSetBaseline}
        onSelect={onSelect}
      />
      <InterfaceDrift onSelect={onSelect} />
      <div className="overview-row">
        <PlanGroup title="Interfaces" items={plan.interfaces} onSelect={onSelect} />
        <PlanGroup title="Data elements" items={plan.elements} onSelect={onSelect} />
      </div>
      <PlanGroup title="Data types" items={plan.types} onSelect={onSelect} />
      {plan.multiplexed.length > 0 && (
        <div className="panel">
          <h3>Multiplexed variants</h3>
          <p className="hint">
            Each selector branch is written as ordinary data elements. The component
            must use the selector value to choose the active branch.
          </p>
          {plan.multiplexed.map((mux) => (
            <div className="mux-preview" key={`${mux.pdu.kind}-${mux.pdu.id}`}>
              <div className="mux-preview-head">
                <button className="link" onClick={() => onSelect(mux.pdu)}>
                  {mux.name}
                </button>
                <span className="muted">
                  selector:{" "}
                  {mux.selector ? (
                    <button
                      className="link"
                      onClick={() => onSelect(mux.selector!.key)}
                    >
                      {mux.selector.name}
                      {!mux.selector.exported ? " (not exported)" : ""}
                    </button>
                  ) : (
                    "—"
                  )}
                </span>
              </div>
              <div className="table-wrap compact">
                <table>
                  <thead>
                    <tr>
                      <th>Branch</th>
                      <th>Signals</th>
                    </tr>
                  </thead>
                  <tbody>
                    {mux.dynamic.map((variant) => (
                      <tr key={variant.code}>
                        <td>
                          m{variant.code}
                          {variant.initial ? " · initial" : ""}
                        </td>
                        <td>
                          <VariantSignals
                            signals={variant.signals}
                            onSelect={onSelect}
                          />
                        </td>
                      </tr>
                    ))}
                    {mux.static_signals.length > 0 && (
                      <tr>
                        <td>static</td>
                        <td>
                          <VariantSignals
                            signals={mux.static_signals}
                            onSelect={onSelect}
                          />
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          ))}
        </div>
      )}
      {plan.excluded.length > 0 && (
        <div className="panel">
          <h3>Excluded</h3>
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>Object</th>
                  <th>Why it is out</th>
                  <th>What to do</th>
                </tr>
              </thead>
              <tbody>
                {plan.excluded.map(([key, name, reason, action]) => (
                  <tr key={`${key.kind}-${key.id}`}>
                    <td>
                      <button className="link" onClick={() => onSelect(key)}>
                        {name}
                      </button>
                    </td>
                    <td className="muted">{reason}</td>
                    <td className="muted">{action}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}

function BaselineChanges({
  baseline,
  busy,
  onSetBaseline,
  onSelect,
}: {
  baseline: BaselineDiff | null;
  busy: boolean;
  onSetBaseline: () => void;
  onSelect: (key: Key) => void;
}) {
  const differences =
    baseline?.entries.filter((entry) => entry.status !== "Unchanged") ?? [];
  const portChanges = baseline?.ports ?? [];
  const matrixChanges = baseline?.matrix_changes ?? [];
  const hasChanges =
    differences.length > 0 ||
    portChanges.length > 0 ||
    matrixChanges.length > 0;
  const downloadBaseline = () => {
    if (!baseline) return;
    const rows: string[][] = [["Kind", "Name", "Status", "Change"]];
    for (const entry of differences) {
      rows.push([entry.kind, entry.name, entry.status, entry.changes.join("; ")]);
    }
    for (const port of portChanges) {
      rows.push(["ECU port", port.ecu, "Changed", port.changes.join("; ")]);
    }
    for (const change of matrixChanges) {
      rows.push([
        change.kind,
        change.name,
        change.status,
        change.changes.join("; "),
      ]);
    }
    download(
      "baseline-changes.csv",
      `\uFEFF${toCsv(rows)}`,
      "text/csv;charset=utf-8",
    );
  };
  return (
    <div className="panel">
      <div className="panel-head">
        <h3>Changes since baseline</h3>
        <div className="actions">
          <button type="button" disabled={!baseline} onClick={downloadBaseline}>
            Download CSV
          </button>
          <button type="button" disabled={busy} onClick={onSetBaseline}>
            Set baseline
          </button>
        </div>
      </div>
      <p className="hint">
        A baseline is captured automatically when ARXML is exported, or by the
        button above. Compare the current interfaces, service operations, data
        elements, type references and ECU ports with that handoff.
      </p>
      {!baseline ? (
        <p className="hint">No baseline yet. Set one before the next edit.</p>
      ) : !hasChanges ? (
        <div className="drift-summary tone-success">
          In sync with the baseline from {baseline.stamp}:{" "}
          {baseline.unchanged} interface(s),{" "}
          {baseline.current_services} service(s).
        </div>
      ) : (
        <>
          <div className="drift-summary tone-warning">
            {baseline.changed} interface(s) changed · {baseline.added} added ·{" "}
            {baseline.removed} removed · {baseline.services_changed} service(s)
            changed · {baseline.services_added} service added ·{" "}
            {baseline.services_removed} service removed ·{" "}
            {baseline.ports_changed} ECU port(s) changed ·{" "}
            {baseline.matrix_changed} matrix change(s) ·{" "}
            {baseline.unchanged} unchanged (baseline {baseline.stamp})
          </div>
          {differences.length > 0 && (
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>Object</th>
                    <th>Kind</th>
                    <th>Status</th>
                    <th>Change</th>
                  </tr>
                </thead>
                <tbody>
                  {differences.map((entry) => (
                    <BaselineRow
                      entry={entry}
                      onSelect={onSelect}
                      key={`${entry.kind}-${entry.name}`}
                    />
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {portChanges.length > 0 && (
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>ECU port</th>
                    <th>Change</th>
                  </tr>
                </thead>
                <tbody>
                  {portChanges.map((port) => (
                    <BaselinePortRow port={port} key={port.ecu} />
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {matrixChanges.length > 0 && (
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>Matrix object</th>
                    <th>Status</th>
                    <th>Change</th>
                  </tr>
                </thead>
                <tbody>
                  {matrixChanges.map((change) => (
                    <BaselineMatrixRow
                      change={change}
                      key={`${change.kind}-${change.name}`}
                    />
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
    </div>
  );
}

function BaselineRow({
  entry,
  onSelect,
}: {
  entry: BaselineEntry;
  onSelect: (key: Key) => void;
}) {
  return (
    <tr>
      <td>
        {entry.key ? (
          <button className="link" onClick={() => onSelect(entry.key!)}>
            {entry.name}
          </button>
        ) : (
          entry.name
        )}
      </td>
      <td className="muted">{entry.kind}</td>
      <td className={baselineTone(entry.status)}>
        {baselineLabel(entry.status)}
      </td>
      <td>
        {entry.changes.length === 0 ? (
          <span className="muted">
            {entry.status === "Added"
              ? `new ${entry.kind.toLowerCase()}`
              : entry.status === "Removed"
                ? `removed ${entry.kind.toLowerCase()} since baseline`
                : "—"}
          </span>
        ) : (
          <div className="diff-list">
            {entry.changes.map((change) => (
              <div key={change}>{change}</div>
            ))}
          </div>
        )}
      </td>
    </tr>
  );
}

function BaselineMatrixRow({ change }: { change: BaselineMatrixChange }) {
  return (
    <tr>
      <td>
        {change.kind} {change.name}
      </td>
      <td className={baselineTone(change.status)}>
        {baselineLabel(change.status)}
      </td>
      <td>
        {change.changes.length === 0 ? (
          <span className="muted">
            {change.status === "Added" ? "added since baseline" : "removed since baseline"}
          </span>
        ) : (
          <div className="diff-list">
            {change.changes.map((item) => (
              <div key={item}>{item}</div>
            ))}
          </div>
        )}
      </td>
    </tr>
  );
}

function BaselinePortRow({ port }: { port: BaselinePortChange }) {
  return (
    <tr>
      <td>{port.ecu}</td>
      <td>
        <div className="diff-list">
          {port.changes.map((change) => (
            <div key={change}>{change}</div>
          ))}
        </div>
      </td>
    </tr>
  );
}

function baselineLabel(status: BaselineEntry["status"]): string {
  return status;
}

function baselineTone(status: BaselineEntry["status"]): string {
  switch (status) {
    case "Added":
      return "tone-success";
    case "Changed":
    case "Removed":
      return "tone-warning";
    default:
      return "tone-muted";
  }
}

function InterfaceDrift({ onSelect }: { onSelect: (key: Key) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const [diff, setDiff] = useState<InterfaceDiff | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const compare = async (file: File | undefined) => {
    if (!file) return;
    setBusy(true);
    setError(null);
    try {
      setDiff(await api.compareInterfaces(file.name, await file.text()));
    } catch (reason) {
      setDiff(null);
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
      if (input.current) input.current.value = "";
    }
  };

  const differences =
    diff?.entries.filter((entry) => entry.status !== "Match") ?? [];
  return (
    <div className="panel">
      <div className="panel-head">
        <h3>Interface drift check</h3>
        <button
          type="button"
          disabled={busy}
          onClick={() => input.current?.click()}
        >
          {busy ? "Comparing…" : "Compare ARXML…"}
        </button>
        <input
          ref={input}
          type="file"
          accept=".arxml,.xml"
          hidden
          onChange={(event) => void compare(event.currentTarget.files?.[0])}
        />
      </div>
      <p className="hint">
        Compare the interface ARXML currently used in System Composer with this
        generated model. Roxy reports renamed Sender-Receiver/Client-Server
        interfaces, added or removed elements/operations, and changed type or
        argument signatures; it does not merge the file.
      </p>
      {error && <div className="form-error">{error}</div>}
      {diff && (
        <>
          <div
            className={`drift-summary ${
              differences.length === 0 ? "tone-success" : "tone-warning"
            }`}
          >
            {differences.length === 0
              ? `In sync with ${diff.file_name}: ${diff.matching} interface(s), ${diff.model_interfaces} in the model.`
              : `${diff.matching} in sync · ${diff.changed} changed · ${diff.missing} missing in file · ${diff.extra} only in file (${diff.file_name})`}
          </div>
          {differences.length > 0 && (
            <div className="table-wrap compact">
              <table>
                <thead>
                  <tr>
                    <th>Interface</th>
                    <th>Kind</th>
                    <th>Status</th>
                    <th>Model elements</th>
                    <th>File elements</th>
                    <th>Difference</th>
                  </tr>
                </thead>
                <tbody>
                  {differences.map((entry) => (
                    <tr key={entry.name}>
                      <td>
                        {entry.key ? (
                          <button
                            className="link"
                            onClick={() => onSelect(entry.key!)}
                          >
                            {entry.name}
                          </button>
                        ) : (
                          <>
                            {entry.name}{" "}
                            <span className="muted">(not generated)</span>
                          </>
                        )}
                      </td>
                      <td className="muted">
                        {entry.kind === "ClientServer"
                          ? "Client-Server"
                          : "Sender-Receiver"}
                      </td>
                      <td className="tone-warning">
                        {diffStatusLabel(entry.status)}
                      </td>
                      <td>{entry.model_elements}</td>
                      <td>{entry.file_elements}</td>
                      <td>
                        <DiffDetails entry={entry} />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
    </div>
  );
}

function DiffDetails({ entry }: { entry: InterfaceDiffEntry }) {
  const changed = entry.elements
    .filter((element) => element.status !== "Match")
    .slice(0, 4);
  return (
    <div className="diff-list">
      {changed.map((element) => (
        <div key={element.name}>
          <strong>{element.name}</strong> {describeElement(element)}
        </div>
      ))}
      {entry.elements.filter((element) => element.status !== "Match").length >
        changed.length && (
        <span className="muted">
          +
          {entry.elements.filter((element) => element.status !== "Match")
            .length - changed.length}{" "}
          more
        </span>
      )}
    </div>
  );
}

function describeElement(element: ElementDiff): string {
  switch (element.status) {
    case "TypeChanged":
      return `type ${element.model_type ?? "—"} → ${element.file_type ?? "—"}`;
    case "MissingInFile":
      return "missing in file";
    case "OnlyInFile":
      return "only in file";
    default:
      return "match";
  }
}

function diffStatusLabel(status: InterfaceDiffEntry["status"]): string {
  switch (status) {
    case "Changed":
      return "Changed";
    case "MissingInFile":
      return "Missing in file";
    case "OnlyInFile":
      return "Only in file";
    default:
      return "Match";
  }
}

function PortMap({
  ecus,
  onSelect,
}: {
  ecus: ExportEcuPorts[];
  onSelect: (key: Key) => void;
}) {
  if (ecus.length === 0) return null;
  const downloadCsv = () => {
    const rows: string[][] = [
      ["Ecu", "Direction", "Interface", "Package", "Name", "Exported", "Note"],
    ];
    for (const ecu of ecus) {
      for (const port of ecu.sent) {
        rows.push([
          ecu.name,
          "Tx",
          port.name,
          port.package,
          port.elements.join("; "),
          port.exported ? "yes" : "no",
          "",
        ]);
      }
      for (const port of ecu.received) {
        rows.push([
          ecu.name,
          "Rx",
          port.name,
          port.package,
          port.elements.join("; "),
          port.exported ? "yes" : "no",
          "",
        ]);
      }
      for (const port of ecu.provided_services) {
        rows.push([
          ecu.name,
          "Server",
          port.name,
          "",
          "",
          "yes",
          `service ${port.service_id}/${port.instance_id}`,
        ]);
      }
      for (const port of ecu.required_services) {
        rows.push([
          ecu.name,
          "Client",
          port.name,
          "",
          "",
          "yes",
          `service ${port.service_id}/${port.instance_id}${
            port.event_groups.length > 0
              ? ` · groups ${port.event_groups.join(", ")}`
              : ""
          }`,
        ]);
      }
      for (const item of ecu.missing) {
        rows.push([ecu.name, "Missing", "", "", item.name, "no", item.reason]);
      }
    }
    download("port-map.csv", `\uFEFF${toCsv(rows)}`, "text/csv;charset=utf-8");
  };
  return (
    <div className="panel">
      <div className="panel-head">
        <h3>ECU port map</h3>
        <button type="button" onClick={downloadCsv}>
          Download CSV
        </button>
      </div>
      <p className="hint">
        The interfaces each selected ECU needs as a component port in System
        Composer. Interfaces are exported here; the component, its ports and its
        behavior are built in System Composer. A missing entry is a signal that
        reaches the ECU but has no generated data element to bind.
      </p>
      <div className="table-wrap compact port-map">
        <table>
          <thead>
            <tr>
              <th>ECU</th>
              <th>Send (Tx)</th>
              <th>Receive (Rx)</th>
              <th>Server (provides)</th>
              <th>Client (requires)</th>
              <th>Missing interface</th>
            </tr>
          </thead>
          <tbody>
            {ecus.map((ecu) => (
              <tr key={`${ecu.key.kind}-${ecu.key.id}`}>
                <td>
                  <button className="link" onClick={() => onSelect(ecu.key)}>
                    {ecu.name}
                  </button>
                </td>
                <td>
                  <PortList ports={ecu.sent} onSelect={onSelect} />
                </td>
                <td>
                  <PortList ports={ecu.received} onSelect={onSelect} />
                </td>
                <td>
                  <ServicePortList ports={ecu.provided_services} />
                </td>
                <td>
                  <ServicePortList ports={ecu.required_services} />
                </td>
                <td>
                  <MissingList items={ecu.missing} onSelect={onSelect} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function GatewayMapping({
  routes,
}: {
  routes: ExportPlan["gateway_routes"];
}) {
  if (routes.length === 0) return null;
  const cycle = (value: number | null) => (value == null ? "—" : `${value} ms`);
  return (
    <div className="panel">
      <h3>Gateway mapping</h3>
      <p className="hint">
        Cross-network PDU routes stay in the matrix and in the Gateways CSV; the
        interface ARXML does not carry them.
      </p>
      <div className="table-wrap compact">
        <table>
          <thead>
            <tr>
              <th>Gateway</th>
              <th>Source</th>
              <th>Source cycle</th>
              <th>Target</th>
              <th>Target cycle</th>
            </tr>
          </thead>
          <tbody>
            {routes.map((route, index) => (
              <tr key={`${route.gateway}-${route.source_pdu}-${route.target_pdu}-${index}`}>
                <td>{route.gateway}</td>
                <td className="muted">
                  {route.source_network} · {route.source_pdu}
                </td>
                <td>{cycle(route.source_cycle_ms)}</td>
                <td className="muted">
                  {route.target_network} · {route.target_pdu}
                </td>
                <td>{cycle(route.target_cycle_ms)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function ServiceMapping({
  services,
}: {
  services: ExportPlan["services"];
}) {
  if (services.length === 0) return null;
  return (
    <div className="panel">
      <h3>SOME/IP services</h3>
      <p className="hint">
        Method deployments become Client-Server interface operations; event
        groups stay in the matrix and service discovery timing is not exported.
      </p>
      <div className="table-wrap compact">
        <table>
          <thead>
            <tr>
              <th>Service</th>
              <th>Service / Instance</th>
              <th>Version</th>
              <th>Provider</th>
              <th>Event groups / events</th>
              <th>Fields / consumers</th>
              <th>Methods / args</th>
              <th>Client-Server</th>
            </tr>
          </thead>
          <tbody>
            {services.map((service) => (
              <tr key={`${service.service_id}-${service.instance_id}`}>
                <td>{service.name}</td>
                <td className="muted">
                  {`0x${service.service_id.toString(16).toUpperCase()}`} /{" "}
                  {service.instance_id}
                </td>
                <td>
                  {service.major_version}.{service.minor_version}
                </td>
                <td>{service.provider ?? "—"}</td>
                <td>
                  {service.event_groups} / {service.events}
                </td>
                <td>
                  {service.fields} / {service.consumers}
                </td>
                <td>
                  {service.methods} / {service.arguments}
                </td>
                <td>{service.exported ? "yes" : "events only"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function ServicePortList({
  ports,
}: {
  ports: ExportPlan["ecus"][number]["provided_services"];
}) {
  if (ports.length === 0) return <span className="muted">—</span>;
  return (
    <div className="port-list">
      {ports.map((port) => (
        <span
          className="port-chip"
          key={`${port.name}-${port.event_groups.join(",")}`}
          title={`service ${port.service_id}/${port.instance_id}${
            port.event_groups.length > 0
              ? ` · event groups ${port.event_groups.join(", ")}`
              : ""
          }`}
        >
          {port.name}
        </span>
      ))}
    </div>
  );
}

function PortList({
  ports,
  onSelect,
}: {
  ports: ExportPort[];
  onSelect: (key: Key) => void;
}) {
  if (ports.length === 0) return <span className="muted">—</span>;
  return (
    <div className="port-list">
      {ports.map((port) => (
        <button
          key={`${port.key.kind}-${port.key.id}`}
          className="link port-chip"
          title={`${port.package} · ${port.elements.join(", ")}${
            port.exported ? "" : " · not exported"
          }`}
          onClick={() => onSelect(port.key)}
        >
          {port.name}
          <span className="muted"> · {port.elements.length}</span>
          {!port.exported && <span className="muted"> (out)</span>}
        </button>
      ))}
    </div>
  );
}

function MissingList({
  items,
  onSelect,
}: {
  items: ExportMissing[];
  onSelect: (key: Key) => void;
}) {
  if (items.length === 0) return <span className="muted">—</span>;
  const shown = items.slice(0, 3);
  return (
    <div className="port-list">
      {shown.map((item) => (
        <button
          key={`${item.key.kind}-${item.key.id}`}
          className="link port-missing"
          title={item.reason}
          onClick={() => onSelect(item.key)}
        >
          {item.name}
        </button>
      ))}
      {items.length > shown.length && (
        <span
          className="muted"
          title={items
            .slice(shown.length)
            .map((item) => item.name)
            .join(", ")}
        >
          +{items.length - shown.length}
        </span>
      )}
    </div>
  );
}

function PlanGroup({
  title,
  items,
  onSelect,
}: {
  title: string;
  items: ExportPlan["interfaces"];
  onSelect: (key: Key) => void;
}) {
  return (
    <section className="panel">
      <h3>{title}</h3>
      {items.length === 0 ? (
        <p className="hint">Nothing.</p>
      ) : (
        <div className="plan-list">
          {items.map((item) => (
            <button key={`${item.key.kind}-${item.key.id}`} className="plan-item" onClick={() => onSelect(item.key)}>
              <span>{item.name}</span>
              <span className="muted">{item.detail}</span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

function VariantSignals({
  signals,
  onSelect,
}: {
  signals: ExportSignal[];
  onSelect: (key: Key) => void;
}) {
  if (signals.length === 0) return <span className="muted">—</span>;
  return (
    <div className="mux-signals">
      {signals.map((signal) => (
        <button
          key={`${signal.key.kind}-${signal.key.id}`}
          className="link"
          title={signal.exported ? undefined : "Not exported for the selected ECUs"}
          onClick={() => onSelect(signal.key)}
        >
          {signal.name}
          {!signal.exported ? " (not exported)" : ""}
        </button>
      ))}
    </div>
  );
}
