import type {
  CompuMethod,
  CreateResponse,
  ElementEdit,
  FileResponse,
  ExportReport,
  InspectResponse,
  Kind,
  MatrixEdit,
  MatrixReport,
  PlanResponse,
  RuleOptionsResponse,
  Rules,
  Snapshot,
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
  sample: () => post<Snapshot>("/api/sample"),
  importFiles: (files: { name: string; data: string }[]) =>
    post<Snapshot>("/api/import", { files }),
  generate: () => post<Snapshot>("/api/generate"),
  validate: () => post<Snapshot>("/api/validate"),
  confirmTypes: (ids: number[] = []) => post<Snapshot>("/api/types/confirm", { ids }),
  clearType: (name: string) => post<Snapshot>("/api/types/clear", { name }),
  updateRules: (rules: Rules) => post<Snapshot>("/api/rules", { rules }),
  ruleOptions: () => request<RuleOptionsResponse>("/api/rules/options"),
  inspect: (kind: Kind, id: number) =>
    post<InspectResponse>("/api/inspect", { kind, id }),
  exportPlan: () => request<PlanResponse>("/api/export-plan"),
  exportArxml: () => post<FileResponse<ExportReport>>("/api/export"),
  saveMatrix: () => post<FileResponse<MatrixReport>>("/api/matrix/save"),
  exportEcus: (ecus: number[]) => post<Snapshot>("/api/export-ecus", { ecus }),
  rename: (kind: Kind, id: number, name: string) =>
    post<Snapshot>("/api/matrix/rename", { kind, id, name }),
  createObject: (kind: Kind, edit: MatrixEdit) =>
    post<CreateResponse>("/api/matrix/create", { kind, edit }),
  updateObject: (kind: Kind, id: number, edit: MatrixEdit) =>
    post<Snapshot>("/api/matrix/update", { kind, id, edit }),
  updateElement: (id: number, edit: ElementEdit) =>
    post<Snapshot>("/api/element/update", { id, ...edit }),
  deleteObject: (kind: Kind, id: number) =>
    post<Snapshot>("/api/matrix/delete", { kind, id }),
  saveUnit: (unit: Omit<Unit, "id"> & { id?: number }) =>
    post<Snapshot>("/api/units", unit),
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

export function download(filename: string, content: string): void {
  const blob = new Blob([content], { type: "application/xml;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  URL.revokeObjectURL(url);
}
