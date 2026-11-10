import type { Diagnostic, Key, ReportKind, ReportLine, Snapshot } from "../types";

export type BottomTab = "problems" | "import" | "generation" | "export" | "matrix";

interface Props {
  snapshot: Snapshot;
  tab: BottomTab;
  height: number;
  collapsed: boolean;
  onToggle: () => void;
  onTab: (tab: BottomTab) => void;
  onSelect: (key: Key) => void;
  onResizeStart: (event: PointerEvent) => void;
  onResetLayout: () => void;
}

const TABS: { id: BottomTab; label: string }[] = [
  { id: "problems", label: "问题" },
  { id: "import", label: "导入日志" },
  { id: "generation", label: "生成日志" },
  { id: "export", label: "导出日志" },
  { id: "matrix", label: "矩阵日志" },
];

export function severityOf(kind: ReportKind): "error" | "warning" | "info" {
  switch (kind) {
    case "Conflict":
    case "Blocked":
      return "error";
    case "Skipped":
    case "NeedsReview":
    case "Removed":
      return "warning";
    default:
      return "info";
  }
}

export function reportHeadline(snapshot: Snapshot): string {
  const report = snapshot.generation;
  if (!report) return "暂无生成报告。";
  if (report.lines.some((line) => line.kind === "Blocked")) {
    return "生成已停止：某个规则输入无效，未做任何更改。";
  }
  const counts = new Map<ReportKind, number>();
  for (const line of report.lines) counts.set(line.kind, (counts.get(line.kind) ?? 0) + 1);
  const changed = (["Changed", "Kept", "Skipped", "NeedsReview", "Conflict", "Removed"] as ReportKind[])
    .filter((kind) => (counts.get(kind) ?? 0) > 0)
    .map((kind) => `${label(kind)} ${counts.get(kind)}`);
  const base = `${report.interfaces} 个接口中的 ${report.created} 个数据元素，${report.types} 个数据类型`;
  return `${report.applied ? "已生成" : "这些规则的预览"}：${base}${changed.length ? ` · ${changed.join(" · ")}` : ""}`;
}

const KIND_LABEL: Record<ReportKind, string> = {
  Created: "已创建",
  Kept: "保留",
  Changed: "已更改",
  Skipped: "已跳过",
  Conflict: "冲突",
  NeedsReview: "需复核",
  Note: "信息",
  Removed: "已移除",
  Blocked: "已阻断",
};

function label(kind: ReportKind): string {
  return KIND_LABEL[kind];
}

export function Reports({
  snapshot,
  tab,
  height,
  collapsed,
  onToggle,
  onTab,
  onSelect,
  onResizeStart,
  onResetLayout,
}: Props) {
  // Info is a fact, not a problem: it belongs to the log of the phase that
  // stated it. The Problems tab carries only what an operator has to act on.
  const problems = snapshot.diagnostics.filter((item) => item.severity !== "Info");
  const imports = snapshot.diagnostics.filter((item) => item.phase === "Import");
  return (
    <section
      className={`bottom${collapsed ? " collapsed" : ""}`}
      style={{ height: collapsed ? "auto" : `${height}px` }}
    >
      {!collapsed && (
        <div
          className="resize-handle horizontal"
          role="separator"
          aria-orientation="horizontal"
          title="拖动可调整底部面板高度，双击恢复默认"
          onPointerDown={onResizeStart}
          onDblClick={onResetLayout}
        />
      )}
      <div className="tabs">
        {TABS.map((item) => {
          const count =
            item.id === "problems"
              ? problems.length
              : item.id === "import"
                ? imports.length
                : 0;
          return (
            <button
              key={item.id}
              className={tab === item.id ? "tab active" : "tab"}
              onClick={() => {
                onTab(item.id);
                if (collapsed) onToggle();
              }}
            >
              {item.label}
              {count > 0 ? ` (${count})` : ""}
            </button>
          );
        })}
        <button
          type="button"
          className="bottom-toggle"
          title={collapsed ? "展开报告面板" : "收起报告面板"}
          aria-label={collapsed ? "展开报告面板" : "收起报告面板"}
          onClick={onToggle}
        >
          {collapsed ? "展开 ▲" : "收起 ▼"}
        </button>
      </div>
      {!collapsed && <div className="bottom-body">
        {tab === "problems" && (
          <Problems
            diagnostics={problems}
            empty="没有问题。"
            onSelect={onSelect}
          />
        )}
        {tab === "import" && (
          <Problems
            diagnostics={imports}
            empty="没有导入消息。"
            onSelect={onSelect}
          />
        )}
        {tab === "generation" && (
          <ReportView
            summary={reportHeadline(snapshot)}
            lines={snapshot.generation?.lines ?? []}
            onSelect={onSelect}
          />
        )}
        {tab === "export" && (
          <ReportView
            summary={
              snapshot.export_report
                ? snapshot.export_report.path
                  ? `已写出 ${snapshot.export_report.path}`
                  : "导出未写出文件。"
                : "尚未导出。"
            }
            lines={snapshot.export_report?.lines ?? []}
            onSelect={onSelect}
          />
        )}
        {tab === "matrix" && (
          <ReportView
            summary={
              snapshot.matrix_report
                ? snapshot.matrix_report.path
                  ? `已写出 ${snapshot.matrix_report.path}`
                  : "矩阵未写出。"
                : "尚未写出矩阵。"
            }
            lines={snapshot.matrix_report?.lines ?? []}
            onSelect={onSelect}
          />
        )}
      </div>}
    </section>
  );
}

function Problems({
  diagnostics,
  empty,
  onSelect,
}: {
  diagnostics: Diagnostic[];
  empty: string;
  onSelect: (key: Key) => void;
}) {
  if (diagnostics.length === 0) return <div className="empty">{empty}</div>;
  return (
    <div className="table-wrap compact">
      <table>
        <thead>
          <tr>
            <th>严重程度</th>
            <th>代码</th>
            <th>消息</th>
            <th>建议操作</th>
          </tr>
        </thead>
        <tbody>
          {diagnostics.map((diagnostic, index) => (
            <tr key={`${diagnostic.code}-${index}`}>
              <td className={`tone-${diagnostic.severity.toLowerCase()}`}>
                {diagnostic.severity}
              </td>
              <td>{diagnostic.code}</td>
              <td>
                {diagnostic.object ? (
                  <button className="link" onClick={() => onSelect(diagnostic.object!)}>
                    {diagnostic.message}
                  </button>
                ) : (
                  diagnostic.message
                )}
              </td>
              <td className="muted">{diagnostic.suggested_action ?? "—"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function ReportView({
  summary,
  lines,
  onSelect,
}: {
  summary: string;
  lines: ReportLine[];
  onSelect: (key: Key) => void;
}) {
  return (
    <div className="report">
      <div className="report-summary">{summary}</div>
      {lines.length === 0 ? (
        <div className="empty">没有记录。</div>
      ) : (
        <div className="report-lines">
          {lines.map((line, index) => (
            <div className={`report-line tone-${severityOf(line.kind)}`} key={index}>
              <span className="report-kind">{label(line.kind)}</span>
              <span className="report-code">{line.code}</span>
              {line.object ? (
                <button className="link" onClick={() => onSelect(line.object!)}>
                  {line.subject}
                </button>
              ) : (
                <span className="report-subject">{line.subject}</span>
              )}
              <span className="report-reason">{line.reason}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
