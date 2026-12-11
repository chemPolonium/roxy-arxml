//! JSON shapes exchanged with the Preact client.

use serde::{Deserialize, Serialize};

use crate::model::{
    Comm, CommunicationMatrix, Counts, Diagnostic, ExportPlan, GenerationReport, IfModel, Kind,
    LogLine, Project, RuleOption, Rules, Stage,
};

/// The result of creating a matrix object: the new state and the id the frontend
/// should select.
#[derive(Serialize)]
pub struct CreateResponse {
    pub project: Snapshot,
    pub id: u32,
}

#[derive(Deserialize)]
pub struct CreateRequest {
    pub kind: Kind,
    pub edit: crate::matrix::MatrixEdit,
}

#[derive(Deserialize)]
pub struct UpdateRequest {
    pub kind: Kind,
    pub id: u32,
    pub edit: crate::matrix::MatrixEdit,
}

#[derive(Deserialize)]
pub struct UnitEdit {
    pub id: Option<u32>,
    pub short_name: String,
    pub long_name: String,
    pub display_name: String,
    pub factor_si_to_unit: f64,
    pub offset_si_to_unit: f64,
}

#[derive(Deserialize)]
pub struct UnitMerge {
    pub source: u32,
    pub target: u32,
}

#[derive(Deserialize)]
pub struct CompuMethodEdit {
    pub id: Option<u32>,
    pub name: String,
    pub category: crate::model::CompuMethodCategory,
    pub unit: Option<u32>,
    pub factor: f64,
    pub offset: f64,
    pub values: Vec<(i64, String)>,
}

#[derive(Deserialize)]
pub struct CatalogId {
    pub id: u32,
}

#[derive(Deserialize)]
pub struct IdRequest {
    pub id: u32,
}

#[derive(Deserialize)]
pub struct ScopeRequest {
    pub networks: Vec<u32>,
}

#[derive(Deserialize)]
pub struct EcuScopeRequest {
    pub ecu: u32,
}

#[derive(Deserialize)]
pub struct MergeRow {
    pub kind: String,
    pub name: String,
    /// Field labels to take; omitted or null applies the whole object.
    #[serde(default)]
    pub fields: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct MergeRequest {
    pub files: Vec<UploadedFile>,
    pub rows: Vec<MergeRow>,
    /// Add every new object (and its dependencies) instead of selected changes.
    #[serde(default)]
    pub add_all: bool,
    #[serde(default)]
    pub added: usize,
    #[serde(default)]
    pub changed: usize,
    #[serde(default)]
    pub missing: usize,
}

#[derive(Deserialize)]
pub struct RoutingGroupRename {
    pub from: String,
    pub to: String,
}

#[derive(Deserialize)]
pub struct RoutingGroupName {
    pub name: String,
}

/// Everything the workbench needs to paint one revision of the project.
#[derive(Serialize)]
pub struct Snapshot {
    pub name: String,
    pub source_file: Option<String>,
    pub mock: bool,
    pub dirty: bool,
    pub stage: Stage,
    pub can_undo: bool,
    pub can_redo: bool,
    pub counts: Counts,
    pub rules: Rules,
    pub schema: crate::model::SchemaVersion,
    pub comm: Comm,
    /// The ECU-to-ECU view of `comm`, derived on the server so every client
    /// reads the same pairs and messages.
    pub communication_matrix: CommunicationMatrix,
    pub model: IfModel,
    pub diagnostics: Vec<Diagnostic>,
    pub generation: Option<GenerationReport>,
    pub export_report: Option<crate::export::ExportReport>,
    pub matrix_report: Option<crate::matrix_write::MatrixReport>,
    pub export_ecus: Vec<crate::model::EcuId>,
    pub supplier_files: Vec<crate::model::SupplierFileRecord>,
    pub confirmed_types: Vec<String>,
    pub logs: Vec<LogLine>,
}

impl Snapshot {
    pub fn of(project: &Project) -> Self {
        let mut diagnostics = project.diagnostics.clone();
        diagnostics.extend(project.comm.soad_diagnostics());
        diagnostics.extend(project.comm.gateway_diagnostics());
        Self {
            name: project.name.clone(),
            source_file: project.source_file.clone(),
            mock: project.mock,
            dirty: project.dirty,
            stage: project.stage,
            can_undo: false,
            can_redo: false,
            counts: project.counts(),
            rules: project.rules.clone(),
            schema: project.schema,
            communication_matrix: project.comm.communication_matrix(),
            comm: project.comm.clone(),
            model: project.model.clone(),
            diagnostics,
            generation: project.generation.clone(),
            export_report: project.export_report.clone(),
            matrix_report: project.matrix_report.clone(),
            export_ecus: project.export_ecus.clone(),
            supplier_files: project.supplier_files.clone(),
            confirmed_types: project.confirmed_types.clone(),
            logs: project.logs.clone(),
        }
    }
}

#[derive(Deserialize)]
pub struct UploadedFile {
    pub name: String,
    /// Base64 of the file bytes. The backend does the DBC/UTF-8 decoding so a
    /// browser does not need to know the source encoding.
    pub data: String,
}

#[derive(Deserialize)]
pub struct ImportRequest {
    pub files: Vec<UploadedFile>,
}

#[derive(Deserialize)]
pub struct RulesRequest {
    pub rules: Rules,
}

#[derive(Deserialize)]
pub struct InterfaceDiffRequest {
    pub file_name: String,
    pub text: String,
}

#[derive(Deserialize)]
pub struct SwcDiffRequest {
    pub file_name: String,
    pub text: String,
}

#[derive(Deserialize)]
pub struct ProjectOpenRequest {
    pub file_name: String,
    pub text: String,
}

#[derive(Serialize)]
pub struct ProjectFileResponse {
    pub filename: String,
    pub content: String,
}

#[derive(Deserialize)]
pub struct SchemaRequest {
    pub schema: crate::model::SchemaVersion,
}

#[derive(Deserialize)]
pub struct DbcRequest {
    pub network: Option<u32>,
}

#[derive(Deserialize)]
pub struct FibexRequest {
    pub network: Option<u32>,
}

#[derive(Deserialize)]
pub struct EcuDbcRequest {
    pub ecu: u32,
    #[serde(default)]
    pub network: Option<u32>,
}

#[derive(Deserialize)]
pub struct InspectRequest {
    pub kind: Kind,
    pub id: u32,
}

#[derive(Serialize)]
pub struct InspectResponse {
    pub description: String,
    pub groups: Vec<crate::model::Group>,
    pub notes: Vec<Diagnostic>,
}

#[derive(Serialize)]
pub struct RuleSection {
    pub title: &'static str,
    pub options: Vec<RuleOption>,
}

#[derive(Serialize)]
pub struct RuleOptionsResponse {
    pub sections: Vec<RuleSection>,
    pub example: String,
}

#[derive(Serialize)]
pub struct FileResponse<T> {
    pub filename: String,
    pub content: String,
    pub report: T,
}

#[derive(Deserialize)]
pub struct ExportEcusRequest {
    pub ecus: Vec<u32>,
}

#[derive(Deserialize)]
pub struct ObjectRequest {
    pub kind: Kind,
    pub id: u32,
}

#[derive(Deserialize)]
pub struct RenameRequest {
    pub kind: Kind,
    pub id: u32,
    pub name: String,
}

#[derive(Deserialize)]
pub struct TypeIdsRequest {
    #[serde(default)]
    pub ids: Vec<u32>,
}

#[derive(Deserialize)]
pub struct TypeNameRequest {
    pub name: String,
}

/// A hand edit of one generated data element. Every field is optional; the
/// element keeps its source signal and becomes `Modified` so a regeneration
/// does not overwrite it.
#[derive(Deserialize)]
pub struct ElementEdit {
    pub id: u32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub data_type: Option<u32>,
    #[serde(default)]
    pub interface: Option<u32>,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Deserialize)]
pub struct InterfaceEdit {
    pub id: u32,
    pub name: String,
}

#[derive(Deserialize)]
pub struct DescriptionEdit {
    pub kind: Kind,
    pub id: u32,
    #[serde(default)]
    pub text: String,
}

#[derive(Deserialize)]
pub struct DataTypeEdit {
    pub id: u32,
    pub name: String,
    pub base_type: String,
    #[serde(default)]
    pub unit: Option<String>,
    pub factor: f64,
    pub offset: f64,
}

#[derive(Serialize)]
pub struct PlanResponse {
    pub plan: ExportPlan,
    pub summary: String,
    pub baseline: Option<crate::model::BaselineDiff>,
}
