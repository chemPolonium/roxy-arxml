import { useEffect, useRef, useState } from "preact/hooks";
import type { CompuMethod, ElementEdit, Key, Kind, MatrixEdit, PlanResponse, RuleOptionsResponse, Rules, Snapshot, Unit } from "./types";
import { api, download, readBase64 } from "./api";
import { DataTable } from "./components/Table";
import { Checklist } from "./components/Checklist";
import { Inspector } from "./components/Inspector";
import { RulesPage } from "./components/RulesPage";
import { HelpPage } from "./components/HelpPage";
import { ExportPreview } from "./components/ExportPreview";
import { MatrixEditor } from "./components/MatrixEditor";
import { CatalogEditor } from "./components/CatalogEditor";
import { GeneratedEditor, type GeneratedEdit } from "./components/GeneratedEditor";
import { Reports, reportHeadline, type BottomTab } from "./components/Reports";
import { CommunicationMatrix } from "./components/CommunicationMatrix";
import {
  EMPTY_SCOPE,
  PAGES,
  countFor,
  isCatalogKind,
  isGeneratedKind,
  isMatrixKind,
  kindLabel,
  nameOf,
  scopedPage,
  tableFor,
  type PageId,
  type ScopeDirection,
  type TableScope,
} from "./pages";

const STAGE_LABEL: Record<Snapshot["stage"], string> = {
  Empty: "Nothing imported",
  Imported: "Matrix imported",
  Generated: "Interfaces generated",
  Validated: "Validated",
  Exported: "Exported",
};

const SCOPE_NOUN: Partial<Record<PageId, string>> = {
  frames: "frames",
  pdus: "PDUs",
  groups: "signal groups",
  signals: "signals",
};

type PanelAxis = "left" | "right" | "bottom";

interface PanelLayout {
  left: number;
  right: number;
  bottom: number;
}

const DEFAULT_LAYOUT: PanelLayout = { left: 196, right: 320, bottom: 210 };
const LAYOUT_KEY = "roxy-arxml.layout";

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function loadLayout(): PanelLayout {
  try {
    const raw = localStorage.getItem(LAYOUT_KEY);
    if (!raw) return DEFAULT_LAYOUT;
    const saved = JSON.parse(raw) as Partial<PanelLayout>;
    return {
      left: clamp(Number(saved.left) || DEFAULT_LAYOUT.left, 150, 420),
      right: clamp(Number(saved.right) || DEFAULT_LAYOUT.right, 240, 620),
      bottom: clamp(Number(saved.bottom) || DEFAULT_LAYOUT.bottom, 120, 520),
    };
  } catch {
    return DEFAULT_LAYOUT;
  }
}

export function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [page, setPage] = useState<PageId>("overview");
  const [selected, setSelected] = useState<Key | null>(null);
  const [inspect, setInspect] = useState<Awaited<ReturnType<typeof api.inspect>> | null>(null);
  const [inspectLoading, setInspectLoading] = useState(false);
  const [options, setOptions] = useState<RuleOptionsResponse | null>(null);
  const [plan, setPlan] = useState<PlanResponse | null>(null);
  const [editor, setEditor] = useState<{ kind: Kind; editKey: Key | null } | null>(null);
  const [bottom, setBottom] = useState<BottomTab>("problems");
  const [filter, setFilter] = useState("");
  const [scopeNetwork, setScopeNetwork] = useState("");
  const [scopeEcu, setScopeEcu] = useState("");
  const [scopeDirection, setScopeDirection] = useState<ScopeDirection>("either");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const [layout, setLayout] = useState<PanelLayout>(loadLayout);
  const dragStart = useRef<{
    axis: PanelAxis;
    x: number;
    y: number;
    layout: PanelLayout;
  } | null>(null);
  const matrixIdentity = snapshot ? `${snapshot.name}\u0000${snapshot.source_file ?? ""}` : "";

  useEffect(() => {
    try {
      localStorage.setItem(LAYOUT_KEY, JSON.stringify(layout));
    } catch {
      // A private-mode browser may refuse storage; the layout still works for
      // this session.
    }
  }, [layout]);

  useEffect(() => {
    setScopeNetwork("");
    setScopeEcu("");
    setScopeDirection("either");
  }, [matrixIdentity]);

  useEffect(() => {
    if (!snapshot) return;
    if (
      scopeNetwork !== "" &&
      !snapshot.comm.networks.some((network) => String(network.id) === scopeNetwork)
    ) {
      setScopeNetwork("");
    }
    if (
      scopeEcu !== "" &&
      !snapshot.comm.ecus.some((ecu) => String(ecu.id) === scopeEcu)
    ) {
      setScopeEcu("");
    }
  }, [snapshot, scopeNetwork, scopeEcu]);

  const moveResize = (event: PointerEvent) => {
    const start = dragStart.current;
    if (!start) return;
    if (start.axis === "left") {
      setLayout((current) => ({
        ...current,
        left: clamp(start.layout.left + event.clientX - start.x, 150, 420),
      }));
    } else if (start.axis === "right") {
      setLayout((current) => ({
        ...current,
        right: clamp(start.layout.right - (event.clientX - start.x), 240, 620),
      }));
    } else {
      setLayout((current) => ({
        ...current,
        bottom: clamp(start.layout.bottom - (event.clientY - start.y), 120, 520),
      }));
    }
  };

  const stopResize = () => {
    dragStart.current = null;
    document.body.style.cursor = "";
    document.body.style.userSelect = "";
    window.removeEventListener("pointermove", moveResize);
    window.removeEventListener("pointerup", stopResize);
    window.removeEventListener("pointercancel", stopResize);
  };

  const startResize = (axis: PanelAxis, event: PointerEvent) => {
    event.preventDefault();
    stopResize();
    dragStart.current = {
      axis,
      x: event.clientX,
      y: event.clientY,
      layout,
    };
    document.body.style.cursor = axis === "bottom" ? "row-resize" : "col-resize";
    document.body.style.userSelect = "none";
    window.addEventListener("pointermove", moveResize);
    window.addEventListener("pointerup", stopResize);
    window.addEventListener("pointercancel", stopResize);
  };

  const resetLayout = () => {
    stopResize();
    setLayout(DEFAULT_LAYOUT);
  };

  useEffect(() => {
    api
      .state()
      .then(setSnapshot)
      .catch((reason: unknown) => setError(String(reason)));
  }, []);

  useEffect(() => {
    if (!selected || !snapshot) {
      setInspect(null);
      return;
    }
    let live = true;
    setInspectLoading(true);
    api
      .inspect(selected.kind, selected.id)
      .then((value) => {
        if (live) setInspect(value);
      })
      .catch((reason: unknown) => {
        if (live) setError(String(reason));
      })
      .finally(() => {
        if (live) setInspectLoading(false);
      });
    return () => {
      live = false;
    };
  }, [selected, snapshot]);

  useEffect(() => {
    if (page !== "rules" || !snapshot || snapshot.comm.signals.length === 0) return;
    api
      .ruleOptions()
      .then(setOptions)
      .catch((reason: unknown) => setError(String(reason)));
  }, [page, snapshot]);

  useEffect(() => {
    if (page !== "export" || !snapshot) return;
    api
      .exportPlan()
      .then(setPlan)
      .catch((reason: unknown) => setError(String(reason)));
  }, [page, snapshot]);

  const run = async (work: () => Promise<Snapshot>, after?: (next: Snapshot) => void) => {
    setBusy(true);
    setError(null);
    try {
      const next = await work();
      setSnapshot(next);
      after?.(next);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const undo = () =>
    run(api.undo, () => {
      setSelected(null);
      setInspect(null);
      setEditor(null);
    });

  const redo = () =>
    run(api.redo, () => {
      setSelected(null);
      setInspect(null);
      setEditor(null);
    });

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (editor != null || busy || !snapshot) return;
      if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
      const target = event.target as HTMLElement | null;
      if (target?.closest?.("input, textarea, select, [contenteditable='true']")) return;
      const key = event.key.toLowerCase();
      if (key === "z") {
        event.preventDefault();
        if (event.shiftKey) void redo();
        else void undo();
      } else if (key === "y") {
        event.preventDefault();
        void redo();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, editor, snapshot]);

  const generate = (next: Snapshot) => {
    const ask = next.generation?.lines.find(
      (line) =>
        line.object != null &&
        (line.kind === "Conflict" ||
          line.kind === "NeedsReview" ||
          line.kind === "Skipped" ||
          line.kind === "Blocked"),
    );
    if (ask?.object) setSelected(ask.object);
    setBottom("generation");
  };

  const loadSample = () =>
    run(async () => {
      const next = await api.sample();
      setPage("signals");
      setSelected(null);
      setBottom("import");
      return next;
    });

  const importFiles = async (files: FileList | null) => {
    if (!files || files.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      const uploaded = await Promise.all(
        Array.from(files).map(async (file) => ({
          name: file.name,
          data: await readBase64(file),
        })),
      );
      const next = await api.importFiles(uploaded);
      setSnapshot(next);
      setPage("signals");
      setSelected(null);
      setBottom("import");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const generateNow = () =>
    run(api.generate, generate);

  const validate = () =>
    run(api.validate, () => setBottom("problems"));

  const confirmTypes = () =>
    run(api.confirmTypes, (next) => {
      generate(next);
      setBottom("generation");
    });

  const exportArxml = async () => {
    setBusy(true);
    setError(null);
    try {
      const file = await api.exportArxml();
      if (file.content) download(file.filename, file.content);
      const next = await api.state();
      setSnapshot(next);
      setBottom("export");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const saveMatrix = async () => {
    setBusy(true);
    setError(null);
    try {
      const file = await api.saveMatrix();
      if (file.content) download(file.filename, file.content);
      const next = await api.state();
      setSnapshot(next);
      setBottom("matrix");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const saveRules = (rules: Rules) =>
    run(
      () => api.updateRules(rules),
      () => {
        void api.ruleOptions().then(setOptions);
      },
    );

  const setExportEcus = (ecus: number[]) =>
    run(() => api.exportEcus(ecus));

  const renameSelected = (key: Key) => {
    if (!snapshot) return;
    const current = nameOf(snapshot, key);
    const name = window.prompt(`New name for ${current || key.kind}`, current);
    if (name == null || name.trim() === "" || name.trim() === current) return;
    void run(() => api.rename(key.kind, key.id, name.trim()));
  };

  const deleteSelected = (key: Key) => {
    if (!snapshot) return;
    const name = nameOf(snapshot, key);
    if (!window.confirm(`Delete ${name || key.kind}? This removes its dependent objects too.`)) {
      return;
    }
    void run(
      () =>
        key.kind === "Unit"
          ? api.deleteUnit(key.id)
          : key.kind === "CompuMethod"
            ? api.deleteCompuMethod(key.id)
            : api.deleteObject(key.kind, key.id),
      () => {
        setSelected(null);
        setInspect(null);
      },
    );
  };

  const saveElement = (id: number, edit: ElementEdit) => {
    void run(() => api.updateElement(id, edit));
  };

  const saveDescription = (key: Key, text: string) => {
    void run(() => api.updateDescription(key.kind, key.id, text));
  };

  const saveGenerated = async (payload: GeneratedEdit): Promise<string | null> => {
    try {
      const next =
        payload.kind === "Interface"
          ? await api.updateInterface(payload.edit)
          : payload.kind === "DataElement"
            ? await api.updateElement(payload.edit.id, payload.edit)
            : await api.updateDataType(payload.edit);
      setSnapshot(next);
      setSelected({ kind: payload.kind, id: payload.edit.id });
      return null;
    } catch (reason) {
      return reason instanceof Error ? reason.message : String(reason);
    }
  };

  const saveMatrixEdit = async (edit: MatrixEdit): Promise<string | null> => {    if (!editor) return "The matrix form is not open.";
    try {
      if (editor.editKey == null) {
        const response = await api.createObject(editor.kind, edit);
        setSnapshot(response.project);
        setSelected({ kind: editor.kind, id: response.id });
      } else {
        const next = await api.updateObject(editor.kind, editor.editKey.id, edit);
        setSnapshot(next);
        setSelected(editor.editKey);
      }
      setBottom("problems");
      return null;
    } catch (reason) {
      return reason instanceof Error ? reason.message : String(reason);
    }
  };

  const saveCatalog = async (
    payload:
      | (Omit<Unit, "id"> & { id?: number })
      | (Omit<CompuMethod, "id"> & { id?: number }),
  ): Promise<string | null> => {
    if (!editor) return "The catalog form is not open.";
    try {
      const next =
        editor.kind === "Unit"
          ? await api.saveUnit(payload as Omit<Unit, "id"> & { id?: number })
          : await api.saveCompuMethod(
              payload as Omit<CompuMethod, "id"> & { id?: number },
            );
      setSnapshot(next);
      if (editor.editKey) setSelected(editor.editKey);
      else if (editor.kind === "Unit") {
        const display = (payload as Omit<Unit, "id">).display_name;
        const unit = next.comm.units.find((item) => item.display_name === display);
        if (unit) setSelected({ kind: "Unit", id: unit.id });
      } else {
        const name = (payload as Omit<CompuMethod, "id">).name;
        const method = next.comm.compu_methods.find((item) => item.name === name);
        if (method) setSelected({ kind: "CompuMethod", id: method.id });
      }
      return null;
    } catch (reason) {
      return reason instanceof Error ? reason.message : String(reason);
    }
  };

  if (!snapshot) {
    return <div className="boot">Connecting to the Roxy backend…</div>;
  }

  const scope: TableScope = {
    network: scopeNetwork === "" ? null : Number(scopeNetwork),
    ecu: scopeEcu === "" ? null : Number(scopeEcu),
    direction: scopeDirection,
  };
  const showScope = scopedPage(page);
  const table = tableFor(snapshot, page, scope);
  const allTable = showScope ? tableFor(snapshot, page, EMPTY_SCOPE) : table;
  const activeScope = scope.network != null || scope.ecu != null;
  const scopeNoun = SCOPE_NOUN[page] ?? "rows";
  const clearScope = () => {
    setScopeNetwork("");
    setScopeEcu("");
    setScopeDirection("either");
  };
  const pageInfo = PAGES.find((item) => item.id === page);
  const tablePage = !["overview", "communication", "rules", "help", "export"].includes(page);
  const focusObject = (key: Key) => {
    setSelected(key);
    const target = PAGES.find((item) => item.kind === key.kind);
    if (target) setPage(target.id);
  };
  const matrixKind =
    pageInfo?.kind != null && isMatrixKind(pageInfo.kind) ? pageInfo.kind : null;
  const catalogKind =
    page === "units" ? "Unit" : page === "compumethods" ? "CompuMethod" : null;
  const reviewCount = snapshot.model.types.filter((type) => type.needs_review).length;

  return (
    <div className="app">
      <header className="topbar">
        <div className="brand">
          <span className="logo">R</span>
          <div>
            <h1>{snapshot.name || "Untitled project"}</h1>
            <div className="subtle">
              {STAGE_LABEL[snapshot.stage]}
              {snapshot.source_file ? ` · ${snapshot.source_file}` : ""}
              {snapshot.mock ? " · sample model" : ""}
            </div>
          </div>
        </div>
        <div className="actions">
          <button
            disabled={busy || !snapshot.can_undo}
            title="Undo (Ctrl+Z)"
            onClick={() => void undo()}
          >
            Undo
          </button>
          <button
            disabled={busy || !snapshot.can_redo}
            title="Redo (Ctrl+Shift+Z / Ctrl+Y)"
            onClick={() => void redo()}
          >
            Redo
          </button>
          <input
            ref={fileInput}
            type="file"
            accept=".arxml,.xml,.dbc"
            multiple
            hidden
            onChange={(event) => {
              void importFiles((event.currentTarget as HTMLInputElement).files);
              (event.currentTarget as HTMLInputElement).value = "";
            }}
          />
          <button disabled={busy} onClick={() => fileInput.current?.click()}>
            Import Matrix
          </button>
          <button disabled={busy} onClick={() => void loadSample()}>
            Load Sample
          </button>
          <button
            className="primary"
            disabled={busy || snapshot.counts.signals === 0}
            title={snapshot.counts.signals === 0 ? "Import a matrix first" : undefined}
            onClick={() => void generateNow()}
          >
            Generate Interfaces
          </button>
          <button
            disabled={busy || snapshot.counts.elements === 0}
            title={snapshot.counts.elements === 0 ? "Generate interfaces first" : undefined}
            onClick={() => void validate()}
          >
            Validate
          </button>
          <button disabled={busy} onClick={() => setPage("rules")}>
            Rules
          </button>
          <button
            disabled={busy || snapshot.counts.elements === 0}
            title={snapshot.counts.elements === 0 ? "Generate interfaces first" : undefined}
            onClick={() => void exportArxml()}
          >
            Export ARXML
          </button>
          <button
            disabled={busy || snapshot.counts.signals === 0}
            title={snapshot.counts.signals === 0 ? "Import a matrix first" : undefined}
            onClick={() => void saveMatrix()}
          >
            Save Matrix
          </button>
        </div>
      </header>

      {error && (
        <div className="error-bar">
          <span>{error}</span>
          <button className="link" onClick={() => setError(null)}>
            dismiss
          </button>
        </div>
      )}

      <div
        className="workspace"
        style={{
          gridTemplateColumns: `${layout.left}px 5px minmax(0, 1fr) 5px ${layout.right}px`,
        }}
      >
        <nav className="sidebar">
          <div className="sidebar-title">PAGES</div>
          {PAGES.map((item) => (
            <button
              key={item.id}
              className={page === item.id ? "page-row active" : "page-row"}
              onClick={() => setPage(item.id)}
            >
              <span>{item.label}</span>
              {countFor(snapshot, item.id) > 0 && (
                <span className="page-count">{countFor(snapshot, item.id)}</span>
              )}
            </button>
          ))}
          <div className="sidebar-summary">
            <div>{snapshot.counts.signals} signals</div>
            <div>{snapshot.counts.interfaces} interfaces</div>
            <div>{snapshot.counts.elements} data elements</div>
            <div>{snapshot.counts.types} data types</div>
          </div>
        </nav>

        <div
          className="resize-handle vertical"
          role="separator"
          aria-orientation="vertical"
          title="Drag to resize the page list; double-click to reset"
          onPointerDown={(event) => startResize("left", event)}
          onDblClick={resetLayout}
        />

        <main className="main">
          <div className="main-head">
            <div>
              <h2>{pageInfo?.label ?? "Workbench"}</h2>
              <span className="subtle">{reportHeadline(snapshot)}</span>
            </div>
            {tablePage && (
              <input
                className="filter"
                placeholder="Filter rows…"
                value={filter}
                onInput={(event) => setFilter((event.currentTarget as HTMLInputElement).value)}
              />
            )}
            {page === "types" && reviewCount > 0 && (
              <button className="primary" disabled={busy} onClick={() => void confirmTypes()}>
                Confirm {reviewCount} data types
              </button>
            )}
            {matrixKind && (
              <button
                className="primary"
                disabled={busy}
                onClick={() => setEditor({ kind: matrixKind, editKey: null })}
              >
                New {kindLabel(matrixKind)}
              </button>
            )}
            {catalogKind && (
              <button
                className="primary"
                disabled={busy}
                onClick={() => setEditor({ kind: catalogKind, editKey: null })}
              >
                New {kindLabel(catalogKind)}
              </button>
            )}
          </div>

          {showScope && (
            <div className="scope-bar">
              <span className="scope-title">SCOPE</span>
              <label className="scope-field">
                Network
                <select
                  value={scopeNetwork}
                  className={scopeNetwork === "" ? "" : "active"}
                  onChange={(event) =>
                    setScopeNetwork((event.currentTarget as HTMLSelectElement).value)
                  }
                >
                  <option value="">All networks</option>
                  {snapshot.comm.networks.map((network) => (
                    <option value={network.id} key={network.id}>
                      {network.name}
                    </option>
                  ))}
                </select>
              </label>
              <span className="scope-sep">›</span>
              <label className="scope-field">
                ECU
                <select
                  value={scopeEcu}
                  className={scopeEcu === "" ? "" : "active"}
                  onChange={(event) =>
                    setScopeEcu((event.currentTarget as HTMLSelectElement).value)
                  }
                >
                  <option value="">All ECUs</option>
                  {snapshot.comm.ecus.map((ecu) => (
                    <option value={ecu.id} key={ecu.id}>
                      {ecu.name}
                    </option>
                  ))}
                </select>
              </label>
              {scopeEcu !== "" && (
                <label className="scope-field">
                  Direction
                  <select
                    value={scopeDirection}
                    onChange={(event) =>
                      setScopeDirection(
                        (event.currentTarget as HTMLSelectElement)
                          .value as ScopeDirection,
                      )
                    }
                  >
                    <option value="either">Sent or received</option>
                    <option value="sent">Sent</option>
                    <option value="received">Received</option>
                  </select>
                </label>
              )}
              <button
                type="button"
                className="link scope-clear"
                disabled={!activeScope}
                onClick={clearScope}
              >
                Clear
              </button>
              <span className="scope-count">
                {table.rows.length} of {allTable.rows.length} {scopeNoun}
              </span>
            </div>
          )}

          <div className={tablePage ? "main-body table-page" : "main-body"}>
            {page === "overview" ? (
              <Overview
                snapshot={snapshot}
                onGenerate={() => void generateNow()}
                onExportEcus={(ecus) => void setExportEcus(ecus)}
              />
            ) : page === "communication" ? (
              <CommunicationMatrix snapshot={snapshot} onSelect={focusObject} />
            ) : page === "rules" ? (
              <RulesPage
                snapshot={snapshot}
                options={options}
                busy={busy}
                onSave={(rules) => void saveRules(rules)}
              />
            ) : page === "help" ? (
              <HelpPage />
            ) : page === "export" ? (
              <ExportPreview
                plan={plan?.plan ?? null}
                summary={plan?.summary ?? "No export plan yet."}
                busy={busy}
                onExport={() => void exportArxml()}
                onSelect={focusObject}
              />
            ) : (
              <DataTable
                model={table}
                selected={selected}
                filter={filter}
                onSelect={focusObject}
              />
            )}
          </div>
        </main>

        <div
          className="resize-handle vertical"
          role="separator"
          aria-orientation="vertical"
          title="Drag to resize the inspector; double-click to reset"
          onPointerDown={(event) => startResize("right", event)}
          onDblClick={resetLayout}
        />

        <Inspector
          inspect={inspect}
          selected={selected}
          loading={inspectLoading}
          types={snapshot.model.types.map((type) => ({ id: type.id, name: type.name }))}
          busy={busy}
          onElementEdit={saveElement}
          onDescriptionEdit={saveDescription}
          onSelect={focusObject}
          onEdit={(key) => setEditor({ kind: key.kind, editKey: key })}
          onRename={renameSelected}
          onDelete={deleteSelected}
        />
      </div>

      <Reports
        snapshot={snapshot}
        tab={bottom}
        height={layout.bottom}
        onResizeStart={(event) => startResize("bottom", event)}
        onResetLayout={resetLayout}
        onTab={setBottom}
        onSelect={focusObject}
      />
      {editor && (
        isGeneratedKind(editor.kind) ? (
          <GeneratedEditor
            key={`${editor.kind}-${editor.editKey?.id ?? "new"}`}
            kind={editor.kind as "Interface" | "DataElement" | "DataType"}
            editKey={editor.editKey}
            snapshot={snapshot}
            onClose={() => setEditor(null)}
            onSave={saveGenerated}
          />
        ) : isCatalogKind(editor.kind) ? (
          <CatalogEditor
            key={`${editor.kind}-${editor.editKey?.id ?? "new"}`}
            kind={editor.kind === "Unit" ? "Unit" : "CompuMethod"}
            editKey={editor.editKey}
            snapshot={snapshot}
            onClose={() => setEditor(null)}
            onSave={saveCatalog}
          />
        ) : (
          <MatrixEditor
            key={`${editor.kind}-${editor.editKey?.id ?? "new"}`}
            kind={editor.kind}
            editKey={editor.editKey}
            snapshot={snapshot}
            onClose={() => setEditor(null)}
            onSave={saveMatrixEdit}
          />
        )
      )}
      {busy && <div className="busy">Working…</div>}
    </div>
  );
}

function Overview({
  snapshot,
  onGenerate,
  onExportEcus,
}: {
  snapshot: Snapshot;
  onGenerate: () => void;
  onExportEcus: (ecus: number[]) => void;
}) {
  const warnings = snapshot.diagnostics.filter((item) => item.severity === "Warning").length;
  const errors = snapshot.diagnostics.filter((item) => item.severity === "Error").length;
  const [scopeNotice, setScopeNotice] = useState<string | null>(null);
  const allEcus = snapshot.comm.ecus.map((ecu) => ecu.id);
  const selectedEcus =
    snapshot.export_ecus.length === 0 ? new Set(allEcus) : new Set(snapshot.export_ecus);
  const cards = [
    ["Signals", snapshot.counts.signals],
    ["PDUs", snapshot.counts.pdus],
    ["Frames", snapshot.counts.frames],
    ["ECUs", snapshot.counts.ecus],
    ["Interfaces", snapshot.counts.interfaces],
    ["Data elements", snapshot.counts.elements],
    ["Data types", snapshot.counts.types],
  ] as const;

  return (
    <div className="overview">
      <div className="cards">
        {cards.map(([label, value]) => (
          <div className="card" key={label}>
            <span>{label}</span>
            <strong>{value}</strong>
          </div>
        ))}
      </div>
      <section className="panel">
        <h3>Export scope</h3>
        {snapshot.comm.ecus.length === 0 ? (
          <p className="hint">No ECUs loaded.</p>
        ) : (
          <>
            <p className="hint">
              The dependency closure of the ECUs in scope is written. All ECUs are in
              scope when none is selected explicitly.
            </p>
            {scopeNotice && <p className="note tone-warning">{scopeNotice}</p>}
            <Checklist
              options={snapshot.comm.ecus.map((ecu) => ({
                id: ecu.id,
                label: ecu.name,
              }))}
              selected={allEcus.filter((id) => selectedEcus.has(id))}
              onChange={(ids) => {
                const next = allEcus.filter((id) => ids.includes(id));
                if (next.length === 0) {
                  setScopeNotice(
                    "At least one ECU must stay in scope; an empty selection would export every ECU.",
                  );
                  return;
                }
                setScopeNotice(null);
                onExportEcus(next.length === allEcus.length ? [] : next);
              }}
              placeholder="Select ECUs…"
              empty="No ECUs loaded."
              summary={(selected, options) =>
                selected.length === 0
                  ? "No ECUs in scope"
                  : selected.length === options.length
                    ? `All ${options.length} ECUs`
                    : `${selected.length} of ${options.length} ECUs`
              }
            />
          </>
        )}
      </section>
      <div className="overview-row">
        <section className="panel">
          <h3>Current model</h3>
          <p>{reportHeadline(snapshot)}</p>
          <p className="hint">
            {errors} error(s), {warnings} warning(s). Generate after changing the matrix
            or the mapping rules.
          </p>
          <button className="primary" onClick={onGenerate} disabled={snapshot.counts.signals === 0}>
            Generate Interfaces
          </button>
        </section>
        <section className="panel">
          <h3>Workflow</h3>
          <ol>
            <li>Import an ARXML or DBC matrix, or load the sample.</li>
            <li>Review the pages and the Problems panel.</li>
            <li>Adjust Mapping Rules, then Generate Interfaces.</li>
            <li>Validate, then export the ARXML for System Composer.</li>
          </ol>
        </section>
      </div>
    </div>
  );
}
