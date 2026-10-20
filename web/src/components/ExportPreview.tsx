import type { ExportPlan, Key } from "../types";

interface Props {
  plan: ExportPlan | null;
  summary: string;
  busy: boolean;
  onExport: () => void;
  onSelect: (key: Key) => void;
}

export function ExportPreview({ plan, summary, busy, onExport, onSelect }: Props) {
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
        <button className="primary" disabled={disabled} title={title} onClick={onExport}>
          Export ARXML
        </button>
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
      <div className="overview-row">
        <PlanGroup title="Interfaces" items={plan.interfaces} onSelect={onSelect} />
        <PlanGroup title="Data elements" items={plan.elements} onSelect={onSelect} />
      </div>
      <PlanGroup title="Data types" items={plan.types} onSelect={onSelect} />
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
