import { Fragment } from "preact";
import { useState } from "preact/hooks";
import { download } from "../api";
import { toCsv } from "../csv";
import type { MergeSelection, SupplierDiff, SupplierDiffRow } from "../types";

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
  const [fields, setFields] = useState<Record<string, Set<string>>>({});
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [applying, setApplying] = useState(false);
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const applicable = report.rows.filter(
    (row) => row.status === "Changed" || row.status === "Added",
  );
  const key = (kind: string, name: string) => `${kind}\u0000${name}`;
  const mergeable = (row: SupplierDiffRow) =>
    (row.fields ?? []).filter((field) => field.mergeable).map((field) => field.label);

  const toggleRow = (row: SupplierDiffRow) => {
    const item = key(row.kind, row.name);
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(item)) next.delete(item);
      else next.add(item);
      return next;
    });
    setFields((current) => {
      const next = { ...current };
      if (next[item]) delete next[item];
      else if (row.status === "Changed") next[item] = new Set(mergeable(row));
      return next;
    });
  };

  const toggleField = (row: SupplierDiffRow, label: string) => {
    const item = key(row.kind, row.name);
    setFields((current) => {
      const next = { ...current };
      const choice = new Set(next[item] ?? []);
      if (choice.has(label)) choice.delete(label);
      else choice.add(label);
      next[item] = choice;
      return next;
    });
  };

  const toggleExpanded = (row: SupplierDiffRow) => {
    const item = key(row.kind, row.name);
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(item)) next.delete(item);
      else next.add(item);
      return next;
    });
  };

  const selectAll = () => {
    const rows = new Set(applicable.map((row) => key(row.kind, row.name)));
    const choices: Record<string, Set<string>> = {};
    for (const row of applicable) {
      if (row.status === "Changed") {
        choices[key(row.kind, row.name)] = new Set(mergeable(row));
      }
    }
    setSelected(rows);
    setFields(choices);
  };

  const apply = async () => {
    const rows: MergeSelection[] = [];
    for (const row of applicable) {
      const item = key(row.kind, row.name);
      if (!selected.has(item)) continue;
      const mergeableFields = mergeable(row);
      if (row.status === "Changed" && mergeableFields.length > 0) {
        const chosen = mergeableFields.filter((label) =>
          fields[item]?.has(label),
        );
        if (chosen.length === 0) {
          setError(
            `${row.kind} ${row.name}：请至少选择一个字段，或取消选择该对象。`,
          );
          return;
        }
        rows.push({ kind: row.kind, name: row.name, fields: chosen });
      } else {
        rows.push({ kind: row.kind, name: row.name });
      }
    }
    if (rows.length === 0) {
      setError("请至少选择一个新增或已更改的对象。");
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
          <h2>供应商文件比较</h2>
          <button type="button" className="link" disabled={applying} onClick={onClose}>
            关闭
          </button>
        </div>
        <p className="hint">
          已将 <strong>{report.file}</strong> 与当前主矩阵进行比较。<em>缺失</em> 表示该对象存在于主矩阵但不在供应商文件中，对于部分抽取可能是正常的。只有
          <em>新增</em> 和 <em>已更改</em> 行可以应用；已更改的对象可以展开后只取部分字段，未勾选的字段保留主矩阵的值。所选新对象的依赖会一并添加。冲突和缺失行保持只读。
        </p>
        <div className="comm-stats">
          <span>{report.added} 个新增</span>
          <span>{report.changed} 个已更改</span>
          <span>{report.conflicts} 个冲突</span>
          <span>{report.missing} 个缺失</span>
          <span>{report.unchanged} 个未更改</span>
          {applicable.length > 0 && (
            <button type="button" className="link" onClick={selectAll}>
              全选可应用项
            </button>
          )}
        </div>
        <div className="table-wrap compact" style={{ maxHeight: "46vh" }}>
          <table>
            <thead>
              <tr>
                <th />
                <th>种类</th>
                <th>名称</th>
                <th>状态</th>
                <th>变更</th>
              </tr>
            </thead>
            <tbody>
              {report.rows.map((row) => {
                const item = key(row.kind, row.name);
                const changedFields = row.fields ?? [];
                return (
                  <Fragment key={`${row.kind}-${row.name}`}>
                    <tr>
                      <td>
                        {(row.status === "Changed" || row.status === "Added") && (
                          <input
                            type="checkbox"
                            checked={selected.has(item)}
                            aria-label={`应用 ${row.kind} ${row.name}`}
                            onChange={() => toggleRow(row)}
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
                        {statusLabel(row.status)}
                      </td>
                      <td style={{ whiteSpace: "normal" }}>
                        {changedFields.length > 0 ? (
                          <button
                            type="button"
                            className="link"
                            onClick={() => toggleExpanded(row)}
                          >
                            {expanded.has(item) ? "收起字段" : `字段 (${changedFields.length})`}
                          </button>
                        ) : null}{" "}
                        {row.changes.length > 0 ? row.changes.join("; ") : "—"}
                      </td>
                    </tr>
                    {expanded.has(item) && changedFields.length > 0 && (
                      <tr>
                        <td colSpan={5}>
                          <table className="supplier-field-table">
                            <thead>
                              <tr>
                                <th />
                                <th>字段</th>
                                <th>主矩阵</th>
                                <th>供应商</th>
                                <th />
                              </tr>
                            </thead>
                            <tbody>
                              {changedFields.map((field) => (
                                <tr key={field.label}>
                                  <td>
                                    <input
                                      type="checkbox"
                                      disabled={!field.mergeable || !selected.has(item)}
                                      checked={
                                        field.mergeable &&
                                        selected.has(item) &&
                                        (fields[item]?.has(field.label) ?? false)
                                      }
                                      aria-label={`合并字段 ${field.label}`}
                                      onChange={() => toggleField(row, field.label)}
                                    />
                                  </td>
                                  <td>{field.label}</td>
                                  <td>{field.before}</td>
                                  <td>{field.after}</td>
                                  <td className="muted">
                                    {field.mergeable ? null : "只能整对象合并"}
                                  </td>
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </td>
                      </tr>
                    )}
                  </Fragment>
                );
              })}
              {report.rows.length === 0 && (
                <tr>
                  <td colSpan={5} className="muted">
                    无差异。
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        {error && <div className="form-error">{error}</div>}
        <div className="modal-actions">
          <button type="button" disabled={applying || adding} onClick={downloadCsv}>
            下载 CSV
          </button>
          <button type="button" disabled={applying || adding} onClick={onClose}>
            关闭
          </button>
          {report.added > 0 && (
            <button
              type="button"
              disabled={applying || adding}
              onClick={() => void addAll()}
            >
              {adding ? "添加中…" : "添加所有新对象"}
            </button>
          )}
          <button
            type="button"
            className="primary"
            disabled={applying || adding || selected.size === 0}
            onClick={() => void apply()}
          >
            {applying ? "应用中…" : "应用所选"}
          </button>
        </div>
      </div>
    </div>
  );
}

function statusLabel(status: SupplierDiff["rows"][number]["status"]): string {
  switch (status) {
    case "Added":
      return "新增";
    case "Changed":
      return "已更改";
    case "Missing":
      return "缺失";
    case "Conflict":
      return "冲突";
    default:
      return status;
  }
}
