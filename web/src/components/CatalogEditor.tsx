import { useState } from "preact/hooks";
import type { CompuMethod, CompuMethodCategory, Key, Snapshot, Unit } from "../types";
import { SearchSelect } from "./SearchSelect";

interface Props {
  kind: "Unit" | "CompuMethod";
  editKey: Key | null;
  snapshot: Snapshot;
  onClose: () => void;
  onSave: (
    payload:
      | (Omit<Unit, "id"> & { id?: number })
      | (Omit<CompuMethod, "id"> & { id?: number }),
  ) => Promise<string | null>;
}

export function CatalogEditor({ kind, editKey, snapshot, onClose, onSave }: Props) {
  const unit = kind === "Unit" ? snapshot.comm.units.find((item) => item.id === editKey?.id) : undefined;
  const method =
    kind === "CompuMethod"
      ? snapshot.comm.compu_methods.find((item) => item.id === editKey?.id)
      : undefined;

  const [shortName, setShortName] = useState(unit?.short_name ?? "");
  const [longName, setLongName] = useState(unit?.long_name ?? "");
  const [displayName, setDisplayName] = useState(unit?.display_name ?? "");
  const [unitFactor, setUnitFactor] = useState(String(unit?.factor_si_to_unit ?? 1));
  const [unitOffset, setUnitOffset] = useState(String(unit?.offset_si_to_unit ?? 0));
  const [name, setName] = useState(method?.name ?? "");
  const [category, setCategory] = useState<CompuMethodCategory>(method?.category ?? "Linear");
  const [unitId, setUnitId] = useState(method?.unit != null ? String(method.unit) : "");
  const [factor, setFactor] = useState(String(method?.factor ?? 1));
  const [offset, setOffset] = useState(String(method?.offset ?? 0));
  const [values, setValues] = useState<{ value: string; label: string }[]>(
    method?.values.map(([value, label]) => ({ value: String(value), label })) ?? [],
  );
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async (event: Event) => {
    event.preventDefault();
    setError(null);
    setSaving(true);
    try {
      if (kind === "Unit") {
        const message = await onSave({
          ...(unit ? { id: unit.id } : {}),
          short_name: shortName.trim(),
          long_name: longName.trim(),
          display_name: displayName.trim(),
          factor_si_to_unit: Number(unitFactor) || 0,
          offset_si_to_unit: Number(unitOffset) || 0,
        });
        if (message) setError(message);
        else onClose();
      } else {
        const table: [number, string][] = [];
        for (const row of values) {
          if (row.value.trim() === "" && row.label.trim() === "") continue;
          table.push([Number(row.value), row.label.trim()]);
        }
        if (category !== "Linear" && table.length === 0) {
          setError("A text table needs at least one value.");
          return;
        }
        const textTable = category !== "Linear";
        const linear = category !== "TextTable";
        const message = await onSave({
          ...(method ? { id: method.id } : {}),
          name: name.trim(),
          category,
          unit: unitId === "" ? null : Number(unitId),
          factor: linear ? Number(factor) || 0 : 1,
          offset: linear ? Number(offset) || 0 : 0,
          values: textTable ? table : [],
        });
        if (message) setError(message);
        else onClose();
      }
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="modal-backdrop" onMouseDown={(event) => event.target === event.currentTarget && onClose()}>
      <form className="modal" onSubmit={(event) => void submit(event)}>
        <div className="modal-head">
          <h2>{editKey == null ? "New" : "Edit"} {kind === "Unit" ? "Unit" : "Compu Method"}</h2>
          <button type="button" className="link" onClick={onClose}>close</button>
        </div>
        {kind === "Unit" ? (
          <div className="form-grid">
            <label className="field">
              <span>Short name</span>
              <input value={shortName} onInput={(e) => setShortName((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field">
              <span>Display name</span>
              <input value={displayName} onInput={(e) => setDisplayName((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field span-2">
              <span>Long name</span>
              <input value={longName} onInput={(e) => setLongName((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field">
              <span>Factor SI → unit</span>
              <input type="number" step="any" value={unitFactor} onInput={(e) => setUnitFactor((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field">
              <span>Offset SI → unit</span>
              <input type="number" step="any" value={unitOffset} onInput={(e) => setUnitOffset((e.currentTarget as HTMLInputElement).value)} />
            </label>
          </div>
        ) : (
          <div className="form-grid">
            <label className="field span-2">
              <span>Name</span>
              <input value={name} onInput={(e) => setName((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field">
              <span>Category</span>
              <select value={category} onChange={(e) => setCategory((e.currentTarget as HTMLSelectElement).value as CompuMethodCategory)}>
                <option value="Linear">Linear</option>
                <option value="TextTable">Text Table</option>
                <option value="ScaleLinearAndTextTable">Linear + Text Table</option>
              </select>
            </label>
            <label className="field">
              <span>Unit</span>
              <SearchSelect
                value={unitId}
                onChange={setUnitId}
                placeholder="(none)"
                options={[
                  { value: "", label: "(none)" },
                  ...snapshot.comm.units.map((item) => ({
                    value: String(item.id),
                    label: item.display_name,
                  })),
                ]}
              />
            </label>
            {category !== "TextTable" && (
              <>
                <label className="field">
                  <span>Factor</span>
                  <input type="number" step="any" value={factor} onInput={(e) => setFactor((e.currentTarget as HTMLInputElement).value)} />
                </label>
                <label className="field">
                  <span>Offset</span>
                  <input type="number" step="any" value={offset} onInput={(e) => setOffset((e.currentTarget as HTMLInputElement).value)} />
                </label>
                <p className="hint span-2">
                  Physical value = raw value × factor + offset.
                  {category === "ScaleLinearAndTextTable" &&
                    " The table values below are exact exceptions to this linear scale."}
                </p>
              </>
            )}
            {category !== "Linear" && (
              <div className="field span-2">
                <span>Text table</span>
                <div className="value-rows">
                  {values.map((row, index) => (
                    <div className="value-row" key={index}>
                      <input className="value-code" type="number" value={row.value} onInput={(e) => {
                        const value = (e.currentTarget as HTMLInputElement).value;
                        setValues((rows) => rows.map((item, at) => at === index ? { ...item, value } : item));
                      }} />
                      <input className="value-label" value={row.label} onInput={(e) => {
                        const label = (e.currentTarget as HTMLInputElement).value;
                        setValues((rows) => rows.map((item, at) => at === index ? { ...item, label } : item));
                      }} />
                      <button type="button" className="row-button" onClick={() => setValues((rows) => rows.filter((_, at) => at !== index))}>×</button>
                    </div>
                  ))}
                </div>
                <div className="value-actions">
                  <button type="button" onClick={() => setValues((rows) => [...rows, { value: String(rows.length), label: "" }])}>
                    Add value
                  </button>
                </div>
                <p className="hint">
                  {category === "ScaleLinearAndTextTable"
                    ? "These raw values map to text instead of the linear scale."
                    : "Raw integers map to these labels; factor and offset do not apply."}
                </p>
              </div>
            )}
          </div>
        )}
        {error && <div className="form-error">{error}</div>}
        <div className="modal-actions">
          <button type="button" onClick={onClose}>Cancel</button>
          <button type="submit" className="primary" disabled={saving}>{saving ? "Saving…" : "Save"}</button>
        </div>
      </form>
    </div>
  );
}
