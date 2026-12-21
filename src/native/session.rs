//! Synchronous workbench state for the native canvat UI.
//!
//! The browser build talks to `server` over JSON and keeps its history behind
//! async locks. The native window runs on the main thread and edits the same
//! `Project` directly, so this module keeps a small synchronous session with
//! the same snapshot shape and undo/redo semantics.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::model::{
    Diagnostic, EcuId, NetworkId, Phase, Project, SchemaVersion, Severity, SourceDocument, Stage,
};
use crate::server::Snapshot;
use crate::{append, export, import, matrix_write, mock, model};

const HISTORY_LIMIT: usize = 50;

pub struct Session {
    project: Project,
    past: Vec<Project>,
    future: Vec<Project>,
    snapshot: Snapshot,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        let project = Project::default();
        let snapshot = Snapshot::of(&project);
        Self {
            project,
            past: vec![],
            future: vec![],
            snapshot,
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Install the result of a background task that worked on a clone of the
    /// project. The pre-task clone becomes the undo step.
    pub fn apply_project_task(&mut self, before: Project, after: Project) {
        self.project = after;
        self.remember(before);
        self.refresh();
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    fn refresh(&mut self) {
        let mut snapshot = Snapshot::of(&self.project);
        snapshot.can_undo = !self.past.is_empty();
        snapshot.can_redo = !self.future.is_empty();
        self.snapshot = snapshot;
    }

    fn remember(&mut self, before: Project) {
        self.past.push(before);
        if self.past.len() > HISTORY_LIMIT {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(before) = self.past.pop() else {
            return false;
        };
        self.future
            .push(std::mem::replace(&mut self.project, before));
        self.refresh();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(after) = self.future.pop() else {
            return false;
        };
        self.past.push(std::mem::replace(&mut self.project, after));
        self.refresh();
        true
    }

    pub fn reset_project(&mut self) -> String {
        let before = self.project.clone();
        self.project = Project::default();
        self.remember(before);
        self.refresh();
        "已新建空白工程".into()
    }

    pub fn load_sample(&mut self) -> String {
        let before = self.project.clone();
        let mut next = mock::sample(None);
        model::apply_generation(&mut next);
        next.stage = Stage::Generated;
        model::sync_encoding_catalog(&mut next);
        let counts = next.counts();
        self.project = next;
        self.remember(before);
        self.refresh();
        format!(
            "已加载示例：{} 个信号 · {} 个 PDU · {} 个帧 · {} 个 ECU · {} 个网络",
            counts.signals, counts.pdus, counts.frames, counts.ecus, counts.networks
        )
    }

    pub fn set_schema(&mut self, schema: SchemaVersion) -> String {
        if self.project.schema == schema {
            return format!("Schema 已是 {}", schema.label());
        }
        let before = self.project.clone();
        self.project.schema = schema;
        self.project.touch();
        self.project.dirty = true;
        self.project.log(
            Phase::Generation,
            format!(
                "AUTOSAR schema set to {} ({}).",
                schema.label(),
                schema.file()
            ),
        );
        self.remember(before);
        self.refresh();
        format!("Schema 切换为 {} ({})", schema.label(), schema.file())
    }

    pub fn generate(&mut self) -> String {
        let before = self.project.clone();
        model::apply_generation(&mut self.project);
        model::sync_encoding_catalog(&mut self.project);
        let counts = self.project.counts();
        self.remember(before);
        self.refresh();
        format!(
            "已生成接口：{} 个接口 · {} 个数据元素 · {} 个类型",
            counts.interfaces, counts.elements, counts.types
        )
    }

    pub fn validate(&mut self) -> String {
        let before = self.project.clone();
        model::validate(&mut self.project);
        if self.project.counts().elements > 0 {
            self.project.stage = Stage::Validated;
        }
        let (errors, warnings) = self.project.problem_counts();
        self.remember(before);
        self.refresh();
        format!("校验完成：{errors} 个错误 · {warnings} 个警告")
    }

    fn decode_file(name: &str, bytes: &[u8]) -> Result<String, String> {
        if import::is_dbc_path(Path::new(name)) {
            crate::dbc_import::decode(bytes, name).map(|(text, _)| text.into_owned())
        } else {
            String::from_utf8(bytes.to_vec()).map_err(|_| format!("{name} is not UTF-8 ARXML."))
        }
    }

    fn read_paths(paths: &[PathBuf]) -> Result<Vec<(String, String)>, String> {
        if paths.is_empty() {
            return Err("No matrix file was given.".into());
        }
        let mut entries = Vec::with_capacity(paths.len());
        for path in paths {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let bytes =
                std::fs::read(path).map_err(|error| format!("Could not read {name}: {error}"))?;
            let text = Self::decode_file(&name, &bytes)?;
            entries.push((name, text));
        }
        Ok(entries)
    }

    fn source_documents(entries: &[(String, String)]) -> Vec<SourceDocument> {
        entries
            .iter()
            .map(|(name, text)| SourceDocument {
                name: name.clone(),
                text: Arc::from(text.as_str()),
            })
            .collect()
    }

    fn first_stem(name: &str) -> String {
        Path::new(name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Project".into())
    }

    pub fn import_paths(&mut self, paths: &[PathBuf]) -> Result<String, String> {
        if paths.is_empty() {
            return Err("No matrix file was given.".into());
        }
        let entries = Self::read_paths(paths)?;
        let imported = import::parse_entries(&entries)?;
        let files = imported.files.join(" + ");
        let counts = imported.comm.counts();
        let mut next = Project::default();
        next.name = Self::first_stem(&entries[0].0);
        next.source_file = Some(files.clone());
        next.source_paths = paths.to_vec();
        next.source_stamps = imported.stamps.clone();
        next.source_documents = Self::source_documents(&entries);
        next.mock = false;
        next.comm = imported.comm;
        next.provenance = imported.provenance;
        next.diagnostics = imported.diagnostics;
        next.rules = self.project.rules.clone();
        next.stage = Stage::Imported;
        next.diagnostics.push(Diagnostic::new(
            Severity::Info,
            "RXA-1001",
            match imported.format {
                crate::arxml::SourceFormat::Dbc => format!(
                    "Read {files}: {} signals, {} PDUs, {} frames, {} ECUs, {} networks from a DBC database.",
                    counts.signals, counts.pdus, counts.frames, counts.ecus, counts.networks
                ),
                crate::arxml::SourceFormat::Arxml => format!(
                    "Read {files}: {} signals, {} PDUs, {} frames, {} ECUs, {} networks from {} ARXML objects in {} packages ({}).",
                    counts.signals,
                    counts.pdus,
                    counts.frames,
                    counts.ecus,
                    counts.networks,
                    imported.objects,
                    imported.packages,
                    imported.schema
                ),
            },
            Phase::Import,
        ));
        next.log(
            Phase::Import,
            format!(
                "{files}: {} signals, {} PDUs, {} frames, {} ECUs, {} networks.",
                counts.signals, counts.pdus, counts.frames, counts.ecus, counts.networks
            ),
        );
        let before = self.project.clone();
        self.project = next;
        model::sync_encoding_catalog(&mut self.project);
        self.remember(before);
        self.refresh();
        Ok(format!(
            "已导入 {files}：{} 个信号 · {} 个 PDU · {} 个帧 · {} 个 ECU · {} 个网络",
            counts.signals, counts.pdus, counts.frames, counts.ecus, counts.networks
        ))
    }

    pub fn append_paths(&mut self, paths: &[PathBuf]) -> Result<String, String> {
        if self.project.comm.signals.is_empty() {
            return Err("Import a matrix first; there is nothing to append these files to.".into());
        }
        let new_entries = Self::read_paths(paths)?;
        let new_names: Vec<String> = new_entries.iter().map(|(name, _)| name.clone()).collect();
        let mut entries: Vec<(String, String)> = self
            .project
            .source_documents
            .iter()
            .map(|document| (document.name.clone(), document.text.to_string()))
            .collect();
        if entries.is_empty() && !self.project.source_paths.is_empty() {
            for path in &self.project.source_paths {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                let text = std::fs::read_to_string(path).map_err(|error| {
                    format!(
                        "The project was opened from {name}, which can no longer be read: {error}."
                    )
                })?;
                entries.push((name, text));
            }
        }
        if entries.is_empty() {
            return Err(
                "This project does not keep its ARXML sources; import all files together instead."
                    .into(),
            );
        }
        entries.extend(new_entries.iter().cloned());
        let imported = import::parse_entries(&entries)?;
        if imported.format == crate::arxml::SourceFormat::Dbc {
            return Err(
                "A DBC is one self-contained matrix and cannot be appended; import ARXML extracts."
                    .into(),
            );
        }
        let before = self.project.clone();
        let had_documents = !self.project.source_documents.is_empty();
        let report = append::append(&mut self.project, &imported);
        let files = imported.files.join(" + ");
        self.project.source_file = Some(files.clone());
        if had_documents {
            self.project
                .source_documents
                .extend(Self::source_documents(&new_entries));
        } else {
            self.project.source_documents = Self::source_documents(&entries);
        }
        self.project.source_paths.clear();
        self.project.source_stamps.clear();
        self.project.diagnostics = imported.diagnostics;
        self.project.diagnostics.push(Diagnostic::new(
            Severity::Info,
            "RXA-1001",
            format!(
                "{} Appended files: {}. The existing objects and hand edits were kept.",
                report.headline(),
                new_names.join(" + ")
            ),
            Phase::Import,
        ));
        self.project.log(
            Phase::Import,
            format!(
                "{} Appended files: {}.",
                report.headline(),
                new_names.join(" + ")
            ),
        );
        model::sync_encoding_catalog(&mut self.project);
        self.remember(before);
        self.refresh();
        Ok(format!(
            "已追加 {}：{}",
            new_names.join(" + "),
            report.headline()
        ))
    }

    pub fn open_project_path(&mut self, path: &Path) -> Result<String, String> {
        let mut project = crate::project::load(path)?;
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        if project.name.trim().is_empty() {
            project.name = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Project".into());
        }
        project.log(Phase::Import, format!("Opened project file {file_name}."));
        self.project = project;
        self.past.clear();
        self.future.clear();
        self.refresh();
        Ok(format!("已打开工程 {file_name}"))
    }

    pub fn save_project_path(&mut self, path: &Path) -> Result<String, String> {
        crate::project::save(path, &self.project)?;
        self.project.dirty = false;
        self.project.touch();
        self.refresh();
        Ok(format!("已保存工程 {}", path.display()))
    }

    pub fn export_interface(&mut self) -> Result<ExportFile<export::ExportReport>, String> {
        let before = self.project.clone();
        let plan = model::plan_export(&self.project);
        let (content, mut report) = export::arxml(&self.project, &plan);
        let filename = export::default_name(&self.project.name);
        if !content.is_empty() {
            report.path = Some(filename.clone());
            self.project.last_export = Some(filename.clone());
            self.project.mapping_baseline = Some(model::capture_baseline(&self.project));
            self.project.stage = Stage::Exported;
            self.project.touch();
        }
        self.project.export_report = Some(report.clone());
        self.remember(before);
        self.refresh();
        Ok(ExportFile {
            filename,
            content,
            report,
        })
    }

    pub fn export_matrix(&mut self) -> Result<ExportFile<matrix_write::MatrixReport>, String> {
        let before = self.project.clone();
        let (content, mut report) = matrix_write::arxml(&self.project);
        let filename = matrix_write::default_name(&self.project.name);
        if !content.is_empty() {
            report.path = Some(filename.clone());
            self.project.touch();
        }
        self.project.matrix_report = Some(report.clone());
        self.remember(before);
        self.refresh();
        Ok(ExportFile {
            filename,
            content,
            report,
        })
    }

    pub fn export_matrix_ecu(
        &mut self,
        ecu: EcuId,
    ) -> Result<ExportFile<matrix_write::MatrixReport>, String> {
        if self.project.comm.ecu(ecu).is_none() {
            return Err(format!("ECU #{} is not in the matrix.", ecu.get()));
        }
        let before = self.project.clone();
        let scoped = crate::scope::for_ecu(&self.project, ecu);
        let ecu_name = self
            .project
            .comm
            .ecu(ecu)
            .map(|ecu| ecu.name.clone())
            .unwrap_or_default();
        let filename = matrix_write::default_name(&format!("{}_{}_Extract", scoped.name, ecu_name));
        let (content, mut report) = matrix_write::arxml(&scoped);
        if !content.is_empty() {
            report.path = Some(filename.clone());
            self.project.touch();
        }
        self.project.matrix_report = Some(report.clone());
        self.remember(before);
        self.refresh();
        Ok(ExportFile {
            filename,
            content,
            report,
        })
    }

    pub fn export_dbc(
        &self,
        network: Option<NetworkId>,
    ) -> ExportFile<crate::dbc_export::DbcReport> {
        let (content, report) = crate::dbc_export::dbc(&self.project, network);
        let name = if report.network.is_empty() {
            "CAN"
        } else {
            report.network.as_str()
        };
        ExportFile {
            filename: crate::dbc_export::default_name(&self.project.name, name),
            content,
            report,
        }
    }

    pub fn export_fibex(
        &self,
        network: Option<NetworkId>,
    ) -> ExportFile<crate::fibex_export::FibexReport> {
        let (content, report) = crate::fibex_export::fibex(&self.project, network);
        let name = if report.network.is_empty() {
            "FlexRay"
        } else {
            report.network.as_str()
        };
        ExportFile {
            filename: crate::fibex_export::default_name(&self.project.name, name),
            content,
            report,
        }
    }
}

pub struct ExportFile<R> {
    pub filename: String,
    pub content: String,
    pub report: R,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_export_commands_produce_files() {
        let mut session = Session::new();
        session.load_sample();
        assert!(session.can_undo());
        let interface = session.export_interface().expect("interface export");
        assert!(!interface.content.is_empty());
        assert!(interface.content.contains("SENDER-RECEIVER-INTERFACE"));
        let matrix = session.export_matrix().expect("matrix export");
        assert!(!matrix.content.is_empty());
        assert!(matrix.content.contains("CAN-CLUSTER"));
        let dbc = session.export_dbc(None);
        assert!(!dbc.content.is_empty());
        let undo = session.undo();
        assert!(undo);
        assert!(session.can_redo());
    }
}
