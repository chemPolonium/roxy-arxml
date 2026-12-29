//! Project files.
//!
//! A `.raproj` stores what the engineer produced — rules, interface model,
//! traceability, export selection — and points at the source ARXML instead of
//! embedding it. Loading re-reads those matrix files, so a project file stays
//! small and the communication model is always the one the files describe.
//! Legacy `.roxyproj` files use the same JSON format and remain readable.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{
    Diagnostic, GenerationReport, IfModel, PageLayout, Phase, Project, ProjectDomains, Rules,
    Severity,
};

/// Version 2 records every matrix file and its fingerprint; version 1 recorded
/// only the first one, which silently dropped the rest of a merge on reopen.
/// Version 3 adds the table layout (sort, state chip, dragged widths).
/// Version 4 stores the communication matrix itself once it has been edited, so a
/// reopen shows the operator's matrix instead of re-reading the files over it.
/// Version 5 keeps the appended ARXML texts so Add ARXML still works after a reopen.
/// Version 6 stores the interface baseline used for change-impact reporting.
/// Version 7 adds the separate `domains` container for future dictionary,
/// software, mapping and behavior state; missing domains default to empty.
pub const FORMAT_VERSION: u32 = 7;
pub const PROJECT_EXTENSION: &str = "raproj";
/// Older project files keep the previous suffix but the same JSON container.
pub const LEGACY_PROJECT_EXTENSION: &str = "roxyproj";

/// True for both the current `.raproj` suffix and the legacy `.roxyproj` one.
pub fn is_project_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case(PROJECT_EXTENSION)
                || extension.eq_ignore_ascii_case(LEGACY_PROJECT_EXTENSION)
        })
}

/// Strip the current or legacy project suffix, case-insensitively.
pub fn strip_project_extension(name: &str) -> &str {
    let trimmed = name.trim();
    for extension in [PROJECT_EXTENSION, LEGACY_PROJECT_EXTENSION] {
        let suffix = format!(".{extension}");
        if trimmed.len() >= suffix.len()
            && trimmed.is_char_boundary(trimmed.len() - suffix.len())
            && trimmed[trimmed.len() - suffix.len()..].eq_ignore_ascii_case(&suffix)
        {
            return &trimmed[..trimmed.len() - suffix.len()];
        }
    }
    trimmed
}

/// Project name taken from an opened file name, accepting both suffixes.
pub fn project_stem(file_name: &str) -> String {
    strip_project_extension(file_name).trim().to_string()
}

/// A file name safe on Windows, used for the browser download.
pub fn default_name(name: &str) -> String {
    let sanitized: String = strip_project_extension(name)
        .chars()
        .map(|character| {
            if character.is_control()
                || matches!(
                    character,
                    '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                )
            {
                '_'
            } else {
                character
            }
        })
        .collect();
    let stem =
        sanitized.trim_matches(|character: char| character == '_' || character.is_whitespace());
    let stem = if stem.is_empty() { "Project" } else { stem };
    format!("{stem}.{PROJECT_EXTENSION}")
}

#[derive(Serialize, Deserialize)]
struct ProjectFile {
    format_version: u32,
    name: String,
    source_file: Option<String>,
    rules: Rules,
    #[serde(default)]
    schema: crate::model::SchemaVersion,
    export_ecus: Vec<crate::model::EcuId>,
    model: IfModel,
    /// Persistent state for the Phase 1+ domain modules. Version 6 files omit
    /// this field and reopen with empty defaults.
    #[serde(default)]
    domains: ProjectDomains,
    /// The report of the last generation, so reopening a project still explains
    /// what the rules did.
    #[serde(default)]
    generation: Option<GenerationReport>,
    /// The report of the last export, so reopening still shows what was written.
    #[serde(default)]
    export_report: Option<crate::export::ExportReport>,
    /// The report of the last matrix write, kept for the same reason.
    #[serde(default)]
    matrix_report: Option<crate::matrix_write::MatrixReport>,
    /// Absolute paths of the matrices this project was read from, so a reopen can
    /// re-read the whole set instead of the first file only.
    #[serde(default)]
    source_paths: Vec<String>,
    /// Fingerprint of each of those files as it was when the model was built.
    #[serde(default)]
    source_stamps: Vec<(String, String)>,
    /// Version 1 recorded a single path; it is migrated into `source_paths`.
    #[serde(default)]
    source_path: Option<String>,
    /// Data type names confirmed by hand; the next generation clears their
    /// review flag again.
    #[serde(default)]
    confirmed_types: Vec<String>,
    #[serde(default)]
    last_export: Option<String>,
    /// How each grid was left. Older files simply reopen with the default layout.
    #[serde(default)]
    layout: Vec<PageLayout>,
    /// The matrix as the operator left it, present only when it was edited here. A
    /// project whose matrix is untouched keeps pointing at its source files instead
    /// of embedding a copy.
    #[serde(default)]
    comm: Option<crate::model::Comm>,
    #[serde(default)]
    matrix_edited: bool,
    /// `(kind, id, the name it had when read)` for every renamed matrix object.
    #[serde(default)]
    matrix_origin: Vec<(crate::model::Kind, u32, String)>,
    /// Source texts kept only when the project has no files to re-read (an
    /// appended matrix). This is what lets Add ARXML continue after a reopen.
    #[serde(default)]
    source_documents: Vec<SourceDocumentFile>,
    /// Interface model captured at the last export or by hand.
    #[serde(default)]
    mapping_baseline: Option<crate::model::MappingBaseline>,
    /// Supplier files compared and applied to this project, newest first.
    #[serde(default)]
    supplier_files: Vec<crate::model::SupplierFileRecord>,
}

#[derive(Serialize, Deserialize)]
struct SourceDocumentFile {
    name: String,
    text: String,
}

impl ProjectFile {
    fn from_project(project: &Project) -> Self {
        Self {
            format_version: FORMAT_VERSION,
            name: project.name.clone(),
            source_file: project.source_file.clone(),
            rules: project.rules.clone(),
            schema: project.schema,
            export_ecus: project.export_ecus.clone(),
            model: clone_model(&project.model),
            domains: project.domains.clone(),
            generation: project.generation.clone(),
            export_report: project.export_report.clone(),
            matrix_report: project.matrix_report.clone(),
            source_paths: project
                .source_paths
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
            source_stamps: project.source_stamps.clone(),
            source_path: None,
            confirmed_types: project.confirmed_types.clone(),
            last_export: project.last_export.clone(),
            layout: project.layout.clone(),
            comm: project.matrix_edited.then(|| project.comm.clone()),
            matrix_edited: project.matrix_edited,
            matrix_origin: project.matrix_origin.clone(),
            source_documents: if project.source_paths.is_empty() {
                project
                    .source_documents
                    .iter()
                    .map(|document| SourceDocumentFile {
                        name: document.name.clone(),
                        text: document.text.to_string(),
                    })
                    .collect()
            } else {
                vec![]
            },
            mapping_baseline: project.mapping_baseline.clone(),
            supplier_files: project.supplier_files.clone(),
        }
    }
}

fn clone_model(model: &IfModel) -> IfModel {
    // `IfModel` is Serialize, so the round trip doubles as a deep copy and keeps
    // one definition of what a saved model contains.
    let text = serde_json::to_string(model).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Serialise a project for the browser download or for `save`.
pub fn to_json(project: &Project) -> Result<String, String> {
    if project.is_empty() {
        return Err("There is nothing to save yet. Import a communication matrix first.".into());
    }
    let file = ProjectFile::from_project(project);
    serde_json::to_string_pretty(&file)
        .map_err(|error| format!("Could not serialise the project: {error}"))
}

pub fn save(path: &Path, project: &Project) -> Result<(), String> {
    let text = to_json(project)?;
    std::fs::write(path, text)
        .map_err(|error| format!("Could not write {}: {error}", path.display()))
}

/// Read a project uploaded by the browser. Source matrix paths are still
/// re-read when they exist; when they do not, the matrix stored in the project
/// is used as-is.
pub fn from_json(text: &str) -> Result<Project, String> {
    load_text(text, None)
}

pub fn load(path: &Path) -> Result<Project, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    load_text(&text, Some(path))
}

fn load_text(text: &str, path: Option<&Path>) -> Result<Project, String> {
    let label = path
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "This project file".to_string());
    let file: ProjectFile = serde_json::from_str(text)
        .map_err(|error| format!("{label} is not a Roxy project file: {error}"))?;
    if file.format_version > FORMAT_VERSION {
        return Err(format!(
            "{label} was written by a newer format (version {}); this build reads up to version {FORMAT_VERSION}.",
            file.format_version
        ));
    }

    // Version 1 recorded only the first file of a merge; migrate it so an old
    // project still re-reads what it can.
    let mut recorded: Vec<PathBuf> = file.source_paths.iter().map(PathBuf::from).collect();
    if recorded.is_empty() {
        recorded = file.source_path.map(PathBuf::from).into_iter().collect();
    }
    let present: Vec<PathBuf> = recorded
        .iter()
        .filter(|path| path.is_file())
        .cloned()
        .collect();
    let source_documents: Vec<crate::model::SourceDocument> = file
        .source_documents
        .iter()
        .map(|document| crate::model::SourceDocument {
            name: document.name.clone(),
            text: std::sync::Arc::from(document.text.as_str()),
        })
        .collect();

    // A matrix edited here is the project's own. The files it was read from are only
    // a check that nothing changed underneath: re-parsing over the stored matrix was
    // how a reopen used to lose every matrix edit without saying so.
    let stored = file.comm;
    let mut project = match stored {
        Some(comm) => {
            let mut read = Project::default();
            read.name = file.name.clone();
            read.source_file = file.source_file.clone();
            read.source_paths = present.clone();
            read.source_stamps = file.source_stamps.clone();
            read.mock = false;
            read.comm = comm;
            if present.is_empty() {
                read.log(
                    Phase::Import,
                    "The matrix edits this project carries were restored; the files they were read from are not where they were, so nothing was re-read.",
                );
            } else {
                match crate::import::parse_files(&present) {
                    Ok(import) => {
                        let changed = file.source_stamps.iter().any(|(path, stamp)| {
                            import
                                .stamps
                                .iter()
                                .any(|(now, current)| now == path && current != stamp)
                        });
                        read.source_stamps = import.stamps.clone();
                        read.diagnostics = import.diagnostics;
                        if changed {
                            read.diagnostics.push(
                                Diagnostic::new(
                                    Severity::Warning,
                                    "RXA-1118",
                                    "A matrix file changed on disk since this project read it. The matrix shown is the one edited in this project; the new file was not read over it.",
                                    Phase::Import,
                                )
                                .action(
                                    "Import the matrix again from Import ARXML if you want the file's version instead of your edits.",
                                ),
                            );
                        }
                        read.log(
                            Phase::Import,
                            format!(
                                "The matrix edits this project carries were restored; {} matrix file(s) were re-read only to check they still match what was read.",
                                present.len()
                            ),
                        );
                    }
                    Err(error) => {
                        read.diagnostics.push(
                            Diagnostic::new(
                                Severity::Warning,
                                "RXA-1117",
                                format!(
                                    "The matrix edits this project carries were restored, but the source files could not be re-read: {error}"
                                ),
                                Phase::Import,
                            )
                            .action(
                                "Check the matrix file is where this project records it; the edited matrix itself is unaffected.",
                            ),
                        );
                        read.log(
                            Phase::Import,
                            format!("The edited matrix was restored; the source files could not be re-read: {error}"),
                        );
                    }
                }
            }
            read
        }
        None if present.is_empty() => {
            let mut sample = crate::mock::sample(file.source_file.clone());
            let reason = if recorded.is_empty() {
                "This project records no matrix file".to_string()
            } else {
                format!(
                    "None of the {} matrix file(s) this project records is where it was",
                    recorded.len()
                )
            };
            sample.log(
            Phase::Import,
            format!(
                "{reason}, so the built-in sample was re-created; the matrix was not parsed from ARXML, and the saved model may point at signals that are not in it."
            ),
        );
            sample
        }
        None => match crate::import::parse_files(&present) {
            Ok(import) => {
                let mut read = Project::default();
                read.name = file.name.clone();
                read.source_file = file.source_file.clone();
                read.source_paths = present.clone();
                read.source_stamps = import.stamps.clone();
                read.mock = false;
                read.comm = import.comm;
                read.provenance = import.provenance;
                read.diagnostics = import.diagnostics;
                read.log(
                    Phase::Import,
                    format!(
                        "Matrix re-read from {}.",
                        present
                            .iter()
                            .map(|path| path.display().to_string())
                            .collect::<Vec<_>>()
                            .join(" + ")
                    ),
                );
                if present.len() != recorded.len() {
                    read.log(
                        Phase::Import,
                        format!(
                            "{} of the {} matrix file(s) this project records are missing; the rest were re-read.",
                            recorded.len() - present.len(),
                            recorded.len()
                        ),
                    );
                }
                report_changed_files(&mut read, &file.source_stamps, &import.stamps);
                read
            }
            Err(error) => {
                let mut fallback = crate::mock::sample(file.source_file.clone());
                fallback.log(
                    Phase::Import,
                    format!("{error} — the built-in sample was loaded instead."),
                );
                fallback
            }
        },
    };
    project.name = file.name;
    project.path = path.map(|path| path.to_path_buf());
    project.rules = file.rules;
    project.schema = file.schema;
    project.export_ecus = file.export_ecus;
    project.model = file.model;
    project.domains = file.domains;
    project.generation = file.generation;
    project.export_report = file.export_report;
    project.matrix_report = file.matrix_report;
    project.confirmed_types = file.confirmed_types;
    project.last_export = file.last_export;
    project.layout = file.layout;
    project.matrix_edited = file.matrix_edited;
    project.matrix_origin = file.matrix_origin;
    project.source_documents = source_documents;
    project.mapping_baseline = file.mapping_baseline;
    project.supplier_files = file.supplier_files;
    project.dirty = false;
    let source = path
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "an uploaded project file".to_string());
    project.log(
        Phase::Import,
        format!(
            "Project opened from {source} ({} interfaces, {} data elements).",
            project.model.interfaces.len(),
            project.model.elements.len()
        ),
    );
    if !project.model.elements.is_empty() {
        project.stage = crate::model::Stage::Generated;
    }
    Ok(project)
}

/// Say so when the file on disk is no longer the copy the model was generated
/// from. Without this the reopened project shows a report about signals that the
/// current file no longer has, and looks like the generator got it wrong.
fn report_changed_files(
    project: &mut Project,
    saved: &[(String, String)],
    current: &[(String, String)],
) {
    // A project saved before fingerprints existed cannot be compared.
    if saved.is_empty() {
        return;
    }
    let changed: Vec<String> = current
        .iter()
        .filter(|(path, stamp)| {
            saved
                .iter()
                .any(|(saved_path, saved_stamp)| saved_path == path && saved_stamp != stamp)
        })
        .map(|(path, _)| {
            Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone())
        })
        .collect();
    if changed.is_empty() {
        return;
    }
    let message = format!(
        "{} of {} matrix file(s) changed since this model was generated: {}. The saved model and its report describe the earlier copy; run Generate Interfaces to match the files on disk.",
        changed.len(),
        saved.len(),
        changed.join(", ")
    );
    project.diagnostics.push(Diagnostic::new(
        Severity::Warning,
        "RXA-1116",
        message.clone(),
        Phase::Import,
    ));
    project.log(Phase::Import, message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_names_use_raproj_and_accept_the_legacy_suffix() {
        assert_eq!(default_name("Body"), "Body.raproj");
        assert_eq!(default_name("Body.raproj"), "Body.raproj");
        assert_eq!(default_name("Body.roxyproj"), "Body.raproj");
        assert_eq!(default_name("Body.ROXYPROJ"), "Body.raproj");
        assert_eq!(project_stem("Body.raproj"), "Body");
        assert_eq!(project_stem("Body.roxyproj"), "Body");
        assert_eq!(project_stem("Body"), "Body");
    }

    #[test]
    fn project_paths_accept_current_and_legacy_extensions() {
        assert!(is_project_path(Path::new("Body.raproj")));
        assert!(is_project_path(Path::new("Body.RAPROJ")));
        assert!(is_project_path(Path::new("Body.roxyproj")));
        assert!(is_project_path(Path::new("Body.ROXYPROJ")));
        assert!(!is_project_path(Path::new("Body.arxml")));
        assert!(!is_project_path(Path::new("Body")));
    }
}
