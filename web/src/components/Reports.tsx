import type { Diagnostic, Key, ReportKind, ReportLine, Snapshot } from "../types";

export type BottomTab = "problems" | "import" | "generation" | "export" | "matrix";

interface Props {
  snapshot: Snapshot;
  tab: BottomTab;
  height: number;
  onTab: (tab: BottomTab) => void;
  onSelect: (key: Key) => void;
  onResizeStart: (event: PointerEvent) => void;
  onResetLayout: () => void;
}

const TABS: { id: BottomTab; label: string }[] = [
  { id: "problems", label: "Problems" },
  { id: "import", label: "Import Log" },
  { id: "generation", label: "Generation Log" },
  { id: "export", label: "Export Log" },
  { id: "matrix", label: "Matrix Log" },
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
  if (!report) return "No generation report yet.";
  if (report.lines.some((line) => line.kind === "Blocked")) {
    return "Generation stopped: a rule input is invalid. Nothing was changed.";
  }
  const counts = new Map<ReportKind, number>();
  for (const line of report.lines) counts.set(line.kind, (counts.get(line.kind) ?? 0) + 1);
  const changed = (["Changed", "Kept", "Skipped", "NeedsReview", "Conflict", "Removed"] as ReportKind[])
    .filter((kind) => (counts.get(kind) ?? 0) > 0)
    .map((kind) => `${counts.get(kind)} ${label(kind)}`);
  const base = `${report.created} data elements in ${report.interfaces} interfaces, ${report.types} data types`;
  return `${report.applied ? "Generated" : "Preview of these rules"}: ${base}${changed.length ? ` · ${changed.join(" · ")}` : ""}`;
}

function label(kind: ReportKind): string {
  switch (kind) {
    case "NeedsReview":
      return "needs review";
    case "Kept":
      return "hand edit kept";
    default:
      return kind.toLowerCase();
  }
}

export function Reports({
  snapshot,
  tab,
  height,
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
    <section className="bottom" style={{ height: `${height}px` }}>
      <div
        className="resize-handle horizontal"
        role="separator"
        aria-orientation="horizontal"
        title="Drag to resize the bottom panel; double-click to reset"
        onPointerDown={onResizeStart}
        onDblClick={onResetLayout}
      />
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
              onClick={() => onTab(item.id)}
            >
              {item.label}
              {count > 0 ? ` (${count})` : ""}
            </button>
          );
        })}
      </div>
      <div className="bottom-body">
        {tab === "problems" && (
          <Problems
            diagnostics={problems}
            empty="No problems."
            onSelect={onSelect}
          />
        )}
        {tab === "import" && (
          <Problems
            diagnostics={imports}
            empty="No import messages."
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
                  ? `Wrote ${snapshot.export_report.path}`
                  : "Export did not write a file."
                : "No export yet."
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
                  ? `Wrote ${snapshot.matrix_report.path}`
                  : "Matrix was not written."
                : "No matrix write yet."
            }
            lines={snapshot.matrix_report?.lines ?? []}
            onSelect={onSelect}
          />
        )}
      </div>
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
            <th>Severity</th>
            <th>Code</th>
            <th>Message</th>
            <th>Suggested action</th>
          </tr>
        </thead>
        <tbody>
          {diagnostics.map((diagnostic, index) => (
            <tr key={`${diagnostic.code}-${index}`}>
              <td className={`tone-${diagnostic.severity.toLowerCase()}`}>
                {diagnostic.severity}
              </td>
              <td className="mono">{diagnostic.code}</td>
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
        <div className="empty">No rows.</div>
      ) : (
        <div className="report-lines">
          {lines.map((line, index) => (
            <div className={`report-line tone-${severityOf(line.kind)}`} key={index}>
              <span className="report-kind">{line.kind}</span>
              <span className="report-code mono">{line.code}</span>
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
