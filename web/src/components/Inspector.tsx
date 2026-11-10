import type { ElementEdit, InspectResponse, Key, Row, Value } from "../types";
import { isCatalogKind, isGeneratedKind, isMatrixKind } from "../pages";
import { groupLabel, rowLabel } from "../labels";
import { SearchSelect } from "./SearchSelect";

interface Props {
  inspect: InspectResponse | null;
  selected: Key | null;
  loading: boolean;
  types: { id: number; name: string }[];
  busy: boolean;
  collapsed: boolean;
  onToggle: () => void;
  onElementEdit: (id: number, edit: ElementEdit) => void;
  onDescriptionEdit: (key: Key, text: string) => void;
  onSelect: (key: Key) => void;
  onEdit: (key: Key) => void;
  onRename: (key: Key) => void;
  onDelete: (key: Key) => void;
  quickActions?: { label: string; onClick: () => void }[];
}

function InspectorHead({ onToggle }: { onToggle: () => void }) {
  return (
    <div className="inspector-head">
      <h2>属性</h2>
      <button
        type="button"
        className="inspector-toggle"
        title="收起属性面板"
        aria-label="收起属性面板"
        onClick={onToggle}
      >
        ›
      </button>
    </div>
  );
}

export function Inspector({
  inspect,
  selected,
  loading,
  types,
  busy,
  collapsed,
  onToggle,
  onElementEdit,
  onDescriptionEdit,
  onSelect,
  onEdit,
  onRename,
  onDelete,
  quickActions = [],
}: Props) {
  if (collapsed) {
    return (
      <aside className="inspector inspector-collapsed">
        <button
          type="button"
          className="inspector-toggle"
          title="展开属性面板"
          aria-label="展开属性面板"
          onClick={onToggle}
        >
          ‹
        </button>
        <span className="inspector-collapsed-title">属性</span>
      </aside>
    );
  }
  if (selected == null) {
    return (
      <aside className="inspector">
        <InspectorHead onToggle={onToggle} />
        <p className="empty">选择一行以查看属性。</p>
      </aside>
    );
  }
  if (loading || inspect == null) {
    return (
      <aside className="inspector">
        <InspectorHead onToggle={onToggle} />
        <p className="empty">加载中…</p>
      </aside>
    );
  }

  const matrixKind = isMatrixKind(selected.kind);
  const catalogKind = isCatalogKind(selected.kind);
  const generatedKind = isGeneratedKind(selected.kind);
  const editable = matrixKind || catalogKind || generatedKind;

  return (
    <aside className="inspector">
      <InspectorHead onToggle={onToggle} />
      <div className="inspector-path">
        <span>{inspect.description || selected.kind}</span>
        {editable && (
          <span className="inspector-actions">
            <button onClick={() => onEdit(selected)}>编辑</button>
            {matrixKind && <button onClick={() => onRename(selected)}>重命名</button>}
            {!generatedKind && (
              <button className="danger" onClick={() => onDelete(selected)}>
                删除
              </button>
            )}
          </span>
        )}
        {quickActions.length > 0 && (
          <span className="inspector-quick-actions">
            {quickActions.map((action) => (
              <button key={action.label} onClick={action.onClick}>
                {action.label}
              </button>
            ))}
          </span>
        )}
      </div>
      {inspect.groups.map((group) => (
        <section className="inspector-group" key={group.title}>
          <h3>{groupLabel(group.title)}</h3>
          {group.rows.map((row, index) => (
            <div className="inspector-row" key={`${group.title}-${index}`}>
              <div className="inspector-label">{rowLabel(row.label)}</div>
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
          <h3>需要关注的原因</h3>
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
        placeholder="（无）"
        onChange={(value) => {
          if (value !== "") onElementEdit(id, { data_type: Number(value) });
        }}
        options={[
          ...(current === "" ? [{ value: "", label: "（无）" }] : []),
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
        placeholder="说明此对象的含义…"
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
  if ("Bool" in value) return <span className={value.Bool ? "yes" : "no"}>{value.Bool ? "是" : "否"}</span>;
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
  if ("Bool" in value) return value.Bool ? "是" : "否";
  if ("Ref" in value) return value.Ref.label;
  if ("Refs" in value) return value.Refs.map(([label]) => label).join(", ");
  return "";
}
