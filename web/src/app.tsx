import { useCallback, useEffect, useRef, useState } from "preact/hooks";
import type { CompuMethod, ElementEdit, Key, Kind, MatrixEdit, PlanResponse, RuleOptionsResponse, Rules, SchemaVersion, Snapshot, SupplierDiff, TrafficReport, Unit } from "./types";
import { api, download, readBase64 } from "./api";
import { toCsv } from "./csv";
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
import { NetworkTraffic } from "./components/NetworkTraffic";
import { Visualization } from "./components/Visualization";
import { CommandPalette } from "./components/CommandPalette";
import { EthernetPage } from "./components/EthernetPage";
import { GatewayPage } from "./components/GatewayPage";
import { GatewayEditor } from "./components/GatewayEditor";
import { SomeIpPage } from "./components/SomeIpPage";
import { SomeIpEditor } from "./components/SomeIpEditor";
import { SoadEditor, type SoadKind } from "./components/SoadEditor";
import { SupplierDiffDialog } from "./components/SupplierDiffDialog";
import { ContextMenu, type ContextMenuItem } from "./components/ContextMenu";
import { RenameDialog } from "./components/RenameDialog";
import { ToolbarMenu } from "./components/ToolbarMenu";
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

const PAGE_GROUPS: { title: string; ids: PageId[] }[] = [
  {
    title: "通信",
    ids: ["overview", "communication", "visualization", "traffic", "gateways"],
  },
  {
    title: "建模对象",
    ids: [
      "networks",
      "ethernet",
      "someip",
      "ecus",
      "frames",
      "pdus",
      "groups",
      "signals",
    ],
  },
  {
    title: "编码字典",
    ids: ["compumethods", "basetypes", "units"],
  },
  {
    title: "生成与导出",
    ids: ["interfaces", "elements", "types", "export"],
  },
  {
    title: "配置",
    ids: ["rules", "help"],
  },
];

const STAGE_LABEL: Record<Snapshot["stage"], string> = {
  Empty: "尚未导入",
  Imported: "已导入矩阵",
  Generated: "已生成接口",
  Validated: "已校验",
  Exported: "已导出",
};

const SCOPE_NOUN: Partial<Record<PageId, string>> = {
  frames: "帧",
  pdus: "PDU",
  groups: "信号组",
  signals: "信号",
};

type PanelAxis = "left" | "right" | "bottom";

interface PanelLayout {
  left: number;
  right: number;
  bottom: number;
  rightCollapsed: boolean;
  bottomCollapsed: boolean;
}

const DEFAULT_LAYOUT: PanelLayout = {
  left: 196,
  right: 320,
  bottom: 210,
  rightCollapsed: false,
  // The report panel starts as a tab strip; imports, generation and validation
  // expand it when they have something to say.
  bottomCollapsed: true,
};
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
      rightCollapsed: saved.rightCollapsed === true,
      bottomCollapsed: saved.bottomCollapsed !== false,
    };
  } catch {
    return DEFAULT_LAYOUT;
  }
}

export function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [page, setPage] = useState<PageId>("overview");
  const [visualFrameId, setVisualFrameId] = useState<number | null>(null);
  const [visualMode, setVisualMode] = useState<"bits" | "schedule">("bits");
  const [collapsedGroups, setCollapsedGroups] = useState<Set<string>>(
    () => new Set(),
  );
  const [commandOpen, setCommandOpen] = useState(false);
  const [selected, setSelected] = useState<Key | null>(null);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        if (snapshot) setCommandOpen(true);
      } else if (event.key === "Escape") {
        setCommandOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [snapshot]);
  const [inspect, setInspect] = useState<Awaited<ReturnType<typeof api.inspect>> | null>(null);
  const [inspectLoading, setInspectLoading] = useState(false);
  const [options, setOptions] = useState<RuleOptionsResponse | null>(null);
  const [plan, setPlan] = useState<PlanResponse | null>(null);
  const [traffic, setTraffic] = useState<TrafficReport | null>(null);
  const [editor, setEditor] = useState<{ kind: Kind; editKey: Key | null } | null>(null);
  const [soadEditor, setSoadEditor] = useState<{
    kind: SoadKind;
    id: number | null;
  } | null>(null);
  const [gatewayEditor, setGatewayEditor] = useState<number | null | undefined>(undefined);
  const [serviceEditor, setServiceEditor] = useState<number | null | undefined>(undefined);
  const [routingGroupRename, setRoutingGroupRename] = useState<string | null>(null);
  const [supplierDiff, setSupplierDiff] = useState<SupplierDiff | null>(null);
  const [supplierFiles, setSupplierFiles] = useState<
    { name: string; data: string }[] | null
  >(null);
  const [renameTarget, setRenameTarget] = useState<Key | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    key: Key;
    x: number;
    y: number;
  } | null>(null);
  const [bottom, setBottom] = useState<BottomTab>("problems");
  const [filter, setFilter] = useState("");
  const [scopeNetwork, setScopeNetwork] = useState("");
  const [scopeEcu, setScopeEcu] = useState("");
  const [scopeDirection, setScopeDirection] = useState<ScopeDirection>("either");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const addFileInput = useRef<HTMLInputElement>(null);
  const compareFileInput = useRef<HTMLInputElement>(null);
  const projectFileInput = useRef<HTMLInputElement>(null);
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

  // At laptop widths the table needs the inspector's 320 px more than the
  // inspector needs to stay open; crossing the breakpoint collapses or
  // restores it without touching the saved manual width.
  useEffect(() => {
    const query = window.matchMedia("(max-width: 1299px)");
    // On first load only the narrow side is enforced: a manual collapse made
    // on a wide screen must survive a reload.
    if (query.matches) {
      setLayout((current) =>
        current.rightCollapsed ? current : { ...current, rightCollapsed: true },
      );
    }
    const onChange = (event: MediaQueryListEvent) =>
      setLayout((current) =>
        current.rightCollapsed === event.matches
          ? current
          : { ...current, rightCollapsed: event.matches },
      );
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);

  // An Error is never hidden behind a collapsed report panel.
  useEffect(() => {
    if (snapshot?.diagnostics.some((item) => item.severity === "Error")) {
      setLayout((current) =>
        current.bottomCollapsed ? { ...current, bottomCollapsed: false } : current,
      );
    }
  }, [snapshot?.diagnostics]);

  useEffect(() => {
    setScopeNetwork("");
    setScopeEcu("");
    setScopeDirection("either");
    setRenameTarget(null);
  }, [matrixIdentity]);

  useEffect(() => {
    setContextMenu(null);
  }, [page, editor, busy, matrixIdentity]);

  // A selection belongs to the page that shows that object kind. Carrying a
  // signal into the data-type page leaves the inspector describing something
  // the table no longer shows.
  useEffect(() => {
    const kind = PAGES.find((item) => item.id === page)?.kind;
    if (kind != null && selected != null && selected.kind !== kind) {
      setSelected(null);
    }
  }, [page, selected]);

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

  const toggleRight = () =>
    setLayout((current) => ({ ...current, rightCollapsed: !current.rightCollapsed }));

  const toggleBottom = () =>
    setLayout((current) => ({ ...current, bottomCollapsed: !current.bottomCollapsed }));

  // Programmatic report changes must not land in a collapsed panel.
  const showBottom = (tab: BottomTab) => {
    setBottom(tab);
    setLayout((current) =>
      current.bottomCollapsed ? { ...current, bottomCollapsed: false } : current,
    );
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

  useEffect(() => {
    if (page !== "traffic" || !snapshot) return;
    setTraffic(null);
    api
      .networkLoad()
      .then(setTraffic)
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
      if (editor != null || renameTarget != null || busy || !snapshot) return;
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
  }, [busy, editor, renameTarget, snapshot]);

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
    showBottom("generation");
  };

  const loadSample = () =>
    run(async () => {
      const next = await api.sample();
      setPage("signals");
      setSelected(null);
      showBottom("import");
      return next;
    });

  const saveProject = async () => {
    setBusy(true);
    setError(null);
    try {
      const file = await api.saveProject();
      if (file.content) {
        download(file.filename, file.content, "application/json;charset=utf-8");
      }
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const openProject = async (files: FileList | null) => {
    if (!files || files.length === 0) return;
    const file = files[0];
    setBusy(true);
    setError(null);
    try {
      const next = await api.openProject(file.name, await file.text());
      setSnapshot(next);
      setPage("overview");
      setSelected(null);
      setInspect(null);
      setEditor(null);
      setSupplierDiff(null);
      showBottom("import");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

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
      showBottom("import");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const generateNow = () =>
    run(api.generate, generate);

  const appendFiles = async (files: FileList | null) => {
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
      const next = await api.appendFiles(uploaded);
      setSnapshot(next);
      setPage("signals");
      setSelected(null);
      showBottom("import");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const compareSupplierFile = async (files: FileList | null) => {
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
      setSupplierFiles(uploaded);
      setSupplierDiff(await api.compareFiles(uploaded));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const validate = () =>
    run(api.validate, () => showBottom("problems"));

  const confirmTypes = () =>
    run(api.confirmTypes, (next) => {
      generate(next);
      showBottom("generation");
    });

  const exportArxml = async () => {
    setBusy(true);
    setError(null);
    try {
      const file = await api.exportArxml();
      if (file.content) download(file.filename, file.content);
      const next = await api.state();
      setSnapshot(next);
      showBottom("export");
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
      showBottom("matrix");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const setBaseline = async () => {
    setBusy(true);
    setError(null);
    try {
      const baseline = await api.setBaseline();
      setPlan((current) =>
        current == null ? current : { ...current, baseline },
      );
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const setSchema = (schema: SchemaVersion) =>
    run(() => api.setSchema(schema));

  const downloadTraceability = async () => {
    setBusy(true);
    setError(null);
    try {
      const rows = await api.traceability();
      const csv = toCsv([
        [
          "Signal",
          "PDU",
          "Frame",
          "Network",
          "Senders",
          "Receivers",
          "Interface",
          "DataElement",
          "DataType",
          "Status",
          "Exported",
        ],
        ...rows.map((row) => [
          row.signal_name,
          row.pdu ?? "",
          row.frame ?? "",
          row.network ?? "",
          row.senders.join("; "),
          row.receivers.join("; "),
          row.interface_name ?? "",
          row.element_name ?? "",
          row.data_type_name ?? "",
          row.status,
          row.exported ? "yes" : "no",
        ]),
      ]);
      download(
        "traceability.csv",
        `\uFEFF${csv}`,
        "text/csv;charset=utf-8",
      );
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const exportDbc = async (network: number) => {
    setBusy(true);
    setError(null);
    try {
      const file = await api.exportDbc(network);
      if (!file.content) {
        const blocked = file.report.lines.find((line) => line.kind === "Blocked");
        setError(
          blocked
            ? `${blocked.code} ${blocked.reason}`
            : file.report.lines[0]?.reason ?? "DBC 导出未生成文件。",
        );
        return;
      }
      download(file.filename, file.content, "text/plain;charset=utf-8");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const exportFibex = async (network: number) => {
    setBusy(true);
    setError(null);
    try {
      const file = await api.exportFibex(network);
      if (!file.content) {
        const blocked = file.report.lines.find((line) => line.kind === "Blocked");
        setError(
          blocked
            ? `${blocked.code} ${blocked.reason}`
            : file.report.lines[0]?.reason ?? "FIBEX 导出未生成文件。",
        );
        return;
      }
      download(file.filename, file.content, "application/xml;charset=utf-8");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const exportEcuExtract = async (ecu: number) => {
    setBusy(true);
    setError(null);
    try {
      const file = await api.saveMatrixEcu(ecu);
      if (!file.content) {
        const blocked = file.report.lines.find((line) => line.kind === "Blocked");
        setError(
          blocked
            ? `${blocked.code} ${blocked.reason}`
            : file.report.lines[0]?.reason ?? "ECU 抽取未生成文件。",
        );
        return;
      }
      download(file.filename, file.content);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const exportEcuDbc = async (ecu: number, network: number) => {
    setBusy(true);
    setError(null);
    try {
      const file = await api.exportDbcEcu(ecu, network);
      if (!file.content) {
        const blocked = file.report.lines.find((line) => line.kind === "Blocked");
        setError(
          blocked
            ? `${blocked.code} ${blocked.reason}`
            : file.report.lines[0]?.reason ?? "ECU DBC 导出未生成文件。",
        );
        return;
      }
      download(file.filename, file.content, "text/plain;charset=utf-8");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const exportScopedMatrix = async (networks: number[]) => {
    setBusy(true);
    setError(null);
    try {
      const file = await api.saveMatrixScope(networks);
      if (!file.content) {
        const blocked = file.report.lines.find((line) => line.kind === "Blocked");
        setError(
          blocked
            ? `${blocked.code} ${blocked.reason}`
            : file.report.lines[0]?.reason ?? "按范围导出矩阵未生成文件。",
        );
        return;
      }
      download(file.filename, file.content);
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
    setRenameTarget(key);
  };

  const saveRename = async (name: string): Promise<string | null> => {
    if (!renameTarget || !snapshot) return "当前没有正在重命名的对象。";
    const taken = <T extends { id: number; name: string }>(items: T[]) =>
      items.some((item) => item.id !== renameTarget.id && item.name === name);
    const comm = snapshot.comm;
    const duplicate =
      (renameTarget.kind === "Ecu" && taken(comm.ecus)) ||
      (renameTarget.kind === "Network" && taken(comm.networks)) ||
      (renameTarget.kind === "Frame" && taken(comm.frames)) ||
      (renameTarget.kind === "Pdu" && taken(comm.pdus)) ||
      (renameTarget.kind === "Signal" && taken(comm.signals)) ||
      (renameTarget.kind === "SignalGroup" && taken(comm.groups));
    if (duplicate) {
      return `${name} 已被另一个${kindLabel(renameTarget.kind)}使用。`;
    }
    try {
      const next = await api.rename(renameTarget.kind, renameTarget.id, name);
      setSnapshot(next);
      setSelected(renameTarget);
      return null;
    } catch (reason) {
      return reason instanceof Error ? reason.message : String(reason);
    }
  };

  const deleteSelected = (key: Key) => {
    if (!snapshot) return;
    const name = nameOf(snapshot, key);
    if (!window.confirm(`删除 ${name || key.kind}？其依赖对象也会一并删除。`)) {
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

  const saveMatrixEdit = async (edit: MatrixEdit): Promise<string | null> => {    if (!editor) return "矩阵表单未打开。";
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
      showBottom("problems");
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
    if (!editor) return "目录表单未打开。";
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

  const mergeUnits = async (source: number, target: number): Promise<string | null> => {
    try {
      const next = await api.mergeUnits(source, target);
      setSnapshot(next);
      setSelected({ kind: "Unit", id: target });
      return null;
    } catch (reason) {
      return reason instanceof Error ? reason.message : String(reason);
    }
  };

  if (!snapshot) {
    return <div className="boot">正在连接 Roxy 后端…</div>;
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
  const scopeNoun = SCOPE_NOUN[page] ?? "行";
  const clearScope = () => {
    setScopeNetwork("");
    setScopeEcu("");
    setScopeDirection("either");
  };
  const pageInfo = PAGES.find((item) => item.id === page);
  const objectPage = pageInfo?.kind != null;
  const tablePage = ![
    "overview",
    "communication",
    "visualization",
    "traffic",
    "ethernet",
    "someip",
    "gateways",
    "rules",
    "help",
    "export",
  ].includes(page);
  const focusObject = (key: Key) => {
    setSelected(key);
    const target = PAGES.find((item) => item.kind === key.kind);
    if (target) setPage(target.id);
  };

  const revealObject = (key: Key) => {
    setFilter("");
    clearScope();
    focusObject(key);
  };

  const showFiltered = (next: PageId, text: string) => {
    clearScope();
    setPage(next);
    setFilter(text);
    setSelected(null);
  };

  const filterByNetwork = (id: number, next: "frames" | "pdus") => {
    setPage(next);
    setFilter("");
    setSelected(null);
    setScopeNetwork(String(id));
    setScopeEcu("");
    setScopeDirection("either");
  };

  const filterByEcu = (
    id: number,
    direction: ScopeDirection,
    next: "frames" | "signals",
  ) => {
    setPage(next);
    setFilter("");
    setSelected(null);
    setScopeNetwork("");
    setScopeEcu(String(id));
    setScopeDirection(direction);
  };

  const copyName = (text: string) => {
    if (!text) return;
    const fallback = () => {
      const area = document.createElement("textarea");
      area.value = text;
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.appendChild(area);
      area.select();
      let copied = false;
      try {
        copied = document.execCommand("copy");
      } catch {
        copied = false;
      }
      area.remove();
      if (!copied) setError("无法将名称复制到剪贴板。");
    };
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(text).catch(fallback);
    } else {
      fallback();
    }
  };

  const openContextMenu = (key: Key, event: MouseEvent) => {
    if (busy) return;
    event.preventDefault();
    setSelected(key);
    setContextMenu({ key, x: event.clientX, y: event.clientY });
  };
  const closeContextMenu = useCallback(() => setContextMenu(null), []);

  const contextItemsFor = (key: Key): ContextMenuItem[] => {
    const name = nameOf(snapshot, key);
    const items: ContextMenuItem[] = [];
    const editable =
      isMatrixKind(key.kind) ||
      isCatalogKind(key.kind) ||
      isGeneratedKind(key.kind);
    if (editable) {
      items.push({
        label: "编辑",
        action: () => setEditor({ kind: key.kind, editKey: key }),
      });
    }
    if (isMatrixKind(key.kind)) {
      items.push({ label: "重命名", action: () => renameSelected(key) });
    }
    if (name) {
      items.push({ label: "复制名称", action: () => copyName(name) });
    }

    const navigation: ContextMenuItem[] = [];
    const open = (kind: Kind, id: number, label: string, hint: string) =>
      navigation.push({
        label,
        hint,
        action: () => revealObject({ kind, id }),
      });
    if (key.kind === "Frame") {
      const frame = snapshot.comm.frames.find((item) => item.id === key.id);
      const pdu =
        frame?.pdu == null
          ? null
          : snapshot.comm.pdus.find((item) => item.id === frame.pdu) ?? null;
      if (pdu) open("Pdu", pdu.id, "打开 PDU", pdu.name);
      navigation.push({
        label: "在信号布局中打开",
        hint: frame?.name,
        action: () => {
          setVisualFrameId(frame?.id ?? null);
          setVisualMode("bits");
          setPage("visualization");
          setSelected(key);
        },
      });
      if (frame?.flexray) {
        navigation.push({
          label: "查看 FlexRay 槽位",
          hint: `slot ${frame.flexray.slot_id}`,
          action: () => {
            setVisualFrameId(frame.id);
            setVisualMode("schedule");
            setPage("visualization");
            setSelected(key);
          },
        });
      }
      if (page !== "communication") {
        navigation.push({
          label: "在通信矩阵中打开",
          action: () => {
            setFilter("");
            setPage("communication");
            setSelected(key);
          },
        });
      }
    } else if (key.kind === "Pdu") {
      const pdu = snapshot.comm.pdus.find((item) => item.id === key.id);
      if (pdu) {
        const frame =
          pdu.frame == null
            ? null
            : snapshot.comm.frames.find((item) => item.id === pdu.frame) ?? null;
        if (frame) open("Frame", frame.id, "打开帧", frame.name);
        if (pdu.container != null) {
          const parent = snapshot.comm.pdus.find(
            (item) => item.id === pdu.container,
          );
          if (parent) open("Pdu", parent.id, "打开容器", parent.name);
        }
        if (pdu.multiplexed_parent != null) {
          const parent = snapshot.comm.pdus.find(
            (item) => item.id === pdu.multiplexed_parent,
          );
          if (parent) open("Pdu", parent.id, "打开多路复用 PDU", parent.name);
        }
        if (pdu.secured_parent != null) {
          const parent = snapshot.comm.pdus.find(
            (item) => item.id === pdu.secured_parent,
          );
          if (parent) open("Pdu", parent.id, "打开安全 PDU", parent.name);
        }
        if (pdu.secured_payload != null) {
          const payload = snapshot.comm.pdus.find(
            (item) => item.id === pdu.secured_payload,
          );
          if (payload) open("Pdu", payload.id, "打开载荷", payload.name);
        }
        const signalPdu =
          pdu.kind === "Signal"
            ? pdu
            : pdu.kind === "Secured" && !pdu.secured?.use_as_cryptographic_ipdu
              ? snapshot.comm.pdus.find((item) => item.id === pdu.secured_payload) ??
                null
              : null;
        if (signalPdu && signalPdu.signals.length > 0) {
          navigation.push({
            label: "显示信号",
            hint: signalPdu.name,
            action: () => showFiltered("signals", signalPdu.name),
          });
        }
      }
    } else if (key.kind === "Signal") {
      const signal = snapshot.comm.signals.find((item) => item.id === key.id);
      if (signal) {
        const pdu = snapshot.comm.pdus.find((item) => item.id === signal.pdu);
        if (pdu) open("Pdu", pdu.id, "打开 PDU", pdu.name);
        const element = snapshot.model.elements.find(
          (item) => item.source_signal === key.id,
        );
        if (element) open("DataElement", element.id, "打开数据元素", element.name);
      }
    } else if (key.kind === "Network") {
      const network = snapshot.comm.networks.find((item) => item.id === key.id);
      if (network) {
        navigation.push(
          {
            label: "显示此网络上的帧",
            hint: network.name,
            action: () => filterByNetwork(network.id, "frames"),
          },
          {
            label: "显示此网络上的 PDU",
            hint: network.name,
            action: () => filterByNetwork(network.id, "pdus"),
          },
          {
            label: "显示此网络上的 ECU",
            action: () => {
              clearScope();
              setPage("ecus");
              setFilter(network.name);
              setSelected(null);
            },
          },
        );
      }
    } else if (key.kind === "Ecu") {
      const ecu = snapshot.comm.ecus.find((item) => item.id === key.id);
      if (ecu) {
        navigation.push(
          {
            label: "显示发送的帧",
            hint: ecu.name,
            action: () => filterByEcu(ecu.id, "sent", "frames"),
          },
          {
            label: "显示接收的帧",
            hint: ecu.name,
            action: () => filterByEcu(ecu.id, "received", "frames"),
          },
          {
            label: "显示发送的信号",
            hint: ecu.name,
            action: () => filterByEcu(ecu.id, "sent", "signals"),
          },
          {
            label: "显示接收的信号",
            hint: ecu.name,
            action: () => filterByEcu(ecu.id, "received", "signals"),
          },
          {
            label: "显示所属网络",
            action: () => {
              clearScope();
              setPage("networks");
              setFilter(ecu.name);
              setSelected(null);
            },
          },
        );
      }
    } else if (key.kind === "Interface") {
      const interfaceItem = snapshot.model.interfaces.find(
        (item) => item.id === key.id,
      );
      if (interfaceItem) {
        navigation.push({
          label: "显示数据元素",
          hint: interfaceItem.name,
          action: () => showFiltered("elements", interfaceItem.name),
        });
      }
    } else if (key.kind === "DataElement") {
      const element = snapshot.model.elements.find((item) => item.id === key.id);
      if (element) {
        if (element.source_signal != null) {
          const signal = snapshot.comm.signals.find(
            (item) => item.id === element.source_signal,
          );
          if (signal) open("Signal", signal.id, "打开源信号", signal.name);
        }
        if (element.data_type != null) {
          const type = snapshot.model.types.find(
            (item) => item.id === element.data_type,
          );
          if (type) open("DataType", type.id, "打开数据类型", type.name);
        }
        const interfaceItem = snapshot.model.interfaces.find(
          (item) => item.id === element.interface_id,
        );
        if (interfaceItem) {
          open("Interface", interfaceItem.id, "打开接口", interfaceItem.name);
        }
      }
    } else if (key.kind === "DataType") {
      const type = snapshot.model.types.find((item) => item.id === key.id);
      if (type) {
        navigation.push({
          label: "显示使用它的数据元素",
          hint: type.name,
          action: () => showFiltered("elements", type.name),
        });
      }
    } else if (key.kind === "Unit") {
      const unit = snapshot.comm.units.find((item) => item.id === key.id);
      if (unit?.display_name) {
        navigation.push({
          label: "显示使用此单位的信号",
          hint: unit.display_name,
          action: () => showFiltered("signals", unit.display_name),
        });
      }
    } else if (key.kind === "BaseType") {
      const base = snapshot.comm.base_types.find((item) => item.id === key.id);
      if (base) {
        navigation.push({
          label: "显示使用此类型的信号",
          hint: base.name,
          action: () => showFiltered("signals", base.name),
        });
      }
    }

    navigation.forEach((item, index) => {
      items.push({ ...item, separated: index === 0 });
    });
    if (isMatrixKind(key.kind) || isCatalogKind(key.kind)) {
      items.push({
        label: "删除",
        danger: true,
        separated: true,
        action: () => deleteSelected(key),
      });
    }
    return items;
  };
  const matrixKind =
    pageInfo?.kind != null && isMatrixKind(pageInfo.kind) ? pageInfo.kind : null;
  const catalogKind =
    page === "units" ? "Unit" : page === "compumethods" ? "CompuMethod" : null;
  const reviewCount = snapshot.model.types.filter((type) => type.needs_review).length;
  const needsGeneration =
    snapshot.stage === "Imported" && snapshot.counts.elements > 0;
  const sourceIsDbc = snapshot.source_file?.toLowerCase().endsWith(".dbc") ?? false;
  const sourceCount = snapshot.source_file?.split(" + ").length ?? 0;
  const sourceLabel =
    sourceCount > 1
      ? `${sourceCount} 个源文件`
      : snapshot.source_file ?? "";
  const canAppend = snapshot.counts.signals > 0 && !snapshot.mock && !sourceIsDbc;
  const appendTitle = sourceIsDbc
    ? "DBC 是单一的自包含矩阵，请改为导入 ARXML 抽取文件。"
    : snapshot.mock
      ? "请先导入真实矩阵，再追加 ARXML 文件。"
      : snapshot.counts.signals === 0
        ? "请先导入矩阵。"
        : "向当前矩阵追加更多 ARXML 文件。";
  const inspectorQuickActions: { label: string; onClick: () => void }[] = [];
  if (selected?.kind === "Frame") {
    const frame = snapshot.comm.frames.find((item) => item.id === selected.id);
    if (frame) {
      inspectorQuickActions.push({
        label: "信号布局",
        onClick: () => {
          setVisualFrameId(frame.id);
          setVisualMode("bits");
          setPage("visualization");
        },
      });
      if (frame.flexray) {
        inspectorQuickActions.push({
          label: "FlexRay 槽位",
          onClick: () => {
            setVisualFrameId(frame.id);
            setVisualMode("schedule");
            setPage("visualization");
          },
        });
      }
      if (frame.pdu !== 0xffffffff) {
        const pdu = snapshot.comm.pdus.find((item) => item.id === frame.pdu);
        if (pdu) {
          inspectorQuickActions.push({
            label: "打开 PDU",
            onClick: () => focusObject({ kind: "Pdu", id: pdu.id }),
          });
        }
      }
    }
  } else if (selected?.kind === "Pdu") {
    const pdu = snapshot.comm.pdus.find((item) => item.id === selected.id);
    const frame = pdu?.frame == null
      ? null
      : snapshot.comm.frames.find((item) => item.id === pdu.frame);
    if (frame) {
      inspectorQuickActions.push({
        label: "在布局中查看",
        onClick: () => {
          setVisualFrameId(frame.id);
          setVisualMode("bits");
          setPage("visualization");
        },
      });
    }
  } else if (selected?.kind === "Signal") {
    const signal = snapshot.comm.signals.find((item) => item.id === selected.id);
    const pdu = signal
      ? snapshot.comm.pdus.find((item) => item.id === signal.pdu)
      : null;
    if (pdu) {
      inspectorQuickActions.push({
        label: "打开所属 PDU",
        onClick: () => focusObject({ kind: "Pdu", id: pdu.id }),
      });
    }
  } else if (selected?.kind === "Network") {
    const network = snapshot.comm.networks.find((item) => item.id === selected.id);
    if (network?.flexray) {
      inspectorQuickActions.push({
        label: "FlexRay 槽位",
        onClick: () => {
          setVisualFrameId(null);
          setVisualMode("schedule");
          setPage("visualization");
        },
      });
    }
  }

  return (
    <div className="app">
      <header className="topbar">
        <div className="brand">
          <span className="logo">R</span>
          <div>
            <h1>{snapshot.name || "未命名项目"}</h1>
            <div className="subtle" title={snapshot.source_file ?? undefined}>
              {STAGE_LABEL[snapshot.stage]}
              {sourceLabel ? ` · ${sourceLabel}` : ""}
              {snapshot.mock ? " · 示例模型" : ""}
            </div>
          </div>
        </div>
        {busy && <span className="busy-pill">处理中…</span>}
        <div className="actions">
          <button
            className="command-trigger"
            title="搜索任何帧、PDU、信号、ECU 或网络（Ctrl+K）"
            onClick={() => setCommandOpen(true)}
          >
            搜索 <kbd>Ctrl K</kbd>
          </button>
          <span className="action-divider" aria-hidden="true" />
          <button
            className="icon-button"
            aria-label="撤销"
            title="撤销（Ctrl+Z）"
            disabled={busy || !snapshot.can_undo}
            onClick={() => void undo()}
          >
            <svg width="15" height="15" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
              <path d="M6.5 3.5 3 6.5l3.5 3" />
              <path d="M3.5 6.5h5.2a3.8 3.8 0 0 1 0 7.6H6" />
            </svg>
          </button>
          <button
            className="icon-button"
            aria-label="重做"
            title="重做（Ctrl+Shift+Z / Ctrl+Y）"
            disabled={busy || !snapshot.can_redo}
            onClick={() => void redo()}
          >
            <svg width="15" height="15" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
              <path d="M9.5 3.5 13 6.5l-3.5 3" />
              <path d="M12.5 6.5H7.3a3.8 3.8 0 0 0 0 7.6H10" />
            </svg>
          </button>
          <input
            ref={projectFileInput}
            type="file"
            accept=".roxyproj,application/json"
            hidden
            onChange={(event) => {
              void openProject((event.currentTarget as HTMLInputElement).files);
              (event.currentTarget as HTMLInputElement).value = "";
            }}
          />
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
          <input
            ref={addFileInput}
            type="file"
            accept=".arxml,.xml"
            multiple
            hidden
            onChange={(event) => {
              void appendFiles((event.currentTarget as HTMLInputElement).files);
              (event.currentTarget as HTMLInputElement).value = "";
            }}
          />
          <input
            ref={compareFileInput}
            type="file"
            accept=".arxml,.xml,.dbc"
            multiple
            hidden
            onChange={(event) => {
              void compareSupplierFile((event.currentTarget as HTMLInputElement).files);
              (event.currentTarget as HTMLInputElement).value = "";
            }}
          />
          <ToolbarMenu
            label="工程"
            items={[
              {
                label: "打开工程…",
                title: "打开已保存的 .roxyproj 工程",
                disabled: busy,
                onClick: () => projectFileInput.current?.click(),
              },
              {
                label: "保存工程",
                title:
                  snapshot.counts.signals === 0
                    ? "请先导入矩阵"
                    : "把矩阵、规则、接口模型、基线和供应商记录下载为 .roxyproj",
                disabled: busy || snapshot.counts.signals === 0,
                onClick: () => void saveProject(),
              },
            ]}
          />
          <ToolbarMenu
            label="导入"
            items={[
              {
                label: "导入矩阵…",
                title: "从 ARXML 或 DBC 建立通信矩阵",
                disabled: busy,
                onClick: () => fileInput.current?.click(),
              },
              {
                label: "追加 ARXML…",
                title: appendTitle,
                disabled: busy || !canAppend,
                onClick: () => addFileInput.current?.click(),
              },
              {
                label: "对比文件…",
                title:
                  snapshot.counts.signals === 0
                    ? "请先导入主矩阵"
                    : "将供应商 ARXML 或 DBC 与主矩阵对比，不修改主矩阵",
                disabled: busy || snapshot.counts.signals === 0,
                onClick: () => compareFileInput.current?.click(),
              },
              {
                label: "加载示例",
                disabled: busy,
                onClick: () => void loadSample(),
              },
            ]}
          />
          <ToolbarMenu
            label="导出"
            items={[
              {
                label: "导出接口 ARXML",
                title:
                  needsGeneration
                    ? "请重新生成接口以纳入已追加的矩阵"
                    : snapshot.counts.elements === 0
                      ? "请先生成接口"
                      : "写出 System Composer 使用的接口 ARXML",
                disabled: busy || snapshot.counts.elements === 0 || needsGeneration,
                onClick: () => void exportArxml(),
              },
              {
                label: "导出矩阵 ARXML",
                title: "把当前通信矩阵写成一个新的 ARXML 文件",
                disabled: busy || snapshot.counts.signals === 0,
                onClick: () => void saveMatrix(),
              },
              {
                label: "导出预览",
                disabled: busy,
                onClick: () => setPage("export"),
              },
            ]}
          />
          {snapshot.counts.signals === 0 && (
            <button disabled={busy} onClick={() => void loadSample()}>
              加载示例
            </button>
          )}
          <button
            disabled={busy || snapshot.counts.elements === 0 || needsGeneration}
            title={
              needsGeneration
                ? "请重新生成接口以纳入已追加的矩阵"
                : snapshot.counts.elements === 0
                  ? "请先生成接口"
                  : undefined
            }
            onClick={() => void validate()}
          >
            校验
          </button>
          <button
            className="primary"
            disabled={busy || snapshot.counts.signals === 0}
            title={snapshot.counts.signals === 0 ? "请先导入矩阵" : undefined}
            onClick={() => void generateNow()}
          >
            生成接口
          </button>
        </div>
      </header>

      {snapshot && (
        <CommandPalette
          open={commandOpen}
          snapshot={snapshot}
          onClose={() => setCommandOpen(false)}
          onSelect={focusObject}
          onFrameLayout={(frame, mode) => {
            setVisualFrameId(frame);
            setVisualMode(mode);
            setPage("visualization");
            setSelected({ kind: "Frame", id: frame });
          }}
        />
      )}

      {error && (
        <div className="error-bar">
          <span>{error}</span>
          <button className="link" onClick={() => setError(null)}>
            关闭
          </button>
        </div>
      )}

      <div
        className="workspace"
        style={{
          gridTemplateColumns: !objectPage
            ? `${layout.left}px 5px minmax(0, 1fr) 0px 0px`
            : layout.rightCollapsed
              ? `${layout.left}px 5px minmax(0, 1fr) 0px 30px`
              : `${layout.left}px 5px minmax(0, 1fr) 5px ${layout.right}px`,
        }}
      >
        <nav className="sidebar">
          <div className="sidebar-title">页面</div>
          {PAGE_GROUPS.map((group) => {
            const collapsed = collapsedGroups.has(group.title);
            return (
            <div className="page-group" key={group.title}>
              <button
                type="button"
                className="page-group-title"
                aria-expanded={!collapsed}
                onClick={() =>
                  setCollapsedGroups((current) => {
                    const next = new Set(current);
                    if (next.has(group.title)) next.delete(group.title);
                    else next.add(group.title);
                    return next;
                  })
                }
              >
                <span>{collapsed ? "▸" : "▾"}</span>
                {group.title}
              </button>
              {!collapsed && group.ids.map((id) => {
                const item = PAGES.find((entry) => entry.id === id);
                if (!item) return null;
                return (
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
                );
              })}
            </div>
            );
          })}
          <div className="sidebar-summary">
            <div>{snapshot.counts.signals} 个信号</div>
            <div>{snapshot.counts.interfaces} 个接口</div>
            <div>{snapshot.counts.elements} 个数据元素</div>
            <div>{snapshot.counts.types} 个数据类型</div>
          </div>
        </nav>

        <div
          className="resize-handle vertical"
          style={{ gridColumn: 2 }}
          role="separator"
          aria-orientation="vertical"
          title="拖动可调整页面列表宽度，双击恢复默认"
          onPointerDown={(event) => startResize("left", event)}
          onDblClick={resetLayout}
        />

        <main className="main">
          <div className="main-head">
            <div>
              <h2>{pageInfo?.label ?? "工作台"}</h2>
              <span className="subtle">{reportHeadline(snapshot)}</span>
            </div>
            {tablePage && (
              <input
                className="filter"
                placeholder="筛选行…"
                value={filter}
                onInput={(event) => setFilter((event.currentTarget as HTMLInputElement).value)}
              />
            )}
            <div className="page-actions">
            {page === "types" && reviewCount > 0 && (
              <button className="primary" disabled={busy} onClick={() => void confirmTypes()}>
                确认 {reviewCount} 个数据类型
              </button>
            )}
            {page === "frames" &&
              selected?.kind === "Frame" &&
              (() => {
                const frame = snapshot.comm.frames.find(
                  (item) => item.id === selected.id,
                );
                if (!frame) return null;
                return (
                  <>
                    <button
                      disabled={busy}
                      title="在字节/bit 网格中查看该帧"
                      onClick={() => {
                        setVisualFrameId(frame.id);
                        setVisualMode("bits");
                        setPage("visualization");
                      }}
                    >
                      信号布局
                    </button>
                    {frame.flexray && (
                      <button
                        disabled={busy}
                        title="在 slot × cycle 调度表中查看该帧"
                        onClick={() => {
                          setVisualFrameId(frame.id);
                          setVisualMode("schedule");
                          setPage("visualization");
                        }}
                      >
                        FlexRay 槽位
                      </button>
                    )}
                  </>
                );
              })()}
            {matrixKind && (
              <button
                className="primary"
                disabled={busy}
                onClick={() => setEditor({ kind: matrixKind, editKey: null })}
              >
                新建 {kindLabel(matrixKind)}
              </button>
            )}
            {catalogKind && (
              <button
                className="primary"
                disabled={busy}
                onClick={() => setEditor({ kind: catalogKind, editKey: null })}
              >
                新建 {kindLabel(catalogKind)}
              </button>
            )}
            </div>
          </div>

          {showScope && (
            <div className="scope-bar">
              <span className="scope-title">范围</span>
              <label className="scope-field">
                网络
                <select
                  value={scopeNetwork}
                  className={scopeNetwork === "" ? "" : "active"}
                  onChange={(event) =>
                    setScopeNetwork((event.currentTarget as HTMLSelectElement).value)
                  }
                >
                  <option value="">全部网络</option>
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
                  <option value="">全部 ECU</option>
                  {snapshot.comm.ecus.map((ecu) => (
                    <option value={ecu.id} key={ecu.id}>
                      {ecu.name}
                    </option>
                  ))}
                </select>
              </label>
              {scopeEcu !== "" && (
                <label className="scope-field">
                  方向
                  <select
                    value={scopeDirection}
                    onChange={(event) =>
                      setScopeDirection(
                        (event.currentTarget as HTMLSelectElement)
                          .value as ScopeDirection,
                      )
                    }
                  >
                    <option value="either">发送或接收</option>
                    <option value="sent">发送</option>
                    <option value="received">接收</option>
                  </select>
                </label>
              )}
              <button
                type="button"
                className="link scope-clear"
                disabled={!activeScope}
                onClick={clearScope}
              >
                清除
              </button>
              <span className="scope-count">
                {table.rows.length} / {allTable.rows.length} {scopeNoun}
              </span>
            </div>
          )}

          <div className={tablePage ? "main-body table-page" : "main-body"}>
            {page === "overview" ? (
              <Overview
                snapshot={snapshot}
                busy={busy}
                onGenerate={() => void generateNow()}
                onExportEcus={(ecus) => void setExportEcus(ecus)}
                onExportDbc={(network) => void exportDbc(network)}
                onExportScopedArxml={(networks) => void exportScopedMatrix(networks)}
                onExportEcuExtract={(ecu) => void exportEcuExtract(ecu)}
                onExportEcuDbc={(ecu, network) => void exportEcuDbc(ecu, network)}
                onExportFibex={(network) => void exportFibex(network)}
              />
            ) : page === "communication" ? (
              <CommunicationMatrix
                snapshot={snapshot}
                onSelect={focusObject}
                onContextMenu={openContextMenu}
                onOpenEthernet={() => setPage("ethernet")}
              />
            ) : page === "visualization" ? (
              <Visualization
                snapshot={snapshot}
                onSelect={focusObject}
                initialFrameId={visualFrameId}
                initialMode={visualMode}
              />
            ) : page === "traffic" ? (
              <NetworkTraffic report={traffic} onSelect={focusObject} />
            ) : page === "gateways" ? (
              <GatewayPage
                snapshot={snapshot}
                onEdit={(id) => setGatewayEditor(id)}
              />
            ) : page === "someip" ? (
              <SomeIpPage
                snapshot={snapshot}
                onEdit={(id) => setServiceEditor(id)}
              />
            ) : page === "ethernet" ? (
              <EthernetPage
                snapshot={snapshot}
                onSelect={focusObject}
                onEditSocket={(id) => setSoadEditor({ kind: "socket", id })}
                onEditBundle={(id) => setSoadEditor({ kind: "bundle", id })}
                onRenameRoutingGroup={setRoutingGroupRename}
                onDeleteRoutingGroup={(name) => {
                  if (
                    window.confirm(
                      `从所有 SoAd 路由中删除路由组 ${name}？`,
                    )
                  ) {
                    void run(() => api.deleteRoutingGroup(name));
                  }
                }}
              />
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
                summary={plan?.summary ?? "暂无导出计划。"}
                baseline={plan?.baseline ?? null}
                schema={snapshot.schema}
                busy={busy}
                onExport={() => void exportArxml()}
                onSetBaseline={() => void setBaseline()}
                onTraceability={() => void downloadTraceability()}
                onSchema={(schema) => void setSchema(schema)}
                onSelect={focusObject}
              />
            ) : (
              <DataTable
                model={table}
                selected={selected}
                filter={filter}
                onSelect={focusObject}
                onActivate={(key) => {
                  if (key.kind === "Frame") {
                    setVisualFrameId(key.id);
                    setVisualMode("bits");
                    setPage("visualization");
                    setSelected(key);
                  } else if (isMatrixKind(key.kind)) {
                    setEditor({ kind: key.kind, editKey: key });
                  }
                }}
                onContextMenu={openContextMenu}
              />
            )}
          </div>
        </main>

        {objectPage && !layout.rightCollapsed && (
          <div
            className="resize-handle vertical"
            style={{ gridColumn: 4 }}
            role="separator"
            aria-orientation="vertical"
            title="拖动可调整属性面板宽度，双击恢复默认"
            onPointerDown={(event) => startResize("right", event)}
            onDblClick={resetLayout}
          />
        )}

        {objectPage && (
          <Inspector
            inspect={inspect}
            selected={selected}
            loading={inspectLoading}
            types={snapshot.model.types.map((type) => ({ id: type.id, name: type.name }))}
            busy={busy}
            collapsed={layout.rightCollapsed}
            onToggle={toggleRight}
            onElementEdit={saveElement}
            onDescriptionEdit={saveDescription}
            onSelect={focusObject}
            onEdit={(key) => setEditor({ kind: key.kind, editKey: key })}
            onRename={renameSelected}
            onDelete={deleteSelected}
            quickActions={inspectorQuickActions}
          />
        )}
      </div>

      <Reports
        snapshot={snapshot}
        tab={bottom}
        height={layout.bottom}
        collapsed={layout.bottomCollapsed}
        onToggle={toggleBottom}
        onResizeStart={(event) => startResize("bottom", event)}
        onResetLayout={resetLayout}
        onTab={setBottom}
        onSelect={focusObject}
      />
      {renameTarget && (
        <RenameDialog
          key={`${renameTarget.kind}-${renameTarget.id}`}
          kind={kindLabel(renameTarget.kind)}
          current={nameOf(snapshot, renameTarget)}
          onClose={() => setRenameTarget(null)}
          onSave={saveRename}
        />
      )}
      {supplierDiff && (
        <SupplierDiffDialog
          report={supplierDiff}
          onClose={() => setSupplierDiff(null)}
          onApply={async (rows) => {
            if (!supplierFiles) return "对比的文件已不可用。";
            try {
              const next = await api.mergeChanges(supplierFiles, rows, false, {
                added: supplierDiff?.added ?? 0,
                changed: supplierDiff?.changed ?? 0,
                missing: supplierDiff?.missing ?? 0,
              });
              setSnapshot(next);
              showBottom("problems");
              return null;
            } catch (reason) {
              return reason instanceof Error ? reason.message : String(reason);
            }
          }}
          onAddAll={async () => {
            if (!supplierFiles) return "对比的文件已不可用。";
            try {
              const next = await api.mergeChanges(supplierFiles, [], true, {
                added: supplierDiff?.added ?? 0,
                changed: supplierDiff?.changed ?? 0,
                missing: supplierDiff?.missing ?? 0,
              });
              setSnapshot(next);
              showBottom("import");
              return null;
            } catch (reason) {
              return reason instanceof Error ? reason.message : String(reason);
            }
          }}
        />
      )}
      {routingGroupRename != null && (
        <RenameDialog
          key={`routing-group-${routingGroupRename}`}
          kind="路由组"
          current={routingGroupRename}
          note="引用此组的所有 SoAd 路由都会被更新；写出器在 /Matrix/RoutingGroups 中定义新名称。"
          onClose={() => setRoutingGroupRename(null)}
          onSave={async (name) => {
            try {
              const next = await api.renameRoutingGroup(routingGroupRename, name);
              setSnapshot(next);
              return null;
            } catch (reason) {
              return reason instanceof Error ? reason.message : String(reason);
            }
          }}
        />
      )}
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
            onMerge={mergeUnits}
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
      {serviceEditor !== undefined && (
        <SomeIpEditor
          key={`service-${serviceEditor ?? "new"}`}
          id={serviceEditor}
          snapshot={snapshot}
          onClose={() => setServiceEditor(undefined)}
          onSaved={(next) => {
            setSnapshot(next);
            showBottom("problems");
          }}
        />
      )}
      {gatewayEditor !== undefined && (
        <GatewayEditor
          key={`gateway-${gatewayEditor ?? "new"}`}
          id={gatewayEditor}
          snapshot={snapshot}
          onClose={() => setGatewayEditor(undefined)}
          onSaved={(next) => {
            setSnapshot(next);
            showBottom("problems");
          }}
        />
      )}
      {soadEditor && (
        <SoadEditor
          key={`${soadEditor.kind}-${soadEditor.id ?? "new"}`}
          kind={soadEditor.kind}
          id={soadEditor.id}
          snapshot={snapshot}
          onClose={() => setSoadEditor(null)}
          onSaved={(next) => {
            setSnapshot(next);
            showBottom("problems");
          }}
        />
      )}
      {contextMenu && (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          items={contextItemsFor(contextMenu.key)}
          onClose={closeContextMenu}
        />
      )}
      {busy && <div className="busy">处理中…</div>}
    </div>
  );
}

function Overview({
  snapshot,
  busy,
  onGenerate,
  onExportEcus,
  onExportDbc,
  onExportScopedArxml,
  onExportEcuExtract,
  onExportEcuDbc,
  onExportFibex,
}: {
  snapshot: Snapshot;
  busy: boolean;
  onGenerate: () => void;
  onExportEcus: (ecus: number[]) => void;
  onExportDbc: (network: number) => void;
  onExportScopedArxml: (networks: number[]) => void;
  onExportEcuExtract: (ecu: number) => void;
  onExportEcuDbc: (ecu: number, network: number) => void;
  onExportFibex: (network: number) => void;
}) {
  const warnings = snapshot.diagnostics.filter((item) => item.severity === "Warning").length;
  const errors = snapshot.diagnostics.filter((item) => item.severity === "Error").length;
  const [scopeNotice, setScopeNotice] = useState<string | null>(null);
  const [dbcNetwork, setDbcNetwork] = useState<number | null>(null);
  const [extractEcu, setExtractEcu] = useState<number | null>(
    snapshot.comm.ecus[0]?.id ?? null,
  );
  const [extractDbcNetwork, setExtractDbcNetwork] = useState<number | null>(null);
  const allEcus = snapshot.comm.ecus.map((ecu) => ecu.id);
  const canNetworks = snapshot.comm.networks.filter(
    (network) => network.medium.toUpperCase() === "CAN",
  );
  const extractCanNetworks = snapshot.comm.networks.filter(
    (network) =>
      network.medium.toUpperCase() === "CAN" &&
      extractEcu != null &&
      network.ecus.includes(extractEcu),
  );
  const selectedExtractDbc = extractCanNetworks.some(
    (network) => network.id === extractDbcNetwork,
  )
    ? extractDbcNetwork
    : extractCanNetworks[0]?.id ?? null;
  const selectedDbc = canNetworks.some((network) => network.id === dbcNetwork)
    ? dbcNetwork
    : canNetworks[0]?.id ?? null;
  const flexrayNetworks = snapshot.comm.networks.filter(
    (network) => network.medium.toUpperCase() === "FLEXRAY",
  );
  const [fibexNetwork, setFibexNetwork] = useState<number | null>(null);
  const selectedFibex = flexrayNetworks.some(
    (network) => network.id === fibexNetwork,
  )
    ? fibexNetwork
    : flexrayNetworks[0]?.id ?? null;
  const selectedEcus =
    snapshot.export_ecus.length === 0 ? new Set(allEcus) : new Set(snapshot.export_ecus);
  const cards = [
    ["信号", snapshot.counts.signals],
    ["PDU", snapshot.counts.pdus],
    ["帧", snapshot.counts.frames],
    ["ECU", snapshot.counts.ecus],
    ["接口", snapshot.counts.interfaces],
    ["数据元素", snapshot.counts.elements],
    ["数据类型", snapshot.counts.types],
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
        <h3>导出范围</h3>
        {snapshot.comm.ecus.length === 0 ? (
          <p className="hint">未加载 ECU。</p>
        ) : (
          <>
            <p className="hint">
              写出范围内 ECU 的依赖闭包。未显式选择时，全部 ECU 都在范围内。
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
                    "范围内至少保留一个 ECU；清空选择将导出全部 ECU。",
                  );
                  return;
                }
                setScopeNotice(null);
                onExportEcus(next.length === allEcus.length ? [] : next);
              }}
              placeholder="选择 ECU…"
              empty="未加载 ECU。"
              summary={(selected, options) =>
                selected.length === 0
                  ? "范围内没有 ECU"
                  : selected.length === options.length
                    ? `全部 ${options.length} 个 ECU`
                    : `${selected.length} / ${options.length} 个 ECU`
              }
            />
          </>
        )}
      </section>
      <section className="panel">
        <h3>ECU 抽取</h3>
        {snapshot.comm.ecus.length === 0 ? (
          <p className="hint">未加载 ECU。</p>
        ) : (
          <>
            <p className="hint">
              写出单个 ECU 的通信子集：其网络、帧、PDU、信号、SoAd/SOME/IP
              关系和网关路由。矩阵 ARXML 已通过 MATLAB R2025b 的 XSD 校验并可导入，
              DaVinci 导入待验收；ECU DBC 是当前可直接用于 DaVinci Com/CanIf 的
              CAN 输入。SWC 与端口来自 System Composer。
            </p>
            <div className="dbc-actions">
              <label>
                ECU
                <select
                  value={extractEcu ?? ""}
                  onChange={(event) =>
                    setExtractEcu(Number(event.currentTarget.value))
                  }
                >
                  {snapshot.comm.ecus.map((ecu) => (
                    <option value={ecu.id} key={ecu.id}>
                      {ecu.name}
                    </option>
                  ))}
                </select>
              </label>
              <button
                className="primary"
                type="button"
                disabled={busy || extractEcu == null}
                onClick={() => {
                  if (extractEcu != null) onExportEcuExtract(extractEcu);
                }}
              >
                导出 ECU 抽取
              </button>
            </div>
            <div className="dbc-actions" style={{ marginTop: "8px" }}>
              <label>
                DBC 网络
                <select
                  value={selectedExtractDbc ?? ""}
                  onChange={(event) =>
                    setExtractDbcNetwork(Number(event.currentTarget.value))
                  }
                >
                  {extractCanNetworks.length === 0 && (
                    <option value="">（无 CAN 网络）</option>
                  )}
                  {extractCanNetworks.map((network) => (
                    <option value={network.id} key={network.id}>
                      {network.name}
                      {network.can_fd ? " · CAN FD" : ""}
                    </option>
                  ))}
                </select>
              </label>
              <button
                type="button"
                disabled={busy || extractEcu == null || selectedExtractDbc == null}
                onClick={() => {
                  if (extractEcu != null && selectedExtractDbc != null) {
                    onExportEcuDbc(extractEcu, selectedExtractDbc);
                  }
                }}
              >
                导出 ECU DBC
              </button>
            </div>
          </>
        )}
      </section>
      <section className="panel">
        <h3>CAN / DBC 导出</h3>
        {canNetworks.length === 0 ? (
          <p className="hint">
            未加载 CAN 或 CAN FD 网络，因此没有可写出的 DBC 网络。
          </p>
        ) : (
          <>
            <p className="hint">
              将一个 CAN/CAN FD 网络写为 Vector DBC，供 CANoe、测试台或下游工具使用。
              DBC 承载通信矩阵，不含生成的接口模型。
            </p>
            <div className="dbc-actions">
              <label>
                网络
                <select
                  value={selectedDbc ?? ""}
                  onChange={(event) =>
                    setDbcNetwork(Number(event.currentTarget.value))
                  }
                >
                  {canNetworks.map((network) => (
                    <option value={network.id} key={network.id}>
                      {network.name}
                      {network.can_fd ? " · CAN FD" : ""}
                    </option>
                  ))}
                </select>
              </label>
              <button
                className="primary"
                type="button"
                disabled={busy || selectedDbc == null}
                onClick={() => {
                  if (selectedDbc != null) onExportDbc(selectedDbc);
                }}
              >
                导出 DBC
              </button>
            </div>
            <p className="hint">
              ContainerIPdu 会阻止 DBC 导出，因为 DBC 没有容器层。
              SecOC 结构不会被表示；ARXML 仍是权威来源。
            </p>
          </>
        )}
      </section>
      <section className="panel">
        <h3>FlexRay / FIBEX 导出</h3>
        {flexrayNetworks.length === 0 ? (
          <p className="hint">
            未加载 FlexRay 网络，因此没有可写出的 FIBEX。
          </p>
        ) : (
          <>
            <p className="hint">
              将一个 FlexRay 网络写为 ASAM FIBEX 3.1.1，供 CANoe 或测试台读取 FlexRay
              信号。当前写出静态段、cycle multiplexing、PDU、信号和编码；动态段帧只在
              报告中说明。
            </p>
            <div className="dbc-actions">
              <label>
                网络
                <select
                  value={selectedFibex ?? ""}
                  onChange={(event) =>
                    setFibexNetwork(Number(event.currentTarget.value))
                  }
                >
                  {flexrayNetworks.map((network) => (
                    <option value={network.id} key={network.id}>
                      {network.name}
                    </option>
                  ))}
                </select>
              </label>
              <button
                className="primary"
                type="button"
                disabled={busy || selectedFibex == null}
                onClick={() => {
                  if (selectedFibex != null) onExportFibex(selectedFibex);
                }}
              >
                导出 FIBEX
              </button>
            </div>
          </>
        )}
      </section>
      {snapshot.supplier_files.length > 0 && (
        <section className="panel">
          <h3>供应商文件</h3>
          <p className="hint">
            已与此项目对比并应用的文件，最新的在前。指纹标识确切的文件版本。
          </p>
          <div className="table-wrap compact">
            <table>
              <thead>
                <tr>
                  <th>文件</th>
                  <th>已应用</th>
                  <th>新增 / 更改 / 缺失</th>
                  <th>时间</th>
                  <th>DBC</th>
                </tr>
              </thead>
              <tbody>
                {snapshot.supplier_files.map((record) => (
                  <tr key={`${record.name}-${record.at}-${record.fingerprint}`}>
                    <td style={{ whiteSpace: "normal" }}>
                      <div>{record.name}</div>
                      <div className="muted">{record.fingerprint}</div>
                    </td>
                    <td>{record.applied}</td>
                    <td>
                      {record.added} / {record.changed} / {record.missing}
                    </td>
                    <td>{record.at}</td>
                    <td>
                      {record.networks.map((name) => {
                        const network = snapshot.comm.networks.find(
                          (item) =>
                            item.name === name &&
                            item.medium.toUpperCase() === "CAN",
                        );
                        return network ? (
                          <button
                            key={name}
                            className="link"
                            type="button"
                            onClick={() => onExportDbc(network.id)}
                          >
                            {name}
                          </button>
                        ) : null;
                      })}
                      {(() => {
                        const scoped = record.networks
                          .map((name) =>
                            snapshot.comm.networks.find(
                              (item) => item.name === name,
                            ),
                          )
                          .filter((item) => item != null);
                        return scoped.length > 0 ? (
                          <>
                            {" "}
                            <button
                              className="link"
                              type="button"
                              onClick={() =>
                                onExportScopedArxml(scoped.map((item) => item.id))
                              }
                            >
                              ARXML
                            </button>
                          </>
                        ) : null;
                      })()}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
      <div className="overview-row">
        <section className="panel">
          <h3>当前模型</h3>
          <p>{reportHeadline(snapshot)}</p>
          <p className="hint">
            {errors} 个错误，{warnings} 个警告。更改矩阵或映射规则后请重新生成。
          </p>
          <button className="primary" onClick={onGenerate} disabled={snapshot.counts.signals === 0}>
            生成接口
          </button>
        </section>
        <section className="panel">
          <h3>工作流</h3>
          <ol>
            <li>导入矩阵（ARXML 或 DBC），或加载示例。</li>
            <li>查看各页面和问题面板。</li>
            <li>调整映射规则，然后生成接口。</li>
            <li>校验后导出供 System Composer 使用的 ARXML。</li>
          </ol>
        </section>
      </div>
    </div>
  );
}

