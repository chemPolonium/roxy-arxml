import { useEffect, useRef, useState } from "preact/hooks";

export interface ChecklistOption {
  id: number;
  label: string;
}

interface Props {
  options: ChecklistOption[];
  selected: number[];
  onChange: (ids: number[]) => void;
  disabled?: boolean;
  placeholder?: string;
  empty?: string;
  summary?: (selected: number[], options: ChecklistOption[]) => string;
}

/**
 * A compact multi-select: one button with a summary and a dropdown of
 * checkboxes. Used instead of a wide checkbox+label grid, so a list of 44
 * signals or many ECUs does not take over the page.
 */
export function Checklist({
  options,
  selected,
  onChange,
  disabled,
  placeholder = "Select…",
  empty = "Nothing to choose.",
  summary,
}: Props) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [menuUp, setMenuUp] = useState(false);
  const [menuLimit, setMenuLimit] = useState<number | null>(null);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (event: MouseEvent) => {
      if (root.current && !root.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [open]);

  if (options.length === 0) return <span className="inline-note">{empty}</span>;
  const names = options.filter((option) => selected.includes(option.id)).map((option) => option.label);
  const text =
    summary?.(selected, options) ??
    (names.length === 0 ? placeholder : names.join(", "));
  const ordered = [...options].sort((left, right) =>
    left.label.localeCompare(right.label, undefined, {
      numeric: true,
      sensitivity: "base",
    }),
  );
  const needle = query.trim().toLocaleLowerCase();
  const shown = needle
    ? ordered.filter((option) => option.label.toLocaleLowerCase().includes(needle))
    : ordered;
  const searchable = options.length > 8;

  const toggle = () => {
    if (!open) setQuery("");
    if (!open && root.current) {
      const rect = root.current.getBoundingClientRect();
      const inModal = rect.width > 0 && root.current.closest(".modal") != null;
      if (inModal) {
        setMenuUp(false);
        setMenuLimit(null);
      } else {
        const below = window.innerHeight - rect.bottom - 10;
        const above = rect.top - 10;
        const wanted = Math.min(210, options.length * 30 + 6);
        const up = below < wanted && above > below;
        setMenuUp(up);
        setMenuLimit(Math.max(96, Math.min(210, up ? above : below)));
      }
    }
    setOpen((current) => !current);
  };

  return (
    <div className="checklist" ref={root}>
      <button
        type="button"
        className="checklist-select"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={toggle}
      >
        <span className={names.length === 0 ? "placeholder" : ""}>{text}</span>
        <span className="checklist-caret" />
      </button>
      {open && (
        <div
          className={`checklist-menu${menuUp ? " up" : ""}`}
          style={menuLimit == null ? undefined : { maxHeight: `${menuLimit}px` }}
          role="listbox"
          aria-multiselectable="true"
        >
          {searchable && (
            <input
              className="search-select-input"
              value={query}
              placeholder="Filter by name…"
              autoFocus
              onInput={(event) =>
                setQuery((event.currentTarget as HTMLInputElement).value)
              }
              onKeyDown={(event) => {
                if (event.key === "Escape") setOpen(false);
              }}
            />
          )}
          {shown.map((option) => (
            <label className="checklist-option" key={option.id}>
              <input
                type="checkbox"
                checked={selected.includes(option.id)}
                onChange={(event) => {
                  const checked = (event.currentTarget as HTMLInputElement).checked;
                  onChange(
                    checked
                      ? [...selected, option.id]
                      : selected.filter((id) => id !== option.id),
                  );
                }}
              />
              {option.label}
            </label>
          ))}
          {shown.length === 0 && (
            <span className="search-select-empty">No match.</span>
          )}
        </div>
      )}
    </div>
  );
}
