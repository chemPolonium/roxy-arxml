import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import type { Key, Snapshot } from "../types";

type CommandItem = {
  key: Key;
  group: string;
  label: string;
  hint: string;
  frameId?: number;
  hasSchedule?: boolean;
};

export function CommandPalette({
  open,
  snapshot,
  onClose,
  onSelect,
  onFrameLayout,
}: {
  open: boolean;
  snapshot: Snapshot;
  onClose: () => void;
  onSelect: (key: Key) => void;
  onFrameLayout: (frame: number, mode: "bits" | "schedule") => void;
}) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const comm = snapshot.comm;

  const items = useMemo<CommandItem[]>(() => {
    const result: CommandItem[] = [];
    const add = (
      group: string,
      key: Key,
      label: string,
      hint: string,
      frameId?: number,
      hasSchedule?: boolean,
    ) => result.push({ group, key, label, hint, frameId, hasSchedule });
    comm.frames.forEach((frame) =>
      add(
        "帧",
        { kind: "Frame", id: frame.id },
        frame.name,
        `${comm.networks.find((network) => network.id === frame.network)?.name ?? "?"} · ${frame.length} B${
          frame.flexray ? ` · slot ${frame.flexray.slot_id}` : ""
        }`,
        frame.id,
        frame.flexray != null,
      ),
    );
    comm.pdus.forEach((pdu) =>
      add("PDU", { kind: "Pdu", id: pdu.id }, pdu.name, `${pdu.length} B · ${pdu.kind}`),
    );
    comm.signals.forEach((signal) => {
      const pdu = comm.pdus.find((item) => item.id === signal.pdu);
      add("信号", { kind: "Signal", id: signal.id }, signal.name, pdu?.name ?? "未归属 PDU");
    });
    comm.ecus.forEach((ecu) =>
      add("ECU", { kind: "Ecu", id: ecu.id }, ecu.name, `${ecu.networks.length} 个网络`),
    );
    comm.networks.forEach((network) =>
      add("网络", { kind: "Network", id: network.id }, network.name, network.medium),
    );
    snapshot.model.interfaces.forEach((item) =>
      add("接口", { kind: "Interface", id: item.id }, item.name, "发送方-接收方接口"),
    );
    snapshot.model.elements.forEach((item) =>
      add("数据元素", { kind: "DataElement", id: item.id }, item.name, "生成的数据元素"),
    );
    snapshot.model.types.forEach((item) =>
      add("数据类型", { kind: "DataType", id: item.id }, item.name, "生成的数据类型"),
    );
    const needle = query.trim().toLowerCase();
    if (!needle) return result.slice(0, 80);
    return result
      .filter(
        (item) =>
          item.label.toLowerCase().includes(needle) ||
          item.hint.toLowerCase().includes(needle) ||
          item.group.toLowerCase().includes(needle),
      )
      .slice(0, 80);
  }, [comm, query, snapshot.model]);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    setActive(0);
    window.setTimeout(() => input.current?.focus(), 0);
  }, [open]);

  useEffect(() => {
    setActive(0);
  }, [query]);

  if (!open) return null;

  const choose = (item: CommandItem) => {
    onSelect(item.key);
    onClose();
  };

  return (
    <div className="command-overlay" role="presentation" onMouseDown={onClose}>
      <div
        className="command-palette"
        role="dialog"
        aria-modal="true"
        aria-label="搜索对象"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <div className="command-search">
          <span>⌘K</span>
          <input
            ref={input}
            value={query}
            placeholder="搜索 Frame、PDU、Signal、ECU、Network…"
            onInput={(event) => setQuery((event.currentTarget as HTMLInputElement).value)}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                onClose();
              } else if (event.key === "ArrowDown") {
                event.preventDefault();
                setActive((current) => Math.min(items.length - 1, current + 1));
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                setActive((current) => Math.max(0, current - 1));
              } else if (event.key === "Enter" && items[active]) {
                choose(items[active]);
              }
            }}
          />
          <kbd>Esc</kbd>
        </div>
        <div className="command-results">
          {items.length === 0 ? (
            <div className="command-empty">没有匹配的对象。</div>
          ) : (
            items.map((item, index) => (
              <div
                className={index === active ? "command-item active" : "command-item"}
                key={`${item.key.kind}-${item.key.id}`}
                onMouseEnter={() => setActive(index)}
                onClick={() => choose(item)}
              >
                <span className="command-kind">{item.group}</span>
                <span className="command-label">{item.label}</span>
                <span className="command-hint">{item.hint}</span>
                {item.frameId != null && (
                  <span className="command-actions">
                    <button
                      type="button"
                      onClick={(event) => {
                        event.stopPropagation();
                        onFrameLayout(item.frameId!, "bits");
                        onClose();
                      }}
                    >
                      布局
                    </button>
                    {item.hasSchedule && (
                      <button
                        type="button"
                        onClick={(event) => {
                          event.stopPropagation();
                          onFrameLayout(item.frameId!, "schedule");
                          onClose();
                        }}
                      >
                        槽位
                      </button>
                    )}
                  </span>
                )}
              </div>
            ))
          )}
        </div>
        <div className="command-footer">
          <span>↑↓ 选择</span>
          <span>Enter 打开</span>
          <span>Esc 关闭</span>
        </div>
      </div>
    </div>
  );
}
