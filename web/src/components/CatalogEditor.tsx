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
  onMerge?: (source: number, target: number) => Promise<string | null>;
}

export function CatalogEditor({ kind, editKey, snapshot, onClose, onSave, onMerge }: Props) {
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
  const [mergeTarget, setMergeTarget] = useState("");
  const [merging, setMerging] = useState(false);
  const [mergeError, setMergeError] = useState<string | null>(null);

  const conflicts =
    kind === "Unit" && unit
      ? snapshot.comm.units.filter(
          (item) =>
            item.id !== unit.id &&
            shortName.trim() !== "" &&
            item.short_name.toLowerCase() === shortName.trim().toLowerCase(),
        )
      : [];

  const merge = async () => {
    if (!unit || !onMerge || mergeTarget === "") return;
    const target = snapshot.comm.units.find((item) => item.id === Number(mergeTarget));
    if (!target) return;
    if (
      !window.confirm(
        `将单位“${unit.display_name}”合并到“${target.display_name}”，并删除前者？所有引用会改为后者。`,
      )
    ) {
      return;
    }
    setMerging(true);
    setMergeError(null);
    try {
      const message = await onMerge(unit.id, target.id);
      if (message) setMergeError(message);
      else onClose();
    } finally {
      setMerging(false);
    }
  };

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
          setError("文本表至少需要一个取值。");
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
          <h2>{editKey == null ? "新建" : "编辑"}{kind === "Unit" ? "单位" : "计算方法"}</h2>
          <button type="button" className="link" onClick={onClose}>关闭</button>
        </div>
        {kind === "Unit" ? (
          <div className="form-grid">
            <label className="field">
              <span>短名称</span>
              <input value={shortName} onInput={(e) => setShortName((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field">
              <span>显示名称</span>
              <input value={displayName} onInput={(e) => setDisplayName((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field span-2">
              <span>长名称</span>
              <input value={longName} onInput={(e) => setLongName((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field">
              <span>系数 SI → 单位</span>
              <input type="number" step="any" value={unitFactor} onInput={(e) => setUnitFactor((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field">
              <span>偏移 SI → 单位</span>
              <input type="number" step="any" value={unitOffset} onInput={(e) => setUnitOffset((e.currentTarget as HTMLInputElement).value)} />
            </label>
            {unit && onMerge && conflicts.length > 0 && (
              <div className="field span-2">
                <span>短名冲突</span>
                <p className="hint">
                  这些单位的短名与当前单位仅大小写不同。AUTOSAR CONSTR_2508 要求同一包内忽略大小写唯一，
                  可以把当前单位合并到其中一个。
                </p>
                <SearchSelect
                  value={mergeTarget}
                  onChange={setMergeTarget}
                  placeholder="选择要合并到的单位"
                  options={[
                    { value: "", label: "（选择目标单位）" },
                    ...conflicts.map((item) => ({
                      value: String(item.id),
                      label: `${item.display_name} (${item.short_name})`,
                    })),
                  ]}
                />
                <button
                  type="button"
                  className="danger"
                  disabled={mergeTarget === "" || merging}
                  onClick={() => void merge()}
                >
                  {merging ? "合并中…" : "合并并删除当前单位"}
                </button>
                {mergeError && <div className="form-error">{mergeError}</div>}
              </div>
            )}
          </div>
        ) : (
          <div className="form-grid">
            <label className="field span-2">
              <span>名称</span>
              <input value={name} onInput={(e) => setName((e.currentTarget as HTMLInputElement).value)} />
            </label>
            <label className="field">
              <span>类别</span>
              <select value={category} onChange={(e) => setCategory((e.currentTarget as HTMLSelectElement).value as CompuMethodCategory)}>
                <option value="Linear">线性</option>
                <option value="TextTable">文本表</option>
                <option value="ScaleLinearAndTextTable">线性 + 文本表</option>
              </select>
            </label>
            <label className="field">
              <span>单位</span>
              <SearchSelect
                value={unitId}
                onChange={setUnitId}
                placeholder="（无）"
                options={[
                  { value: "", label: "（无）" },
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
                  <span>系数</span>
                  <input type="number" step="any" value={factor} onInput={(e) => setFactor((e.currentTarget as HTMLInputElement).value)} />
                </label>
                <label className="field">
                  <span>偏移</span>
                  <input type="number" step="any" value={offset} onInput={(e) => setOffset((e.currentTarget as HTMLInputElement).value)} />
                </label>
                <p className="hint span-2">
                  物理值 = 原始值 × 系数 + 偏移。
                  {category === "ScaleLinearAndTextTable" &&
                    " 下表中的取值是该线性标定的精确例外。"}
                </p>
              </>
            )}
            {category !== "Linear" && (
              <div className="field span-2">
                <span>文本表</span>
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
                    添加取值
                  </button>
                </div>
                <p className="hint">
                  {category === "ScaleLinearAndTextTable"
                    ? "这些原始值映射为文本，而不走线性标定。"
                    : "原始整数映射为这些标签；系数和偏移不适用。"}
                </p>
              </div>
            )}
          </div>
        )}
        {error && <div className="form-error">{error}</div>}
        <div className="modal-actions">
          <button type="button" onClick={onClose}>取消</button>
          <button type="submit" className="primary" disabled={saving}>{saving ? "保存中…" : "保存"}</button>
        </div>
      </form>
    </div>
  );
}
