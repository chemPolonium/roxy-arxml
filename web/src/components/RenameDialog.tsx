import { useEffect, useRef, useState } from "preact/hooks";

interface Props {
  kind: string;
  current: string;
  note?: string;
  onClose: () => void;
  onSave: (name: string) => Promise<string | null>;
}

export function RenameDialog({ kind, current, note, onClose, onSave }: Props) {
  const [name, setName] = useState(current);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !saving) {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [saving, onClose]);

  const unchanged = name.trim() === current;

  const submit = async (event: Event) => {
    event.preventDefault();
    const next = name.trim();
    if (next === "") {
      setError(`${kind}需要名称。`);
      input.current?.focus();
      return;
    }
    if (next === current) {
      onClose();
      return;
    }
    setSaving(true);
    setError(null);
    const problem = await onSave(next);
    setSaving(false);
    if (problem != null) {
      setError(problem);
      input.current?.focus();
    } else {
      onClose();
    }
  };

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !saving) onClose();
      }}
    >
      <form className="modal rename-modal" onSubmit={(event) => void submit(event)}>
        <div className="modal-head">
          <h2>重命名{kind}</h2>
          <button type="button" className="link" disabled={saving} onClick={onClose}>
            关闭
          </button>
        </div>
        <div className="form-grid">
          <label className="field span-2">
            <span>名称</span>
            <input
              ref={input}
              value={name}
              onInput={(event) => {
                setName((event.currentTarget as HTMLInputElement).value);
                setError(null);
              }}
            />
          </label>
          <span className="inline-note span-2">
            {note ??
              "只更改名称；引用和对象标识保持不变。"}
          </span>
          {error && <div className="form-error span-2">{error}</div>}
        </div>
        <div className="modal-actions">
          <button type="button" disabled={saving} onClick={onClose}>
            取消
          </button>
          <button
            type="submit"
            className="primary"
            disabled={saving || name.trim() === "" || unchanged}
          >
            {saving ? "重命名中…" : "重命名"}
          </button>
        </div>
      </form>
    </div>
  );
}
