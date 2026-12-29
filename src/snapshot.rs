//! Read-only project snapshot and editor DTOs for the native UI.

use serde::{Deserialize, Serialize};

use crate::model::{
    Comm, CommunicationMatrix, Counts, Diagnostic, GenerationReport, IfModel, LogLine, Project,
    ProjectDomains, Rules, Stage,
};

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
    pub domains: ProjectDomains,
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
            domains: project.domains.clone(),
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
pub struct UnitEdit {
    pub id: Option<u32>,
    pub short_name: String,
    pub long_name: String,
    pub display_name: String,
    pub factor_si_to_unit: f64,
    pub offset_si_to_unit: f64,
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
