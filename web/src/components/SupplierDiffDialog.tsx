import { useState } from "preact/hooks";
import { download } from "../api";
import { toCsv } from "../csv";
import type { MergeSelection, SupplierDiff } from "../types";

export function SupplierDiffDialog({
  report,
  onClose,
  onApply,
  onAddAll,
}: {
  report: SupplierDiff;
  onClose: () => void;
  onApply: (rows: MergeSelection[]) => Promise<string | null>;
  onAddAll: () => Promise<string | null>;
}) {
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [applying, setApplying] = useState(false);
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const applicable = report.rows.filter(
    (row) => row.status === "Changed" || row.status === "Added",
  );
  const key = (kind: string, name: string) => `${kind}\u0000${name}`;
  const toggle = (kind: string, name: string) => {
    setSelected((current) => {
      const next = new Set(current);
      const item = key(kind, name);
      if (next.has(item)) next.delete(item);
      else next.add(item);
      return next;
    });
  };
  const selectAll = () => {
    setSelected(new Set(applicable.map((row) => key(row.kind, row.name))));
  };

  const apply = async () => {
    const rows: MergeSelection[] = applicable
      .filter((row) => selected.has(key(row.kind, row.name)))
      .map((row) => ({ kind: row.kind, name: row.name }));
    if (rows.length === 0) {
      setError("Select at least one added or changed object.");
      return;
    }
    setApplying(true);
    setError(null);
    const problem = await onApply(rows);
    setApplying(false);
    if (problem) setError(problem);
    else onClose();
  };

  const addAll = async () => {
    setAdding(true);
    setError(null);
    const problem = await onAddAll();
    setAdding(false);
    if (problem) setError(problem);
    else onClose();
  };

  const downloadCsv = () => {
    download(
      "supplier-diff.csv",
      toCsv([
        ["Kind", "Name", "Status", "Changes"],
        ...report.rows.map((row) => [
          row.kind,
          row.name,
          row.status,
          row.changes.join("; "),
        ]),
      ]),
      "text/csv;charset=utf-8",
    );
  };

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !applying) onClose();
      }}
    >
      <div className="modal frame-modal">
        <div className="modal-head">
          <h2>Supplier file compare</h2>
          <button type="button" className="link" disabled={applying} onClick={onClose}>
            close
          </button>
        </div>
        <p className="hint">
          Compared <strong>{report.file}</strong> with the current master matrix.{" "}
          <em>Missing</em> means the object is in the master matrix but not in the
          supplier file, which may be intentional for a partial extract. Only
          <em>Added</em> and <em>Changed</em> rows can be applied individually;
          dependencies of selected new objects are added with them. Conflict and
          Missing rows stay read-only.
        </p>
        <div className="comm-stats">
          <span>{report.added} added</span>
          <span>{report.changed} changed</span>
          <span>{report.conflicts} conflicts</span>
          <span>{report.missing} missing</span>
          <span>{report.unchanged} unchanged</span>
          {applicable.length > 0 && (
            <button type="button" className="link" onClick={selectAll}>
              Select all applicable
            </button>
          )}
        </div>
        <div className="table-wrap compact" style={{ maxHeight: "46vh" }}>
          <table>
            <thead>
              <tr>
                <th />
                <th>Kind</th>
                <th>Name</th>
                <th>Status</th>
                <th>Changes</th>
              </tr>
            </thead>
            <tbody>
              {report.rows.map((row) => {
                const item = key(row.kind, row.name);
                return (
                  <tr key={`${row.kind}-${row.name}-${row.status}`}>
                    <td>
                      {(row.status === "Changed" || row.status === "Added") && (
                        <input
                          type="checkbox"
                          checked={selected.has(item)}
                          aria-label={`Apply ${row.kind} ${row.name}`}
                          onChange={() => toggle(row.kind, row.name)}
                        />
                      )}
                    </td>
                    <td>{row.kind}</td>
                    <td>{row.name}</td>
                    <td
                      className={
                        row.status === "Added"
                          ? "tone-success"
                          : row.status === "Missing"
                            ? "tone-danger"
                            : row.status === "Conflict"
                              ? "tone-warning"
                              : undefined
                      }
                    >
                      {row.status}
                    </td>
                    <td style={{ whiteSpace: "normal" }}>
                      {row.changes.length > 0 ? row.changes.join("; ") : "—"}
                    </td>
                  </tr>
                );
              })}
              {report.rows.length === 0 && (
                <tr>
                  <td colSpan={5} className="muted">
                    No differences.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        {error && <div className="form-error">{error}</div>}
        <div className="modal-actions">
          <button type="button" disabled={applying || adding} onClick={downloadCsv}>
            Download CSV
          </button>
          <button type="button" disabled={applying || adding} onClick={onClose}>
            Close
          </button>
          {report.added > 0 && (
            <button
              type="button"
              disabled={applying || adding}
              onClick={() => void addAll()}
            >
              {adding ? "Adding…" : "Add all new objects"}
            </button>
          )}
          <button
            type="button"
            className="primary"
            disabled={applying || adding || selected.size === 0}
            onClick={() => void apply()}
          >
            {applying ? "Applying…" : "Apply selected"}
          </button>
        </div>
      </div>
    </div>
  );
}
