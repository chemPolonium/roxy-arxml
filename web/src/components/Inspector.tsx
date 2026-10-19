import type { InspectResponse, Key, Row, Value } from "../types";
import { isCatalogKind, isMatrixKind } from "../pages";

interface Props {
  inspect: InspectResponse | null;
  selected: Key | null;
  loading: boolean;
  onSelect: (key: Key) => void;
  onEdit: (key: Key) => void;
  onRename: (key: Key) => void;
  onDelete: (key: Key) => void;
}

export function Inspector({
  inspect,
  selected,
  loading,
  onSelect,
  onEdit,
  onRename,
  onDelete,
}: Props) {
  if (selected == null) {
    return (
      <aside className="inspector">
        <h2>PROPERTIES</h2>
        <p className="empty">Select a row to inspect it.</p>
      </aside>
    );
  }
  if (loading || inspect == null) {
    return (
      <aside className="inspector">
        <h2>PROPERTIES</h2>
        <p className="empty">Loading…</p>
      </aside>
    );
  }

  const matrixKind = isMatrixKind(selected.kind);
  const catalogKind = isCatalogKind(selected.kind);
  const editable = matrixKind || catalogKind;

  return (
    <aside className="inspector">
      <h2>PROPERTIES</h2>
      <div className="inspector-path">
        <span>{inspect.description || selected.kind}</span>
        {editable && (
          <span className="inspector-actions">
            <button onClick={() => onEdit(selected)}>Edit</button>
            {matrixKind && <button onClick={() => onRename(selected)}>Rename</button>}
            <button className="danger" onClick={() => onDelete(selected)}>
              Delete
            </button>
          </span>
        )}
      </div>
      {inspect.groups.map((group) => (
        <section className="inspector-group" key={group.title}>
          <h3>{group.title}</h3>
          {group.rows.map((row, index) => (
            <div className="inspector-row" key={`${group.title}-${index}`}>
              <div className="inspector-label">{row.label}</div>
              <div className="inspector-value">
                <ValueView value={row.value} onSelect={onSelect} />
              </div>
            </div>
          ))}
        </section>
      ))}
      {inspect.notes.length > 0 && (
        <section className="inspector-group">
          <h3>Why This Needs Attention</h3>
          {inspect.notes.map((note) => (
            <div className={`note tone-${note.severity.toLowerCase()}`} key={note.code + note.message}>
              <strong>{note.code}</strong> {note.message}
            </div>
          ))}
        </section>
      )}
    </aside>
  );
}

function ValueView({ value, onSelect }: { value: Value; onSelect: (key: Key) => void }) {
  if (value === "Empty") return <span className="muted">—</span>;
  if ("Text" in value) return <>{value.Text || "—"}</>;
  if ("Bool" in value) return <span className={value.Bool ? "yes" : "no"}>{value.Bool ? "yes" : "no"}</span>;
  if ("Ref" in value) {
    return (
      <button className="link" onClick={() => onSelect(value.Ref.target)}>
        {value.Ref.label}
      </button>
    );
  }
  return (
    <div className="ref-list">
      {value.Refs.map(([label, key]) => (
        <button
          className="link"
          key={`${key.kind}-${key.id}`}
          onClick={() => onSelect(key)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

export function rowValueText(row: Row): string {
  const value = row.value;
  if (value === "Empty") return "";
  if ("Text" in value) return value.Text;
  if ("Bool" in value) return value.Bool ? "yes" : "no";
  if ("Ref" in value) return value.Ref.label;
  if ("Refs" in value) return value.Refs.map(([label]) => label).join(", ");
  return "";
}
