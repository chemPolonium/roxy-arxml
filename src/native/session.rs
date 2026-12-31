//! Synchronous workbench state for the native canvat UI.
//!
//! The native window runs on the main thread and edits the `Project` directly,
//! so this module keeps a small synchronous session with a cached snapshot and
//! undo/redo history.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::model::{
    CompuMethod, CompuMethodId, Diagnostic, EcuId, Grouping, Key, Kind, Naming, NetworkId, Phase,
    Project, Rules, SchemaVersion, Severity, SourceDocument, Stage, TypeMapping, Unit, UnitId,
};
use crate::snapshot::{CompuMethodEdit, Snapshot, UnitEdit};
use crate::{append, export, import, matrix, matrix_write, mock, model};

const HISTORY_LIMIT: usize = 50;

#[derive(Clone, Debug, Default)]
pub struct BridgeReport {
    pub headline: String,
    pub rows: Vec<(String, String)>,
}

pub struct Session {
    project: Project,
    past: Vec<Project>,
    future: Vec<Project>,
    snapshot: Snapshot,
    bridge_report: BridgeReport,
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
            bridge_report: BridgeReport::default(),
        }
    }

    pub fn bridge_report(&self) -> &BridgeReport {
        &self.bridge_report
    }

    pub fn set_bridge_report(&mut self, report: BridgeReport) {
        self.bridge_report = report;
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

    #[cfg(test)]
    pub(crate) fn set_project_for_test(&mut self, project: Project) {
        self.project = project;
        self.past.clear();
        self.future.clear();
        self.refresh();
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

    fn commit_trial(&mut self, before: Project, trial: Project) {
        self.project = trial;
        self.remember(before);
        self.refresh();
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
            String::from_utf8(bytes.to_vec()).map_err(|_| format!("{name} is not UTF-8 XML/ARXML."))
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
        next.domains = imported.domains;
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
                crate::arxml::SourceFormat::Fibex => format!(
                    "Read {files}: {} signals, {} PDUs, {} frames, {} ECUs, {} networks from a FIBEX XML file ({}).",
                    counts.signals,
                    counts.pdus,
                    counts.frames,
                    counts.ecus,
                    counts.networks,
                    imported.schema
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
        let recovered = crate::autosave::has_autosave(path);
        let mut project = if recovered {
            crate::autosave::recover_autosave(path)?
        } else {
            crate::project::load(path)?
        };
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
        project.log(
            Phase::Import,
            if recovered {
                format!("Recovered autosaved project for {file_name}; save to write it back.")
            } else {
                format!("Opened project file {file_name}.")
            },
        );
        self.project = project;
        self.past.clear();
        self.future.clear();
        self.refresh();
        Ok(if recovered {
            format!("已恢复自动保存工程 {file_name}")
        } else {
            format!("已打开工程 {file_name}")
        })
    }

    pub fn save_project_path(&mut self, path: &Path) -> Result<String, String> {
        crate::project::save(path, &self.project)?;
        let _ = crate::autosave::clear_autosave(path);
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

    pub fn export_matrix_scope(
        &mut self,
        networks: &[u32],
    ) -> Result<ExportFile<matrix_write::MatrixReport>, String> {
        if networks.is_empty() {
            return Err("请至少选择一个网络".into());
        }
        let mut ids = vec![];
        for id in networks {
            let network = crate::model::NetworkId(*id);
            if self.project.comm.network(network).is_none() {
                return Err(format!("网络 #{id} 不在矩阵中"));
            }
            ids.push(network);
        }
        let before = self.project.clone();
        let scoped = crate::scope::for_networks(&self.project, &ids);
        let filename = matrix_write::default_name(&format!("{}_Scoped", scoped.name));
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

    pub fn traceability_rows(&self) -> Vec<crate::model::TraceRow> {
        crate::model::traceability(&self.project)
    }

    pub fn compare_supplier_paths(
        &self,
        paths: &[PathBuf],
    ) -> Result<(crate::supplier_diff::SupplierDiff, Vec<(String, String)>), String> {
        let entries = Self::read_paths(paths)?;
        let imported = import::parse_entries(&entries)?;
        let file = imported.files.join(", ");
        let mut incoming = Project {
            comm: imported.comm,
            ..Default::default()
        };
        model::sync_encoding_catalog(&mut incoming);
        let diff = crate::supplier_diff::compare(&self.project, &incoming.comm, &file);
        Ok((diff, entries))
    }

    pub fn merge_supplier_paths(
        &mut self,
        paths: &[PathBuf],
        rows: Vec<crate::supplier_merge::MergeTarget>,
        add_all: bool,
    ) -> Result<String, String> {
        if !add_all && rows.is_empty() {
            return Err("请至少选择一个新增或已更改的对象".into());
        }
        let entries = Self::read_paths(paths)?;
        let imported = import::parse_entries(&entries)?;
        let file = imported.files.join(", ");
        let fingerprint = crate::arxml::fingerprint(
            &entries
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<String>(),
        );
        let supplier_networks: Vec<String> = imported
            .comm
            .networks
            .iter()
            .map(|network| network.name.clone())
            .collect();
        let before = self.project.clone();
        let mut trial = before.clone();
        let mut incoming = Project {
            comm: imported.comm.clone(),
            ..Default::default()
        };
        model::sync_encoding_catalog(&mut incoming);
        let report = crate::supplier_diff::compare(&trial, &incoming.comm, &file);
        let added_count = report.added;
        let changed_count = report.changed;
        let missing_count = report.missing;
        let applied = if add_all {
            append::append(&mut trial, &imported);
            format!("all {added_count} new object(s)")
        } else {
            let mut added = vec![];
            let mut changed = vec![];
            let all_added: Vec<(String, String)> = report
                .rows
                .iter()
                .filter(|row| row.status == crate::supplier_diff::SupplierDiffStatus::Added)
                .map(|row| (row.kind.clone(), row.name.clone()))
                .collect();
            for target in &rows {
                let Some(row) = report
                    .rows
                    .iter()
                    .find(|row| row.kind == target.kind && row.name == target.name)
                else {
                    return Err(format!(
                        "{} {} 不在此文件的差异中",
                        target.kind, target.name
                    ));
                };
                match row.status {
                    crate::supplier_diff::SupplierDiffStatus::Added => {
                        added.push((target.kind.clone(), target.name.clone()));
                    }
                    crate::supplier_diff::SupplierDiffStatus::Changed => {
                        if let Some(fields) = &target.fields {
                            if fields.is_empty() {
                                return Err(format!(
                                    "{} {}：请至少选择一个字段",
                                    target.kind, target.name
                                ));
                            }
                            for field in fields {
                                let Some(change) =
                                    row.fields.iter().find(|item| item.label == *field)
                                else {
                                    return Err(format!(
                                        "{} {} 没有已更改字段 {field}",
                                        target.kind, target.name
                                    ));
                                };
                                if !change.mergeable {
                                    return Err(format!(
                                        "{} {} 的字段 {field} 不能单独合并",
                                        target.kind, target.name
                                    ));
                                }
                            }
                        }
                        changed.push(target.clone());
                    }
                    crate::supplier_diff::SupplierDiffStatus::Conflict
                    | crate::supplier_diff::SupplierDiffStatus::Missing => {
                        return Err(format!(
                            "{} {} 的状态不能自动应用",
                            target.kind, target.name
                        ));
                    }
                }
            }
            crate::supplier_add::apply_additions(&mut trial, &imported, &all_added, &added)?;
            if !changed.is_empty() {
                crate::supplier_merge::apply_changes(&mut trial, &incoming.comm, &changed)?;
            }
            format!("{} added, {} changed object(s)", added.len(), changed.len())
        };
        model::sync_encoding_catalog(&mut trial);
        trial.supplier_files.insert(
            0,
            crate::model::SupplierFileRecord {
                name: file,
                fingerprint,
                at: crate::stamp(),
                added: added_count,
                changed: changed_count,
                missing: missing_count,
                applied: applied.clone(),
                networks: supplier_networks,
            },
        );
        trial.supplier_files.truncate(20);
        trial.touch();
        trial.dirty = true;
        self.commit_trial(before, trial);
        Ok(format!("供应商合并完成：{applied}"))
    }

    // -----------------------------------------------------------------------
    // Matrix and generated-object edits
    // -----------------------------------------------------------------------

    pub fn create_object(&mut self, kind: Kind, edit: &matrix::MatrixEdit) -> Result<u32, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let id = matrix::create(&mut trial, kind, edit)?;
        model::sync_encoding_catalog(&mut trial);
        self.commit_trial(before, trial);
        Ok(id)
    }

    pub fn update_object(&mut self, key: Key, edit: &matrix::MatrixEdit) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        matrix::apply_edit(&mut trial, key, edit)?;
        model::sync_encoding_catalog(&mut trial);
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn delete_object(&mut self, key: Key) -> String {
        let before = self.project.clone();
        let mut trial = before.clone();
        let removed = matrix::delete(&mut trial, key);
        trial
            .comm
            .descriptions
            .retain(|description| description.object != key);
        model::sync_encoding_catalog(&mut trial);
        self.commit_trial(before, trial);
        format!("已删除 {} {}", matrix::label(key.kind), removed.name)
    }

    pub fn rename_object(&mut self, key: Key, name: &str) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        match key.kind {
            Kind::DictionaryType => trial
                .domains
                .dictionary
                .rename_type(crate::model::DictionaryTypeId(key.id), name)?,
            Kind::DictionaryInterface => trial
                .domains
                .dictionary
                .rename_interface(crate::model::DictionaryInterfaceId(key.id), name)?,
            Kind::DictionaryUnit => {
                if let Some(unit) = trial
                    .domains
                    .dictionary
                    .units
                    .iter_mut()
                    .find(|unit| unit.id.get() == key.id)
                {
                    let name = name.trim();
                    if name.is_empty() {
                        return Err("A dictionary unit needs a short name.".into());
                    }
                    unit.name = name.to_string();
                } else {
                    return Err("That dictionary unit no longer exists.".into());
                }
            }
            Kind::SoftwareComponent => trial
                .domains
                .software
                .rename_component(crate::model::SwcComponentId(key.id), name)?,
            Kind::SoftwarePort => trial
                .domains
                .software
                .rename_port(crate::model::SwcPortId(key.id), name)?,
            _ => {
                if !matrix::rename(&mut trial, key, name) {
                    return Err("名称为空或已被同类对象使用".into());
                }
            }
        }
        trial.dirty = true;
        trial.touch();
        model::sync_encoding_catalog(&mut trial);
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn save_dictionary_type(
        &mut self,
        id: Option<crate::model::DictionaryTypeId>,
        data: crate::model::dictionary::DictionaryDataType,
    ) -> Result<crate::model::DictionaryTypeId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial.domains.dictionary.save_type(id, data)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn save_dictionary_interface(
        &mut self,
        id: Option<crate::model::DictionaryInterfaceId>,
        interface: crate::model::dictionary::DictionaryInterface,
    ) -> Result<crate::model::DictionaryInterfaceId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial.domains.dictionary.save_interface(id, interface)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn save_dictionary_unit(
        &mut self,
        id: Option<crate::model::DictionaryUnitId>,
        unit: crate::model::dictionary::DictionaryUnit,
    ) -> Result<crate::model::DictionaryUnitId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial.domains.dictionary.save_unit(id, unit)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn save_software_component(
        &mut self,
        id: Option<crate::model::SwcComponentId>,
        component: crate::model::software::SwcComponent,
    ) -> Result<crate::model::SwcComponentId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial.domains.software.save_component(id, component)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn save_software_port(
        &mut self,
        id: Option<crate::model::SwcPortId>,
        port: crate::model::software::SwcPort,
    ) -> Result<crate::model::SwcPortId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial
            .domains
            .software
            .save_port(id, &trial.domains.dictionary, port)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn save_composition(
        &mut self,
        id: Option<crate::model::SwCompositionId>,
        composition: crate::model::software::SwComposition,
    ) -> Result<crate::model::SwCompositionId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial.domains.software.save_composition(id, composition)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn delete_composition(&mut self, id: crate::model::SwCompositionId) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.software.delete_composition(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn save_prototype(
        &mut self,
        composition: crate::model::SwCompositionId,
        id: Option<crate::model::SwComponentPrototypeId>,
        prototype: crate::model::software::SwComponentPrototype,
    ) -> Result<crate::model::SwComponentPrototypeId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial
            .domains
            .software
            .save_prototype(composition, id, prototype)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn delete_prototype(
        &mut self,
        composition: crate::model::SwCompositionId,
        prototype: crate::model::SwComponentPrototypeId,
    ) -> Result<usize, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let removed = trial
            .domains
            .software
            .delete_prototype(composition, prototype)?;
        trial.domains.mapping.delete_for_prototype(prototype);
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(removed)
    }

    pub fn save_connector(
        &mut self,
        composition: crate::model::SwCompositionId,
        id: Option<crate::model::SwConnectorId>,
        connector: crate::model::software::SwConnector,
    ) -> Result<crate::model::SwConnectorId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial
            .domains
            .software
            .save_connector(composition, id, connector)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn delete_connector(
        &mut self,
        composition: crate::model::SwCompositionId,
        connector: crate::model::SwConnectorId,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial
            .domains
            .software
            .delete_connector(composition, connector)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn save_deployment(
        &mut self,
        id: Option<crate::model::SwcDeploymentId>,
        deployment: crate::model::software::SwcDeployment,
    ) -> Result<crate::model::SwcDeploymentId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial.domains.software.save_deployment(id, deployment)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn delete_deployment(&mut self, id: crate::model::SwcDeploymentId) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.software.delete_deployment(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn save_mapping(
        &mut self,
        id: Option<crate::model::SystemMappingId>,
        mapping: crate::model::mapping::SystemMapping,
    ) -> Result<crate::model::SystemMappingId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial.domains.mapping.save_mapping(id, mapping)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn delete_mapping(&mut self, id: crate::model::SystemMappingId) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.mapping.delete_mapping(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn save_runnable(
        &mut self,
        id: Option<crate::model::RunnableId>,
        runnable: crate::model::behavior::RunnableEntity,
    ) -> Result<crate::model::RunnableId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial.domains.behavior.save_runnable(id, runnable)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn delete_runnable(&mut self, id: crate::model::RunnableId) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.behavior.delete_runnable(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    fn edit_runnable(
        &mut self,
        id: crate::model::RunnableId,
        edit: impl FnOnce(&mut crate::model::behavior::RunnableEntity) -> Result<(), String>,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let runnable = trial
            .domains
            .behavior
            .runnable_mut(id)
            .ok_or_else(|| "That runnable no longer exists.".to_string())?;
        edit(runnable)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn delete_runnable_event(
        &mut self,
        runnable: crate::model::RunnableId,
        id: crate::model::RunnableEventId,
    ) -> Result<(), String> {
        self.edit_runnable(runnable, |item| {
            let before = item.events.len();
            item.events.retain(|event| event.id != id);
            if item.events.len() == before {
                return Err("That event no longer exists.".into());
            }
            Ok(())
        })
    }

    pub fn delete_data_access(
        &mut self,
        runnable: crate::model::RunnableId,
        id: crate::model::DataAccessId,
    ) -> Result<(), String> {
        self.edit_runnable(runnable, |item| {
            let before = item.data_accesses.len();
            item.data_accesses.retain(|access| access.id != id);
            if item.data_accesses.len() == before {
                return Err("That data access no longer exists.".into());
            }
            Ok(())
        })
    }

    pub fn delete_server_call(
        &mut self,
        runnable: crate::model::RunnableId,
        id: crate::model::ServerCallPointId,
    ) -> Result<(), String> {
        self.edit_runnable(runnable, |item| {
            let before = item.server_call_points.len();
            item.server_call_points.retain(|call| call.id != id);
            if item.server_call_points.len() == before {
                return Err("That server call no longer exists.".into());
            }
            Ok(())
        })
    }

    pub fn delete_parameter_access(
        &mut self,
        runnable: crate::model::RunnableId,
        id: crate::model::ParameterAccessId,
    ) -> Result<(), String> {
        self.edit_runnable(runnable, |item| {
            let before = item.parameter_accesses.len();
            item.parameter_accesses.retain(|access| access.id != id);
            if item.parameter_accesses.len() == before {
                return Err("That parameter access no longer exists.".into());
            }
            Ok(())
        })
    }

    pub fn save_per_instance_memory(
        &mut self,
        id: Option<crate::model::PerInstanceMemoryId>,
        memory: crate::model::behavior::PerInstanceMemory,
    ) -> Result<crate::model::PerInstanceMemoryId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial
            .domains
            .behavior
            .save_per_instance_memory(id, memory)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn delete_per_instance_memory(
        &mut self,
        id: crate::model::PerInstanceMemoryId,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.behavior.delete_per_instance_memory(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn save_inter_runnable_variable(
        &mut self,
        id: Option<crate::model::InterRunnableVariableId>,
        variable: crate::model::behavior::InterRunnableVariable,
    ) -> Result<crate::model::InterRunnableVariableId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial
            .domains
            .behavior
            .save_inter_runnable_variable(id, variable)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn delete_inter_runnable_variable(
        &mut self,
        id: crate::model::InterRunnableVariableId,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.behavior.delete_inter_runnable_variable(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn save_bsw_service_need(
        &mut self,
        id: Option<crate::model::BswServiceNeedId>,
        need: crate::model::behavior::BswServiceNeed,
    ) -> Result<crate::model::BswServiceNeedId, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let saved = trial.domains.behavior.save_bsw_service_need(id, need)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(saved)
    }

    pub fn delete_bsw_service_need(
        &mut self,
        id: crate::model::BswServiceNeedId,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.behavior.delete_bsw_service_need(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn delete_dictionary_type(
        &mut self,
        id: crate::model::DictionaryTypeId,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.dictionary.delete_type(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn delete_dictionary_interface(
        &mut self,
        id: crate::model::DictionaryInterfaceId,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        if trial
            .domains
            .software
            .ports
            .iter()
            .any(|port| port.interface == Some(id))
        {
            return Err("The dictionary interface is still used by SWC ports.".into());
        }
        trial.domains.dictionary.delete_interface(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn delete_dictionary_unit(
        &mut self,
        id: crate::model::DictionaryUnitId,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.dictionary.delete_unit(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn delete_software_component(
        &mut self,
        id: crate::model::SwcComponentId,
    ) -> Result<usize, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let removed = trial.domains.software.delete_component(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(removed)
    }

    pub fn delete_software_port(&mut self, id: crate::model::SwcPortId) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.domains.software.delete_port(id)?;
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn preview_dictionary_sync(&self) -> crate::model::dictionary::DictionarySyncReport {
        let mut dictionary = self.project.domains.dictionary.clone();
        dictionary.sync_generated_from_if_model(&self.project.model, false)
    }

    pub fn apply_dictionary_sync(&mut self) -> crate::model::dictionary::DictionarySyncReport {
        let before = self.project.clone();
        let mut trial = before.clone();
        let report = trial
            .domains
            .dictionary
            .sync_generated_from_if_model(&trial.model, true);
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        report
    }

    pub fn export_domains(&self) -> ExportFile<crate::domain_export::DomainExportReport> {
        let (content, report) = crate::domain_export::arxml(&self.project);
        ExportFile {
            filename: crate::domain_export::default_name(&self.project.name),
            content,
            report,
        }
    }

    pub fn export_system(&self) -> ExportFile<crate::system_export::SystemExportReport> {
        let (content, report) = crate::system_export::arxml(&self.project);
        ExportFile {
            filename: crate::system_export::default_name(&self.project.name),
            content,
            report,
        }
    }

    pub fn export_system_ecu(
        &self,
        ecu: EcuId,
    ) -> ExportFile<crate::system_export::SystemExportReport> {
        let (content, report) = crate::system_export::ecu_extract(&self.project, ecu);
        let ecu_name = self
            .project
            .comm
            .ecu(ecu)
            .map(|item| item.name.as_str())
            .unwrap_or("ECU");
        ExportFile {
            filename: crate::system_export::default_extract_name(&self.project.name, ecu_name),
            content,
            report,
        }
    }

    pub fn update_description(&mut self, key: Key, text: &str) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        if key.kind == Kind::Rule || trial.describe(key).is_none() {
            return Err("该对象已不在模型中".into());
        }
        let text = text.trim().to_string();
        let text = (!text.is_empty()).then_some(text);
        match key.kind {
            Kind::Interface => {
                if let Some(interface) = trial
                    .model
                    .interfaces
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    interface.comment = text;
                    interface.edited = true;
                }
            }
            Kind::DataType => {
                if let Some(data_type) = trial
                    .model
                    .types
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    data_type.comment = text;
                    data_type.edited = true;
                }
            }
            Kind::DataElement => {
                if let Some(element) = trial
                    .model
                    .elements
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    element.comment = text;
                    element.status = crate::model::GenStatus::Modified;
                }
            }
            Kind::DictionaryType => {
                if let Some(item) = trial
                    .domains
                    .dictionary
                    .data_types
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            Kind::DictionaryInterface => {
                if let Some(item) = trial
                    .domains
                    .dictionary
                    .interfaces
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            Kind::DictionaryUnit => {
                if let Some(item) = trial
                    .domains
                    .dictionary
                    .units
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            Kind::DictionaryCompuMethod => {
                if let Some(item) = trial
                    .domains
                    .dictionary
                    .compu_methods
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            Kind::DictionaryConstraint => {
                if let Some(item) = trial
                    .domains
                    .dictionary
                    .constraints
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            Kind::DictionaryConstant => {
                if let Some(item) = trial
                    .domains
                    .dictionary
                    .constants
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            Kind::DictionaryParameter => {
                if let Some(item) = trial
                    .domains
                    .dictionary
                    .parameters
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            Kind::DictionaryMappingSet => {
                if let Some(item) = trial
                    .domains
                    .dictionary
                    .mapping_sets
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            Kind::SoftwareComponent => {
                if let Some(item) = trial
                    .domains
                    .software
                    .components
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            Kind::SoftwarePort => {
                if let Some(item) = trial
                    .domains
                    .software
                    .ports
                    .iter_mut()
                    .find(|item| item.id.get() == key.id)
                {
                    item.description = text;
                }
            }
            _ => trial.comm.set_description(key, text.as_deref()),
        }
        trial.dirty = true;
        trial.touch();
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn edit_element(
        &mut self,
        id: u32,
        name: Option<&str>,
        data_type: Option<u32>,
        interface: Option<u32>,
        comment: Option<&str>,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        model::edit_element(&mut trial, id, name, data_type, interface, comment)?;
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn edit_interface(&mut self, id: u32, name: &str) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        model::edit_interface(&mut trial, id, name)?;
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn edit_data_type(
        &mut self,
        id: u32,
        name: &str,
        base_type: &str,
        unit: Option<&str>,
        factor: f64,
        offset: f64,
    ) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        model::edit_data_type(&mut trial, id, name, base_type, unit, factor, offset)?;
        self.commit_trial(before, trial);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Catalog: units and computation methods
    // -----------------------------------------------------------------------

    pub fn save_unit(&mut self, edit: &UnitEdit) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let short = edit.short_name.trim().to_string();
        let display = edit.display_name.trim().to_string();
        if short.is_empty() || display.is_empty() {
            return Err("单位需要短名和显示名".into());
        }
        if !crate::export::identifier_ok(&short) {
            return Err("单位短名必须以字母开头，只能包含字母和数字".into());
        }
        if trial.comm.units.iter().any(|unit| {
            Some(unit.id.get()) != edit.id && unit.short_name.eq_ignore_ascii_case(&short)
        }) {
            return Err(format!("单位短名 {short} 已被使用"));
        }
        let id = edit.id.map(UnitId).unwrap_or_else(|| {
            UnitId(
                trial
                    .comm
                    .units
                    .iter()
                    .map(|unit| unit.id.get())
                    .max()
                    .unwrap_or(0)
                    + 1,
            )
        });
        let unit = Unit {
            id,
            short_name: short,
            long_name: edit.long_name.trim().to_string(),
            display_name: display.clone(),
            factor_si_to_unit: edit.factor_si_to_unit,
            offset_si_to_unit: edit.offset_si_to_unit,
        };
        match trial.comm.units.iter_mut().find(|item| item.id == id) {
            Some(item) => *item = unit,
            None => trial.comm.units.push(unit),
        }
        let methods: Vec<CompuMethodId> = trial
            .comm
            .compu_methods
            .iter()
            .filter(|method| method.unit == Some(id))
            .map(|method| method.id)
            .collect();
        for signal in &mut trial.comm.signals {
            if signal
                .compu_method
                .is_some_and(|method| methods.contains(&method))
            {
                signal.unit = Some(display.clone());
            }
        }
        for data_type in &mut trial.model.types {
            if data_type
                .compu_method
                .is_some_and(|method| methods.contains(&method))
            {
                data_type.unit = Some(display.clone());
            }
        }
        model::sync_encoding_catalog(&mut trial);
        if !trial.model.elements.is_empty() {
            model::apply_generation(&mut trial);
            model::sync_encoding_catalog(&mut trial);
        }
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn save_compu_method(&mut self, edit: &CompuMethodEdit) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let name = edit.name.trim().to_string();
        if name.is_empty() {
            return Err("计算方法需要名称".into());
        }
        if !crate::export::identifier_ok(&name) {
            return Err("计算方法名称必须以字母开头，只能包含字母和数字".into());
        }
        if trial.comm.compu_methods.iter().any(|method| {
            Some(method.id.get()) != edit.id && method.name.eq_ignore_ascii_case(&name)
        }) {
            return Err(format!("计算方法 {name} 已被使用"));
        }
        if let Some(unit) = edit.unit
            && trial.comm.units.iter().all(|item| item.id.get() != unit)
        {
            return Err("该单位不在目录中".into());
        }
        let mut factor = edit.factor;
        let mut offset = edit.offset;
        let mut values = edit.values.clone();
        match edit.category {
            crate::model::CompuMethodCategory::Linear => values.clear(),
            crate::model::CompuMethodCategory::TextTable => {
                if values.is_empty() {
                    return Err("文本表计算方法至少需要一个值".into());
                }
                factor = 1.0;
                offset = 0.0;
            }
            crate::model::CompuMethodCategory::ScaleLinearAndTextTable => {
                if values.is_empty() {
                    return Err("线性+文本表计算方法至少需要一个文本值".into());
                }
                if factor == 0.0 {
                    return Err("线性+文本表计算方法的系数不能为 0".into());
                }
            }
        }
        let id = edit.id.map(CompuMethodId).unwrap_or_else(|| {
            CompuMethodId(
                trial
                    .comm
                    .compu_methods
                    .iter()
                    .map(|method| method.id.get())
                    .max()
                    .unwrap_or(0)
                    + 1,
            )
        });
        let method = CompuMethod {
            id,
            name,
            category: edit.category,
            unit: edit.unit.map(UnitId),
            factor,
            offset,
            values: values.clone(),
        };
        match trial
            .comm
            .compu_methods
            .iter_mut()
            .find(|item| item.id == id)
        {
            Some(item) => *item = method,
            None => trial.comm.compu_methods.push(method),
        }
        let unit = edit
            .unit
            .and_then(|unit| trial.comm.units.iter().find(|item| item.id.get() == unit));
        let unit = unit.map(|unit| unit.display_name.clone());
        for signal in &mut trial.comm.signals {
            if signal.compu_method == Some(id) {
                signal.factor = factor;
                signal.offset = offset;
                signal.values = values.clone();
                signal.unit = unit.clone();
            }
        }
        for data_type in &mut trial.model.types {
            if data_type.compu_method == Some(id) {
                data_type.factor = (factor != 1.0).then_some(factor);
                data_type.offset = (offset != 0.0).then_some(offset);
                data_type.values = values.clone();
                data_type.unit = unit.clone();
            }
        }
        model::apply_generation(&mut trial);
        model::sync_encoding_catalog(&mut trial);
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn merge_units(&mut self, source: u32, target: u32) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        model::merge_units(&mut trial, UnitId(source), UnitId(target))?;
        model::sync_encoding_catalog(&mut trial);
        if !trial.model.elements.is_empty() {
            model::apply_generation(&mut trial);
            model::sync_encoding_catalog(&mut trial);
        }
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn delete_unit(&mut self, id: u32) -> Result<(), String> {
        if self
            .project
            .comm
            .compu_methods
            .iter()
            .any(|method| method.unit == Some(UnitId(id)))
        {
            return Err("该单位仍被计算方法使用，请先解除引用".into());
        }
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.comm.units.retain(|unit| unit.id.get() != id);
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn delete_compu_method(&mut self, id: u32) -> Result<(), String> {
        if self
            .project
            .comm
            .signals
            .iter()
            .any(|signal| signal.compu_method == Some(CompuMethodId(id)))
            || self
                .project
                .model
                .types
                .iter()
                .any(|data_type| data_type.compu_method == Some(CompuMethodId(id)))
        {
            return Err("该计算方法仍被信号或数据类型使用".into());
        }
        let before = self.project.clone();
        let mut trial = before.clone();
        trial
            .comm
            .compu_methods
            .retain(|method| method.id != CompuMethodId(id));
        self.commit_trial(before, trial);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Ethernet SoAd, gateways, SOME/IP
    // -----------------------------------------------------------------------

    pub fn save_socket(&mut self, edit: &matrix::SoAdSocketEdit) -> Result<u32, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let id = matrix::save_socket(&mut trial, edit)?;
        self.commit_trial(before, trial);
        Ok(id)
    }

    pub fn delete_socket(&mut self, id: u32) {
        let before = self.project.clone();
        let mut trial = before.clone();
        matrix::delete_socket(&mut trial, id);
        self.commit_trial(before, trial);
    }

    pub fn save_bundle(&mut self, edit: &matrix::SoAdBundleEdit) -> Result<u32, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let id = matrix::save_bundle(&mut trial, edit)?;
        self.commit_trial(before, trial);
        Ok(id)
    }

    pub fn delete_bundle(&mut self, id: u32) {
        let before = self.project.clone();
        let mut trial = before.clone();
        matrix::delete_bundle(&mut trial, id);
        self.commit_trial(before, trial);
    }

    pub fn rename_routing_group(&mut self, from: &str, to: &str) -> Result<usize, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let changed = matrix::rename_routing_group(&mut trial, from, to)?;
        self.commit_trial(before, trial);
        Ok(changed)
    }

    pub fn delete_routing_group(&mut self, name: &str) -> Result<usize, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let changed = matrix::delete_routing_group(&mut trial, name)?;
        self.commit_trial(before, trial);
        Ok(changed)
    }

    pub fn save_gateway(&mut self, edit: &matrix::GatewayEdit) -> Result<u32, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let id = matrix::save_gateway(&mut trial, edit)?;
        self.commit_trial(before, trial);
        Ok(id)
    }

    pub fn delete_gateway(&mut self, id: u32) {
        let before = self.project.clone();
        let mut trial = before.clone();
        matrix::delete_gateway(&mut trial, id);
        self.commit_trial(before, trial);
    }

    pub fn save_service(&mut self, edit: &matrix::SomeIpServiceEdit) -> Result<u32, String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        let id = matrix::save_service(&mut trial, edit)?;
        self.commit_trial(before, trial);
        Ok(id)
    }

    pub fn delete_service(&mut self, id: u32) {
        let before = self.project.clone();
        let mut trial = before.clone();
        matrix::delete_service(&mut trial, id);
        self.commit_trial(before, trial);
    }

    // -----------------------------------------------------------------------
    // Rules, export selection and baseline
    // -----------------------------------------------------------------------

    pub fn update_rules(&mut self, rules: Rules) {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.rules = rules;
        trial.touch();
        trial.dirty = true;
        trial.log(Phase::Generation, "Mapping rules changed.");
        self.commit_trial(before, trial);
    }

    pub fn apply_rule_choice(&mut self, section: &str, option: &str) -> Result<(), String> {
        let mut rules = self.project.rules.clone();
        match section {
            "Interface grouping" => {
                let value = Grouping::all()
                    .into_iter()
                    .find(|value| model::describe_grouping(*value) == option)
                    .ok_or_else(|| format!("未知分组选项：{option}"))?;
                rules.grouping = value;
            }
            "Data element naming" => {
                let value = Naming::all()
                    .into_iter()
                    .find(|value| model::describe_naming(*value) == option)
                    .ok_or_else(|| format!("未知命名选项：{option}"))?;
                rules.naming = value;
            }
            "Data type mapping" => {
                let value = TypeMapping::all()
                    .into_iter()
                    .find(|value| model::describe_type_mapping(*value) == option)
                    .ok_or_else(|| format!("未知类型映射选项：{option}"))?;
                rules.type_mapping = value;
            }
            _ => return Err(format!("未知规则分组：{section}")),
        }
        self.update_rules(rules);
        Ok(())
    }

    pub fn set_export_ecus(&mut self, ecus: Vec<EcuId>) {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.export_ecus = ecus;
        trial.touch();
        self.commit_trial(before, trial);
    }

    pub fn set_baseline(&mut self) -> crate::model::BaselineDiff {
        let before = self.project.clone();
        let mut trial = before.clone();
        trial.mapping_baseline = Some(model::capture_baseline(&trial));
        trial.touch();
        let diff = trial
            .mapping_baseline
            .as_ref()
            .map(|baseline| baseline.diff(&trial))
            .unwrap_or_else(|| model::capture_baseline(&trial).diff(&trial));
        self.commit_trial(before, trial);
        diff
    }

    pub fn confirm_types(&mut self, ids: &[u32]) -> String {
        let before = self.project.clone();
        let mut trial = before.clone();
        let review_ids = if ids.is_empty() {
            model::reviewable_types(&trial)
                .into_iter()
                .map(|(id, _, _)| id)
                .collect()
        } else {
            ids.to_vec()
        };
        let names = model::confirm_data_types(&mut trial, &review_ids);
        if names.is_empty() {
            return "没有需要确认的数据类型".into();
        }
        trial.log(
            Phase::Generation,
            format!("Confirmed data types: {}", names.join(", ")),
        );
        model::apply_generation(&mut trial);
        model::sync_encoding_catalog(&mut trial);
        self.commit_trial(before, trial);
        format!("已确认 {} 个数据类型并重新生成", names.len())
    }

    pub fn clear_type_confirmation(&mut self, name: &str) -> Result<(), String> {
        let before = self.project.clone();
        let mut trial = before.clone();
        if !model::clear_type_confirmation(&mut trial, name) {
            return Err(format!("{name} 没有人工确认记录"));
        }
        trial.log(
            Phase::Generation,
            format!("{name} is flagged for review again."),
        );
        model::apply_generation(&mut trial);
        model::sync_encoding_catalog(&mut trial);
        self.commit_trial(before, trial);
        Ok(())
    }

    pub fn export_ecu_dbc(
        &self,
        ecu: EcuId,
        network: Option<NetworkId>,
    ) -> Result<ExportFile<crate::dbc_export::DbcReport>, String> {
        if self.project.comm.ecu(ecu).is_none() {
            return Err(format!("ECU #{} is not in the matrix.", ecu.get()));
        }
        let scoped = crate::scope::for_ecu(&self.project, ecu);
        let network = network
            .filter(|network| {
                scoped
                    .comm
                    .network(*network)
                    .is_some_and(|network| network.medium.eq_ignore_ascii_case("CAN"))
            })
            .or_else(|| {
                scoped
                    .comm
                    .networks
                    .iter()
                    .find(|network| network.medium.eq_ignore_ascii_case("CAN"))
                    .map(|network| network.id)
            })
            .ok_or_else(|| "该 ECU 没有可导出的 CAN / CAN FD 网络".to_string())?;
        let (content, report) = crate::dbc_export::dbc(&scoped, Some(network));
        let name = scoped
            .comm
            .network(network)
            .map(|network| network.name.clone())
            .unwrap_or_else(|| "CAN".into());
        let filename = crate::dbc_export::default_name(
            &format!(
                "{}_{}",
                scoped.name,
                self.project
                    .comm
                    .ecu(ecu)
                    .map(|ecu| ecu.name.as_str())
                    .unwrap_or("ECU")
            ),
            &name,
        );
        Ok(ExportFile {
            filename,
            content,
            report,
        })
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

    #[test]
    fn scoped_exports_and_supplier_compare_work_on_the_sample() {
        let mut session = Session::new();
        session.load_sample();
        let network = session
            .project()
            .comm
            .networks
            .first()
            .map(|network| network.id.get())
            .expect("sample network");
        let scoped = session
            .export_matrix_scope(&[network])
            .expect("scoped matrix export");
        assert!(!scoped.content.is_empty());
        let ecu = session.project().comm.ecus[0].id;
        let extract = session.export_matrix_ecu(ecu).expect("ECU extract");
        assert!(!extract.content.is_empty());
        let matrix = session.export_matrix().expect("matrix export");
        let dir = std::env::temp_dir().join(format!("roxy-native-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("matrix.arxml");
        std::fs::write(&path, &matrix.content).expect("write temp matrix");
        let (diff, entries) = session
            .compare_supplier_paths(std::slice::from_ref(&path))
            .expect("supplier compare");
        assert!(!entries.is_empty());
        assert!(!diff.rows.is_empty(), "{}", diff.headline());
        assert_eq!(diff.added, 0, "{}", diff.headline());
        assert!(
            session
                .merge_supplier_paths(std::slice::from_ref(&path), vec![], false)
                .is_err(),
            "merge without a selection must be refused"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
