import { useEffect, useMemo, useRef, useState } from "preact/hooks";

export interface SearchOption {
  value: string;
  label: string;
}

interface Props {
  value: string;
  options: SearchOption[];
  onChange: (value: string) => void;
  placeholder?: string;
  disabled?: boolean;
}

/**
 * A single-select dropdown for long object lists. Options are sorted by label
 * and can be filtered as the operator types; short enums keep using a native
 * select so their operating behaviour stays familiar.
 */
export function SearchSelect({
  value,
  options,
  onChange,
  placeholder = "Select…",
  disabled = false,
}: Props) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [highlight, setHighlight] = useState(0);
  const [up, setUp] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);

  const ordered = useMemo(() => {
    const empty = options.filter((option) => option.value === "");
    const rest = options
      .filter((option) => option.value !== "")
      .slice()
      .sort((left, right) =>
        left.label.localeCompare(right.label, undefined, {
          numeric: true,
          sensitivity: "base",
        }),
      );
    return [...empty, ...rest];
  }, [options]);
  const current = options.find((option) => option.value === value);
  const needle = query.trim().toLocaleLowerCase();
  const filtered = needle
    ? ordered.filter((option) =>
        option.label.toLocaleLowerCase().includes(needle),
      )
    : ordered;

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

  useEffect(() => {
    if (!open) return;
    input.current?.focus();
    setHighlight(0);
  }, [open, needle]);

  const toggle = () => {
    if (disabled) return;
    if (!open && root.current) {
      const rect = root.current.getBoundingClientRect();
      const inModal = root.current.closest(".modal") != null;
      setUp(!inModal && window.innerHeight - rect.bottom < 240 && rect.top > 240);
    }
    setQuery("");
    setOpen((value) => !value);
  };

  const choose = (next: string) => {
    onChange(next);
    setOpen(false);
    setQuery("");
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setHighlight((index) => Math.min(index + 1, filtered.length - 1));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setHighlight((index) => Math.max(index - 1, 0));
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (filtered[highlight]) choose(filtered[highlight].value);
    } else if (event.key === "Escape") {
      event.preventDefault();
      setOpen(false);
    }
  };

  return (
    <div className="search-select" ref={root}>
      <button
        type="button"
        className="checklist-select"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={toggle}
      >
        <span className={current ? "" : "placeholder"}>
          {current?.label ?? (value === "" ? placeholder : value)}
        </span>
        <span className="checklist-caret" />
      </button>
      {open && (
        <div className={`search-select-menu${up ? " up" : ""}`}>
          <input
            ref={input}
            className="search-select-input"
            value={query}
            placeholder="Filter by name…"
            onInput={(event) =>
              setQuery((event.currentTarget as HTMLInputElement).value)
            }
            onKeyDown={onKeyDown}
          />
          <div className="search-select-options" role="listbox">
            {filtered.map((option, index) => (
              <button
                type="button"
                role="option"
                aria-selected={option.value === value}
                className={`search-select-option${index === highlight ? " highlight" : ""}`}
                key={option.value}
                onMouseEnter={() => setHighlight(index)}
                onClick={() => choose(option.value)}
              >
                {option.label}
              </button>
            ))}
            {filtered.length === 0 && (
              <span className="search-select-empty">No match.</span>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
