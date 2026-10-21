import { useMemo, useState } from "preact/hooks";
import type { Key } from "../types";
import type { TableModel, Tone } from "../pages";

interface Props {
  model: TableModel;
  selected: Key | null;
  filter: string;
  onSelect: (key: Key) => void;
}

export function DataTable({ model, selected, filter, onSelect }: Props) {
  const [sort, setSort] = useState<{ column: number; descending: boolean } | null>(null);

  const rows = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    const filtered = needle
      ? model.rows.filter((row) =>
          row.cells.some((cell) => cell.text.toLowerCase().includes(needle)),
        )
      : [...model.rows];
    if (!sort) return filtered;
    return filtered.sort((left, right) => {
      const a = left.cells[sort.column]?.text ?? "";
      const b = right.cells[sort.column]?.text ?? "";
      const compared = a.localeCompare(b, undefined, { numeric: true });
      return sort.descending ? -compared : compared;
    });
  }, [model, filter, sort]);

  if (model.columns.length === 0) {
    return <div className="empty">Nothing on this page yet.</div>;
  }

  return (
    <div className="table-wrap">
      <table>
        <thead>
          <tr>
            {model.columns.map((column, index) => (
              <th
                key={column.label}
                className={column.right ? "right" : ""}
                style={column.width ? { width: `${column.width}px` } : undefined}
                onClick={() =>
                  setSort((current) =>
                    current != null && current.column === index
                      ? { column: index, descending: !current.descending }
                      : { column: index, descending: false },
                  )
                }
              >
                {column.label}
                {sort != null && sort.column === index ? (sort.descending ? " ▾" : " ▴") : ""}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => {
            const isSelected =
              selected?.kind === row.key.kind && selected.id === row.key.id;
            return (
              <tr
                key={`${row.key.kind}-${row.key.id}`}
                className={isSelected ? "selected" : ""}
                onClick={() => onSelect(row.key)}
              >
                {row.cells.map((cell, index) => (
                  <td
                    key={index}
                    title={cell.title}
                    className={[
                      cell.right ? "right" : "",
                      cell.mono ? "mono" : "",
                      cell.tone ? `tone-${cell.tone}` : "",
                    ]
                      .filter(Boolean)
                      .join(" ")}
                  >
                    {cell.usedBy != null ? (
                      <button
                        className="count-button"
                        title={`Show the data elements that use this type`}
                        onClick={(event) => {
                          event.stopPropagation();
                          onSelect(cell.usedBy!);
                        }}
                      >
                        {cell.count ?? cell.text}
                      </button>
                    ) : cell.ref ? (
                      <button
                        className="link"
                        onClick={(event) => {
                          event.stopPropagation();
                          onSelect(cell.ref!);
                        }}
                      >
                        {cell.text}
                      </button>
                    ) : (
                      cell.text
                    )}
                    {cell.detail && <div className="cell-detail">{cell.detail}</div>}
                  </td>
                ))}
              </tr>
            );
          })}
          {rows.length === 0 && (
            <tr>
              <td className="empty" colSpan={model.columns.length}>
                No row matches the current scope or filter.
              </td>
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}

export function Badge({ tone, text }: { tone: Tone; text: string }) {
  return <span className={`badge tone-${tone}`}>{text}</span>;
}
