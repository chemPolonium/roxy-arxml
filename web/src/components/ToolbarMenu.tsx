import { useEffect, useRef, useState } from "preact/hooks";

export interface ToolbarMenuItem {
  label: string;
  onClick: () => void;
  disabled?: boolean;
  title?: string;
}

/**
 * A top-bar dropdown. Global actions live here instead of as a row of
 * same-weight buttons, so the one primary action (生成接口) keeps its
 * prominence and the bar stays on one line at laptop widths.
 */
export function ToolbarMenu({
  label,
  items,
}: {
  label: string;
  items: ToolbarMenuItem[];
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  return (
    <div className="toolbar-menu" ref={root}>
      <button
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        className={open ? "active" : ""}
        onClick={() => setOpen((value) => !value)}
      >
        {label}
        <span className="menu-caret" aria-hidden="true" />
      </button>
      {open && (
        <div className="toolbar-menu-popup" role="menu">
          {items.map((item) => (
            <button
              key={item.label}
              type="button"
              role="menuitem"
              disabled={item.disabled}
              title={item.title}
              onClick={() => {
                setOpen(false);
                item.onClick();
              }}
            >
              {item.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
