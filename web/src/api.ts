import type {
  BaselineDiff,
  CompuMethod,
  CreateResponse,
  DataTypeEdit,
  DbcReport,
  ElementEdit,
  FileResponse,
  ExportReport,
  FibexReport,
  InspectResponse,
  InterfaceDiff,
  InterfaceEdit,
  Kind,
  GatewayEdit,
  MatrixEdit,
  MergeSelection,
  SoAdBundleEdit,
  SoAdSocketEdit,
  SomeIpServiceEdit,
  MatrixReport,
  PlanResponse,
  ProjectFileResponse,
  RuleOptionsResponse,
  Rules,
  SchemaVersion,
  Snapshot,
  SupplierDiff,
  SwcDiff,
  TraceRow,
  TrafficReport,
  Unit,
} from "./types";

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  const response = await fetch(url, {
    headers: { "content-type": "application/json" },
    ...init,
  });
  if (!response.ok) {
    throw new Error((await response.text()) || `${response.status} ${response.statusText}`);
  }
  return (await response.json()) as T;
}

function post<T>(url: string, body?: unknown): Promise<T> {
  return request<T>(url, {
    method: "POST",
    body: body === undefined ? undefined : JSON.stringify(body),
  });
}

export const api = {
  state: () => request<Snapshot>("/api/state"),
  undo: () => post<Snapshot>("/api/undo"),
  redo: () => post<Snapshot>("/api/redo"),
  saveProject: () => post<ProjectFileResponse>("/api/project/save"),
  openProject: (file_name: string, text: string) =>
    post<Snapshot>("/api/project/open", { file_name, text }),
  setSchema: (schema: SchemaVersion) => post<Snapshot>("/api/schema", { schema }),
  sample: () => post<Snapshot>("/api/sample"),
  importFiles: (files: { name: string; data: string }[]) =>
    post<Snapshot>("/api/import", { files }),
  appendFiles: (files: { name: string; data: string }[]) =>
    post<Snapshot>("/api/import/add", { files }),
  compareFiles: (files: { name: string; data: string }[]) =>
    post<SupplierDiff>("/api/import/compare", { files }),
  mergeChanges: (
    files: { name: string; data: string }[],
    rows: MergeSelection[],
    addAll = false,
    counts: { added: number; changed: number; missing: number } = {
      added: 0,
      changed: 0,
      missing: 0,
    },
  ) =>
    post<Snapshot>("/api/import/merge", {
      files,
      rows,
      add_all: addAll,
      ...counts,
    }),
  generate: () => post<Snapshot>("/api/generate"),
  validate: () => post<Snapshot>("/api/validate"),
  confirmTypes: (ids: number[] = []) => post<Snapshot>("/api/types/confirm", { ids }),
  clearType: (name: string) => post<Snapshot>("/api/types/clear", { name }),
  updateRules: (rules: Rules) => post<Snapshot>("/api/rules", { rules }),
  ruleOptions: () => request<RuleOptionsResponse>("/api/rules/options"),
  inspect: (kind: Kind, id: number) =>
    post<InspectResponse>("/api/inspect", { kind, id }),
  exportPlan: () => request<PlanResponse>("/api/export-plan"),
  setBaseline: () => post<BaselineDiff>("/api/baseline"),
  networkLoad: () => request<TrafficReport>("/api/network-load"),
  traceability: () => request<TraceRow[]>("/api/traceability"),
  compareInterfaces: (file_name: string, text: string) =>
    post<InterfaceDiff>("/api/interfaces/compare", { file_name, text }),
  compareSwc: (file_name: string, text: string) =>
    post<SwcDiff>("/api/swc/compare", { file_name, text }),
  exportArxml: () => post<FileResponse<ExportReport>>("/api/export"),
  exportDbc: (network: number) =>
    post<FileResponse<DbcReport>>("/api/export-dbc", { network }),
  exportFibex: (network: number) =>
    post<FileResponse<FibexReport>>("/api/export-fibex", { network }),
  exportDbcEcu: (ecu: number, network: number) =>
    post<FileResponse<DbcReport>>("/api/export-dbc-ecu", { ecu, network }),
  saveMatrix: () => post<FileResponse<MatrixReport>>("/api/matrix/save"),
  saveMatrixScope: (networks: number[]) =>
    post<FileResponse<MatrixReport>>("/api/matrix/save-scope", { networks }),
  saveMatrixEcu: (ecu: number) =>
    post<FileResponse<MatrixReport>>("/api/matrix/save-ecu", { ecu }),
  exportEcus: (ecus: number[]) => post<Snapshot>("/api/export-ecus", { ecus }),
  rename: (kind: Kind, id: number, name: string) =>
    post<Snapshot>("/api/matrix/rename", { kind, id, name }),
  createObject: (kind: Kind, edit: MatrixEdit) =>
    post<CreateResponse>("/api/matrix/create", { kind, edit }),
  updateObject: (kind: Kind, id: number, edit: MatrixEdit) =>
    post<Snapshot>("/api/matrix/update", { kind, id, edit }),
  saveSocket: (edit: SoAdSocketEdit) =>
    post<CreateResponse>("/api/soad/socket", edit),
  deleteSocket: (id: number) => post<Snapshot>("/api/soad/socket/delete", { id }),
  saveBundle: (edit: SoAdBundleEdit) =>
    post<CreateResponse>("/api/soad/bundle", edit),
  deleteBundle: (id: number) => post<Snapshot>("/api/soad/bundle/delete", { id }),
  renameRoutingGroup: (from: string, to: string) =>
    post<Snapshot>("/api/soad/routing-group/rename", { from, to }),
  deleteRoutingGroup: (name: string) =>
    post<Snapshot>("/api/soad/routing-group/delete", { name }),
  saveGateway: (edit: GatewayEdit) =>
    post<CreateResponse>("/api/gateway", edit),
  deleteGateway: (id: number) => post<Snapshot>("/api/gateway/delete", { id }),
  saveService: (edit: SomeIpServiceEdit) =>
    post<CreateResponse>("/api/someip/service", edit),
  deleteService: (id: number) =>
    post<Snapshot>("/api/someip/service/delete", { id }),
  updateElement: (id: number, edit: ElementEdit) =>
    post<Snapshot>("/api/element/update", { id, ...edit }),
  updateInterface: (edit: InterfaceEdit) =>
    post<Snapshot>("/api/interface/update", edit),
  updateDataType: (edit: DataTypeEdit) =>
    post<Snapshot>("/api/data-type/update", edit),
  updateDescription: (kind: Kind, id: number, text: string) =>
    post<Snapshot>("/api/description", { kind, id, text }),
  deleteObject: (kind: Kind, id: number) =>
    post<Snapshot>("/api/matrix/delete", { kind, id }),
  saveUnit: (unit: Omit<Unit, "id"> & { id?: number }) =>
    post<Snapshot>("/api/units", unit),
  mergeUnits: (source: number, target: number) =>
    post<Snapshot>("/api/units/merge", { source, target }),
  deleteUnit: (id: number) => post<Snapshot>("/api/units/delete", { id }),
  saveCompuMethod: (method: Omit<CompuMethod, "id"> & { id?: number }) =>
    post<Snapshot>("/api/compu-methods", method),
  deleteCompuMethod: (id: number) =>
    post<Snapshot>("/api/compu-methods/delete", { id }),
};

export async function readBase64(file: File): Promise<string> {
  const buffer = await file.arrayBuffer();
  const bytes = new Uint8Array(buffer);
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

export function download(
  filename: string,
  content: string,
  type = "application/xml;charset=utf-8",
): void {
  const blob = new Blob([content], { type });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  URL.revokeObjectURL(url);
}
