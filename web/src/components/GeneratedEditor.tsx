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
    kind === "DataElement" ? "Data Element" : kind === "DataType" ? "Data Type" : kind;

  const submit = async (event: Event) => {
    event.preventDefault();
    let problem: string | null = null;
    if (name.trim() === "") problem = `A ${label.toLowerCase()} needs a name.`;
    let payload: GeneratedEdit | null = null;
    if (kind === "Interface" && iface) {
      payload = { kind, edit: { id: iface.id, name: name.trim() } };
    } else if (kind === "DataElement" && element) {
      if (interfaceId === "") problem = "A data element needs an interface.";
      if (dataTypeId === "") problem = "A data element needs a data type.";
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
        problem = "Factor must be a finite, non-zero number.";
      }
      if (!Number.isFinite(offsetValue)) {
        problem = "Offset must be a finite number.";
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
      setError(problem ?? "This object is no longer in the model.");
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
          <h2>Edit {label}</h2>
          <button type="button" className="link" onClick={onClose}>
            close
          </button>
        </div>
        <div className="form-grid">
          <label className="field span-2">
            <span>Name</span>
            <input
              autoFocus
              value={name}
              onInput={(event) => setName((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          {kind === "DataElement" && element && (
            <>
              <label className="field">
                <span>Interface</span>
                <SearchSelect
                  value={interfaceId}
                  onChange={setInterfaceId}
                  placeholder="Select interface…"
                  options={snapshot.model.interfaces.map((item) => ({
                    value: String(item.id),
                    label: item.name,
                  }))}
                />
              </label>
              <label className="field">
                <span>Data type</span>
                <SearchSelect
                  value={dataTypeId}
                  onChange={setDataTypeId}
                  placeholder="Select data type…"
                  options={snapshot.model.types.map((item) => ({
                    value: String(item.id),
                    label: item.name,
                  }))}
                />
              </label>
              <label className="field span-2">
                <span>Note</span>
                <input
                  value={comment}
                  placeholder="Optional note kept across regeneration"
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
                <span>Base type</span>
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
                <span>Unit</span>
                <input
                  value={unit}
                  placeholder="(none)"
                  onInput={(event) =>
                    setUnit((event.currentTarget as HTMLInputElement).value)
                  }
                />
              </label>
              <label className="field">
                <span>Factor</span>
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
                <span>Offset</span>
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
                    ? `Text table with ${type.values.length} values; edit it on the source signal or Compu Method.`
                    : "No text table on this type."}
                </span>
              </div>
            </>
          )}
          {error && <div className="form-error span-2">{error}</div>}
        </div>
        <div className="modal-actions">
          <button type="button" disabled={saving} onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "Saving…" : "Save changes"}
          </button>
        </div>
      </form>
    </div>
  );
}
