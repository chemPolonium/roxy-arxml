//! JSON shapes exchanged with the Preact client.

use serde::{Deserialize, Serialize};

pub use crate::snapshot::{CompuMethodEdit, Snapshot, UnitEdit};

use crate::model::{Diagnostic, ExportPlan, Kind, RuleOption, Rules};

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
pub struct UnitMerge {
    pub source: u32,
    pub target: u32,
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
