import type { ElementEdit, InspectResponse, Key, Row, Value } from "../types";
import { isCatalogKind, isGeneratedKind, isMatrixKind } from "../pages";
import { SearchSelect } from "./SearchSelect";

interface Props {
  inspect: InspectResponse | null;
  selected: Key | null;
  loading: boolean;
  types: { id: number; name: string }[];
  busy: boolean;
  onElementEdit: (id: number, edit: ElementEdit) => void;
  onDescriptionEdit: (key: Key, text: string) => void;
  onSelect: (key: Key) => void;
  onEdit: (key: Key) => void;
  onRename: (key: Key) => void;
  onDelete: (key: Key) => void;
}

export function Inspector({
  inspect,
  selected,
  loading,
  types,
  busy,
  onElementEdit,
  onDescriptionEdit,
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
  const generatedKind = isGeneratedKind(selected.kind);
  const editable = matrixKind || catalogKind || generatedKind;

  return (
    <aside className="inspector">
      <h2>PROPERTIES</h2>
      <div className="inspector-path">
        <span>{inspect.description || selected.kind}</span>
        {editable && (
          <span className="inspector-actions">
            <button onClick={() => onEdit(selected)}>Edit</button>
            {matrixKind && <button onClick={() => onRename(selected)}>Rename</button>}
            {!generatedKind && (
              <button className="danger" onClick={() => onDelete(selected)}>
                Delete
              </button>
            )}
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
                <FieldValue
                  row={row}
                  types={types}
                  busy={busy}
                  onElementEdit={onElementEdit}
                  onDescriptionEdit={onDescriptionEdit}
                  onSelect={onSelect}
                />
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

function FieldValue({
  row,
  types,
  busy,
  onElementEdit,
  onDescriptionEdit,
  onSelect,
}: {
  row: Row;
  types: { id: number; name: string }[];
  busy: boolean;
  onElementEdit: (id: number, edit: ElementEdit) => void;
  onDescriptionEdit: (key: Key, text: string) => void;
  onSelect: (key: Key) => void;
}) {
  if (row.editable === "None") {
    return <ValueView value={row.value} onSelect={onSelect} />;
  }
  if ("ElementName" in row.editable) {
    const id = row.editable.ElementName;
    const text = rowValueText(row);
    return (
      <input
        className="inline-edit"
        key={`name-${id}-${text}`}
        defaultValue={text}
        disabled={busy}
        onBlur={(event) => {
          const value = event.currentTarget.value.trim();
          if (value !== "" && value !== text) onElementEdit(id, { name: value });
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") (event.currentTarget as HTMLInputElement).blur();
        }}
      />
    );
  }
  if ("ElementType" in row.editable) {
    const id = row.editable.ElementType;
    const current =
      typeof row.value === "object" && row.value !== null && "Ref" in row.value
        ? String(row.value.Ref.target.id)
        : "";
    return (
      <SearchSelect
        value={current}
        disabled={busy}
        placeholder="(none)"
        onChange={(value) => {
          if (value !== "") onElementEdit(id, { data_type: Number(value) });
        }}
        options={[
          ...(current === "" ? [{ value: "", label: "(none)" }] : []),
          ...types.map((type) => ({
            value: String(type.id),
            label: type.name,
          })),
        ]}
      />
    );
  }
  if ("Description" in row.editable) {
    const key = row.editable.Description;
    const text = rowValueText(row);
    return (
      <textarea
        className="inline-edit description-edit"
        key={`description-${key.kind}-${key.id}-${text}`}
        defaultValue={text}
        rows={3}
        placeholder="Describe what this object means…"
        disabled={busy}
        onBlur={(event) => {
          const value = event.currentTarget.value.trim();
          if (value !== text.trim()) onDescriptionEdit(key, value);
        }}
      />
    );
  }
  if ("ElementComment" in row.editable) {
    const id = row.editable.ElementComment;
    const text = rowValueText(row);
    return (
      <input
        className="inline-edit"
        key={`comment-${id}-${text}`}
        defaultValue={text}
        disabled={busy}
        onBlur={(event) => {
          const value = event.currentTarget.value.trim();
          if (value !== text) onElementEdit(id, { comment: value });
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") (event.currentTarget as HTMLInputElement).blur();
        }}
      />
    );
  }
  return <ValueView value={row.value} onSelect={onSelect} />;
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
