import { useState } from "preact/hooks";
import type {
  DataTypeEdit,
  ElementEdit,
  InterfaceEdit,
  Key,
  Snapshot,
} from "../types";
import { SearchSelect } from "./SearchSelect";

export type GeneratedKind = "Interface" | "DataElement" | "DataType";

export type GeneratedEdit =
  | { kind: "Interface"; edit: InterfaceEdit }
  | { kind: "DataElement"; edit: ElementEdit & { id: number } }
  | { kind: "DataType"; edit: DataTypeEdit };

interface Props {
  kind: GeneratedKind;
  editKey: Key | null;
  snapshot: Snapshot;
  onClose: () => void;
  onSave: (payload: GeneratedEdit) => Promise<string | null>;
}

const BASE_TYPES = [
  "boolean",
  "sint8",
  "uint8",
  "sint16",
  "uint16",
  "sint32",
  "uint32",
  "sint64",
  "uint64",
  "float32",
  "float64",
];

export function GeneratedEditor({ kind, editKey, snapshot, onClose, onSave }: Props) {
  const element =
    kind === "DataElement"
      ? snapshot.model.elements.find((item) => item.id === editKey?.id)
      : undefined;
  const type =
    kind === "DataType"
      ? snapshot.model.types.find((item) => item.id === editKey?.id)
      : undefined;
  const iface =
    kind === "Interface"
      ? snapshot.model.interfaces.find((item) => item.id === editKey?.id)
      : undefined;

  const [name, setName] = useState(element?.name ?? type?.name ?? iface?.name ?? "");
  const [interfaceId, setInterfaceId] = useState(
    element?.interface_id?.toString() ?? "",
  );
  const [dataTypeId, setDataTypeId] = useState(
    element?.data_type?.toString() ?? "",
  );
  const [comment, setComment] = useState(element?.note ?? "");
  const [baseType, setBaseType] = useState(type?.impl_type ?? "uint8");
  const [unit, setUnit] = useState(type?.unit ?? "");
  const [factor, setFactor] = useState(String(type?.factor ?? 1));
  const [offset, setOffset] = useState(String(type?.offset ?? 0));
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const label =
    kind === "DataElement"
      ? "数据元素"
      : kind === "DataType"
        ? "数据类型"
        : kind === "Interface"
          ? "接口"
          : kind;

  const submit = async (event: Event) => {
    event.preventDefault();
    let problem: string | null = null;
    if (name.trim() === "") problem = `请填写${label}的名称。`;
    let payload: GeneratedEdit | null = null;
    if (kind === "Interface" && iface) {
      payload = { kind, edit: { id: iface.id, name: name.trim() } };
    } else if (kind === "DataElement" && element) {
      if (interfaceId === "") problem = "数据元素需要接口。";
      if (dataTypeId === "") problem = "数据元素需要数据类型。";
      payload = {
        kind,
        edit: {
          id: element.id,
          name: name.trim(),
          interface: Number(interfaceId),
          data_type: Number(dataTypeId),
          comment: comment.trim(),
        },
      };
    } else if (kind === "DataType" && type) {
      const factorValue = Number(factor);
      const offsetValue = Number(offset);
      if (!Number.isFinite(factorValue) || factorValue === 0) {
        problem = "系数必须是有限且非零的数字。";
      }
      if (!Number.isFinite(offsetValue)) {
        problem = "偏移必须是有限数字。";
      }
      payload = {
        kind,
        edit: {
          id: type.id,
          name: name.trim(),
          base_type: baseType,
          unit: unit.trim() === "" ? null : unit.trim(),
          factor: factorValue,
          offset: offsetValue,
        },
      };
    }
    if (problem || payload == null) {
      setError(problem ?? "该对象已不在模型中。");
      return;
    }
    setError(null);
    setSaving(true);
    try {
      const message = await onSave(payload);
      if (message) setError(message);
      else onClose();
    } finally {
      setSaving(false);
    }
  };

  const baseOptions = BASE_TYPES.includes(baseType)
    ? BASE_TYPES
    : [baseType, ...BASE_TYPES];

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <form className="modal" onSubmit={submit}>
        <div className="modal-head">
          <h2>编辑{label}</h2>
          <button type="button" className="link" onClick={onClose}>
            关闭
          </button>
        </div>
        <div className="form-grid">
          <label className="field span-2">
            <span>名称</span>
            <input
              autoFocus
              value={name}
              onInput={(event) => setName((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          {kind === "DataElement" && element && (
            <>
              <label className="field">
                <span>接口</span>
                <SearchSelect
                  value={interfaceId}
                  onChange={setInterfaceId}
                  placeholder="选择接口…"
                  options={snapshot.model.interfaces.map((item) => ({
                    value: String(item.id),
                    label: item.name,
                  }))}
                />
              </label>
              <label className="field">
                <span>数据类型</span>
                <SearchSelect
                  value={dataTypeId}
                  onChange={setDataTypeId}
                  placeholder="选择数据类型…"
                  options={snapshot.model.types.map((item) => ({
                    value: String(item.id),
                    label: item.name,
                  }))}
                />
              </label>
              <label className="field span-2">
                <span>备注</span>
                <input
                  value={comment}
                  placeholder="可选备注，重新生成后保留"
                  onInput={(event) =>
                    setComment((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
            </>
          )}
          {kind === "DataType" && type && (
            <>
              <label className="field">
                <span>基础类型</span>
                <select
                  value={baseType}
                  onChange={(event) => setBaseType(event.currentTarget.value)}
                >
                  {baseOptions.map((item) => (
                    <option value={item} key={item}>
                      {item}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>单位</span>
                <input
                  value={unit}
                  placeholder="（无）"
                  onInput={(event) =>
                    setUnit((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>系数</span>
                <input
                  type="number"
                  step="any"
                  value={factor}
                  onInput={(event) =>
                    setFactor((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>偏移</span>
                <input
                  type="number"
                  step="any"
                  value={offset}
                  onInput={(event) =>
                    setOffset((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <div className="field span-2">
                <span className="inline-note">
                  {type.values.length > 0
                    ? `文本表包含 ${type.values.length} 个值；请到源信号或计算方法中编辑。`
                    : "该类型没有文本表。"}
                </span>
              </div>
            </>
          )}
          {error && <div className="form-error span-2">{error}</div>}
        </div>
        <div className="modal-actions">
          <button type="button" disabled={saving} onClick={onClose}>
            取消
          </button>
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "保存中…" : "保存修改"}
          </button>
        </div>
      </form>
    </div>
  );
}
